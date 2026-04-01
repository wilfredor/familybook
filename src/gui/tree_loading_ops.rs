use super::*;

impl GpuiRoot {
    pub(crate) fn load_tree_for_root(&mut self, root_id: String) -> Result<()> {
        let normalized_root = root_id.trim().to_uppercase();
        let snapshot =
            Self::load_tree_snapshot(&self.db_path, &normalized_root, self.tree.pedigree_depth as u32)?;
        self.tree.family_tree = snapshot.family_tree;
        self.tree.pedigree = snapshot.pedigree;
        self.tree.active_spouse_id = Self::default_active_spouse_id(self.tree.family_tree.as_ref());
        self.tree.spouse_menu_open = false;
        self.tree.collapsed_ancestors_nodes.clear();
        self.tree.collapsed_children_nodes.clear();
        self.tree.layout = layout_from_sources(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            &self.tree.siblings_cache,
            &self.tree.ancestors_cache,
            &self.tree.children_cache,
            self.tree.active_spouse_id.as_deref(),
        );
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
        self.tree.active_spouse_id = spouse_id.clone();
        self.tree.spouse_menu_open = false;
        self.tree.layout = layout_from_sources(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            &self.tree.siblings_cache,
            &self.tree.ancestors_cache,
            &self.tree.children_cache,
            self.tree.active_spouse_id.as_deref(),
        );
        let msg = match &spouse_id {
            None => "Mostrando todas las parejas".to_string(),
            Some(id) => {
                let label = self.tree.family_tree.as_ref()
                    .and_then(|f| family_level_nodes(f, "spouse").iter()
                        .find(|s| s.person_id == *id)
                        .and_then(|s| s.name.as_deref())
                        .map(str::trim)
                        .filter(|n| !n.is_empty())
                        .map(str::to_string))
                    .unwrap_or_else(|| id.clone());
                format!("Mostrando pareja: {label}")
            }
        };
        self.set_info(msg);
        cx.notify();
    }

    pub(crate) fn load_tree_snapshot(db_path: &Path, root_id: &str, depth: u32) -> Result<TreeLoadSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let family_tree = db::tree::get_tree_family(&conn, root_id)
            .context("query family tree")?
            .map(Arc::new);
        let pedigree = db::tree::get_pedigree(&conn, root_id, depth)
            .context("query pedigree")?
            .map(Arc::new);

        Self::persist_default_root_person_id_value(db_path, root_id)?;
        Ok(TreeLoadSnapshot {
            root_person_id: root_id.to_string(),
            family_tree,
            pedigree,
        })
    }

    pub(crate) fn load_tree_for_root_async(
        &mut self,
        root_id: String,
        load_person_detail: bool,
        cx: &mut Context<Self>,
    ) {
        let normalized_root = root_id.trim().to_uppercase();
        if normalized_root.is_empty() {
            self.set_error("Invalid root ID: empty.");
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
                    let result =
                        cx.background_executor()
                            .spawn(async move {
                                Self::load_tree_snapshot(&db_path, &root_for_query, depth)
                            })
                            .await;

                    this.update(&mut cx, |this, cx| {
                        this.tree.tree_loading = false;
                        match result {
                            Ok(snapshot) => {
                                let root = snapshot.root_person_id.clone();
                                this.tree.family_tree = snapshot.family_tree;
                                this.tree.pedigree = snapshot.pedigree;
                                this.tree.active_spouse_id =
                                    Self::default_active_spouse_id(
                                        this.tree.family_tree.as_ref(),
                                    );
                                this.tree.spouse_menu_open = false;
                                this.tree.expanded_siblings.clear();
                                this.tree.siblings_cache.clear();
                                this.tree.expanded_ancestors.clear();
                                this.tree.ancestors_cache.clear();
                                this.tree.expanded_children_nodes.clear();
                                this.tree.children_cache.clear();
                                this.tree.collapsed_ancestors_nodes.clear();
                                this.tree.collapsed_children_nodes.clear();
                                this.tree.layout = layout_from_sources(
                                    this.tree.pedigree.as_ref(),
                                    this.tree.family_tree.as_ref(),
                                    &this.tree.siblings_cache,
                                    &this.tree.ancestors_cache,
                                    &this.tree.children_cache,
                                    this.tree.active_spouse_id.as_deref(),
                                );
                                this.explorer.root_person_id = root.clone();
                                this.animate_pan_to(0.0, 0.0, cx);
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

    pub(crate) fn persist_default_root_person_id_value(db_path: &Path, root_person_id: &str) -> Result<()> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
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
            .fs.settings_root_input
            .read(cx)
            .content()
            .trim()
            .to_uppercase();
        if requested_root.is_empty() {
            self.set_error("Invalid root ID: enter a Person ID.");
            cx.notify();
            return;
        }

        if !self
            .explorer.person_lookup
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
        self.set_info(format!("Changing tree root to {requested_root}..."));
        cx.notify();
    }
}
