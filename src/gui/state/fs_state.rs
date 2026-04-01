use std::path::PathBuf;
use std::sync::mpsc::Receiver as StdReceiver;

use gpui::{AppContext, Context, Entity};

use crate::gui::{FsAuthEvent, GpuiRoot, GpuiTextInput, PendingFsAuth, FS_CONFIG_FILENAME};

#[derive(Debug)]
pub(crate) struct FsState {
    pub(crate) fs_config_loaded: bool,
    pub(crate) fs_connected: bool,
    pub(crate) fs_username: Option<String>,
    pub(crate) fs_config_path: PathBuf,

    // Config input fields
    pub(crate) fs_input_client_id: Entity<GpuiTextInput>,
    pub(crate) fs_input_authorization_url: Entity<GpuiTextInput>,
    pub(crate) fs_input_token_url: Entity<GpuiTextInput>,
    pub(crate) fs_input_redirect_uri: Entity<GpuiTextInput>,
    pub(crate) fs_input_callback_url: Entity<GpuiTextInput>,
    pub(crate) settings_root_input: Entity<GpuiTextInput>,

    // Auth state
    pub(crate) fs_pending_auth: Option<PendingFsAuth>,
    pub(crate) fs_auth_in_progress: bool,
    pub(crate) fs_auth_rx: Option<StdReceiver<FsAuthEvent>>,
    pub(crate) fs_auth_poller_running: bool,
    pub(crate) fs_callback_rx:
        Option<StdReceiver<familybook::sync::oauth_server::OAuthCallbackResult>>,
    pub(crate) fs_auto_callback_received: bool,
    pub(crate) fs_pending_auth_started: Option<std::time::Instant>,
}

impl FsState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let fs_input_client_id = cx.new(|cx| GpuiTextInput::new(cx, "Client ID"));
        let fs_input_authorization_url =
            cx.new(|cx| GpuiTextInput::new(cx, "Authorization URL"));
        let fs_input_token_url = cx.new(|cx| GpuiTextInput::new(cx, "Token URL"));
        let fs_input_redirect_uri = cx.new(|cx| GpuiTextInput::new(cx, "Redirect URI"));
        let fs_input_callback_url =
            cx.new(|cx| GpuiTextInput::new(cx, "Paste the final URL or code=...&state=..."));
        let settings_root_input =
            cx.new(|cx| GpuiTextInput::new(cx, "Root Person ID (local, e.g. KW7S-BBQ)"));

        Self {
            fs_config_loaded: false,
            fs_connected: false,
            fs_username: None,
            fs_config_path: PathBuf::from(FS_CONFIG_FILENAME),
            fs_input_client_id,
            fs_input_authorization_url,
            fs_input_token_url,
            fs_input_redirect_uri,
            fs_input_callback_url,
            settings_root_input,
            fs_pending_auth: None,
            fs_auth_in_progress: false,
            fs_auth_rx: None,
            fs_auth_poller_running: false,
            fs_callback_rx: None,
            fs_auto_callback_received: false,
            fs_pending_auth_started: None,
        }
    }
}
