//! A stand-in for the Python of a Basalt build, used by the desktop's regression test for a pack whose checks run again (an older
//! verify rule). Not part of the product.
//!
//! It prints the two reports the executor accepts, and reads nothing:
//!
//! * `-u <converter>/convert.py --verify <pack> --gguf <part>`: the pack verifier's report (`convert::pack_report_accepted`);
//! * `-u <work>/steps/verify_split.py <pack> <part>...`: the split check's JSON (`convert::split_report_accepted`), with the number
//!   of parts it was given.
//!
//! Anything else exits 1, so a step the test did not expect fails instead of passing.

fn serve(args: &[String]) -> ! {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    let mut port: Option<u16> = None;
    let mut alias = "basalt-fixture".to_string();
    if let Some(at) = args.iter().position(|a| a == "--config") {
        if let Some(path) = args.get(at + 1) {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    port = v["server"]["port"].as_u64().and_then(|n| u16::try_from(n).ok());
                    if let Some(a) = v["models"][0]["alias"].as_str() {
                        alias = a.to_string();
                    }
                }
            }
        }
    }
    if let Some(at) = args.iter().position(|a| a == "--port") {
        if let Some(p) = args.get(at + 1).and_then(|s| s.parse().ok()) {
            port = Some(p);
        }
    }
    if let Some(at) = args.iter().position(|a| a == "--alias") {
        if let Some(a) = args.get(at + 1) {
            alias = a.clone();
        }
    }
    let port = port.unwrap_or(43191);
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("fake-python serve bind failed: {e}");
            std::process::exit(71);
        }
    };
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let request = String::from_utf8_lossy(&buf[..n]);
        let shutdown = request.starts_with("POST /shutdown ");
        let body = if request.starts_with("GET /health ") {
            "{\"status\":\"ok\"}".to_string()
        } else if request.starts_with("POST /v1/chat/completions ") {
            serde_json::json!({"choices":[{"message":{"role":"assistant","content":format!("answer from {alias}")}}],"model":alias}).to_string()
        } else if shutdown {
            "{}".to_string()
        } else {
            "{}".to_string()
        };
        let status = if request.starts_with("GET /health ") || request.starts_with("POST /v1/chat/completions ") || shutdown { "200 OK" } else { "404 Not Found" };
        let response = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let _ = stream.write_all(response.as_bytes());
        if shutdown {
            std::process::exit(0);
        }
    }
    std::process::exit(0);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "serve") {
        serve(&args);
    }
    if args.iter().any(|a| a == "--verify") {
        // the pack verifier's report: every source tensor is located and none differs (10 of 10), so nothing is missing
        println!("source: 10 tensors, 1.0 GiB; located 10 (float tensors are in the dense pool)");
        println!("tensors: 10 checked, 0 differ, 0 copied from --sections-from");
        println!("verify: OK");
        return;
    }
    if let Some(at) = args.iter().position(|a| a.ends_with("verify_split.py")) {
        // `<script> <pack> <part>...`: the number of parts the check was given
        let parts = args.len().saturating_sub(at + 2);
        println!(
            "{}",
            serde_json::json!({
                "problem_count": 0,
                "parts": parts,
                "checked_count": 0,
                "checked": [],
                "nowhere": { "derived": [], "verifier_listed": [], "verifier_count": 0 },
                "reconciled": true,
            })
        );
        return;
    }
    eprintln!("fake-python: not a conversion step this stand-in knows");
    std::process::exit(1);
}
