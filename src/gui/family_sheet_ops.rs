use super::*;

impl GpuiRoot {
    /// Asynchronously generate a family group sheet HTML for `person_id`
    /// and prompt the user to save it.
    pub(crate) fn export_family_group_sheet_async(
        &mut self,
        person_id: String,
        cx: &mut gpui::Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    // Pick save path
                    let path = rfd::AsyncFileDialog::new()
                        .set_file_name(format!("family-group-{}.html", &person_id))
                        .add_filter("HTML", &["html"])
                        .save_file()
                        .await
                        .map(|h| h.path().to_owned());

                    let Some(path) = path else { return };

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            build_family_group_sheet(&conn, &person_id)
                        })
                        .await;

                    let _ = this.update(&mut cx, |this, cx| match result {
                        Ok(html) => {
                            if let Err(e) = std::fs::write(&path, html) {
                                this.set_error(format!("save family sheet: {e:#}"));
                            } else {
                                this.set_info(format!("Family sheet saved to {}", path.display()));
                                // Open in default browser
                                if let Err(e) = open::that_detached(&path) {
                                    log::warn!("failed to open family sheet in OS: {e:#}");
                                }
                            }
                            cx.notify();
                        }
                        Err(e) => {
                            this.set_error(format!("build family sheet: {e:#}"));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();
    }
}

// ── HTML builder ──────────────────────────────────────────────────────────────

fn build_family_group_sheet(
    conn: &rusqlite::Connection,
    person_id: &str,
) -> anyhow::Result<String> {
    use familybook::db::person_detail::get_person_detail;
    use familybook::db::tree::{get_person_direct_children, get_person_direct_spouses};

    let detail = get_person_detail(conn, person_id)?
        .ok_or_else(|| anyhow::anyhow!("person not found: {person_id}"))?;
    let spouses = get_person_direct_spouses(conn, person_id).unwrap_or_default();
    let children = get_person_direct_children(conn, person_id).unwrap_or_default();

    let name = detail
        .person
        .name
        .clone()
        .unwrap_or_else(|| person_id.to_string());
    let gender = detail.person.gender.as_deref().unwrap_or("");
    let birth_date = detail.person.birth_date.clone().unwrap_or_default();
    let birth_place = detail.person.birth_place.clone().unwrap_or_default();
    let death_date = detail.person.death_date.clone().unwrap_or_default();
    let death_place = detail.person.death_place.clone().unwrap_or_default();

    // Build parents from grouped_relationships
    let father = detail
        .grouped_relationships
        .get("father")
        .and_then(|v| v.first())
        .and_then(|r| r.related_person.as_ref())
        .and_then(|p| p.name.clone())
        .unwrap_or_default();
    let mother = detail
        .grouped_relationships
        .get("mother")
        .and_then(|v| v.first())
        .and_then(|r| r.related_person.as_ref())
        .and_then(|p| p.name.clone())
        .unwrap_or_default();

    let gender_label = match gender {
        "M" => "Male",
        "F" => "Female",
        _ => "",
    };

    let mut html = String::new();
    html.push_str(&format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<title>Family Group Sheet — {name}</title>
<style>
  body {{ font-family: Georgia, serif; max-width: 900px; margin: 40px auto; color: #222; }}
  h1 {{ font-size: 22px; border-bottom: 2px solid #333; padding-bottom: 8px; margin-bottom: 20px; }}
  h2 {{ font-size: 15px; text-transform: uppercase; letter-spacing: 0.08em; color: #555;
        border-bottom: 1px solid #ccc; padding-bottom: 4px; margin-top: 28px; margin-bottom: 10px; }}
  table {{ width: 100%; border-collapse: collapse; font-size: 13px; }}
  th {{ background: #f0f0f0; text-align: left; padding: 5px 8px; font-weight: bold; border: 1px solid #ccc; width: 160px; }}
  td {{ padding: 5px 8px; border: 1px solid #ccc; }}
  .child-row td {{ padding: 4px 8px; }}
  .child-no {{ width: 30px; text-align: center; color: #888; }}
  .empty {{ color: #aaa; font-style: italic; }}
  .print-date {{ font-size: 11px; color: #999; margin-top: 40px; border-top: 1px solid #eee; padding-top: 8px; }}
</style>
</head>
<body>
<h1>Family Group Sheet</h1>
"#
    ));

    // ── Primary person ────────────────────────────────────────────────────────
    let section_title = if gender == "F" {
        "Wife / Mother"
    } else {
        "Husband / Father"
    };
    html.push_str(&format!("<h2>{section_title}</h2>\n"));
    html.push_str("<table>\n");
    html.push_str(&tr("Full Name", &name));
    html.push_str(&tr("Gender", gender_label));
    html.push_str(&tr("Birth Date", &birth_date));
    html.push_str(&tr("Birth Place", &birth_place));
    html.push_str(&tr("Death Date", &death_date));
    html.push_str(&tr("Death Place", &death_place));
    html.push_str(&tr("Father", &father));
    html.push_str(&tr("Mother", &mother));
    html.push_str("</table>\n");

    // ── Spouses ───────────────────────────────────────────────────────────────
    if !spouses.is_empty() {
        for (i, spouse) in spouses.iter().enumerate() {
            let sp_name = spouse
                .name
                .clone()
                .unwrap_or_else(|| spouse.person_id.clone());
            let sp_birth = spouse.birth_date.clone().unwrap_or_default();
            let sp_death = spouse.death_date.clone().unwrap_or_default();
            let sp_label = if spouses.len() > 1 {
                if gender == "F" {
                    format!("Husband / Father #{}", i + 1)
                } else {
                    format!("Wife / Mother #{}", i + 1)
                }
            } else if gender == "F" {
                "Husband / Father".to_string()
            } else {
                "Wife / Mother".to_string()
            };
            html.push_str(&format!("<h2>{sp_label}</h2>\n"));
            html.push_str("<table>\n");
            html.push_str(&tr("Full Name", &sp_name));
            html.push_str(&tr("Birth Date", &sp_birth));
            html.push_str(&tr("Death Date", &sp_death));
            html.push_str("</table>\n");
        }
    }

    // ── Children ─────────────────────────────────────────────────────────────
    html.push_str("<h2>Children</h2>\n");
    if children.is_empty() {
        html.push_str("<p class=\"empty\">No children recorded.</p>\n");
    } else {
        html.push_str(
            "<table>\n\
             <tr><th class=\"child-no\">#</th><th>Name</th>\
             <th>Birth Date</th><th>Death Date</th></tr>\n",
        );
        for (i, child) in children.iter().enumerate() {
            let cn = child
                .name
                .clone()
                .unwrap_or_else(|| child.person_id.clone());
            let cb = child.birth_date.clone().unwrap_or_default();
            let cd = child.death_date.clone().unwrap_or_default();
            html.push_str(&format!(
                "<tr class=\"child-row\"><td class=\"child-no\">{}</td>\
                 <td>{}</td><td>{}</td><td>{}</td></tr>\n",
                i + 1,
                escape_html(&cn),
                escape_html(&cb),
                escape_html(&cd),
            ));
        }
        html.push_str("</table>\n");
    }

    // ── Footer ────────────────────────────────────────────────────────────────
    let now = today_date_string();
    html.push_str(&format!(
        "<p class=\"print-date\">Printed: {now} · FamilyBook</p>\n"
    ));
    html.push_str("</body>\n</html>\n");

    Ok(html)
}

fn tr(label: &str, value: &str) -> String {
    let val = if value.is_empty() {
        "<span class=\"empty\">—</span>".to_string()
    } else {
        escape_html(value)
    };
    format!("<tr><th>{}</th><td>{}</td></tr>\n", escape_html(label), val)
}

fn today_date_string() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Simple Gregorian calendar conversion
    let days = secs / 86400;
    let (mut y, mut doy) = (1970i32, days as i32);
    loop {
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let ydays = if leap { 366 } else { 365 };
        if doy < ydays {
            break;
        }
        doy -= ydays;
        y += 1;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let mdays = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut m = 0usize;
    let mut d = doy + 1;
    for md in &mdays {
        if d <= *md {
            break;
        }
        d -= md;
        m += 1;
    }
    format!("{y}-{:02}-{:02}", m + 1, d)
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
