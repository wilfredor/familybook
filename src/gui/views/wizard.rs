use gpui::{Context, FontWeight, IntoElement, SharedString, div, prelude::*, px};

use crate::gui::GpuiRoot;
use crate::gui::messages::ProjectMsg;
use crate::gui::recent_files::RecentProjectEntry;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};

impl GpuiRoot {
    /// Launcher screen: shown when no project is open, or when the active view
    /// has an empty tree (Tree / Connections / Book).
    ///
    /// Replaces the old dropdown-based wizard with direct action buttons plus
    /// an inline recents list. `wizard_import_menu_open` is no longer used for
    /// the primary flow (it is still cleared on global mouse-down in render.rs
    /// so it stays harmless if left as a field).
    pub(crate) fn render_empty_wizard(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        let recovery_offer = self.startup_recovery_offer.clone();
        let recovery_pending = recovery_offer.is_some();

        let recent_entries = crate::gui::recent_files::load_recent_entries();
        let first_recent = recent_entries.first().cloned();

        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(theme.tokens.colors.bg.app)
            .gap_5()
            // ── Header ────────────────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.tokens.colors.text.primary)
                            .child("FamilyBook"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.disabled)
                            .child(t.wizard_empty_tree),
                    ),
            )
            .when_some(recovery_offer.as_ref(), |parent, offer| {
                parent.child(self.wizard_recovery_card(cx, offer))
            })
            // ── Action cards row ──────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(self.wizard_card_open(cx, first_recent.as_ref(), recovery_pending))
                    .child(self.wizard_card_new(cx, recovery_pending)),
            )
            // ── Inline recents (only when there are entries) ──────────────
            .when(!recent_entries.is_empty(), |parent| {
                parent.child(wizard_recents_inline(
                    self,
                    cx,
                    &recent_entries,
                    recovery_pending,
                ))
            })
    }

    // ── Card: open / continue ─────────────────────────────────────────────────

    fn wizard_card_open(
        &mut self,
        cx: &mut Context<Self>,
        first_recent: Option<&RecentProjectEntry>,
        disabled: bool,
    ) -> impl IntoElement {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);

        let mut card = div()
            .w(px(240.0))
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
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.tokens.colors.text.primary)
                    .child(t.menu_open_project),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.wizard_open_project_desc),
            )
            .child(
                button(
                    theme,
                    t.menu_open_project,
                    ButtonVariant::Primary,
                    ControlSize::Sm,
                    disabled,
                )
                .id("wizard_open_fbook_btn")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.handle_message(ProjectMsg::OpenFbook, cx);
                })),
            );

        // "Continue: <filename>" button — only when there is a recent project
        if let Some(entry) = first_recent {
            let label = format!("{}: {}", t.wizard_continue_last, recent_entry_title(entry));
            let path_clone = entry.path.clone();
            card = card.child(
                button(
                    theme,
                    SharedString::from(label),
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    disabled,
                )
                .id("wizard_continue_last_btn")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.handle_message(ProjectMsg::OpenRecentFbook(path_clone.clone()), cx);
                })),
            );
        }

        card
    }

    // ── Card: new project (empty / GEDCOM / backup / FamilySearch) ────────────

    fn wizard_card_new(&mut self, cx: &mut Context<Self>, disabled: bool) -> impl IntoElement {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);
        div()
            .w(px(240.0))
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
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.tokens.colors.text.primary)
                    .child(t.wizard_new_project),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.disabled)
                    .child(t.wizard_new_project_desc),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    // New empty
                    .child(
                        button(
                            theme,
                            t.wizard_create_scratch,
                            ButtonVariant::Secondary,
                            ControlSize::Sm,
                            disabled,
                        )
                        .id("wizard_new_empty_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::NewProject, cx);
                        })),
                    )
                    // From GEDCOM
                    .child(
                        button(
                            theme,
                            t.import_gedcom,
                            ButtonVariant::Secondary,
                            ControlSize::Sm,
                            disabled,
                        )
                        .id("wizard_new_gedcom_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::ImportGedcom, cx);
                        })),
                    )
                    // From backup
                    .child(
                        button(
                            theme,
                            t.wizard_import_backup,
                            ButtonVariant::Secondary,
                            ControlSize::Sm,
                            disabled,
                        )
                        .id("wizard_new_backup_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::ImportBackup, cx);
                        })),
                    )
                    // FamilySearch
                    .child(
                        button(
                            theme,
                            t.wizard_import_fs,
                            ButtonVariant::Secondary,
                            ControlSize::Sm,
                            disabled,
                        )
                        .id("wizard_new_fs_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::StartFamilySearchProject, cx);
                        })),
                    ),
            )
    }

    fn wizard_recovery_card(
        &mut self,
        cx: &mut Context<Self>,
        offer: &crate::gui::StartupRecoveryOffer,
    ) -> impl IntoElement {
        let theme = &self.theme;
        let t = crate::gui::i18n::t(self.lang);

        let mut detail_lines = vec![
            offer.project_title.clone(),
            t.startup_recovery_found_unsaved.to_string(),
        ];
        if let Some(saved_at) = offer.workspace_last_saved_at.as_deref() {
            let saved_label = saved_at.get(..10).unwrap_or(saved_at);
            if !saved_label.is_empty() {
                detail_lines.push(format!("{} {saved_label}", t.recent_saved_label));
            }
        }

        let saved_status = if offer.can_open_saved_project() {
            offer
                .canonical_last_saved_at
                .as_deref()
                .map(|saved_at| {
                    let saved_label = saved_at.get(..10).unwrap_or(saved_at);
                    format!(
                        "{} · {} {saved_label}",
                        t.startup_recovery_saved_available, t.recent_saved_label
                    )
                })
                .unwrap_or_else(|| t.startup_recovery_saved_available.to_string())
        } else if offer.canonical_exists {
            t.startup_recovery_saved_conflict.to_string()
        } else {
            t.startup_recovery_saved_missing.to_string()
        };

        let mut details = div().flex().flex_col().gap_0p5();
        for line in detail_lines {
            details = details.child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(line),
            );
        }

        div()
            .w(px(495.0))
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_1()
            .border_color(theme.tokens.colors.status.warning.opacity(0.5))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.status.warning)
                    .child(t.startup_recovery_title),
            )
            .child(details)
            .child(
                div()
                    .text_xs()
                    .text_color(theme.tokens.colors.text.muted)
                    .child(saved_status),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button(
                            theme,
                            t.startup_recovery_resume,
                            ButtonVariant::Primary,
                            ControlSize::Sm,
                            false,
                        )
                        .id("wizard_resume_recovery_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::ResumeStartupRecovery, cx);
                        })),
                    )
                    .when(offer.can_open_saved_project(), |row| {
                        row.child(
                            button(
                                theme,
                                t.startup_recovery_open_saved,
                                ButtonVariant::Secondary,
                                ControlSize::Sm,
                                false,
                            )
                            .id("wizard_open_saved_recovery_btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(ProjectMsg::OpenSavedProjectFromRecovery, cx);
                            })),
                        )
                    })
                    .child(
                        button(
                            theme,
                            t.startup_recovery_discard,
                            ButtonVariant::Ghost,
                            ControlSize::Sm,
                            false,
                        )
                        .id("wizard_discard_recovery_btn")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(ProjectMsg::DiscardStartupRecovery, cx);
                        })),
                    ),
            )
    }
}

// ── Inline recents section ────────────────────────────────────────────────────

fn wizard_recents_inline(
    root: &GpuiRoot,
    cx: &mut Context<GpuiRoot>,
    recents: &[RecentProjectEntry],
    disabled: bool,
) -> impl IntoElement {
    let theme = &root.theme;
    let t = crate::gui::i18n::t(root.lang);

    let mut list = div().flex().flex_col().gap_0p5();
    for entry in recents.iter().take(5) {
        let path_clone = entry.path.clone();
        let title = recent_entry_title(entry);
        let file_line = if title != entry.file_name {
            Some(entry.file_name.clone())
        } else {
            None
        };
        let meta = recent_entry_meta(entry, t);

        let item = div()
            .id(SharedString::from(format!(
                "wiz-recent-{}",
                entry.path.display()
            )))
            .px_2()
            .py_1p5()
            .rounded(theme.corner(4.0))
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.tokens.colors.text.primary)
                            .child(title),
                    )
                    .when_some(file_line, |col, file_name| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(file_name),
                        )
                    })
                    .when_some(meta, |col, meta| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(meta),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(entry.dir.clone()),
                    ),
            );

        list = if disabled {
            list.child(item.opacity(0.65))
        } else {
            list.child(
                item.cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(ProjectMsg::OpenRecentFbook(path_clone.clone()), cx);
                    })),
            )
        };
    }

    div()
        .w(px(495.0)) // matches 2 cards (240 × 2 + gap 15)
        .p_3()
        .bg(theme.tokens.colors.bg.panel)
        .border_1()
        .border_color(theme.tokens.colors.border.default)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.tokens.colors.text.secondary)
                .child(t.recent_projects_title),
        )
        .child(list)
        .child(
            div()
                .pt_1()
                .border_t_1()
                .border_color(theme.tokens.colors.border.muted)
                .flex()
                .justify_between()
                .items_center()
                .child(
                    button(
                        theme,
                        t.open_other_fbook,
                        ButtonVariant::Ghost,
                        ControlSize::Xs,
                        disabled,
                    )
                    .id("wiz-open-other")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(ProjectMsg::OpenFbook, cx);
                    })),
                )
                .child(
                    button(
                        theme,
                        t.menu_recent_projects,
                        ButtonVariant::Ghost,
                        ControlSize::Xs,
                        disabled,
                    )
                    .id("wiz-show-all-recents")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(ProjectMsg::ShowRecentFbooks, cx);
                    })),
                ),
        )
}

fn recent_entry_title(entry: &RecentProjectEntry) -> String {
    entry
        .preview
        .as_ref()
        .and_then(|preview| preview.project_title.clone())
        .filter(|title| !title.trim().is_empty())
        .or_else(|| {
            entry
                .preview
                .as_ref()
                .and_then(|preview| preview.root_person_name.clone())
                .filter(|name| !name.trim().is_empty())
        })
        .unwrap_or_else(|| entry.file_name.clone())
}

fn recent_entry_meta(
    entry: &RecentProjectEntry,
    t: &'static crate::gui::i18n::Translations,
) -> Option<String> {
    let preview = entry.preview.as_ref()?;
    let mut parts = Vec::new();

    let saved_at = preview
        .last_saved_at
        .as_deref()
        .unwrap_or(&preview.created_at);
    let saved_date = saved_at.get(..10).unwrap_or(saved_at);
    if !saved_date.is_empty() {
        parts.push(format!("{} {saved_date}", t.recent_saved_label));
    }

    parts.push(format!(
        "{} {}",
        preview.persons_count, t.recent_people_label
    ));

    if preview.media_count > 0 {
        parts.push(format!("{} {}", preview.media_count, t.recent_media_label));
    }

    if preview.includes_dna {
        parts.push("DNA".to_string());
    }

    Some(parts.join(" · "))
}
