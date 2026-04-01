use gpui::{Context, IntoElement, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, View};
use familybook::db;

impl GpuiRoot {
    /// Shown when the tree is empty and fully loaded (no persons in DB).
    pub(crate) fn render_empty_wizard(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(theme.tokens.colors.bg.app)
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .child("FamilyBook"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child("The family tree is empty. How would you like to start?"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(self.wizard_card_gedcom(cx))
                    .child(self.wizard_card_familysearch(cx))
                    .child(self.wizard_card_scratch(cx)),
            )
    }

    fn wizard_card_gedcom(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .w(px(210.0))
            .p_4()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child("Import GEDCOM"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("Load a .ged file exported from another genealogy program."),
            )
            .child(
                div()
                    .id("wizard_gedcom_btn")
                    .px_3()
                    .py_1()
                    .bg(theme.tokens.colors.status.success)
                    .text_color(theme.tokens.colors.text.inverse)
                    .text_xs()
                    .cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.status.success.opacity(0.8)))
                    .child("\u{2193} Select .ged file...")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let Some(path) = rfd::FileDialog::new()
                            .add_filter("GEDCOM", &["ged", "gedcom"])
                            .pick_file()
                        else {
                            return;
                        };
                        match std::fs::read(&path) {
                            Err(err) => this.set_error(format!("leer gedcom: {err:#}")),
                            Ok(bytes) => {
                                match familybook::gedcom::parser::parse_gedcom_records(&bytes) {
                                    Err(err) => {
                                        this.set_error(format!("parsear gedcom: {err:#}"));
                                    }
                                    Ok((individuals, families)) => {
                                        match db::open_connection(&this.db_path).and_then(|conn| {
                                            familybook::gedcom::importer::import_gedcom(
                                                &conn,
                                                &individuals,
                                                &families,
                                            )
                                        }) {
                                            Err(err) => {
                                                this.set_error(format!(
                                                    "importar gedcom: {err:#}"
                                                ));
                                            }
                                            Ok(report) => {
                                                let t = crate::gui::i18n::t(this.lang);
                                                this.load_people_lookup_async(false, cx);
                                                this.handle_message(AppMessage::NavigateTo(View::Explorer), cx);
                                                this.set_info(format!(
                                                    "{}: {} {}, {} {}, {} {}, {} {}",
                                                    t.gedcom_imported_label,
                                                    report.created, t.gedcom_created,
                                                    report.updated, t.gedcom_updated,
                                                    report.skipped, t.gedcom_skipped,
                                                    report.errors.len(), t.gedcom_errors_label,
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        cx.notify();
                    })),
            )
    }

    fn wizard_card_familysearch(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .w(px(210.0))
            .p_4()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child("Import from FamilySearch"),
            )
            .child(div().text_xs().text_color(theme.tokens.colors.text.disabled).child(
                "Connect to FamilySearch and import your tree starting from a central person.",
            ))
            .child(
                div()
                    .id("wizard_fs_btn")
                    .px_3()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.app)
                    .text_color(theme.tokens.colors.text.primary)
                    .text_xs()
                    .cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child("Go to Sync →")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::NavigateTo(View::Sync), cx);
                    })),
            )
    }

    fn wizard_card_scratch(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .w(px(210.0))
            .p_4()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.tokens.colors.text.primary)
                    .child("Create tree from scratch"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child("Start with an empty person and build the tree manually from the People section."),
            )
            .child(
                div()
                    .id("wizard_scratch_btn")
                    .px_3()
                    .py_1()
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .bg(theme.tokens.colors.bg.app)
                    .text_color(theme.tokens.colors.text.primary)
                    .text_xs()
                    .cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child("Go to People →")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::NavigateTo(View::Explorer), cx);
                    })),
            )
    }
}
