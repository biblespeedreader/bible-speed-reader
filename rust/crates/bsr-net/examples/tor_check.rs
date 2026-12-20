//! Live check: bootstrap the embedded Tor client and ask check.torproject.org whether the request
//! arrived through Tor.   cargo run -p bsr-net --example tor_check -- <state-dir> <cache-dir>

use std::path::PathBuf;
use std::time::{Duration, Instant};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let state = PathBuf::from(args.next().unwrap_or_else(|| "target/tor-state".into()));
    let cache = PathBuf::from(args.next().unwrap_or_else(|| "target/tor-cache".into()));
    let t0 = Instant::now();
    let tor = bsr_net::Tor::bootstrap(bsr_net::TorDirs { state: &state, cache: &cache }).await?;
    println!("bootstrapped in {:.1}s", t0.elapsed().as_secs_f32());
    for i in 0..2 {
        let t = Instant::now();
        let r = tor.get("https://check.torproject.org/api/ip", 64 * 1024, Duration::from_secs(60)).await?;
        println!("request {i}: HTTP {} in {:.1}s: {}", r.status, t.elapsed().as_secs_f32(), String::from_utf8_lossy(&r.body));
    }
    match tor.get("http://example.org/", 1024, Duration::from_secs(5)).await {
        Err(e) => println!("plain http refused as expected: {e}"),
        Ok(_) => return Err("plain http was allowed".into()),
    }
    Ok(())
}
