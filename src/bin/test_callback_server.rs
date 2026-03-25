use anyhow::Result;
use familybook::sync::oauth_server;
use std::time::Duration;
use tokio::runtime::Runtime;

fn main() -> Result<()> {
    let rt = Runtime::new()?;
    // Attempt to start the callback server on 127.0.0.1:53682
    let rx = oauth_server::start_callback_server("127.0.0.1:53682", &rt)?;
    println!("TEST: start_callback_server returned Ok; waiting briefly for server to run...");
    std::thread::sleep(Duration::from_secs(2));
    match rx.try_recv() {
        Ok(cb) => println!(
            "TEST: Received callback: code={} state={}",
            cb.code, cb.state
        ),
        Err(std::sync::mpsc::TryRecvError::Empty) => {
            println!("TEST: No callback received (expected)")
        }
        Err(e) => println!("TEST: Receiver error: {:?}", e),
    }
    Ok(())
}
