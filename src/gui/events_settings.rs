use anyhow::Context as _;

use super::*;

impl GpuiRoot {
    /// Persist events settings (wiki domain + chosen wiki_lang) to DB metadata.
    pub(crate) fn save_events_settings(&mut self, cx: &mut Context<Self>) -> Result<()> {
        let domain = self
            .settings_events_domain_input
            .read(cx)
            .content()
            .trim()
            .to_string();
        let domain = if domain.is_empty() {
            "wikipedia.org".to_string()
        } else {
            domain
        };
        let wiki_lang = self.historical.wiki_lang.clone();

        let conn = db::open_connection(&self.db_path)
            .with_context(|| format!("open db {}", self.db_path.display()))?;
        familybook::db::metadata::set(&conn, "events_wiki_domain", &domain)
            .context("upsert metadata.events_wiki_domain")?;
        familybook::db::metadata::set(&conn, "events_wiki_lang", &wiki_lang)
            .context("upsert metadata.events_wiki_lang")?;

        self.events_wiki_domain = domain;
        self.set_info(i18n::t(self.lang).events_save_btn);
        Ok(())
    }
}
