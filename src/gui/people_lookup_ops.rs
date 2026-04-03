use super::*;

impl GpuiRoot {
    pub(crate) fn load_people_lookup(&mut self) -> Result<()> {
        let snapshot = Self::load_people_lookup_snapshot(
            &self.db_path,
            Some(self.explorer.root_person_id.as_str()),
        )?;
        self.explorer.person_lookup = snapshot.people;
        if let Some(root) = snapshot.root_person_id {
            self.explorer.root_person_id = root.clone();
            self.explorer.selected_person_id = Some(root);
        }
        Ok(())
    }

    pub(crate) fn load_people_lookup_snapshot(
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

    pub(crate) fn load_people_lookup_async(
        &mut self,
        reload_tree_after: bool,
        cx: &mut Context<Self>,
    ) {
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
}
