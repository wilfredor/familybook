use gpui::{Context, IntoElement, SharedString, div, prelude::*, px};

use crate::gui::messages::DnaMsg;
use crate::gui::views::tree::find_person_lookup_matches;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_dna(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let t = i18n::t(self.lang);
        let loaded = self.dna.loaded;
        let loading = self.dna.loading;
        let tab = self.dna.tab;

        let picker_open = self.dna.person_picker_open;
        let import_picker_open = self.dna.import_picker_open;
        let import_menu_open = self.dna.import_menu_open;
        let export_menu_open = self.dna.export_menu_open;
        let tab_overflow_open = self.dna.tab_overflow_open;
        let export_loading = self.dna.export_loading;
        let export_result = self.dna.export_result.clone();

        let person_name = self
            .dna
            .person_id
            .as_ref()
            .and_then(|pid| {
                self.explorer
                    .person_lookup
                    .iter()
                    .find(|p| &p.person_id == pid)
            })
            .and_then(|p| p.name.clone())
            .or_else(|| self.dna.person_id.clone())
            .unwrap_or_default();

        // Person switcher: only living people
        let living_people: Vec<_> = self
            .explorer
            .person_lookup
            .iter()
            .filter(|p| p.death_date.is_none())
            .cloned()
            .collect();

        // Import picker: alive or died >= 2000
        let importable_people: Vec<_> = self
            .explorer
            .person_lookup
            .iter()
            .filter(|p| match &p.death_date {
                None => true,
                Some(d) => d
                    .get(..4)
                    .and_then(|y| y.parse::<i32>().ok())
                    .map_or(true, |y| y >= 2000),
            })
            .cloned()
            .collect();

        let search_query = self.dna.person_search.read(cx).content().trim().to_string();
        let search_matches = if picker_open && !search_query.is_empty() {
            find_person_lookup_matches(&living_people, &search_query, 8)
        } else if import_picker_open && !search_query.is_empty() {
            find_person_lookup_matches(&importable_people, &search_query, 8)
        } else {
            Vec::new()
        };
        let dna_search_input = self.dna.person_search.clone();

        // ── Color tokens ──────────────────────────────────────────────────────
        let c_border = theme.tokens.colors.border.default;
        let c_bg_panel = theme.tokens.colors.bg.panel;
        let c_bg_app = theme.tokens.colors.bg.app;
        let c_bg_hover = theme.tokens.colors.bg.hover;
        let c_accent = theme.tokens.colors.accent.default;
        let c_inverse = theme.tokens.colors.text.inverse;
        let c_primary = theme.tokens.colors.text.primary;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;

        // ── Shared helper: dropdown menu item ─────────────────────────────────
        let make_import_item = |id: &'static str, label: &'static str, enabled: bool| {
            div()
                .id(id)
                .px_3()
                .py_1()
                .text_xs()
                .cursor_pointer()
                .border_b_1()
                .border_color(c_border)
                .when(enabled, move |d| {
                    d.text_color(c_accent).hover(move |h| h.bg(c_bg_hover))
                })
                .when(!enabled, |d| d.text_color(c_dim))
                .child(label)
        };

        // ── TOP BAR ───────────────────────────────────────────────────────────
        // Single compact row: [ADN · persona  Cambiar] ──── [↑ Importar ▾] [↓ Exportar ▾]
        let import_arrow = if import_menu_open { "▴" } else { "▾" };
        let export_arrow = if export_menu_open { "▴" } else { "▾" };

        let mut top_bar = div()
            .flex()
            .flex_row()
            .items_center()
            .px_3()
            .py_1p5()
            .gap_2()
            .bg(c_bg_panel)
            .border_b_1()
            .border_color(c_border);

        // Left: section label
        top_bar = top_bar.child(div().text_xs().text_color(c_dim).child(t.dna_section_label));

        // Separator dot
        top_bar = top_bar.child(div().text_size(px(8.0)).text_color(c_dim).child("·"));

        // Person name (or placeholder when not loaded)
        if loaded && !person_name.is_empty() {
            top_bar = top_bar
                .child(div().text_xs().text_color(c_primary).child(person_name))
                .child(
                    div()
                        .id("dna_change_person_btn")
                        .px_1p5()
                        .py_0p5()
                        .border_1()
                        .border_color(c_border)
                        .bg(if picker_open { c_bg_hover } else { c_bg_panel })
                        .text_size(px(9.0))
                        .text_color(c_accent)
                        .cursor_pointer()
                        .hover(|h| h.bg(c_bg_hover))
                        .child(if picker_open { "✕" } else { t.dna_change })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(DnaMsg::ToggleDnaPersonPicker, cx);
                            if !this.dna.person_picker_open {
                                this.dna.person_search.update(cx, |i, _| i.set_content(""));
                            }
                        })),
                );
        } else if !loaded {
            top_bar = top_bar.child(div().text_xs().text_color(c_dim).child(t.dna_no_data_short));
        }

        // Spacer
        top_bar = top_bar.child(div().flex_1());

        // Import button — dropdown rendered at root level to avoid being clipped
        top_bar = top_bar.child(
            div()
                .id("dna_import_menu_btn")
                .px_2()
                .py_1()
                .border_1()
                .border_color(c_border)
                .bg(if import_menu_open {
                    c_bg_hover
                } else {
                    c_bg_panel
                })
                .text_xs()
                .text_color(c_accent)
                .cursor_pointer()
                .hover(move |h| h.bg(c_bg_hover))
                .child(format!("{} {import_arrow}", t.dna_import_btn))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(DnaMsg::ToggleDnaImportMenu, cx);
                })),
        );

        // Export button (dropdown rendered at root level)
        if loaded {
            top_bar = top_bar.child(
                div()
                    .id("dna_export_menu_btn")
                    .px_2()
                    .py_1()
                    .border_1()
                    .border_color(c_border)
                    .bg(if export_menu_open {
                        c_bg_hover
                    } else {
                        c_bg_panel
                    })
                    .text_xs()
                    .text_color(if export_loading { c_dim } else { c_accent })
                    .cursor_pointer()
                    .hover(move |h| h.bg(c_bg_hover))
                    .child(if export_loading {
                        t.dna_exporting.to_string()
                    } else {
                        format!("{} {export_arrow}", t.dna_export_btn)
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(DnaMsg::ToggleDnaExportMenu, cx);
                    })),
            );
        }

        // ── TOP SECTION (bar + dropdowns + picker) ────────────────────────────
        let mut top_section = div().flex().flex_col().child(top_bar);

        // Person switcher picker (when loaded, Cambiar was clicked)
        if picker_open {
            let mut picker = div()
                .mx_3()
                .mt_1()
                .mb_1()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .bg(c_bg_app)
                .border_1()
                .border_color(c_border)
                .rounded(theme.corner(4.0))
                .child(dna_search_input.clone());

            if search_query.is_empty() {
                picker = picker.child(div().text_xs().text_color(c_dim).child(t.dna_search_living));
            } else if search_matches.is_empty() {
                picker = picker.child(div().text_xs().text_color(c_dim).child(t.dna_no_matches));
            } else {
                for (i, candidate) in search_matches.iter().enumerate() {
                    let cname = candidate
                        .name
                        .clone()
                        .unwrap_or_else(|| candidate.person_id.clone());
                    let cpid = candidate.person_id.clone();
                    picker = picker.child(
                        div()
                            .id(SharedString::from(format!("dna_pick_{i}")))
                            .px_2()
                            .py_1()
                            .rounded(theme.corner(3.0))
                            .text_xs()
                            .text_color(c_primary)
                            .cursor_pointer()
                            .hover(move |h| h.bg(c_bg_hover).text_color(c_accent))
                            .child(cname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dna.person_picker_open = false;
                                this.dna.person_search.update(cx, |i, _| i.set_content(""));
                                this.load_dna_for_person(cpid.clone(), cx);
                            })),
                    );
                }
            }
            top_section = top_section.child(picker);
        }

        // (import and export dropdowns now rendered as absolute overlays inside their button wrappers)

        // Export result banner
        if let Some(ref msg) = export_result {
            let msg = msg.clone();
            top_section = top_section.child(
                div()
                    .mx_3()
                    .mb_1()
                    .px_3()
                    .py_1p5()
                    .rounded(theme.corner(4.0))
                    .bg(c_bg_panel)
                    .border_1()
                    .border_color(c_border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(c_accent).child(msg))
                    .child(
                        div()
                            .id("dna_export_dismiss_btn")
                            .px_2()
                            .py_0p5()
                            .text_size(px(10.0))
                            .text_color(c_muted)
                            .cursor_pointer()
                            .hover(move |h| h.bg(c_bg_hover))
                            .child("✕")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dna.export_result = None;
                                cx.notify();
                            })),
                    ),
            );
        }

        // Import person picker
        if import_picker_open {
            let dna_search_input = self.dna.person_search.clone();
            let mut picker = div()
                .mx_3()
                .mb_1()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .bg(c_bg_app)
                .border_1()
                .border_color(c_border)
                .rounded(theme.corner(4.0))
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c_muted)
                        .mb_1()
                        .child(t.dna_who_is_file),
                )
                .child(dna_search_input);

            if search_query.is_empty() {
                picker = picker.child(div().text_xs().text_color(c_dim).child(t.dna_search_name));
            } else if search_matches.is_empty() {
                picker = picker.child(div().text_xs().text_color(c_dim).child(t.dna_no_matches));
            } else {
                for (i, candidate) in search_matches.iter().enumerate() {
                    let cname = candidate
                        .name
                        .clone()
                        .unwrap_or_else(|| candidate.person_id.clone());
                    let cpid = candidate.person_id.clone();
                    picker = picker.child(
                        div()
                            .id(SharedString::from(format!("dna_import_pick_{i}")))
                            .px_2()
                            .py_1()
                            .rounded(theme.corner(3.0))
                            .text_xs()
                            .text_color(c_accent)
                            .cursor_pointer()
                            .hover(move |h| h.bg(c_bg_hover))
                            .child(cname)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    DnaMsg::DnaImportPickerSelectPerson(cpid.clone()),
                                    cx,
                                );
                            })),
                    );
                }
            }

            picker = picker.child(
                div()
                    .id("dna_import_picker_cancel")
                    .mt_1()
                    .pt_1()
                    .border_t_1()
                    .border_color(c_border)
                    .text_size(px(9.0))
                    .text_color(c_muted)
                    .cursor_pointer()
                    .hover(move |h| h.text_color(c_accent))
                    .child(t.cancel)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dna.import_picker_open = false;
                        this.dna.person_search.update(cx, |i, _| i.set_content(""));
                        cx.notify();
                    })),
            );

            top_section = top_section.child(picker);
        }

        // ── Not-loaded state ──────────────────────────────────────────────────
        if !loaded {
            // Build import dropdown for the not-loaded path too
            let import_panel_nl: Option<gpui::Div> = if import_menu_open {
                let fs_ok = self.fs.fs_connected && !loading;
                Some(
                    div()
                        .absolute()
                        .top(px(32.0))
                        .right(px(8.0))
                        .border_1()
                        .border_color(c_border)
                        .bg(c_bg_panel)
                        .rounded(theme.corner(4.0))
                        .when(!reduce_fx, |d| d.shadow_md())
                        .flex()
                        .flex_col()
                        .w(px(260.0))
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .text_size(px(9.0))
                                .text_color(c_dim)
                                .child(t.dna_by_person),
                        )
                        .child(
                            make_import_item(
                                "dna_import_file_btn_nl",
                                "↑ ADN en bruto (23andMe, FTDNA, Ancestry…)",
                                !loading,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.dna.loading {
                                    return;
                                }
                                this.handle_message(DnaMsg::OpenDnaImportPicker(0), cx);
                            })),
                        )
                        .child(
                            make_import_item(
                                "dna_import_matches_btn_nl",
                                "↑ Lista de matches (CSV)",
                                !loading,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.dna.loading {
                                    return;
                                }
                                this.handle_message(DnaMsg::OpenDnaImportPicker(2), cx);
                            })),
                        )
                        .child(
                            make_import_item(
                                "dna_import_segments_btn_nl",
                                "↑ Segmentos IBD (CSV)",
                                !loading,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.dna.loading {
                                    return;
                                }
                                this.handle_message(DnaMsg::OpenDnaImportPicker(1), cx);
                            })),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .text_size(px(9.0))
                                .text_color(c_dim)
                                .border_t_1()
                                .border_color(c_border)
                                .child("FamilySearch"),
                        )
                        .child(
                            make_import_item(
                                "dna_import_fs_matches_btn_nl",
                                "↑ Matches desde FamilySearch",
                                fs_ok,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.fs.fs_connected || this.dna.loading {
                                    return;
                                }
                                this.dna.import_menu_open = false;
                                this.handle_message(DnaMsg::ImportDnaMatchesFromFs, cx);
                            })),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .text_size(px(9.0))
                                .text_color(c_dim)
                                .border_t_1()
                                .border_color(c_border)
                                .child(t.dna_global_ref),
                        )
                        .child(
                            make_import_item(
                                "dna_import_traits_csv_btn_nl",
                                "↑ Rasgos / Traits (CSV)",
                                true,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dna.import_menu_open = false;
                                this.handle_message(DnaMsg::ImportTraitsCsv, cx);
                            })),
                        ),
                )
            } else {
                None
            };
            let mut not_loaded_root = div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .bg(c_bg_app)
                .child(top_section)
                .child(
                    div()
                        .flex_grow()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().text_sm().text_color(c_dim).child(if loading {
                            "Cargando datos ADN…"
                        } else {
                            "Importa el ADN de una persona para comenzar."
                        })),
                );
            if let Some(p) = import_panel_nl {
                not_loaded_root = not_loaded_root.child(p);
            }
            return not_loaded_root.into_any_element();
        }

        // ── TAB BAR (5 primary + ··· overflow) ───────────────────────────────
        // Primary tabs: Resumen, Orígenes, Matches, Traits, Cromosomas (0–4)
        // Secondary tabs: Base Rasgos, Análisis, Calculadora, Bib. SNP (5–8)
        let primary_tabs: [(u8, &str); 5] = [
            (0, t.dna_tab_summary),
            (1, t.dna_tab_origins),
            (2, t.dna_tab_matches),
            (3, t.dna_tab_traits),
            (4, t.dna_tab_chromosomes),
        ];
        let secondary_tabs: [(u8, &str); 6] = [
            (5, t.dna_tab_trait_db),
            (6, t.dna_tab_analysis),
            (7, t.dna_tab_calc),
            (8, t.dna_tab_snp_library),
            (9, t.dna_tab_cases),
            (10, t.dna_tab_compare),
        ];

        let secondary_active = tab >= 5;
        let overflow_label: &str = if secondary_active {
            secondary_tabs
                .iter()
                .find(|(i, _)| *i == tab)
                .map(|(_, l)| *l)
                .unwrap_or("···")
        } else {
            "···"
        };

        let mut tab_bar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_3()
            .py_1()
            .bg(c_bg_panel)
            .border_b_1()
            .border_color(c_border);

        for (idx, label) in primary_tabs {
            let is_active = tab == idx;
            tab_bar = tab_bar.child(
                div()
                    .id(("dna_tab", idx as usize))
                    .px_2()
                    .py_0p5()
                    .text_xs()
                    .cursor_pointer()
                    .rounded(theme.corner(3.0))
                    .when(is_active, |d| d.bg(c_accent).text_color(c_inverse))
                    .when(!is_active, |d| {
                        d.text_color(c_muted)
                            .hover(move |h| h.bg(c_bg_hover).text_color(c_primary))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dna.tab_overflow_open = false;
                        this.handle_message(DnaMsg::SetDnaTab(idx), cx);
                    })),
            );
        }

        // Separator
        tab_bar = tab_bar.child(div().w(px(1.0)).h(px(14.0)).bg(c_border).mx_1());

        // Overflow button: shows active secondary tab name or "···"
        tab_bar = tab_bar.child(
            div()
                .id("dna_tab_overflow_btn")
                .px_2()
                .py_0p5()
                .text_xs()
                .cursor_pointer()
                .rounded(theme.corner(3.0))
                .when(secondary_active || tab_overflow_open, move |d| {
                    d.bg(c_accent).text_color(c_inverse)
                })
                .when(!secondary_active && !tab_overflow_open, move |d| {
                    d.text_color(c_muted)
                        .hover(move |h| h.bg(c_bg_hover).text_color(c_primary))
                })
                .child(overflow_label)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(DnaMsg::ToggleDnaTabOverflow, cx);
                })),
        );

        // ── Overflow dropdown (built here, added as overlay at root) ─────────
        let mut overflow_panel: Option<gpui::Div> = None;
        if tab_overflow_open {
            let mut od = div()
                .absolute()
                .top(px(60.0)) // below top_bar (~32px) + tab_bar (~28px)
                .right(px(12.0))
                .border_1()
                .border_color(c_border)
                .bg(c_bg_panel)
                .rounded(theme.corner(4.0))
                .flex()
                .flex_col()
                .w(px(160.0))
                .when(!reduce_fx, |d| d.shadow_md());
            for (idx, label) in secondary_tabs {
                let is_active = tab == idx;
                od = od.child(
                    div()
                        .id(("dna_overflow_tab", idx as usize))
                        .px_3()
                        .py_1()
                        .text_xs()
                        .cursor_pointer()
                        .border_b_1()
                        .border_color(c_border)
                        .when(is_active, move |d| d.text_color(c_accent))
                        .when(!is_active, move |d| {
                            d.text_color(c_muted)
                                .hover(move |h| h.bg(c_bg_hover).text_color(c_primary))
                        })
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dna.tab_overflow_open = false;
                            this.handle_message(DnaMsg::SetDnaTab(idx), cx);
                        })),
                );
            }
            overflow_panel = Some(od);
        }

        // ── Import dropdown panel (added as overlay at root) ──────────────────
        let import_panel: Option<gpui::Div> = if import_menu_open {
            let fs_ok = self.fs.fs_connected && loaded && !loading;
            Some(
                div()
                    .absolute()
                    .top(px(32.0))
                    .right(px(92.0)) // to the left of export button
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .rounded(theme.corner(4.0))
                    .when(!reduce_fx, |d| d.shadow_md())
                    .flex()
                    .flex_col()
                    .w(px(260.0))
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .text_size(px(9.0))
                            .text_color(c_dim)
                            .child(t.dna_by_person),
                    )
                    .child(
                        make_import_item(
                            "dna_import_file_btn",
                            "↑ ADN en bruto (23andMe, FTDNA, Ancestry…)",
                            !loading,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.dna.loading {
                                return;
                            }
                            this.handle_message(DnaMsg::OpenDnaImportPicker(0), cx);
                        })),
                    )
                    .child(
                        make_import_item(
                            "dna_import_matches_btn",
                            "↑ Lista de matches (CSV)",
                            !loading,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.dna.loading {
                                return;
                            }
                            this.handle_message(DnaMsg::OpenDnaImportPicker(2), cx);
                        })),
                    )
                    .child(
                        make_import_item(
                            "dna_import_segments_btn",
                            "↑ Segmentos IBD (CSV)",
                            !loading,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.dna.loading {
                                return;
                            }
                            this.handle_message(DnaMsg::OpenDnaImportPicker(1), cx);
                        })),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .text_size(px(9.0))
                            .text_color(c_dim)
                            .border_t_1()
                            .border_color(c_border)
                            .child("FamilySearch"),
                    )
                    .child(
                        make_import_item(
                            "dna_import_fs_matches_btn",
                            "↑ Matches desde FamilySearch",
                            fs_ok,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.fs.fs_connected || this.dna.loading {
                                return;
                            }
                            this.dna.import_menu_open = false;
                            this.handle_message(DnaMsg::ImportDnaMatchesFromFs, cx);
                        })),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .text_size(px(9.0))
                            .text_color(c_dim)
                            .border_t_1()
                            .border_color(c_border)
                            .child(t.dna_global_ref),
                    )
                    .child(
                        make_import_item(
                            "dna_import_traits_csv_btn",
                            "↑ Rasgos / Traits (CSV)",
                            true,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dna.import_menu_open = false;
                            this.handle_message(DnaMsg::ImportTraitsCsv, cx);
                        })),
                    ),
            )
        } else {
            None
        };

        // ── Export dropdown panel (added as overlay at root) ──────────────────
        let export_panel: Option<gpui::Div> = if export_menu_open {
            let export_enabled = loaded && !export_loading;
            Some(
                div()
                    .absolute()
                    .top(px(32.0))
                    .right(px(8.0))
                    .border_1()
                    .border_color(c_border)
                    .bg(c_bg_panel)
                    .rounded(theme.corner(4.0))
                    .when(!reduce_fx, |d| d.shadow_md())
                    .flex()
                    .flex_col()
                    .w(px(260.0))
                    .child(
                        div()
                            .id("dna_export_csv_btn")
                            .px_3()
                            .py_1()
                            .text_xs()
                            .cursor_pointer()
                            .border_b_1()
                            .border_color(c_border)
                            .when(export_enabled, move |d| {
                                d.text_color(c_accent).hover(move |h| h.bg(c_bg_hover))
                            })
                            .when(!export_enabled, |d| d.text_color(c_dim))
                            .child(t.dna_export_csv_btn)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dna.export_menu_open = false;
                                if !this.dna.loaded || this.dna.export_loading {
                                    return;
                                }
                                this.handle_message(DnaMsg::ExportDnaCsv, cx);
                            })),
                    ),
            )
        } else {
            None
        };

        // ── Content ───────────────────────────────────────────────────────────
        let content: gpui::AnyElement = match tab {
            0 => self.render_dna_summary_dashboard(cx),
            1 => self.render_dna_origins(cx),
            2 => self.render_dna_matches_view(cx),
            3 => self.render_dna_traits().into_any_element(),
            4 => self.render_dna_chromosomes(cx),
            5 => self.render_dna_trait_db(cx),
            6 => self.render_dna_analysis(cx),
            7 => self.render_dna_calc(cx),
            8 => self.render_dna_snp_library(cx),
            9 => self.render_dna_cases(cx).into_any_element(),
            10 => self.render_dna_compare(cx),
            _ => div().into_any_element(),
        };

        // Root div: .relative() so all absolute overlays are anchored here.
        // Dropdowns rendered LAST so they paint on top of tab content.
        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(c_bg_app)
            .child(top_section)
            .child(tab_bar)
            .child(div().flex_grow().overflow_hidden().child(content));

        if let Some(p) = import_panel {
            root = root.child(p);
        }
        if let Some(p) = export_panel {
            root = root.child(p);
        }
        if let Some(p) = overflow_panel {
            root = root.child(p);
        }

        root.into_any_element()
    }
}
