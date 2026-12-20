//! Guard: library code must never open network connections itself — only through Arti.

#[test]
fn library_source_has_no_direct_socket_apis() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let forbidden = ["TcpStream", "UdpSocket", "std::net", "tokio::net", "ToSocketAddrs", "lookup_host", "reqwest", "hyper"];
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let code: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for f in forbidden {
            assert!(!code.contains(f), "{} uses {f}: all traffic must go through Tor", path.display());
        }
    }
}
