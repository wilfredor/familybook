use familybook::db;
use familybook::domain::dto::{CreatePersonRequest, DuplicateCandidate, FindDuplicatesRequest};
use familybook::domain::person::{
    DateQualifier, FactType, Gender, NormalizedDate, PersonDraft, PersonFact, PersonName,
};
use familybook::use_cases::create_person::create_person_in_tree;
use familybook::use_cases::find_duplicates::find_potential_duplicates;
use gpui::{Context, IntoElement, Styled, div, prelude::*, rgb};

use crate::gui::views::person_form_types::{
    DateValidity, DupSearchState, FormContext, FormSaveState, PersonFormState,
};
use crate::gui::{GpuiRoot, i18n};

// ---------------------------------------------------------------------------
// GpuiRoot logic / action methods for person form
// ---------------------------------------------------------------------------

impl GpuiRoot {
    pub(crate) fn close_person_form(&mut self, cx: &mut Context<Self>) {
        // If a new person was successfully saved in a relational context,
        // refresh the currently viewed person detail so the new link appears.
        let was_success = self
            .explorer
            .person_form
            .as_ref()
            .map(|s| matches!(s.save_state, FormSaveState::Success { .. }))
            .unwrap_or(false);
        let context_pid: Option<String> = self.explorer.person_form.as_ref().and_then(|s| match &s
            .context
        {
            FormContext::AsParentOf(pid)
            | FormContext::AsFatherOf(pid)
            | FormContext::AsMotherOf(pid)
            | FormContext::AsChildOf(pid)
            | FormContext::AsSonOf(pid)
            | FormContext::AsDaughterOf(pid)
            | FormContext::AsSpouseOf(pid) => Some(pid.clone()),
            FormContext::Standalone => None,
        });

        self.explorer.person_form = None;
        // Close the OS window if open
        if let Some(handle) = self.layout.person_form_window_handle.take() {
            handle.update(cx, |_, window, _| window.remove_window()).ok();
        }
        self.explorer.pf_given_name.update(cx, |i, _| i.clear());
        self.explorer.pf_surname.update(cx, |i, _| i.clear());
        self.explorer.pf_birth_date.update(cx, |i, _| i.clear());
        self.explorer.pf_birth_place.update(cx, |i, _| i.clear());
        self.explorer.pf_death_date.update(cx, |i, _| i.clear());
        self.explorer.pf_death_place.update(cx, |i, _| i.clear());

        // Reload the related person's detail to reflect the new relationship
        if was_success {
            if let Some(pid) = context_pid {
                self.load_person_detail_for_id(pid, cx);
                return; // load_person_detail_for_id calls cx.notify() internally
            }
        }

        cx.notify();
    }

    pub(crate) fn open_person_form(&mut self, context: FormContext, cx: &mut Context<Self>) {
        let gender_hint = match &context {
            FormContext::AsFatherOf(_) | FormContext::AsSonOf(_) => Some("M"),
            FormContext::AsMotherOf(_) | FormContext::AsDaughterOf(_) => Some("F"),
            _ => None,
        };
        self.explorer.person_form = Some(PersonFormState::new(context));
        self.layout.person_form_drag = Default::default();
        if let (Some(g), Some(state)) = (gender_hint, &mut self.explorer.person_form) {
            state.gender = g.to_string();
        }
        self.explorer.pf_given_name.update(cx, |i, _| i.clear());
        self.explorer.pf_surname.update(cx, |i, _| i.clear());
        self.explorer.pf_birth_date.update(cx, |i, _| i.clear());
        self.explorer.pf_birth_place.update(cx, |i, _| i.clear());
        self.explorer.pf_death_date.update(cx, |i, _| i.clear());
        self.explorer.pf_death_place.update(cx, |i, _| i.clear());

        // Open as a separate OS window — deferred so GpuiRoot is NOT leased when the
        // first draw of PersonFormWin fires (open_window draws immediately).
        let root_entity = cx.entity();
        cx.defer(move |cx| {
            let opts = crate::gui::dialog_windows::dialog_window_options("New Person", 500.0, 640.0, cx);
            if let Ok(handle) = cx.open_window(opts, |_window, cx| {
                cx.new(|_| crate::gui::dialog_windows::PersonFormWin { root: root_entity.clone() })
            }) {
                let _ = root_entity.update(cx, |root, _cx| {
                    root.layout.person_form_window_handle = Some(handle.into());
                });
            }
        });
        cx.notify();
    }

    pub(crate) fn build_draft_from_form(&self, cx: &Context<Self>) -> PersonDraft {
        let given = self
            .explorer
            .pf_given_name
            .read(cx)
            .content()
            .trim()
            .to_string();
        let surname = self
            .explorer
            .pf_surname
            .read(cx)
            .content()
            .trim()
            .to_string();
        let birth_date = self
            .explorer
            .pf_birth_date
            .read(cx)
            .content()
            .trim()
            .to_string();
        let birth_place = self
            .explorer
            .pf_birth_place
            .read(cx)
            .content()
            .trim()
            .to_string();
        let death_date = self
            .explorer
            .pf_death_date
            .read(cx)
            .content()
            .trim()
            .to_string();
        let death_place = self
            .explorer
            .pf_death_place
            .read(cx)
            .content()
            .trim()
            .to_string();

        let (living, gender_str) = self
            .explorer
            .person_form
            .as_ref()
            .map(|s| (s.living, s.gender.clone()))
            .unwrap_or((true, "U".to_string()));

        let gender = match gender_str.as_str() {
            "M" => Gender::Male,
            "F" => Gender::Female,
            _ => Gender::Unknown,
        };

        let full_text = {
            let mut parts = Vec::new();
            if !given.is_empty() {
                parts.push(given.clone());
            }
            if !surname.is_empty() {
                parts.push(surname.clone());
            }
            parts.join(" ")
        };

        let names = if !full_text.is_empty() {
            vec![PersonName {
                name_type: familybook::domain::person::NameType::Birth,
                preferred: true,
                full_text,
                given_name: if given.is_empty() { None } else { Some(given) },
                surname: if surname.is_empty() {
                    None
                } else {
                    Some(surname)
                },
                prefix: None,
                suffix: None,
                language: None,
            }]
        } else {
            vec![]
        };

        let mut facts = vec![];
        if !birth_date.is_empty() || !birth_place.is_empty() {
            facts.push(PersonFact {
                fact_type: FactType::Birth,
                date_original: if birth_date.is_empty() {
                    None
                } else {
                    Some(birth_date.clone())
                },
                date_normalized: parse_year_from_text(&birth_date),
                date_qualifier: if birth_date.is_empty() {
                    None
                } else {
                    Some(DateQualifier::Exact)
                },
                place_original: if birth_place.is_empty() {
                    None
                } else {
                    Some(birth_place.clone())
                },
                place_normalized: if birth_place.is_empty() {
                    None
                } else {
                    Some(birth_place)
                },
                value: None,
                is_primary: true,
            });
        }
        if !living && (!death_date.is_empty() || !death_place.is_empty()) {
            facts.push(PersonFact {
                fact_type: FactType::Death,
                date_original: if death_date.is_empty() {
                    None
                } else {
                    Some(death_date.clone())
                },
                date_normalized: parse_year_from_text(&death_date),
                date_qualifier: if death_date.is_empty() {
                    None
                } else {
                    Some(DateQualifier::Exact)
                },
                place_original: if death_place.is_empty() {
                    None
                } else {
                    Some(death_place.clone())
                },
                place_normalized: if death_place.is_empty() {
                    None
                } else {
                    Some(death_place)
                },
                value: None,
                is_primary: true,
            });
        }

        PersonDraft {
            living,
            gender,
            names,
            facts,
            notes: vec![],
            source_keys: vec![],
            external_id: None,
        }
    }

    pub(crate) fn person_form_search_duplicates(&mut self, cx: &mut Context<Self>) {
        let draft = self.build_draft_from_form(cx);
        let db_path = self.db_path.clone();

        let result = (|| -> anyhow::Result<Vec<DuplicateCandidate>> {
            let conn = db::open_connection(&db_path)?;
            let req = FindDuplicatesRequest::from_draft(&draft);
            find_potential_duplicates(&conn, &req)
        })();

        if let Some(state) = &mut self.explorer.person_form {
            match result {
                Ok(candidates) => {
                    state.dup_state = DupSearchState::Done(candidates);
                }
                Err(err) => {
                    state.dup_state = DupSearchState::Error(format!("{err:#}"));
                }
            }
            state.save_state = FormSaveState::Idle;
        }
        cx.notify();
    }

    pub(crate) fn person_form_save(&mut self, cx: &mut Context<Self>) {
        let t = i18n::t(self.lang);
        // If dup check hasn't run yet, run it automatically on first save attempt.
        // If it finds blocking duplicates, abort so the user can review them.
        let needs_dup_check = self
            .explorer
            .person_form
            .as_ref()
            .is_some_and(|s| matches!(s.dup_state, DupSearchState::Idle));
        if needs_dup_check {
            self.person_form_search_duplicates(cx);
            let has_blocking = self.explorer.person_form.as_ref().is_some_and(|s| {
                if let DupSearchState::Done(candidates) = &s.dup_state {
                    candidates.iter().any(|c| {
                        c.confidence.blocks_save() && !s.override_dup_ids.contains(&c.person_id)
                    })
                } else {
                    false
                }
            });
            if has_blocking {
                // Blocking dups found — the UI will show them; user must dismiss or override
                return;
            }
            // No blocking dups → fall through and complete the save
        }

        // Reject if there are unresolved blocking duplicates from a previous check
        if let Some(state) = &self.explorer.person_form {
            if let DupSearchState::Done(candidates) = &state.dup_state {
                let blocking: Vec<_> = candidates
                    .iter()
                    .filter(|c| {
                        c.confidence.blocks_save() && !state.override_dup_ids.contains(&c.person_id)
                    })
                    .collect();
                if !blocking.is_empty() {
                    let names: Vec<_> = blocking.iter().map(|c| c.full_name.as_str()).collect();
                    let msg = t.likely_dup_warning.replace("{}", &names.join(", "));
                    if let Some(s) = &mut self.explorer.person_form {
                        s.save_state = FormSaveState::Error(msg);
                    }
                    cx.notify();
                    return;
                }
            }
        }

        let draft = self.build_draft_from_form(cx);
        let context = self
            .explorer
            .person_form
            .as_ref()
            .map(|s| s.context.clone())
            .unwrap_or(FormContext::Standalone);

        // Require a family connection when the tree already has people.
        if context == FormContext::Standalone && !self.explorer.person_lookup.is_empty() {
            let msg = "You must connect this person to someone in the tree (father, mother, spouse, or child). \
                       Only the first person can be added without a connection."
                .to_string();
            if let Some(s) = &mut self.explorer.person_form {
                s.save_state = FormSaveState::Error(msg);
            }
            cx.notify();
            return;
        }

        let override_ids = self
            .explorer
            .person_form
            .as_ref()
            .map(|s| s.override_dup_ids.clone())
            .unwrap_or_default();
        let db_path = self.db_path.clone();

        if let Some(state) = &mut self.explorer.person_form {
            state.save_state = FormSaveState::Saving;
        }
        cx.notify();

        let result = (|| -> anyhow::Result<String> {
            let conn = db::open_connection(&db_path)?;
            let request = CreatePersonRequest {
                draft,
                context: context.into_domain(),
                override_duplicate_ids: override_ids,
            };
            let resp = create_person_in_tree(&conn, request)?;
            Ok(resp.person_id)
        })();

        match result {
            Ok(person_id) => {
                if let Some(state) = &mut self.explorer.person_form {
                    state.save_state = FormSaveState::Success {
                        person_id: person_id.clone(),
                    };
                }
                self.mark_project_dirty();
                self.set_info(format!("Person created: {person_id}"));
                self.load_map_people(cx);
                self.load_people_lookup_async(true, cx);
            }
            Err(err) => {
                if let Some(state) = &mut self.explorer.person_form {
                    state.save_state = FormSaveState::Error(format!("{err:#}"));
                }
            }
        }
        cx.notify();
    }
}

// ---------------------------------------------------------------------------
// Pure helpers used by rendering and logic
// ---------------------------------------------------------------------------

pub(crate) fn parse_year_from_text(text: &str) -> Option<NormalizedDate> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    for token in text.split(|c: char| !c.is_ascii_digit()) {
        if token.len() == 4 {
            if let Ok(year) = token.parse::<i32>() {
                if (1000..=2100).contains(&year) {
                    return Some(NormalizedDate {
                        year,
                        month: None,
                        day: None,
                    });
                }
            }
        }
    }
    None
}

/// Renders a small format hint row below a date input.
/// Shows validation state color + example format.
pub(crate) fn date_hint_row(validity: DateValidity) -> impl IntoElement {
    let (color, text) = match validity {
        DateValidity::Empty => (
            rgb(0x3E4451u32),
            "Ej: 15 MAR 1935 · MAR 1935 · 1935 · ABT 1920",
        ),
        DateValidity::Valid => (rgb(0x98C379u32), "✓ Valid date"),
        DateValidity::Partial => (rgb(0xE5C07Bu32), "⚠ Incomplete - add month or year"),
        DateValidity::Invalid => (rgb(0xE06C75u32), "✗ Invalid format - Example: 15 MAR 1935"),
    };
    div().text_xs().text_color(color).child(text)
}
