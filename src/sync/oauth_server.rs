use anyhow::{Context, Result, anyhow};
use std::net::{TcpListener, SocketAddr};
use tokio::sync::mpsc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, Clone)]
pub struct OAuthCallbackResult {
    pub code: String,
    pub state: String,
}

/// Starts a local HTTP server listening for OAuth callbacks on the given address.
/// Returns a channel receiver that will be populated when a callback is received.
pub fn start_callback_server(
    listen_addr: &str,
    runtime: &tokio::runtime::Runtime,
) -> Result<mpsc::Receiver<OAuthCallbackResult>> {
    let (tx, rx) = mpsc::channel(1);
    
    // Parse address
    let socket_addr: SocketAddr = listen_addr.parse()
        .context("failed to parse listen address")?;
    
    // Bind listener (synchronously)
    let listener = TcpListener::bind(socket_addr)
        .context("failed to bind callback server")?;
    listener.set_nonblocking(true)
        .context("failed to set listener non-blocking")?;
    
    log::info!("OAuth callback server listening on {}", listen_addr);
    
    // Spawn async task to handle incoming connections within the provided runtime
    runtime.spawn(async move {
        if let Err(e) = handle_callback_loop(listener, tx).await {
            log::error!("OAuth callback server error: {}", e);
        }
    });
    
    Ok(rx)
}

async fn handle_callback_loop(listener: TcpListener, tx: mpsc::Sender<OAuthCallbackResult>) -> Result<()> {
    let listener = tokio::net::TcpListener::from_std(listener)
        .context("failed to convert to tokio listener")?;
    
    loop {
        match listener.accept().await {
            Ok((mut stream, _addr)) => {
                let tx_clone = tx.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(&mut stream, &tx_clone).await {
                        log::warn!("Error handling callback connection: {}", e);
                    }
                });
            }
            Err(e) => {
                log::error!("Error accepting connection: {}", e);
                return Err(anyhow!("Callback server error: {}", e));
            }
        }
    }
}

async fn handle_connection(
    stream: &mut tokio::net::TcpStream,
    tx: &mpsc::Sender<OAuthCallbackResult>,
) -> Result<()> {
    let mut buffer = [0; 4096];
    let n = stream.read(&mut buffer).await
        .context("failed to read from stream")?;
    
    if n == 0 {
        return Ok(());
    }
    
    let request = String::from_utf8_lossy(&buffer[..n]);
    
    // Parse HTTP request line
    let request_line = request.lines().next().unwrap_or("");
    
    // Extract path from request line (e.g., "GET /callback?code=...&state=... HTTP/1.1")
    let path = request_line
        .split(' ')
        .nth(1)
        .unwrap_or("/");
    
    // Parse query string
    if !path.starts_with("/callback") {
        send_error_response(stream, "404 Not Found").await.ok();
        return Ok(());
    }
    
    // Extract query string
    let query_string = if let Some(q) = path.split('?').nth(1) {
        q
    } else {
        send_error_response(stream, "400 Bad Request").await.ok();
        return Ok(());
    };
    
    // Parse code and state from query string
    let code = parse_query_param(query_string, "code");
    let state = parse_query_param(query_string, "state");
    
    match (code, state) {
        (Some(code), Some(state)) => {
            // Send success response
            send_success_response(stream).await.ok();
            
            // Send result through channel
            let result = OAuthCallbackResult { code, state };
            let _ = tx.send(result).await;
            
            Ok(())
        }
        _ => {
            send_error_response(stream, "400 Bad Request: missing code or state").await.ok();
            Ok(())
        }
    }
}

fn parse_query_param(query_string: &str, param_name: &str) -> Option<String> {
    for pair in query_string.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            if key == param_name {
                // Simple URL decode (handle %20, %3D, etc.)
                let decoded = percent_decode(value);
                return Some(decoded);
            }
        }
    }
    None
}

/// Simple percent-decoding for URL parameters
fn percent_decode(s: &str) -> String {
    let mut result = String::new();
    let mut chars = s.chars();
    
    while let Some(c) = chars.next() {
        if c == '%' {
            // Try to parse the next two hex characters
            let hex1 = chars.next();
            let hex2 = chars.next();
            
            if let (Some(h1), Some(h2)) = (hex1, hex2) {
                if let Ok(byte_str) = format!("{}{}", h1, h2).parse::<u8>() {
                    if let Ok(s) = String::from_utf8(vec![byte_str]) {
                        result.push_str(&s);
                        continue;
                    }
                }
            }
            // If parsing failed, keep the % and the characters
            result.push('%');
            if let Some(h) = hex1 { result.push(h); }
            if let Some(h) = hex2 { result.push(h); }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    
    result
}

async fn send_success_response(stream: &mut tokio::net::TcpStream) -> Result<()> {
    let response = "HTTP/1.1 200 OK\r\n\
        Content-Type: text/html; charset=utf-8\r\n\
        Content-Length: 200\r\n\
        Connection: close\r\n\
        \r\n\
        <html>\
        <head><title>Authorization Successful</title></head>\
        <body>\
        <h1>Authorization Successful</h1>\
        <p>You can close this window and return to FamilyBook.</p>\
        </body>\
        </html>";
    
    stream.write_all(response.as_bytes()).await
        .context("failed to write success response")?;
    Ok(())
}

async fn send_error_response(stream: &mut tokio::net::TcpStream, error: &str) -> Result<()> {
    let response = format!(
        "HTTP/1.1 {}\r\n\
        Content-Type: text/plain\r\n\
        Content-Length: {}\r\n\
        Connection: close\r\n\
        \r\n\
        {}",
        error,
        error.len(),
        error
    );
    
    stream.write_all(response.as_bytes()).await
        .context("failed to write error response")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_query_param() {
        let query = "code=abc123&state=xyz789&other=value";
        assert_eq!(parse_query_param(query, "code"), Some("abc123".to_string()));
        assert_eq!(parse_query_param(query, "state"), Some("xyz789".to_string()));
        assert_eq!(parse_query_param(query, "other"), Some("value".to_string()));
        assert_eq!(parse_query_param(query, "missing"), None);
    }
}
