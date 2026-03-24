use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

pub const FAMILYSEARCH_AUTHORIZATION_URL: &str =
    "https://ident.familysearch.org/cis-web/oauth2/v3/authorization";
pub const FAMILYSEARCH_TOKEN_URL: &str = "https://ident.familysearch.org/cis-web/oauth2/v3/token";

#[derive(Debug, Clone)]
pub struct PkceChallenge {
    pub code_verifier: String,
    pub code_challenge: String,
    pub state: String,
}

impl Default for PkceChallenge {
    fn default() -> Self {
        Self::new()
    }
}

impl PkceChallenge {
    #[must_use]
    pub fn new() -> Self {
        let mut verifier_bytes = [0u8; 64];
        rand::rngs::OsRng.fill_bytes(&mut verifier_bytes);
        let code_verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);

        let mut hasher = Sha256::new();
        hasher.update(code_verifier.as_bytes());
        let digest = hasher.finalize();
        let code_challenge = URL_SAFE_NO_PAD.encode(digest);

        let mut state_bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut state_bytes);
        let state = URL_SAFE_NO_PAD.encode(state_bytes);

        Self {
            code_verifier,
            code_challenge,
            state,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OAuthCallback {
    pub code: String,
    pub state: String,
}

#[must_use]
pub fn start_local_callback_server(
    port: u16,
) -> (
    tokio::task::JoinHandle<Result<()>>,
    oneshot::Receiver<OAuthCallback>,
) {
    start_local_callback_server_with_path(port, "/auth/callback")
}

#[must_use]
pub fn start_local_callback_server_with_path(
    port: u16,
    callback_path: &str,
) -> (
    tokio::task::JoinHandle<Result<()>>,
    oneshot::Receiver<OAuthCallback>,
) {
    let callback_path = callback_path.trim().to_string();
    let (callback_tx, callback_rx) = oneshot::channel::<OAuthCallback>();

    let handle = tokio::spawn(async move {
        let listener = TcpListener::bind(("127.0.0.1", port))
            .await
            .with_context(|| format!("bind oauth callback server on port {port}"))?;

        loop {
            let accept_result =
                tokio::time::timeout(std::time::Duration::from_secs(300), listener.accept()).await;
            let (mut socket, _) = accept_result
                .context("oauth callback timeout (5 min)")?
                .context("accept oauth callback")?;

            let mut request_buf = Vec::<u8>::new();
            let mut chunk = [0u8; 1024];
            loop {
                let n = socket
                    .read(&mut chunk)
                    .await
                    .context("read oauth callback request")?;
                if n == 0 {
                    break;
                }
                request_buf.extend_from_slice(&chunk[..n]);
                if request_buf.windows(4).any(|w| w == b"\r\n\r\n") || request_buf.len() > 16 * 1024
                {
                    break;
                }
            }

            let request_text = String::from_utf8_lossy(&request_buf);
            let first_line = request_text.lines().next().unwrap_or_default();
            let mut first_parts = first_line.split_whitespace();

            let method = first_parts.next().unwrap_or_default();
            let target = first_parts.next().unwrap_or_default();

            if method != "GET" {
                let _ = write_http_response(
                    &mut socket,
                    "405 Method Not Allowed",
                    "Only GET is supported.",
                )
                .await;
                continue;
            }

            let (path, query) = split_target(target);
            if path != callback_path {
                let _ =
                    write_http_response(&mut socket, "404 Not Found", "Callback path not found.")
                        .await;
                continue;
            }

            let code = extract_query_param(query, "code").unwrap_or_default();
            let state = extract_query_param(query, "state").unwrap_or_default();

            if code.is_empty() || state.is_empty() {
                write_http_response(
                    &mut socket,
                    "400 Bad Request",
                    "Missing code/state query parameters.",
                )
                .await?;
                bail!("oauth callback missing code/state query params");
            }

            write_http_response(
                &mut socket,
                "200 OK",
                "Callback OAuth recibido. Vuelve a FamilyBook para completar y validar la autenticacion.",
            )
            .await?;

            callback_tx
                .send(OAuthCallback { code, state })
                .map_err(|_| anyhow::anyhow!("failed to deliver oauth callback over oneshot"))?;

            break;
        }

        Ok(())
    });

    (handle, callback_rx)
}

fn split_target(target: &str) -> (&str, &str) {
    if let Some((path, query)) = target.split_once('?') {
        (path, query)
    } else {
        (target, "")
    }
}

fn extract_query_param(query: &str, key: &str) -> Option<String> {
    let probe_url = reqwest::Url::parse(&format!("http://localhost/?{query}")).ok()?;
    for (k, v) in probe_url.query_pairs() {
        if k == key {
            return Some(v.into_owned());
        }
    }
    None
}

async fn write_http_response(
    socket: &mut tokio::net::TcpStream,
    status: &str,
    body: &str,
) -> Result<()> {
    let payload = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    socket
        .write_all(payload.as_bytes())
        .await
        .context("write oauth callback response")?;
    Ok(())
}
