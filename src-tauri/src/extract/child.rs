//! Reads a file in a process of its own, so that a parser that crashes, hangs or takes all memory
//! does not touch the app.
//!
//! The child gets, on its input: the length of the header (4 bytes, little endian), the header
//! (JSON with the name and the mime type), and the bytes of the file up to the end of the input. It
//! answers with a `FileText` as JSON on its output.

use super::{limit, read, FileText, Limits, Status};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The argument that makes the app one of these children.
pub const ARGUMENT: &str = "--read-attached-file";

const HEADER: u32 = 64 * 1024;
const STACK: usize = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Header {
    name: String,
    mime: String,
}

/// The whole work of the child. Gives the exit code of the process.
pub fn run() -> i32 {
    let limits = Limits::default();
    limit::this_process(limits.time);
    // The message of a panic may hold text of the file.
    std::panic::set_hook(Box::new(|_| {}));
    let work = std::thread::Builder::new().stack_size(STACK).spawn(move || answer(&limits));
    match work.map(|work| work.join()) {
        Ok(Ok(Ok(()))) => 0,
        _ => 1,
    }
}

fn answer(limits: &Limits) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length);
    if length > HEADER {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut header = vec![0; length as usize];
    input.read_exact(&mut header)?;
    let header: Header = serde_json::from_slice(&header)?;
    let mut bytes = Vec::new();
    // One byte more than allowed is enough to see that a file is too large.
    input.take(limits.file_bytes as u64 + 1).read_to_end(&mut bytes)?;
    let file = read(&header.name, &header.mime, &bytes);
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, &file)?;
    output.flush()
}

/// Starts `program`, which must call `run`, and gives it the file. A child that crashes, hangs or
/// gives a wrong answer makes the file broken; an error means that it could not be started. Of the
/// limits, the time, the file size and the text size are kept here; the child has the default ones.
pub fn read_in_child(
    program: &Path,
    args: &[&str],
    name: &str,
    mime: &str,
    bytes: &[u8],
    limits: &Limits,
) -> io::Result<FileText> {
    if bytes.len() > limits.file_bytes {
        return Ok(FileText::empty(Status::TooLarge));
    }
    let header = serde_json::to_vec(&Header { name: name.to_string(), mime: mime.to_string() })?;
    let deadline = Instant::now() + limits.time;
    let mut child = start(program, args)?;
    let mut input = child.stdin.take().expect("input is piped");
    let output = child.stdout.take().expect("output is piped");
    // In JSON a character may take two bytes, and each part has a few more around it.
    let most = limits.text_bytes * 2 + 1024 * 1024;
    let too_much = AtomicBool::new(false);

    let (ended_well, answer) = std::thread::scope(|scope| {
        scope.spawn(move || {
            // A child that ends early closes the pipe. Its exit code and answer tell the rest.
            let _ = input
                .write_all(&(header.len() as u32).to_le_bytes())
                .and_then(|()| input.write_all(&header))
                .and_then(|()| input.write_all(bytes));
        });
        let answer = scope.spawn(|| {
            let mut answer = Vec::new();
            let _ = output.take(most as u64 + 1).read_to_end(&mut answer);
            too_much.store(answer.len() > most, Ordering::Relaxed);
            answer
        });
        let ended_well = wait(&mut child, deadline, &too_much);
        (ended_well, answer.join().unwrap_or_default())
    });
    let file = serde_json::from_slice::<FileText>(&answer).ok().filter(|file| {
        let size: usize = file.parts.iter().map(|part| part.text.len()).sum();
        ended_well && size <= limits.text_bytes
    });
    Ok(file.unwrap_or(FileText::empty(Status::Broken)))
}

fn start(program: &Path, args: &[&str]) -> io::Result<Child> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    command.spawn()
}

/// Waits for the child and makes sure that it is gone. Whether it ended by itself, without an error.
fn wait(child: &mut Child, deadline: Instant, too_much: &AtomicBool) -> bool {
    while Instant::now() < deadline && !too_much.load(Ordering::Relaxed) {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Ok(Some(status)) => return status.success(),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}
