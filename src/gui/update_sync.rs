use gpui::Context;

use super::messages::{
    AppMessage, SyncMsg,
};
use super::GpuiRoot;

impl GpuiRoot {
    pub(crate) fn handle_sync_msg(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── Sync / FamilySearch ──────────────────────────────────────────────
            AppMessage::Sync(SyncMsg::StartSync) | AppMessage::StartSync => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::Sync, cx) {
                    self.set_error(format!("start sync: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Sync(SyncMsg::CancelSync) | AppMessage::CancelSync => {
                self.request_stop_sync_worker();
            }
            AppMessage::Sync(SyncMsg::StartTreeImport) | AppMessage::StartTreeImport => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::ImportTree, cx) {
                    self.set_error(format!("start tree import: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Sync(SyncMsg::StartStubSync) | AppMessage::StartStubSync => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::StubSync, cx) {
                    self.set_error(format!("start stub sync: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Sync(SyncMsg::SyncSinglePerson(pid))
            | AppMessage::SyncSinglePerson(pid) => {
                self.sync_single_person(pid, cx);
            }
            AppMessage::Sync(SyncMsg::ReloadSyncView) | AppMessage::ReloadSyncView => {
                self.sync.loaded = false;
                self.load_sync_if_needed(cx);
            }

            // ─── FamilySearch auth / settings ─────────────────────────────────────
            AppMessage::Sync(SyncMsg::FsStartAuth) | AppMessage::FsStartAuth => {
                if let Err(e) = self.start_fs_auth(cx) {
                    self.set_error(format!("start FS auth: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::FsCancelAuth => {
                self.cancel_fs_auth(cx);
            }
            AppMessage::FsSubmitCallback => {
                if let Err(e) = self.complete_fs_auth_from_callback(cx) {
                    self.set_error(format!("FS callback: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Sync(SyncMsg::FsLogout) | AppMessage::FsLogout => {
                if let Err(e) = self.disconnect_familysearch(cx) {
                    self.set_error(format!("FS logout: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::FsSaveConfig => {
                if let Err(e) = self.save_fs_settings(cx) {
                    self.set_error(format!("save FS config: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::SaveEventsSettings => {
                if let Err(e) = self.save_events_settings(cx) {
                    self.set_error(format!("save events config: {e:#}"));
                }
                cx.notify();
            }
            AppMessage::SetEventsWikiLangPersist(lang) => {
                self.historical.wiki_lang = lang;
                self.historical.loaded = false;
                self.explorer.hist_events_loaded = false;
                if let Err(e) = self.save_events_settings(cx) {
                    self.set_error(format!("save events lang: {e:#}"));
                }
                cx.notify();
            }
            AppMessage::SaveSettingsRootPerson => {
                self.apply_root_from_settings(cx);
            }

            // ─── Connections view ──────────────────────────────────────────────────
            AppMessage::FindConnection => {
                self.find_connection(cx);
            }
            AppMessage::SetConnectionHubMode(hub_mode) => {
                self.conn.hub_mode = hub_mode;
                cx.notify();
            }
            AppMessage::FindHubConnections => {
                self.find_hub_connections(cx);
            }
            AppMessage::AddHubPerson(pid) => {
                if !self.conn.hub_people.contains(&pid) {
                    self.conn.hub_people.push(pid);
                    cx.notify();
                }
            }
            AppMessage::RemoveHubPerson(pid) => {
                self.conn.hub_people.retain(|p| p != &pid);
                cx.notify();
            }

            _ => {}
        }
    }
}
