//! A child that misbehaves in the way its argument names.

use hankomail_lib::extract::limit;
use std::io::{Read, Write};
use std::time::Duration;

fn say(text: &str) {
    let json = serde_json::json!({ "status": "read", "parts": [{ "page": null, "text": text }] });
    print!("{json}");
    std::io::stdout().flush().unwrap();
}

fn hang() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}

fn eat_memory() -> ! {
    let mut eaten: Vec<Vec<u8>> = Vec::new();
    loop {
        eaten.push(vec![1; 16 * 1024 * 1024]);
        std::hint::black_box(&eaten);
    }
}

fn refused<T>(result: std::io::Result<T>) -> &'static str {
    if result.is_err() { "refused" } else { "opened" }
}

fn main() {
    let how = std::env::args().nth(1).unwrap();
    match how.as_str() {
        "hang" => hang(),
        "abort" => std::process::abort(),
        "panic" => panic!("on purpose"),
        "exit" => std::process::exit(3),
        "answer-then-abort" => {
            say("good");
            std::process::abort();
        }
        "garbage" => print!("{{\"status\": \"read\", \"par\u{0}"),
        "endless" => loop {
            if std::io::stdout().write_all(&[b' '; 65_536]).is_err() {
                hang();
            }
        },
        "too-much-text" => say(&"a".repeat(3 * 1024 * 1024)),
        "close-and-hang" => {
            say("good");
            close_output();
            hang();
        }
        "eat-memory" => {
            limit::this_process(Duration::from_secs(20));
            eat_memory();
        }
        #[cfg(unix)]
        "eat-watched-memory" => {
            limit::watch_memory(200 << 20);
            eat_memory();
        }
        "try-memory" => {
            limit::this_process(Duration::from_secs(20));
            let refused = Vec::<u8>::new().try_reserve_exact(2 << 30).is_err();
            say(if refused { "refused" } else { "given" });
        }
        "open" => {
            limit::this_process(Duration::from_secs(20));
            let file = refused(std::fs::File::open(std::env::current_exe().unwrap()));
            let net = refused(std::net::UdpSocket::bind("127.0.0.1:0"));
            say(&format!("{file} {net}"));
        }
        "tell" => {
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            let all: Vec<String> = std::env::args().chain(std::env::vars().map(|(_, value)| value)).collect();
            say(&all.join("\n"));
        }
        _ => unreachable!(),
    }
}

#[cfg(unix)]
fn close_output() {
    unsafe { libc::close(1) };
}

#[cfg(not(unix))]
fn close_output() {}
