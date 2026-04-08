use super::*;

impl GpuiRoot {
    pub(crate) fn compose_tree_graph_layout(&self) -> Option<crate::gui::views::tree::GraphLayout> {
        let mut layout = layout_from_sources(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            &self.tree.siblings_cache,
            &self.tree.ancestors_cache,
            &self.tree.children_cache,
            &self.tree.spouses_cache,
            &self.tree.couple_children_cache,
            self.tree.active_spouse_id.as_deref(),
        )?;
        crate::gui::views::tree::reflow_graph_layout(&mut layout, self.tree.zoom, self.tree.tree_w);
        Some(layout)
    }

    pub(crate) fn load_tree_for_root(&mut self, root_id: String) -> Result<()> {
        let normalized_root = root_id.trim().to_uppercase();
        let snapshot = Self::load_tree_snapshot(
            &self.db_path,
            &normalized_root,
            self.tree.pedigree_depth as u32,
        )?;
        self.tree.family_tree = snapshot.family_tree;
        self.tree.pedigree = snapshot.pedigree;
        self.tree.active_spouse_id = Self::default_active_spouse_id(self.tree.family_tree.as_ref());
        self.tree.spouse_menu_open = false;

        // Populate initial visible descendants (including root as generation 1).
        // The UI should initially show 4 generations (counting the root) both
        // upwards (pedigree_depth already controls ancestors) and downwards.
        const INITIAL_VISIBLE_GENERATIONS: usize = 4;
        self.tree.expanded_children_nodes.clear();
        self.tree.children_cache.clear();
        if INITIAL_VISIBLE_GENERATIONS > 1 {
            let conn = db::open_connection(&self.db_path)
                .with_context(|| format!("open db {}", self.db_path.display()))?;
            let mut frontier = vec![snapshot.root_person_id.clone()];
            for _level in 1..INITIAL_VISIBLE_GENERATIONS {
                let mut next_frontier = Vec::new();
                for pid in &frontier {
                    let children = familybook::db::tree::get_person_direct_children(&conn, pid)
                        .with_context(|| format!("get children for {pid}"))?;
                    if !children.is_empty() {
                        self.tree
                            .children_cache
                            .insert(pid.clone(), children.clone());
                        self.tree.expanded_children_nodes.insert(pid.clone());
                        for c in &children {
                            next_frontier.push(c.person_id.clone());
                        }
                    }
                }
                if next_frontier.is_empty() {
                    break;
                }
                frontier = next_frontier;
            }
        }

        self.tree.collapsed_ancestors_nodes.clear();
        self.tree.collapsed_children_nodes.clear();
        self.tree.expanded_spouses.clear();
        self.tree.spouses_cache.clear();
        self.tree.node_spouse_menu_open = None;
        self.tree.node_spouses_available.clear();
        self.invalidate_tree_layout();
        self.tree.layout = self.compose_tree_graph_layout();
        self.explorer.root_person_id = snapshot.root_person_id.clone();
        self.explorer.selected_person_id = Some(snapshot.root_person_id);
        Ok(())
    }

    pub(crate) fn default_active_spouse_id(
        family_tree: Option<&Arc<FamilyTree>>,
    ) -> Option<String> {
        let family = family_tree?;
        let spouses = family_level_nodes(family, "spouse");
        // Default to first spouse; None if zero spouses.
        spouses.first().map(|s| s.person_id.clone())
    }

    pub(crate) fn set_active_spouse(&mut self, spouse_id: Option<String>, cx: &mut Context<Self>) {
        self.clear_non_root_spouse_views(None);
        self.tree.active_spouse_id = spouse_id.clone();
        self.tree.spouse_menu_open = false;
        self.invalidate_tree_layout();
        self.set_layout_animated(self.compose_tree_graph_layout(), cx);
        let msg = match &spouse_id {
            None => "Mostrando todas las parejas".to_string(),
            Some(id) => {
                let label = self
                    .tree
                    .family_tree
                    .as_ref()
                    .and_then(|f| {
                        family_level_nodes(f, "spouse")
                            .iter()
                            .find(|s| s.person_id == *id)
                            .and_then(|s| s.name.as_deref())
                            .map(str::trim)
                            .filter(|n| !n.is_empty())
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| id.clone());
                format!("Mostrando pareja: {label}")
            }
        };
        self.set_info(msg);
        self.debug_tree_action(format!(
            "set_active_spouse spouse={}",
            spouse_id.as_deref().unwrap_or("ALL")
        ));
        cx.notify();
    }

    pub(crate) fn load_tree_snapshot(
        db_path: &Path,
        root_id: &str,
        depth: u32,
    ) -> Result<TreeLoadSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let snapshot = familybook::use_cases::load_tree::load(&conn, root_id, depth)
            .context("load tree snapshot")?;

        Self::persist_default_root_person_id_value(&conn, root_id)?;
        Ok(TreeLoadSnapshot {
            root_person_id: root_id.to_string(),
            family_tree: snapshot.family_tree,
            pedigree: snapshot.pedigree,
        })
    }

    pub(crate) fn load_tree_for_root_async(
        &mut self,
        root_id: String,
        load_person_detail: bool,
        cx: &mut Context<Self>,
    ) {
        self.load_tree_for_root_async_inner(root_id, load_person_detail, true, cx);
    }

    pub(crate) fn load_tree_for_root_async_keep_pan(
        &mut self,
        root_id: String,
        load_person_detail: bool,
        cx: &mut Context<Self>,
    ) {
        self.load_tree_for_root_async_inner(root_id, load_person_detail, false, cx);
    }

    fn load_tree_for_root_async_inner(
        &mut self,
        root_id: String,
        load_person_detail: bool,
        reset_pan: bool,
        cx: &mut Context<Self>,
    ) {
        let normalized_root = root_id.trim().to_uppercase();
        if normalized_root.is_empty() {
            self.set_error(i18n::t(self.lang).status_invalid_root_empty);
            cx.notify();
            return;
        }

        self.tree.tree_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        let depth = self.tree.pedigree_depth as u32;
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let root_for_query = normalized_root.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            // Load the snapshot (pedigree & family tree) first.
                            let snapshot =
                                Self::load_tree_snapshot(&db_path, &root_for_query, depth)?;
                            // Build initial visible descendants cache up to the configured
                            // initial generations (counting the root). This runs in the
                            // background so the UI update can apply a layout that
                            // already includes these descendant nodes.
                            const INITIAL_VISIBLE_GENERATIONS: usize = 4;
                            let mut children_cache: std::collections::HashMap<
                                String,
                                Vec<familybook::db::tree::PersonSummary>,
                            > = std::collections::HashMap::new();
                            let mut expanded_children: std::collections::HashSet<String> =
                                std::collections::HashSet::new();
                            if INITIAL_VISIBLE_GENERATIONS > 1 {
                                let conn = db::open_connection(&db_path)
                                    .with_context(|| format!("open db {}", db_path.display()))?;
                                let mut frontier = vec![snapshot.root_person_id.clone()];
                                for _level in 1..INITIAL_VISIBLE_GENERATIONS {
                                    let mut next_frontier = Vec::new();
                                    for pid in &frontier {
                                        let children =
                                            familybook::db::tree::get_person_direct_children(
                                                &conn, pid,
                                            )
                                            .with_context(|| format!("get children for {pid}"))?;
                                        if !children.is_empty() {
                                            children_cache.insert(pid.clone(), children.clone());
                                            expanded_children.insert(pid.clone());
                                            for c in &children {
                                                next_frontier.push(c.person_id.clone());
                                            }
                                        }
                                    }
                                    if next_frontier.is_empty() {
                                        break;
                                    }
                                    frontier = next_frontier;
                                }
                            }
                            Ok::<_, anyhow::Error>((snapshot, children_cache, expanded_children))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.tree.tree_loading = false;
                        match result {
                            Ok((snapshot, children_cache, expanded_children)) => {
                                let root = snapshot.root_person_id.clone();
                                this.tree.family_tree = snapshot.family_tree;
                                this.tree.pedigree = snapshot.pedigree;
                                this.tree.active_spouse_id =
                                    Self::default_active_spouse_id(this.tree.family_tree.as_ref());
                                this.tree.spouse_menu_open = false;
                                this.tree.expanded_siblings.clear();
                                this.tree.siblings_cache.clear();
                                this.tree.expanded_ancestors.clear();
                                this.tree.ancestors_cache.clear();
                                // Apply the pre-fetched children cache & expanded set
                                this.tree.expanded_children_nodes = expanded_children;
                                this.tree.children_cache = children_cache;
                                this.tree.collapsed_ancestors_nodes.clear();
                                this.tree.collapsed_children_nodes.clear();
                                this.tree.expanded_spouses.clear();
                                this.tree.spouses_cache.clear();
                                this.tree.node_spouse_menu_open = None;
                                this.tree.node_spouses_available.clear();
                                this.tree.couple_children_cache.clear();
                                this.invalidate_tree_layout();
                                this.set_layout_animated(this.compose_tree_graph_layout(), cx);
                                if this.tree.layout_mode
                                    == crate::gui::views::tree::TreeLayoutMode::Descendants
                                {
                                    this.tree.descendants = None;
                                    this.load_descendants_async(cx);
                                }
                                this.explorer.root_person_id = root.clone();
                                if reset_pan {
                                    this.animate_pan_to(0.0, 0.0, cx);
                                }
                                // Automatically enrich any stub nodes visible in this tree
                                // layout (parents, spouses, children, siblings) by syncing
                                // them from FamilySearch in the background.
                                let root_for_enrich = root.clone();
                                this.enqueue_and_auto_sync_layout_stubs(&root_for_enrich, cx);
                                this.sync.input_root.update(cx, |input, _| {
                                    input.set_content(root.clone());
                                });
                                this.fs.settings_root_input.update(cx, |input, _| {
                                    input.set_content(root.clone());
                                });
                                // Only navigate to root if the caller signalled intent
                                // (selected_person_id already set to this root) or if
                                // there is no selection yet (initial load).
                                let should_navigate = load_person_detail
                                    && (this.explorer.selected_person_id.is_none()
                                        || this.explorer.selected_person_id.as_deref()
                                            == Some(root.as_str()));
                                if this.explorer.selected_person_id.is_none() {
                                    this.explorer.selected_person_id = Some(root.clone());
                                }
                                if should_navigate {
                                    this.load_person_detail_for_id(root, cx);
                                }
                            }
                            Err(err) => {
                                this.set_error(format!("load tree for {normalized_root}: {err:#}"))
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(crate) fn persist_default_root_person_id_value(
        conn: &rusqlite::Connection,
        root_person_id: &str,
    ) -> Result<()> {
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('default_root_person_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [root_person_id],
        )
        .context("upsert metadata.default_root_person_id")?;
        Ok(())
    }

    pub(crate) fn apply_root_from_settings(&mut self, cx: &mut Context<Self>) {
        let requested_root = self
            .fs
            .settings_root_input
            .read(cx)
            .content()
            .trim()
            .to_uppercase();
        if requested_root.is_empty() {
            self.set_error(i18n::t(self.lang).status_invalid_root_enter);
            cx.notify();
            return;
        }

        if !self
            .explorer
            .person_lookup
            .iter()
            .any(|person| person.person_id == requested_root)
        {
            self.set_error(format!(
                "Invalid root ID: '{requested_root}' does not exist in the local database."
            ));
            cx.notify();
            return;
        }

        self.explorer.selected_person_id = Some(requested_root.clone());
        self.load_tree_for_root_async(requested_root.clone(), true, cx);
        self.set_info(
            i18n::t(self.lang)
                .status_changing_root
                .replace("{}", &requested_root),
        );
        cx.notify();
    }

    /// Load the descendants tree for the current root, asynchronously.
    pub(crate) fn load_descendants_async(&mut self, cx: &mut gpui::Context<Self>) {
        let root_id = self.explorer.root_person_id.clone();
        if root_id.is_empty() {
            return;
        }
        let db_path = self.db_path.clone();
        let depth = self.tree.pedigree_depth;
        self.tree.descendants = None;
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            familybook::db::tree::load_descendants_tree(&conn, &root_id, depth)
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        match result {
                            Ok(tree) => {
                                this.tree.descendants = Some(std::sync::Arc::new(tree));
                            }
                            Err(e) => {
                                log::warn!("load descendants failed: {e:#}");
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }
}
