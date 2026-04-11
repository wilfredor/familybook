use super::*;

impl GpuiRoot {
    pub(crate) fn render_explorer_filter_row(
        &self,
        filter_panel_open: bool,
        has_active_filters: bool,
        filter_gender: Option<&str>,
        filter_deceased: u8,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let _t = i18n::t(self.lang);

        // Toggle button label
        let toggle_label = if filter_panel_open {
            "▲ Filtros"
        } else {
            "▼ Filtros"
        };
        let toggle_variant = if has_active_filters {
            ButtonVariant::Subtle
        } else {
            ButtonVariant::Ghost
        };

        let toggle_btn = button(theme, toggle_label, toggle_variant, ControlSize::Xs, false)
            .id("filter_toggle_btn")
            .on_click(cx.listener(|this, _, _, cx| {
                this.handle_message(ExplorerMsg::ToggleExplorerFilterPanel, cx);
            }));

        let clear_btn = button(
            theme,
            "✕ Limpiar",
            ButtonVariant::Ghost,
            ControlSize::Xs,
            false,
        )
        .id("filter_clear_btn")
        .on_click(cx.listener(|this, _, _, cx| {
            this.handle_message(ExplorerMsg::ClearExplorerFilters, cx);
        }));

        // Header row: toggle + optional clear
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .child(toggle_btn)
            .when(has_active_filters, |d| d.child(clear_btn));

        if !filter_panel_open {
            return header.into_any_element();
        }

        // --- Expanded filter panel ---
        let text_muted = theme.tokens.colors.text.secondary;
        let border_color = theme.tokens.colors.border.default;

        // Gender pills
        let gender_pills = {
            let cur = filter_gender;

            let make_pill = |label: &'static str,
                             value: Option<&'static str>,
                             id: &'static str,
                             cx: &mut gpui::Context<GpuiRoot>| {
                let active = cur == value;
                button(
                    theme,
                    label,
                    if active {
                        ButtonVariant::Subtle
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Xs,
                    active,
                )
                .id(id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(
                        ExplorerMsg::SetFilterGender(value.map(|s| s.to_string())),
                        cx,
                    );
                }))
            };

            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_1()
                .items_center()
                .child(div().text_xs().text_color(text_muted).child("Sexo:"))
                .child(make_pill("Todos", None, "fg_all", cx))
                .child(make_pill("M", Some("M"), "fg_male", cx))
                .child(make_pill("F", Some("F"), "fg_female", cx))
        };

        // Deceased status pills
        let status_pills = {
            let make_pill = |label: &'static str,
                             value: u8,
                             id: &'static str,
                             cx: &mut gpui::Context<GpuiRoot>| {
                let active = filter_deceased == value;
                button(
                    theme,
                    label,
                    if active {
                        ButtonVariant::Subtle
                    } else {
                        ButtonVariant::Ghost
                    },
                    ControlSize::Xs,
                    active,
                )
                .id(id)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(ExplorerMsg::SetFilterDeceased(value), cx);
                }))
            };

            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_1()
                .items_center()
                .child(div().text_xs().text_color(text_muted).child("Estado:"))
                .child(make_pill("Todos", 0, "fd_all", cx))
                .child(make_pill("Vivos", 1, "fd_living", cx))
                .child(make_pill("Fallecidos", 2, "fd_deceased", cx))
        };

        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let bevel = &theme.tokens.colors.bevel;

        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(header)
            .child(if is_win95 {
                use crate::gui::theme::appearance::apply_raised_bevel_w95;
                apply_raised_bevel_w95(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_2()
                        .py_2()
                        .mx_2()
                        .mb_1()
                        .bg(bevel.face)
                        .child(gender_pills)
                        .child(status_pills),
                    bevel,
                )
                .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_2()
                    .py_2()
                    .mx_2()
                    .mb_1()
                    .rounded_md()
                    .border_1()
                    .border_color(border_color)
                    .child(gender_pills)
                    .child(status_pills)
                    .into_any_element()
            })
            .into_any_element()
    }
}
