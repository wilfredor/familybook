use super::*;

// ── Helpers ────────────────────────────────────────────────────────────────────

pub(super) fn browser_chip(
    value: &str,
    label: &str,
    label_color: gpui::Hsla,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_0p5()
        .px_2()
        .py_1()
        .child(
            div()
                .text_sm()
                .text_color(theme.tokens.colors.accent.default)
                .child(value.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(label_color)
                .child(label.to_string()),
        )
}

pub(super) fn legend_swatch(hex: u32, label: &str, theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(div().w(px(10.0)).h(px(10.0)).bg(gpui::Rgba::from(rgb(hex))))
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(label.to_string()),
        )
}

pub(super) fn legend_swatch_rgba(
    r: f32,
    g: f32,
    b: f32,
    a: f32,
    label: &str,
    theme: &crate::gui::theme::AppTheme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(div().w(px(10.0)).h(px(10.0)).bg(gpui::Rgba { r, g, b, a }))
        .child(
            div()
                .text_xs()
                .text_color(theme.tokens.colors.text.disabled)
                .child(label.to_string()),
        )
}

pub(super) fn x_path_color(path: familybook::dna::kinship::XDnaMatchPath, incompatible: bool) -> u32 {
    if incompatible {
        return 0xEF4444;
    }

    match path {
        familybook::dna::kinship::XDnaMatchPath::Maternal => 0x14B8A6,
        familybook::dna::kinship::XDnaMatchPath::Paternal => 0xF59E0B,
        familybook::dna::kinship::XDnaMatchPath::Mixed => 0x3B82F6,
        familybook::dna::kinship::XDnaMatchPath::Unknown => 0x9CA3AF,
    }
}

pub(super) fn x_mode_label(
    mode: familybook::dna::kinship::XDnaTesterMode,
    lang: crate::gui::i18n::Lang,
) -> &'static str {
    match (mode, lang) {
        (familybook::dna::kinship::XDnaTesterMode::MaternalOnly, crate::gui::i18n::Lang::Es) => {
            "solo materna"
        }
        (familybook::dna::kinship::XDnaTesterMode::Biparental, crate::gui::i18n::Lang::Es) => {
            "ambas líneas"
        }
        (familybook::dna::kinship::XDnaTesterMode::Unknown, crate::gui::i18n::Lang::Es) => {
            "sin contexto"
        }
        (familybook::dna::kinship::XDnaTesterMode::MaternalOnly, crate::gui::i18n::Lang::En) => {
            "maternal only"
        }
        (familybook::dna::kinship::XDnaTesterMode::Biparental, crate::gui::i18n::Lang::En) => {
            "both lines"
        }
        (familybook::dna::kinship::XDnaTesterMode::Unknown, crate::gui::i18n::Lang::En) => {
            "no context"
        }
    }
}

pub(super) fn x_path_label(
    path: familybook::dna::kinship::XDnaMatchPath,
    lang: crate::gui::i18n::Lang,
) -> &'static str {
    match (path, lang) {
        (familybook::dna::kinship::XDnaMatchPath::Maternal, crate::gui::i18n::Lang::Es) => {
            "materna"
        }
        (familybook::dna::kinship::XDnaMatchPath::Paternal, crate::gui::i18n::Lang::Es) => {
            "paterna"
        }
        (familybook::dna::kinship::XDnaMatchPath::Mixed, crate::gui::i18n::Lang::Es) => "mixta",
        (familybook::dna::kinship::XDnaMatchPath::Unknown, crate::gui::i18n::Lang::Es) => {
            "desconocida"
        }
        (familybook::dna::kinship::XDnaMatchPath::Maternal, crate::gui::i18n::Lang::En) => {
            "maternal"
        }
        (familybook::dna::kinship::XDnaMatchPath::Paternal, crate::gui::i18n::Lang::En) => {
            "paternal"
        }
        (familybook::dna::kinship::XDnaMatchPath::Mixed, crate::gui::i18n::Lang::En) => "mixed",
        (familybook::dna::kinship::XDnaMatchPath::Unknown, crate::gui::i18n::Lang::En) => "unknown",
    }
}

pub(super) fn x_gender_label(gender: Option<&str>, t: &crate::gui::i18n::Translations) -> &'static str {
    match gender
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("m") | Some("male") | Some("masculino") | Some("hombre") => t.male,
        Some("f") | Some("female") | Some("femenino") | Some("mujer") => t.female,
        _ => t.gender_unknown,
    }
}

pub(super) fn x_conflict_label(lang: crate::gui::i18n::Lang) -> &'static str {
    match lang {
        crate::gui::i18n::Lang::Es => "incompatible",
        crate::gui::i18n::Lang::En => "incompatible",
    }
}

pub(super) fn x_incompatible_label(count: usize, lang: crate::gui::i18n::Lang) -> String {
    match lang {
        crate::gui::i18n::Lang::Es => format!("{count} matches X incompatibles"),
        crate::gui::i18n::Lang::En => format!("{count} incompatible X matches"),
    }
}
