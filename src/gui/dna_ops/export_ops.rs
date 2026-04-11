use super::*;

impl GpuiRoot {
    /// Export matches, segments and clusters (if computed) to CSV files.
    /// Opens a folder picker then writes the files synchronously.
    pub(crate) fn export_dna_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded);
            return;
        };
        if self.dna.export_loading {
            return;
        }

        let db_path = self.db_path.clone();
        let clusters = self.dna.analysis_ui.clusters.clone();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let out_dir = rfd::AsyncFileDialog::new()
                        .set_title("Elegir carpeta para exportar CSV de ADN")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(out_dir) = out_dir else { return };

                    let _ = this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = true;
                        this.dna.export_result = None;
                        cx.notify();
                    });

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_all(
                                &conn, &person_id, &clusters, &out_dir,
                            )
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        this.dna.export_menu_open = false;
                        match result {
                            Ok(r) => {
                                let mut msg = format!(
                                    "Exportados {} matches, {} segmentos",
                                    r.matches_count, r.segments_count
                                );
                                if let Some((_, n)) = r.clusters {
                                    msg.push_str(&format!(" y {n} filas de clusters"));
                                }
                                msg.push('.');
                                this.dna.export_result = Some(msg.clone());
                                // Open the folder in Finder/Explorer.
                                if let Err(e) = open::that_detached(
                                    r.matches_path.parent().unwrap_or(&r.matches_path),
                                ) {
                                    log::warn!("failed to open export folder in OS: {e:#}");
                                }
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(err) => {
                                this.dna.export_result = Some(format!("Error: {err:#}"));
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

    /// Export only matches CSV for the current DNA person.
    pub(crate) fn export_dna_matches_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded);
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let out_dir = rfd::AsyncFileDialog::new()
                        .set_title("Exportar coincidencias ADN — elegir carpeta")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(out_dir) = out_dir else { return };

                    let _ = this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = true;
                        this.dna.export_result = None;
                        cx.notify();
                    });

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_matches_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} coincidencias exportadas.");
                                this.dna.export_result = Some(msg.clone());
                                if let Err(e) = open::that_detached(path.parent().unwrap_or(&path)) {
                                    log::warn!("failed to open export folder in OS: {e:#}");
                                }
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Export only shared segments CSV for the current DNA person.
    pub(crate) fn export_dna_segments_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded);
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let out_dir = rfd::AsyncFileDialog::new()
                        .set_title("Exportar segmentos compartidos — elegir carpeta")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(out_dir) = out_dir else { return };

                    let _ = this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = true;
                        this.dna.export_result = None;
                        cx.notify();
                    });

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_segments_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} segmentos exportados.");
                                this.dna.export_result = Some(msg.clone());
                                if let Err(e) = open::that_detached(path.parent().unwrap_or(&path)) {
                                    log::warn!("failed to open export folder in OS: {e:#}");
                                }
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Export traits CSV for the current DNA person.
    pub(crate) fn export_dna_traits_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded);
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let out_dir = rfd::AsyncFileDialog::new()
                        .set_title("Exportar rasgos genéticos — elegir carpeta")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(out_dir) = out_dir else { return };

                    let _ = this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = true;
                        this.dna.export_result = None;
                        cx.notify();
                    });

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_traits_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} rasgos exportados.");
                                this.dna.export_result = Some(msg.clone());
                                if let Err(e) = open::that_detached(path.parent().unwrap_or(&path)) {
                                    log::warn!("failed to open export folder in OS: {e:#}");
                                }
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Export ethnicity CSV for the current DNA person.
    pub(crate) fn export_dna_ethnicity_csv(&mut self, cx: &mut Context<Self>) {
        let Some(person_id) = self.dna.person_id.clone() else {
            self.set_error(i18n::t(self.lang).status_no_person_loaded);
            return;
        };
        if self.dna.export_loading {
            return;
        }
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let out_dir = rfd::AsyncFileDialog::new()
                        .set_title("Exportar etnias — elegir carpeta")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf());
                    let Some(out_dir) = out_dir else { return };

                    let _ = this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = true;
                        this.dna.export_result = None;
                        cx.notify();
                    });

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::dna_export::export_ethnicity_csv(
                                &conn, &person_id, &out_dir,
                            )
                        })
                        .await;
                    this.update(&mut cx, |this, cx| {
                        this.dna.export_loading = false;
                        match result {
                            Ok((path, n)) => {
                                let msg = format!("{n} etnias exportadas.");
                                this.dna.export_result = Some(msg.clone());
                                if let Err(e) = open::that_detached(path.parent().unwrap_or(&path)) {
                                    log::warn!("failed to open export folder in OS: {e:#}");
                                }
                                this.handle_message(
                                    crate::gui::messages::DnaMsg::DnaExportDone(msg),
                                    cx,
                                );
                            }
                            Err(e) => this.dna.export_result = Some(format!("Error: {e:#}")),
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
