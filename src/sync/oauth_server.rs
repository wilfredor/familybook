use anyhow::{Context, Result, anyhow};
use std::net::{TcpListener, SocketAddr};
use std::sync::mpsc;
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
    eprintln!("DEBUG: start_callback_server called with listen_addr={}", listen_addr);
    let (tx, rx) = mpsc::channel();
    
    // Parse address
    let addr = if listen_addr == "localhost:53682" || listen_addr.starts_with("localhost:") {
        listen_addr.replace("localhost", "127.0.0.1")
    } else {
        listen_addr.to_string()
    };
    
    eprintln!("DEBUG: Resolved address: {}", addr);
    
    let socket_addr: SocketAddr = addr.parse()
        .context(format!("failed to parse listen address: {}", addr))?;
    
    eprintln!("DEBUG: Parsed socket address: {}", socket_addr);
    
    // Bind listener (synchronously, blocking mode)
    // Important: DO NOT set non-blocking here. tokio::net::TcpListener::from_std()
    // expects a blocking listener and will manage non-blocking internally.
    eprintln!("DEBUG: Attempting to bind to {}", socket_addr);
    let listener = TcpListener::bind(socket_addr)
        .context(format!("failed to bind callback server on {}", addr))?;
    
    eprintln!("DEBUG: Successfully bound listener to {}", socket_addr);
    eprintln!("DEBUG: Listener local address: {:?}", listener.local_addr());
    
    log::info!("OAuth callback server listening on {} (resolved from {})", addr, listen_addr);
    eprintln!("DEBUG: OAuth callback server listening on {} (resolved from {})", addr, listen_addr);
    
    // Spawn async task to handle incoming connections within the provided runtime
    eprintln!("DEBUG: Spawning callback loop in runtime");
    runtime.spawn(async move {
        eprintln!("DEBUG: Inside runtime.spawn() closure");
        if let Err(e) = handle_callback_loop(listener, tx).await {
            log::error!("OAuth callback server error: {}", e);
            eprintln!("DEBUG: OAuth callback server error: {}", e);
        }
    });
    eprintln!("DEBUG: runtime.spawn() completed, returning receiver");
    
    // CRITICAL: Give the runtime time to actually start the spawned task
    // on one of its worker threads. Without this, the browser may connect
    // before the listener is actually listening.
    std::thread::sleep(std::time::Duration::from_millis(100));
    eprintln!("DEBUG: Finished sleep, callback server should be ready");
    
    Ok(rx)
}

async fn handle_callback_loop(listener: TcpListener, tx: mpsc::Sender<OAuthCallbackResult>) -> Result<()> {
    eprintln!("DEBUG: Converting std::net::TcpListener to tokio::net::TcpListener...");
    let listener = tokio::net::TcpListener::from_std(listener)
        .context("failed to convert to tokio listener")?;
    
    eprintln!("DEBUG: Successfully converted to tokio listener, entering accept loop");
    log::debug!("Entering OAuth callback loop");
    loop {
        eprintln!("DEBUG: Waiting for connection...");
        match listener.accept().await {
            Ok((mut stream, addr)) => {
                eprintln!("DEBUG: OAuth callback: accepted connection from {}", addr);
                log::debug!("OAuth callback: accepted connection from {}", addr);
                let tx_clone = tx.clone();
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(&mut stream, &tx_clone).await {
                        eprintln!("DEBUG: Error handling callback connection: {}", e);
                        log::warn!("Error handling callback connection: {}", e);
                    }
                });
            }
            Err(e) => {
                eprintln!("DEBUG: Error accepting connection: {}", e);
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
    eprintln!("DEBUG: handle_connection started");
    let mut buffer = [0; 4096];
    let n = stream.read(&mut buffer).await
        .context("failed to read from stream")?;
    
    eprintln!("DEBUG: Read {} bytes from stream", n);
    
    if n == 0 {
        eprintln!("DEBUG: OAuth: received empty read");
        log::debug!("OAuth: received empty read");
        return Ok(());
    }
    
    let request = String::from_utf8_lossy(&buffer[..n]);
    eprintln!("DEBUG: OAuth: received request:\n{}", request);
    log::debug!("OAuth: received request:\n{}", request);
    
    // Parse HTTP request line
    let request_line = request.lines().next().unwrap_or("");
    
    // Extract path from request line (e.g., "GET /callback?code=...&state=... HTTP/1.1")
    let path = request_line
        .split(' ')
        .nth(1)
        .unwrap_or("/");
    
    eprintln!("DEBUG: OAuth: path = {}", path);
    log::debug!("OAuth: path = {}", path);
    
    // Parse query string
    if !path.starts_with("/callback") {
        eprintln!("DEBUG: OAuth: path doesn't start with /callback, sending 404");
        log::debug!("OAuth: path doesn't start with /callback, sending 404");
        if let Err(e) = send_error_response(stream, "404 Not Found").await {
            eprintln!("DEBUG: Failed to send 404 response: {}", e);
        }
        return Ok(());
    }
    
    // Extract query string
    let query_string = if let Some(q) = path.split('?').nth(1) {
        q
    } else {
        eprintln!("DEBUG: OAuth: no query string found, sending 400");
        log::debug!("OAuth: no query string found, sending 400");
        if let Err(e) = send_error_response(stream, "400 Bad Request").await {
            eprintln!("DEBUG: Failed to send 400 response: {}", e);
        }
        return Ok(());
    };
    
    eprintln!("DEBUG: OAuth: query_string = {}", query_string);
    log::debug!("OAuth: query_string = {}", query_string);
    
    // Parse code and state from query string
    let code = parse_query_param(query_string, "code");
    let state = parse_query_param(query_string, "state");
    
    eprintln!("DEBUG: OAuth: code={:?}, state={:?}", code.is_some(), state.is_some());
    log::debug!("OAuth: code={:?}, state={:?}", code.is_some(), state.is_some());
    
    match (code, state) {
        (Some(code), Some(state)) => {
            eprintln!("DEBUG: OAuth: successful callback received, code and state present");
            log::info!("OAuth: successful callback received, code and state present");
            // Send success response
            eprintln!("DEBUG: Sending success response to browser");
            match send_success_response(stream).await {
                Ok(_) => {
                    eprintln!("DEBUG: Success response sent successfully");
                    log::info!("OAuth: successfully sent response to browser");
                }
                Err(e) => {
                    eprintln!("DEBUG: FAILED to send success response: {}", e);
                    log::error!("OAuth: failed to send success response: {}", e);
                    return Err(e);
                }
            }
            
            // Send result through channel
            let result = OAuthCallbackResult { code, state };
            match tx.send(result) {
                Ok(_) => {
                    eprintln!("DEBUG: OAuth: successfully sent callback through channel");
                    log::info!("OAuth: successfully sent callback through channel");
                }
                Err(e) => {
                    eprintln!("DEBUG: OAuth: failed to send callback through channel: {}", e);
                    log::error!("OAuth: failed to send callback through channel: {}", e);
                }
            }
            
            Ok(())
        }
        _ => {
            eprintln!("DEBUG: OAuth: missing code or state, sending 400");
            log::debug!("OAuth: missing code or state, sending 400");
            if let Err(e) = send_error_response(stream, "400 Bad Request: missing code or state").await {
                eprintln!("DEBUG: Failed to send 400 response: {}", e);
            }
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
    let body = "<html>\
        <head><title>Authorization Successful</title></head>\
        <body>\
        <h1>Authorization Successful</h1>\
        <p>You can close this window and return to FamilyBook.</p>\
        </body>\
        </html>";
    
    let response = format!(
        "HTTP/1.1 200 OK\r\n\
        Content-Type: text/html; charset=utf-8\r\n\
        Content-Length: {}\r\n\
        Connection: close\r\n\
        \r\n\
        {}",
        body.len(),
        body
    );
    
    eprintln!("DEBUG: Sending response ({} bytes):\n{}", response.len(), response);
    stream.write_all(response.as_bytes()).await
        .context("failed to write success response")?;
    stream.flush().await
        .context("failed to flush success response")?;
    eprintln!("DEBUG: Response flushed successfully");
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
    
    eprintln!("DEBUG: Sending error response:\n{}", response);
    stream.write_all(response.as_bytes()).await
        .context("failed to write error response")?;
    stream.flush().await
        .context("failed to flush error response")?;
    eprintln!("DEBUG: Error response flushed");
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
