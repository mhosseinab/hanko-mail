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
        // One page, and a picture that says it is 60,000 pixels wide and high.
        "huge-picture" => {
            let side = 60_000u32.to_be_bytes();
            let picture = [&1u32.to_le_bytes()[..], b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", &side, &side].concat();
            std::io::stdout().write_all(&picture).unwrap();
        }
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
        #[cfg(target_os = "linux")]
        "protected-owner" => {
            use std::os::unix::fs::MetadataExt;
            let owner = || std::fs::metadata("/proc/self/status").unwrap().uid();
            let before = owner();
            // SAFETY: these prctl operations use integer arguments only in this test child.
            assert_eq!(unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) }, 0);
            assert_eq!(unsafe { libc::prctl(libc::PR_GET_DUMPABLE, 0, 0, 0, 0) }, 0);
            println!("{before} {}", owner());
        }
        "limited-hang" => {
            limit::this_process(Duration::from_secs(20));
            hang();
        }
        "try-memory" => {
            limit::this_process(Duration::from_secs(20));
            let refused = Vec::<u8>::new().try_reserve_exact(2 << 30).is_err();
            say(if refused { "refused" } else { "given" });
        }
        "open" => {
            let program = std::env::current_exe().unwrap();
            limit::this_process(Duration::from_secs(20));
            let file = refused(std::fs::File::open(program));
            let net = refused(std::net::UdpSocket::bind("127.0.0.1:0"));
            say(&format!("{file} {net}"));
        }
        // The file that it is given names a file and an address that the test itself can reach.
        "reach" => {
            let mut input = Vec::new();
            std::io::stdin().read_to_end(&mut input).unwrap();
            let header = u32::from_le_bytes(input[..4].try_into().unwrap()) as usize;
            let (path, address) = std::str::from_utf8(&input[4 + header..]).unwrap().split_once('\n').unwrap();
            let address = address.parse().unwrap();
            limit::this_process(Duration::from_secs(20));
            let file = refused(std::fs::File::open(path));
            let new = refused(std::fs::File::create(format!("{path}.new")));
            let net = refused(std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)));
            say(&format!("{file} {new} {net}"));
        }
        #[cfg(windows)]
        "start-program" => {
            let program = std::env::current_exe().unwrap();
            limit::this_process(Duration::from_secs(20));
            say(refused(std::process::Command::new(program).arg("exit").spawn()));
        }
        // With a descriptor to spare, so that only the kernel's lock is in the way.
        #[cfg(unix)]
        "break-out" => {
            let program = std::env::current_exe().unwrap();
            limit::this_process(Duration::from_secs(20));
            unsafe { libc::close(0) };
            let made = std::env::temp_dir().join(format!("hankomail-break-out-{}", std::process::id()));
            let file = refused(std::fs::File::open(program));
            let new = refused(std::fs::File::create(&made));
            let _ = std::fs::remove_file(&made);
            let net = refused(std::net::UdpSocket::bind("127.0.0.1:0"));
            unsafe { libc::execv(c"/bin/echo".as_ptr(), [c"echo".as_ptr(), std::ptr::null()].as_ptr()) };
            say(&format!("{file} {new} {net} still here"));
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
