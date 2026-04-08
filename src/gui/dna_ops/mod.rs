use super::*;
use rusqlite::{OptionalExtension, params};

mod kit_import;
mod analysis_ops;
mod export_ops;

/// First year in which commercial consumer DNA genealogy tests were available.
/// Family Tree DNA launched in 2000, the first such service.
/// Anyone who died before this year could not have taken a DNA test.
const DNA_ERA_START: i32 = 2000;

/// Extract the 4-digit year from a date string like "1985-03-15" or "1985".
fn parse_death_year(date: &str) -> Option<i32> {
    date.get(..4)?.parse::<i32>().ok()
}

impl GpuiRoot {
    pub(crate) fn selected_person_for_dna_import(&self) -> Result<String> {
        let detail = self
            .explorer
            .person_detail
            .as_ref()
            .ok_or_else(|| anyhow!("Select a person in People first"))?;

        if let Some(death_date) = &detail.person.death_date {
            if let Some(year) = parse_death_year(death_date) {
                if year < DNA_ERA_START {
                    return Err(anyhow!(
                        "{} falleció en {year}, antes de que existieran los tests de ADN genealógico ({})",
                        detail.person.name.as_deref().unwrap_or("Esta persona"),
                        DNA_ERA_START
                    ));
                }
            }
        }

        Ok(detail.person.person_id.clone())
    }

    pub(crate) fn refresh_dna_after_import(&mut self, person_id: String, cx: &mut Context<Self>) {
        self.dna.loaded = false;
        self.load_dna_for_person(person_id, cx);
    }

    pub(crate) fn load_dna_for_person(&mut self, person_id: String, cx: &mut Context<Self>) {
        if self.dna.person_id.as_deref() == Some(&person_id)
            && (self.dna.loaded || self.dna.loading)
        {
            return;
        }
        self.dna.loading = true;
        self.dna.loaded = false;
        self.dna.person_id = Some(person_id.clone());
        self.dna.person_gender = None;
        self.dna.summary = None;
        self.dna.ethnicity = None;
        self.dna.matches = None;
        self.dna.painter = None;
        self.dna.haplogroups = None;
        // Clear stale haplogroup scores from the previous person.
        self.dna.haplo_ui.y_scores = Vec::new();
        self.dna.haplo_ui.mt_scores = Vec::new();
        self.dna.haplo_ui.compute_result = None;
        cx.notify();

        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let pid = person_id.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move { Self::load_dna_snapshot(&db_path, &pid) })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.dna.loading = false;
                        match result {
                            Ok((
                                person_gender,
                                summary,
                                ethnicity,
                                matches,
                                painter,
                                haplogroups,
                                traits,
                                y_scores,
                                mt_scores,
                                haplo_stats,
                            )) => {
                                this.dna.person_gender = person_gender;
                                this.dna.summary = Some(summary);
                                this.dna.ethnicity = Some(ethnicity);
                                this.dna.matches = Some(matches);
                                this.dna.painter = Some(painter);
                                this.dna.haplogroups = Some(haplogroups);
                                this.dna.traits = Some(traits);
                                this.dna.haplo_ui.y_scores = y_scores;
                                this.dna.haplo_ui.mt_scores = mt_scores;
                                this.dna.haplo_ui.y_db_count = haplo_stats.y_count;
                                this.dna.haplo_ui.mt_db_count = haplo_stats.mt_count;
                                this.dna.loaded = true;
                            }
                            Err(err) => {
                                this.dna.loaded = false;
                                this.set_error(format!("load DNA {person_id}: {err:#}"));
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

    pub(crate) fn load_dna_snapshot(
        db_path: &Path,
        person_id: &str,
    ) -> Result<(
        Option<String>,
        familybook::db::dna::DnaSummary,
        familybook::db::dna::DnaEthnicityResponse,
        familybook::db::dna::DnaMatchesResponse,
        familybook::db::dna::DnaPainterResponse,
        familybook::db::dna::DnaHaplogroupsResponse,
        familybook::db::dna::DnaTraitsResponse,
        // Haplogroup engine extras
        Vec<familybook::dna::HapScore>, // cached Y scores
        Vec<familybook::dna::HapScore>, // cached MT scores
        familybook::db::haplogroup_db::HaplogroupDbStats,
    )> {
        let conn = db::open_connection(db_path)
            .with_context(|| format!("open db {}", db_path.display()))?;
        let person_gender = conn
            .query_row(
                "SELECT gender FROM persons WHERE person_id = ?1 LIMIT 1",
                params![person_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .context("load dna person gender")?
            .flatten();
        let summary =
            familybook::db::dna::get_dna_summary(&conn, person_id).context("dna summary")?;
        let ethnicity =
            familybook::db::dna::get_dna_ethnicity(&conn, person_id).context("dna ethnicity")?;
        let matches =
            familybook::db::dna::get_dna_matches(&conn, person_id).context("dna matches")?;
        let painter =
            familybook::db::dna::get_dna_painter(&conn, person_id).context("dna painter")?;
        let haplogroups = familybook::db::dna::get_dna_haplogroups(&conn, person_id)
            .context("dna haplogroups")?;
        let traits = familybook::db::dna::get_dna_traits(&conn, person_id).context("dna traits")?;
        let y_scores = familybook::db::haplogroup_db::load_haplo_scores(&conn, person_id, "Y")
            .context("cached Y scores")?;
        let mt_scores = familybook::db::haplogroup_db::load_haplo_scores(&conn, person_id, "MT")
            .context("cached MT scores")?;
        let haplo_stats =
            familybook::db::haplogroup_db::get_haplo_db_stats(&conn).context("haplo db stats")?;
        Ok((
            person_gender,
            summary,
            ethnicity,
            matches,
            painter,
            haplogroups,
            traits,
            y_scores,
            mt_scores,
            haplo_stats,
        ))
    }
}
