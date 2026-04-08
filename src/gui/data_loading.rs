use super::*;

impl GpuiRoot {
    pub(super) fn load_people_lookup(&mut self) -> Result<()> {
        let snapshot =
            Self::load_people_lookup_snapshot(&self.db_path, Some(self.explorer.root_person_id.as_str()))?;
        self.explorer.person_lookup = snapshot.people;
        if let Some(root) = snapshot.root_person_id {
            self.explorer.root_person_id = root.clone();
            self.explorer.selected_person_id = Some(root);
        } else {
            self.explorer.root_person_id.clear();
            self.explorer.selected_person_id = None;
        }
        Ok(())
    }

    pub(super) fn load_people_lookup_snapshot(
        db_path: &Path,
        preferred_root: Option<&str>,
    ) -> Result<PeopleLookupSnapshot> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let people = db::people::list_people_lookup(&conn).context("list people lookup")?;
        let default_root: Option<String> = conn
            .query_row(
                "SELECT value FROM metadata WHERE key = 'default_root_person_id' LIMIT 1",
                [],
                |row| row.get(0),
            )
            .ok();

        let has_person =
            |person_id: &str| people.iter().any(|person| person.person_id == person_id);
        let preferred = preferred_root
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.to_uppercase())
            .filter(|value| has_person(value));
        let fallback = default_root
            .map(|value| value.trim().to_uppercase())
            .filter(|value| !value.is_empty())
            .filter(|value| has_person(value));
        let root_person_id = preferred
            .or(fallback)
            .or_else(|| people.first().map(|person| person.person_id.clone()));

        Ok(PeopleLookupSnapshot {
            people,
            root_person_id,
        })
    }

    pub(super) fn load_people_lookup_async(&mut self, reload_tree_after: bool, cx: &mut Context<Self>) {
        if self.explorer.people_lookup_loading {
            return;
        }
        self.explorer.people_lookup_loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        let current_root = self.explorer.root_person_id.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            Self::load_people_lookup_snapshot(&db_path, Some(current_root.as_str()))
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.explorer.people_lookup_loading = false;
                        match result {
                            Ok(snapshot) => {
                                let previous_root = this.explorer.root_person_id.clone();
                                this.explorer.person_lookup = snapshot.people;
                                if let Some(root) = snapshot.root_person_id {
                                    // Track whether this is the very first load (no selection yet
                                    // and nobody being viewed) so we can navigate to root once.
                                    let is_initial = this.explorer.selected_person_id.is_none()
                                        && this.explorer.person_detail.is_none()
                                        && !this.explorer.person_detail_loading;
                                    this.explorer.root_person_id = root.clone();
                                    if this.explorer.selected_person_id.is_none() {
                                        this.explorer.selected_person_id = Some(root.clone());
                                    }
                                    this.sync.input_root.update(cx, |input, _| {
                                        input.set_content(root.clone());
                                    });
                                    this.fs.settings_root_input.update(cx, |input, _| {
                                        input.set_content(root.clone());
                                    });
                                    if reload_tree_after
                                        || this.tree.layout.is_none()
                                        || previous_root != this.explorer.root_person_id
                                    {
                                        // Never navigate from within a background tree reload —
                                        // pass false so load_tree_for_root_async only updates the
                                        // layout without touching the explorer's current person.
                                        this.load_tree_for_root_async(root.clone(), false, cx);
                                    }
                                    // Navigate to root only on initial app load.
                                    if is_initial {
                                        this.load_person_detail_for_id(root, cx);
                                    }
                                } else {
                                    this.explorer.root_person_id.clear();
                                    this.explorer.selected_person_id = None;
                                    this.explorer.person_detail = None;
                                    this.tree.family_tree = None;
                                    this.tree.pedigree = None;
                                    this.tree.layout = None;
                                    this.sync.input_root.update(cx, |input, _| {
                                        input.set_content("");
                                    });
                                    this.fs.settings_root_input.update(cx, |input, _| {
                                        input.set_content("");
                                    });
                                }
                            }
                            Err(err) => this.set_error(format!("load people: {err:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(super) fn load_tree_for_root(&mut self, root_id: String) -> Result<()> {
        let normalized_root = root_id.trim().to_uppercase();
        let snapshot =
            Self::load_tree_snapshot(&self.db_path, &normalized_root, self.tree.pedigree_depth as u32)?;
        self.tree.family_tree = snapshot.family_tree;
        self.tree.pedigree = snapshot.pedigree;
        self.tree.layout = layout_from_sources(
            self.tree.pedigree.as_ref(),
            self.tree.family_tree.as_ref(),
            &self.tree.siblings_cache,
            &self.tree.ancestors_cache,
            &self.tree.children_cache,
            &self.tree.spouses_cache,
            &self.tree.couple_children_cache,
            self.tree.active_spouse_id.as_deref(),
        );
        self.explorer.root_person_id = snapshot.root_person_id.clone();
        self.explorer.selected_person_id = Some(snapshot.root_person_id);
        Ok(())
    }

    pub(super) fn load_tree_snapshot(db_path: &Path, root_id: &str, depth: u32) -> Result<TreeLoadSnapshot> {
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

    pub(super) fn load_tree_for_root_async(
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
                                this.tree.expanded_siblings.clear();
                                this.tree.siblings_cache.clear();
                                this.tree.expanded_spouses.clear();
                                this.tree.spouses_cache.clear();
                                this.invalidate_tree_layout();
                                this.set_layout_animated(layout_from_sources(
                                    this.tree.pedigree.as_ref(),
                                    this.tree.family_tree.as_ref(),
                                    &this.tree.siblings_cache,
                                    &this.tree.ancestors_cache,
                                    &this.tree.children_cache,
                                    &this.tree.spouses_cache,
                                    this.tree.active_spouse_id.as_deref(),
                                ), cx);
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
                            Err(err) => this
                                .set_error(format!("load tree for {normalized_root}: {err:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    pub(super) fn persist_default_root_person_id_value(conn: &rusqlite::Connection, root_person_id: &str) -> Result<()> {
        conn.execute(
            "INSERT INTO metadata(key, value) VALUES('default_root_person_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [root_person_id],
        )
        .context("upsert metadata.default_root_person_id")?;
        Ok(())
    }

    pub(super) fn apply_root_from_settings(&mut self, cx: &mut Context<Self>) {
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
