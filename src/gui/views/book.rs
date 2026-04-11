use gpui::{Context, IntoElement, deferred, div, px, prelude::*};

use crate::gui::messages::{AppMessage, BookMsg};
use crate::gui::state::book_state::{
    BookAdvancedDna, BookCombo, BookCoverage, BookDetailLevel, BookDnaLevel, BookDocEvidence,
    BookExportMode, BookOrganization, BookOutputFormat, BookScope, BookType, BookUncertainData,
    BookVisualMaterial,
};
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_book(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let cfg = self.book_config.clone();
        let book_loading = self.book_loading;
        let _has_content = self.book_markdown.is_some();
        let progress = self.book_progress.clone();
        let result = self.book_result.clone();
        let open_combo = self.book_open_combo;
        let show_advanced = cfg.advanced_open;

        let c = &theme.tokens.colors;
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;

        // ─────────────────────────────────────────────────────────────────────
        // PRIMITIVES
        // ─────────────────────────────────────────────────────────────────────

        /// Trigger button. Returns Stateful<Div> so .on_click() can chain.
        macro_rules! trig {
            ($id:expr, $label:expr, $open:expr) => {{
                let open: bool = $open;
                let border_col = if open {
                    c.border.selected
                } else if is_win95 {
                    c.bevel.dark_shadow
                } else {
                    c.border.muted
                };
                let bg_col = if is_win95 { c.bevel.face } else { c.bg.surface };
                div()
                    .id(gpui::ElementId::Name($id.into()))
                    .w(px(220.0))
                    .h(theme.control_sm())
                    .px_2()
                    .rounded(px(0.0))
                    .border_1()
                    .border_color(border_col)
                    .bg(bg_col)
                    .text_xs()
                    .text_color(c.text.primary)
                    .cursor_pointer()
                    .when(!is_win95, |d| d.hover(|h| h.bg(c.bg.hover)))
                    .flex()
                    .justify_between()
                    .items_center()
                    .child($label)
                    .child(
                        div().text_xs().text_color(c.text.muted)
                            .child(if open { "▴" } else { "▾" })
                    )
            }};
        }

        /// One option row inside the dropdown.
        macro_rules! opt {
            ($id:expr, $label:expr, $selected:expr, $on_click:expr) => {{
                let selected: bool = $selected;
                let opt_bg = if selected {
                    if is_win95 { c.bg.selected } else { c.bg.selected.opacity(0.44) }
                } else {
                    if is_win95 { c.bevel.face } else { c.bg.elevated }
                };
                let opt_text = if selected && is_win95 {
                    c.text.inverse
                } else if selected {
                    c.text.primary
                } else {
                    c.text.secondary
                };
                div()
                    .id(gpui::ElementId::Name($id.into()))
                    .w(px(220.0))
                    .px_2()
                    .h(theme.control_sm())
                    .text_xs()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .bg(opt_bg)
                    .text_color(opt_text)
                    .when(!is_win95, |h| h.hover(|h| h.bg(c.bg.hover)))
                    .when(is_win95, |h| h.hover(|h| h.bg(c.bg.selected).text_color(c.text.inverse)))
                    .child($label)
                    .child(if selected { "✓" } else { "" })
                    .on_click(cx.listener($on_click))
            }};
        }

        /// Right column: 220px fixed, trigger on top, dropdown as absolute overlay.
        macro_rules! right_col {
            ($trig_id:expr, $combo:expr, $trig_label:expr, $is_open:expr,
             $($opt:expr),+ $(,)?) => {{
                let is_open: bool = $is_open;
                div()
                    .w(px(220.0))
                    .flex_none()
                    .relative()
                    .child(
                        trig!($trig_id, $trig_label, is_open).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::Book(BookMsg::SetCombo($combo)),
                                    cx,
                                );
                            }),
                        ),
                    )
                    .when(is_open, |d| {
                        d.child(
                            deferred(
                                div()
                                    .absolute()
                                    .top(theme.control_sm())
                                    .left(px(0.0))
                                    .w(px(220.0))
                                    .bg(c.bg.elevated)
                                    .border_1()
                                    .border_color(c.border.selected)
                                    .rounded(px(0.0))
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .occlude()
                                    $(.child($opt))+
                            ).with_priority(100)
                        )
                    })
            }};
        }

        /// Setting row: label (flex_1) + right_col (220px fixed).
        macro_rules! row {
            ($label:expr, $right:expr) => {
                div()
                    .flex()
                    .flex_row()
                    .items_start()        // items_start so label stays at top when dropdown opens
                    .gap_4()
                    .px_5()
                    .py_0p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(theme.control_sm())   // same height as trigger for alignment
                            .flex()
                            .items_center()
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(c.text.primary)
                            .child($label),
                    )
                    .child($right)
            };
        }

        /// Thin horizontal divider.
        macro_rules! divider {
            () => {
                div().h(px(1.0)).bg(c.border.muted).mx_5()
            };
        }

        /// Small section label above a group of rows.
        macro_rules! section_label {
            ($txt:expr) => {
                div()
                    .px_5()
                    .pt_3()
                    .pb_0p5()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c.text.muted)
                    .child($txt)
            };
        }

        // ─────────────────────────────────────────────────────────────────────
        // BASIC SETTING ROWS
        // ─────────────────────────────────────────────────────────────────────

        let type_row = row!(
            t.book_form_type,
            right_col!(
                "bk_type_trig", BookCombo::Type,
                match cfg.book_type {
                    BookType::FamilyGeneral  => t.book_type_family_general,
                    BookType::Ancestors      => t.book_type_ancestors,
                    BookType::Descendants    => t.book_type_descendants,
                    BookType::BySurname      => t.book_type_by_surname,
                    BookType::Chronological  => t.book_type_chronological,
                    BookType::WithDna        => t.book_type_with_dna,
                },
                open_combo == BookCombo::Type,
                opt!("bk_type_fg",   t.book_type_family_general, cfg.book_type == BookType::FamilyGeneral,  |t,_,_,cx| { t.book_config.book_type = BookType::FamilyGeneral;  t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_type_anc",  t.book_type_ancestors,      cfg.book_type == BookType::Ancestors,      |t,_,_,cx| { t.book_config.book_type = BookType::Ancestors;      t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_type_desc", t.book_type_descendants,    cfg.book_type == BookType::Descendants,    |t,_,_,cx| { t.book_config.book_type = BookType::Descendants;    t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_type_sur",  t.book_type_by_surname,     cfg.book_type == BookType::BySurname,      |t,_,_,cx| { t.book_config.book_type = BookType::BySurname;      t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_type_chr",  t.book_type_chronological,  cfg.book_type == BookType::Chronological,  |t,_,_,cx| { t.book_config.book_type = BookType::Chronological;  t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_type_dna",  t.book_type_with_dna,       cfg.book_type == BookType::WithDna,        |t,_,_,cx| { t.book_config.book_type = BookType::WithDna;        t.book_open_combo = BookCombo::None; cx.notify(); }),
            )
        );

        let scope_row = row!(
            t.book_form_scope,
            right_col!(
                "bk_scope_trig", BookCombo::Scope,
                match cfg.scope {
                    BookScope::Short    => t.book_scope_short,
                    BookScope::Medium   => t.book_scope_medium,
                    BookScope::Complete => t.book_scope_complete,
                },
                open_combo == BookCombo::Scope,
                opt!("bk_scope_sh", t.book_scope_short,    cfg.scope == BookScope::Short,    |t,_,_,cx| { t.book_config.scope = BookScope::Short;    t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_scope_md", t.book_scope_medium,   cfg.scope == BookScope::Medium,   |t,_,_,cx| { t.book_config.scope = BookScope::Medium;   t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_scope_co", t.book_scope_complete, cfg.scope == BookScope::Complete, |t,_,_,cx| { t.book_config.scope = BookScope::Complete; t.book_open_combo = BookCombo::None; cx.notify(); }),
            )
        );

        let detail_row = row!(
            t.book_form_detail,
            right_col!(
                "bk_detail_trig", BookCombo::Detail,
                match cfg.detail {
                    BookDetailLevel::Summary     => t.book_detail_summary,
                    BookDetailLevel::Standard    => t.book_detail_standard,
                    BookDetailLevel::Detailed    => t.book_detail_detailed,
                    BookDetailLevel::Documentary => t.book_detail_documentary,
                },
                open_combo == BookCombo::Detail,
                opt!("bk_det_sum", t.book_detail_summary,     cfg.detail == BookDetailLevel::Summary,     |t,_,_,cx| { t.book_config.detail = BookDetailLevel::Summary;     t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_det_std", t.book_detail_standard,    cfg.detail == BookDetailLevel::Standard,    |t,_,_,cx| { t.book_config.detail = BookDetailLevel::Standard;    t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_det_det", t.book_detail_detailed,    cfg.detail == BookDetailLevel::Detailed,    |t,_,_,cx| { t.book_config.detail = BookDetailLevel::Detailed;    t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_det_doc", t.book_detail_documentary, cfg.detail == BookDetailLevel::Documentary, |t,_,_,cx| { t.book_config.detail = BookDetailLevel::Documentary; t.book_open_combo = BookCombo::None; cx.notify(); }),
            )
        );

        let dna_row = row!(
            t.book_form_dna,
            right_col!(
                "bk_dna_trig", BookCombo::DnaLevel,
                match cfg.dna_level {
                    BookDnaLevel::None     => t.book_dna_none,
                    BookDnaLevel::Summary  => t.book_dna_summary,
                    BookDnaLevel::Extended => t.book_dna_extended,
                },
                open_combo == BookCombo::DnaLevel,
                opt!("bk_dna_no",  t.book_dna_none,     cfg.dna_level == BookDnaLevel::None,     |t,_,_,cx| { t.book_config.dna_level = BookDnaLevel::None;     t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_dna_sum", t.book_dna_summary,  cfg.dna_level == BookDnaLevel::Summary,  |t,_,_,cx| { t.book_config.dna_level = BookDnaLevel::Summary;  t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_dna_ext", t.book_dna_extended, cfg.dna_level == BookDnaLevel::Extended, |t,_,_,cx| { t.book_config.dna_level = BookDnaLevel::Extended; t.book_open_combo = BookCombo::None; cx.notify(); }),
            )
        );

        let fmt_label = match cfg.output_format {
            BookOutputFormat::Pdf  => t.book_format_pdf,
            BookOutputFormat::Word => t.book_format_word,
            BookOutputFormat::Epub => t.book_format_epub,
        };
        let fmt_default_name = match cfg.output_format {
            BookOutputFormat::Pdf  => "familybook.pdf",
            BookOutputFormat::Word => "familybook.docx",
            BookOutputFormat::Epub => "familybook.epub",
        };
        let fmt_row = row!(
            t.book_form_format,
            right_col!(
                "bk_fmt_trig", BookCombo::Format,
                fmt_label,
                open_combo == BookCombo::Format,
                opt!("bk_fmt_pdf",  t.book_format_pdf,  cfg.output_format == BookOutputFormat::Pdf,  |t,_,_,cx| { t.book_config.output_format = BookOutputFormat::Pdf;  t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_fmt_word", t.book_format_word, cfg.output_format == BookOutputFormat::Word, |t,_,_,cx| { t.book_config.output_format = BookOutputFormat::Word; t.book_open_combo = BookCombo::None; cx.notify(); }),
                opt!("bk_fmt_epub", t.book_format_epub, cfg.output_format == BookOutputFormat::Epub, |t,_,_,cx| { t.book_config.output_format = BookOutputFormat::Epub; t.book_open_combo = BookCombo::None; cx.notify(); }),
            )
        );

        // ─────────────────────────────────────────────────────────────────────
        // CHECKBOXES
        // ─────────────────────────────────────────────────────────────────────

        macro_rules! chk {
            ($id:expr, $label:expr, $checked:expr, $msg:expr) => {{
                let checked: bool = $checked;
                let msg: BookMsg = $msg;
                div()
                    .id(gpui::ElementId::Name($id.into()))
                    .flex().items_center().gap_1p5().cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(AppMessage::Book(msg.clone()), cx);
                    }))
                    .child(
                        div()
                            .w(px(14.0)).h(px(14.0)).rounded(theme.corner(3.0)).border_1()
                            .border_color(if checked { c.border.selected } else { c.border.muted })
                            .bg(if checked { c.accent.default } else { c.bg.surface })
                            .flex().items_center().justify_center()
                            .child(if checked {
                                div().text_xs().text_color(c.text.inverse).child("✓")
                            } else {
                                div()
                            }),
                    )
                    .child(div().text_xs().text_color(c.text.secondary).child($label))
            }};
        }

        let checks_row = div()
            .flex().flex_row().gap_5().px_5()
            .h(theme.control_sm()).items_center()
            .child(chk!("bk_chk_photos", t.book_form_photos, cfg.include_photos, BookMsg::TogglePhotos))
            .child(chk!("bk_chk_docs",   t.book_form_docs,   cfg.include_docs,   BookMsg::ToggleDocs))
            .child(chk!("bk_chk_tree",   t.book_form_tree,   cfg.include_tree,   BookMsg::ToggleTree));

        // ─────────────────────────────────────────────────────────────────────
        // ADVANCED ROWS
        // ─────────────────────────────────────────────────────────────────────

        let org_row = row!(t.book_adv_organization, right_col!(
            "bk_org_trig", BookCombo::Organization,
            match cfg.organization {
                BookOrganization::ByGeneration => t.book_org_by_generation,
                BookOrganization::ByFamily     => t.book_org_by_family,
                BookOrganization::ByLineage    => t.book_org_by_lineage,
                BookOrganization::Chronological=> t.book_org_chronological,
                BookOrganization::BySurname    => t.book_org_by_surname,
            },
            open_combo == BookCombo::Organization,
            opt!("bk_org_gen", t.book_org_by_generation, cfg.organization == BookOrganization::ByGeneration, |t,_,_,cx| { t.book_config.organization = BookOrganization::ByGeneration; t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_org_fam", t.book_org_by_family,     cfg.organization == BookOrganization::ByFamily,     |t,_,_,cx| { t.book_config.organization = BookOrganization::ByFamily;     t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_org_lin", t.book_org_by_lineage,    cfg.organization == BookOrganization::ByLineage,    |t,_,_,cx| { t.book_config.organization = BookOrganization::ByLineage;    t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_org_chr", t.book_org_chronological, cfg.organization == BookOrganization::Chronological,|t,_,_,cx| { t.book_config.organization = BookOrganization::Chronological;t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_org_sur", t.book_org_by_surname,    cfg.organization == BookOrganization::BySurname,    |t,_,_,cx| { t.book_config.organization = BookOrganization::BySurname;    t.book_open_combo = BookCombo::None; cx.notify(); }),
        ));

        let cov_row = row!(t.book_adv_coverage, right_col!(
            "bk_cov_trig", BookCombo::Coverage,
            match cfg.coverage {
                BookCoverage::DirectLineOnly => t.book_cov_direct_only,
                BookCoverage::NearCollateral => t.book_cov_near_collateral,
                BookCoverage::AllBranches    => t.book_cov_all_branches,
            },
            open_combo == BookCombo::Coverage,
            opt!("bk_cov_dir",  t.book_cov_direct_only,    cfg.coverage == BookCoverage::DirectLineOnly, |t,_,_,cx| { t.book_config.coverage = BookCoverage::DirectLineOnly; t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_cov_near", t.book_cov_near_collateral, cfg.coverage == BookCoverage::NearCollateral, |t,_,_,cx| { t.book_config.coverage = BookCoverage::NearCollateral; t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_cov_all",  t.book_cov_all_branches,   cfg.coverage == BookCoverage::AllBranches,    |t,_,_,cx| { t.book_config.coverage = BookCoverage::AllBranches;    t.book_open_combo = BookCombo::None; cx.notify(); }),
        ));

        let unc_row = row!(t.book_adv_uncertain, right_col!(
            "bk_unc_trig", BookCombo::UncertainData,
            match cfg.uncertain_data {
                BookUncertainData::Hide            => t.book_unc_hide,
                BookUncertainData::ShowWithMark    => t.book_unc_show_with_mark,
                BookUncertainData::MoveToAppendix  => t.book_unc_move_to_appendix,
            },
            open_combo == BookCombo::UncertainData,
            opt!("bk_unc_hide", t.book_unc_hide,             cfg.uncertain_data == BookUncertainData::Hide,           |t,_,_,cx| { t.book_config.uncertain_data = BookUncertainData::Hide;           t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_unc_mark", t.book_unc_show_with_mark,   cfg.uncertain_data == BookUncertainData::ShowWithMark,   |t,_,_,cx| { t.book_config.uncertain_data = BookUncertainData::ShowWithMark;   t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_unc_app",  t.book_unc_move_to_appendix, cfg.uncertain_data == BookUncertainData::MoveToAppendix, |t,_,_,cx| { t.book_config.uncertain_data = BookUncertainData::MoveToAppendix; t.book_open_combo = BookCombo::None; cx.notify(); }),
        ));

        let doc_row = row!(t.book_adv_doc_evidence, right_col!(
            "bk_doc_trig", BookCombo::DocEvidence,
            match cfg.doc_evidence {
                BookDocEvidence::NoNotes         => t.book_doc_no_notes,
                BookDocEvidence::SimpleRefs      => t.book_doc_simple_refs,
                BookDocEvidence::FullRefs        => t.book_doc_full_refs,
                BookDocEvidence::AttachDocuments => t.book_doc_attach,
            },
            open_combo == BookCombo::DocEvidence,
            opt!("bk_doc_no",   t.book_doc_no_notes,    cfg.doc_evidence == BookDocEvidence::NoNotes,         |t,_,_,cx| { t.book_config.doc_evidence = BookDocEvidence::NoNotes;         t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_doc_sim",  t.book_doc_simple_refs, cfg.doc_evidence == BookDocEvidence::SimpleRefs,      |t,_,_,cx| { t.book_config.doc_evidence = BookDocEvidence::SimpleRefs;      t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_doc_full", t.book_doc_full_refs,   cfg.doc_evidence == BookDocEvidence::FullRefs,        |t,_,_,cx| { t.book_config.doc_evidence = BookDocEvidence::FullRefs;        t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_doc_att",  t.book_doc_attach,      cfg.doc_evidence == BookDocEvidence::AttachDocuments, |t,_,_,cx| { t.book_config.doc_evidence = BookDocEvidence::AttachDocuments; t.book_open_combo = BookCombo::None; cx.notify(); }),
        ));

        let vis_row = row!(t.book_adv_visual, right_col!(
            "bk_vis_trig", BookCombo::VisualMaterial,
            match cfg.visual_material {
                BookVisualMaterial::FewImages      => t.book_vis_few,
                BookVisualMaterial::Balanced       => t.book_vis_balanced,
                BookVisualMaterial::PrioritizeTree => t.book_vis_prioritize_tree,
                BookVisualMaterial::Maps           => t.book_vis_maps,
                BookVisualMaterial::DocumentGallery=> t.book_vis_doc_gallery,
            },
            open_combo == BookCombo::VisualMaterial,
            opt!("bk_vis_few",  t.book_vis_few,             cfg.visual_material == BookVisualMaterial::FewImages,       |t,_,_,cx| { t.book_config.visual_material = BookVisualMaterial::FewImages;       t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_vis_bal",  t.book_vis_balanced,        cfg.visual_material == BookVisualMaterial::Balanced,        |t,_,_,cx| { t.book_config.visual_material = BookVisualMaterial::Balanced;        t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_vis_tree", t.book_vis_prioritize_tree, cfg.visual_material == BookVisualMaterial::PrioritizeTree,  |t,_,_,cx| { t.book_config.visual_material = BookVisualMaterial::PrioritizeTree;  t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_vis_maps", t.book_vis_maps,            cfg.visual_material == BookVisualMaterial::Maps,            |t,_,_,cx| { t.book_config.visual_material = BookVisualMaterial::Maps;            t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_vis_gal",  t.book_vis_doc_gallery,     cfg.visual_material == BookVisualMaterial::DocumentGallery, |t,_,_,cx| { t.book_config.visual_material = BookVisualMaterial::DocumentGallery; t.book_open_combo = BookCombo::None; cx.notify(); }),
        ));

        let adna_row = row!(t.book_adv_dna, right_col!(
            "bk_adna_trig", BookCombo::AdvancedDna,
            match cfg.advanced_dna {
                BookAdvancedDna::Disabled  => t.book_adna_disabled,
                BookAdvancedDna::Summary   => t.book_adna_summary,
                BookAdvancedDna::Detailed  => t.book_adna_detailed,
                BookAdvancedDna::Technical => t.book_adna_technical,
            },
            open_combo == BookCombo::AdvancedDna,
            opt!("bk_adna_off", t.book_adna_disabled,  cfg.advanced_dna == BookAdvancedDna::Disabled,  |t,_,_,cx| { t.book_config.advanced_dna = BookAdvancedDna::Disabled;  t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_adna_sum", t.book_adna_summary,   cfg.advanced_dna == BookAdvancedDna::Summary,   |t,_,_,cx| { t.book_config.advanced_dna = BookAdvancedDna::Summary;   t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_adna_det", t.book_adna_detailed,  cfg.advanced_dna == BookAdvancedDna::Detailed,  |t,_,_,cx| { t.book_config.advanced_dna = BookAdvancedDna::Detailed;  t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_adna_tec", t.book_adna_technical, cfg.advanced_dna == BookAdvancedDna::Technical, |t,_,_,cx| { t.book_config.advanced_dna = BookAdvancedDna::Technical; t.book_open_combo = BookCombo::None; cx.notify(); }),
        ));

        let exp_row = row!(t.book_adv_export_mode, right_col!(
            "bk_exp_trig", BookCombo::ExportMode,
            match cfg.export_mode {
                BookExportMode::Reading              => t.book_exp_reading,
                BookExportMode::Editable             => t.book_exp_editable,
                BookExportMode::Epub                 => t.book_exp_epub,
                BookExportMode::Print                => t.book_exp_print,
                BookExportMode::TechnicalWithAppendix=> t.book_exp_technical,
                BookExportMode::SummaryToShare       => t.book_exp_summary_share,
            },
            open_combo == BookCombo::ExportMode,
            opt!("bk_exp_read",  t.book_exp_reading,       cfg.export_mode == BookExportMode::Reading,               |t,_,_,cx| { t.book_config.export_mode = BookExportMode::Reading;               t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_exp_edit",  t.book_exp_editable,      cfg.export_mode == BookExportMode::Editable,              |t,_,_,cx| { t.book_config.export_mode = BookExportMode::Editable;              t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_exp_epub",  t.book_exp_epub,          cfg.export_mode == BookExportMode::Epub,                  |t,_,_,cx| { t.book_config.export_mode = BookExportMode::Epub;                  t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_exp_print", t.book_exp_print,         cfg.export_mode == BookExportMode::Print,                 |t,_,_,cx| { t.book_config.export_mode = BookExportMode::Print;                 t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_exp_tech",  t.book_exp_technical,     cfg.export_mode == BookExportMode::TechnicalWithAppendix, |t,_,_,cx| { t.book_config.export_mode = BookExportMode::TechnicalWithAppendix; t.book_open_combo = BookCombo::None; cx.notify(); }),
            opt!("bk_exp_shr",   t.book_exp_summary_share, cfg.export_mode == BookExportMode::SummaryToShare,        |t,_,_,cx| { t.book_config.export_mode = BookExportMode::SummaryToShare;        t.book_open_combo = BookCombo::None; cx.notify(); }),
        ));

        // ─────────────────────────────────────────────────────────────────────
        // ADVANCED TOGGLE
        // ─────────────────────────────────────────────────────────────────────

        let adv_toggle = div()
            .id("bk_adv_toggle")
            .flex().flex_row().items_center().gap_1()
            .px_5().h(theme.control_sm())
            .cursor_pointer()
            .when(!is_win95, |d| d.hover(|h| h.bg(c.bg.hover)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.handle_message(AppMessage::Book(BookMsg::ToggleAdvanced), cx);
            }))
            .child(div().text_xs().text_color(c.text.muted)
                .child(if show_advanced { "▾" } else { "▸" }))
            .child(div().text_xs().text_color(c.text.secondary)
                .child(t.book_form_advanced));

        // ─────────────────────────────────────────────────────────────────────
        // PROGRESS BAR (only while book_loading == true)
        // ─────────────────────────────────────────────────────────────────────

        let progress_section = if book_loading {
            let frac = progress.fraction();
            div().px_5().pt_2().pb_1().flex().flex_col().gap_1()
                .child(
                    div().flex().flex_row().justify_between()
                        .child(div().text_xs().text_color(c.text.secondary).child(progress.stage.label()))
                        .child(div().text_xs().text_color(c.text.muted).child(format!("{:.0}%", frac * 100.0))),
                )
                .child(
                    div().w_full().h(px(3.0)).when(!is_win95, |d| d.rounded_full()).bg(c.bg.surface)
                        .child(div().h_full().when(!is_win95, |d| d.rounded_full()).bg(c.accent.default).w(gpui::relative(frac))),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };

        // ─────────────────────────────────────────────────────────────────────
        // RESULT CARD (only after book_result is set)
        // ─────────────────────────────────────────────────────────────────────

        let result_section = if let Some(ref res) = result {
            div()
                .mx_5().mt_1()
                .bg(c.bg.surface).border_1().border_color(c.border.muted).rounded(theme.corner(6.0))
                .px_4().py_2().flex().flex_row().gap_6()
                .child(book_stat(c.text.muted, c.text.primary,   "Incluidas",  &res.persons_included.to_string()))
                .child(book_stat(c.text.muted, c.text.secondary, "Apéndice",   &res.persons_appendix.to_string()))
                .child(book_stat(c.text.muted, c.text.muted,     "Excluidas",  &res.persons_excluded.to_string()))
                .child(book_stat(c.text.muted, c.text.primary,   "Pág. est.",  &format!("~{}", res.estimated_pages)))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        // ─────────────────────────────────────────────────────────────────────
        // BUTTONS — compact (flex_row wrapper → button doesn't stretch)
        // ─────────────────────────────────────────────────────────────────────

        // Single button: picks save path first, then generates + exports automatically.
        let gen_label = if book_loading {
            t.book_regenerating
        } else {
            t.book_form_generate
        };
        let gen_btn = div()
            .id("bk_generate")
            .px_4().h(theme.control_sm()).rounded(theme.corner(6.0))
            .bg(if book_loading { c.bg.panel_muted } else { c.accent.default })
            .text_color(if book_loading { c.text.muted } else { c.text.inverse })
            .text_xs().font_weight(gpui::FontWeight::SEMIBOLD)
            .flex().items_center().gap_1p5().cursor_pointer()
            .hover(|h| h.bg(c.accent.hover))
            .child(gen_label)
            .child(
                div().text_xs().text_color(if book_loading { c.text.muted } else { c.text.inverse })
                    .child(format!("→ {fmt_label}"))
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.book_loading { return; }
                let fmt_default_name = fmt_default_name.to_string();
                cx.spawn(move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                    let mut cx = cx.clone();
                    async move {
                        let path = rfd::AsyncFileDialog::new()
                            .set_file_name(&fmt_default_name)
                            .save_file()
                            .await
                            .map(|h| h.path().to_path_buf());
                        let Some(path) = path else { return };
                        let _ = this.update(&mut cx, |this, cx| {
                            this.book_export_path = Some(path);
                            this.book_loaded = false;
                            this.book_markdown = None;
                            this.book_result = None;
                            this.load_book_if_needed(cx);
                        });
                    }
                }).detach();
            }));

        // ─────────────────────────────────────────────────────────────────────
        // ASSEMBLE
        // ─────────────────────────────────────────────────────────────────────

        div()
            .size_full()
            .bg(c.bg.app)
            .flex()
            .flex_col()
            .child(
                div()
                    .id("bk_scroll")
                    .overflow_y_scroll()
                    .flex_1()
                    .flex()
                    .flex_col()
                    // Constrain and center content
                    .child(
                        div()
                            .w_full()
                            .max_w(px(640.0))
                            .flex()
                            .flex_col()
                            .py_4()
                            // Title
                            .child(
                                div().px_5().pb_3()
                                    .text_sm().font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(c.text.primary)
                                    .child(t.book_title),
                            )
                            .child(divider!())
                            // Basic settings
                            .child(section_label!("Configuración"))
                            .child(type_row)
                            .child(scope_row)
                            .child(detail_row)
                            .child(dna_row)
                            .child(fmt_row)
                            // Checkboxes
                            .child(divider!())
                            .child(checks_row)
                            // Advanced
                            .child(divider!())
                            .child(adv_toggle)
                            .when(show_advanced, |d| {
                                d.child(divider!())
                                    .child(section_label!(t.book_form_advanced))
                                    .child(org_row)
                                    .child(cov_row)
                                    .child(unc_row)
                                    .child(doc_row)
                                    .child(vis_row)
                                    .child(adna_row)
                                    .child(exp_row)
                            })
                            // Generate
                            .child(divider!())
                            .child(
                                // flex_row wrapper → button doesn't stretch to full width
                                div().flex().flex_row().px_5().py_2().child(gen_btn)
                            )
                            // Progress (only during loading)
                            .child(progress_section)
                            // Result card
                            .child(result_section)
                            .child(div().pb_4()),
                    ),
            )
    }
}

// ── Stat cell for result card ─────────────────────────────────────────────────

fn book_stat(
    label_color: gpui::Hsla,
    value_color: gpui::Hsla,
    label: &str,
    value: &str,
) -> impl IntoElement {
    div()
        .flex().flex_col().gap_0p5()
        .child(div().text_xs().text_color(label_color).child(label.to_string()))
        .child(
            div().text_sm().font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(value_color).child(value.to_string()),
        )
}
