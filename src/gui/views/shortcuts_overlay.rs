use gpui::{Context, IntoElement, SharedString, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};

/// A shortcut entry: (key_label, description)
type ShortcutEntry = (&'static str, &'static str);

/// Groups: (section_name, entries)
const SHORTCUTS: &[(&str, &[ShortcutEntry])] = &[
    (
        "Global",
        &[
            ("Cmd+K", "Búsqueda global"),
            ("?", "Panel de atajos"),
            ("Escape", "Cerrar panel / cancelar"),
            ("Cmd+1…9", "Navegar a vista (Explorer, Árbol, …)"),
        ],
    ),
    (
        "Árbol",
        &[
            ("↑ / ↓ / ← / →", "Navegar entre nodos"),
            ("+  /  −", "Más/menos generaciones"),
            ("= / Cmd++", "Zoom in"),
            ("- / Cmd+-", "Zoom out"),
            ("0 / Cmd+0", "Zoom 100 % y centrar"),
        ],
    ),
    (
        "Explorador",
        &[
            ("F / Cmd+F", "Ir a búsqueda de personas"),
        ],
    ),
    (
        "DNA",
        &[
            ("Cmd+1…9", "Cambiar tab DNA (desde vista DNA)"),
        ],
    ),
    (
        "Personas",
        &[
            ("Cmd+Z", "Deshacer cambio de persona"),
            ("Cmd+Shift+Z", "Rehacer cambio de persona"),
        ],
    ),
    (
        "Temas y apariencia",
        &[
            ("Cmd+Shift+L", "Ciclar tema claro/oscuro"),
        ],
    ),
];

impl GpuiRoot {
    pub(crate) fn render_shortcuts_overlay(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let _t = i18n::t(self.lang);

        let c_overlay = gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.65 };
        let c_bg = theme.tokens.colors.bg.panel;
        let c_border = theme.tokens.colors.border.default;
        let c_section = theme.tokens.colors.text.secondary;
        let c_key_bg = theme.tokens.colors.bg.panel_muted;
        let c_key_border = theme.tokens.colors.border.default;
        let c_key_text = theme.tokens.colors.text.primary;
        let c_desc_text = theme.tokens.colors.text.secondary;
        let c_dim = theme.tokens.colors.text.disabled;

        // Backdrop
        let backdrop = div()
            .id("shortcuts_backdrop")
            .absolute()
            .inset_0()
            .bg(c_overlay)
            .on_click(cx.listener(|this, _, _, cx| {
                this.handle_message(AppMessage::ToggleShortcutsOverlay, cx);
            }));

        // Panel content
        let mut panel = div()
            .w(px(520.0))
            .max_h(px(560.0))
            .flex()
            .flex_col()
            .bg(c_bg)
            .border_1()
            .border_color(c_border)
            .rounded(px(8.0))
            .shadow_lg()
            .overflow_hidden();

        // Header
        panel = panel.child(
            div()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(c_border)
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_key_text)
                        .child("Atajos de teclado"),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(c_dim)
                        .child("Esc para cerrar"),
                ),
        );

        // Scrollable body
        let mut body = div()
            .id("shortcuts_body")
            .overflow_scroll()
            .flex()
            .flex_col()
            .p_4()
            .gap_4();

        for (section_name, entries) in SHORTCUTS {
            let mut section = div().flex().flex_col().gap_1p5();

            // Section header
            section = section.child(
                div()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c_section)
                    .mb_1()
                    .child(*section_name),
            );

            for (key, desc) in *entries {
                let key_s = SharedString::from(*key);
                let desc_s = SharedString::from(*desc);
                section = section.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .border_1()
                                .border_color(c_key_border)
                                .bg(c_key_bg)
                                .text_size(px(10.0))
                                .font_family("monospace")
                                .text_color(c_key_text)
                                .child(key_s),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_desc_text)
                                .child(desc_s),
                        ),
                );
            }

            body = body.child(section);
        }

        panel = panel.child(body);

        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .pt(px(80.0))
            .child(backdrop)
            .child(div().relative().child(panel))
            .into_any_element()
    }
}
