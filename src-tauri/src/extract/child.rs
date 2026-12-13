//! Reads a file in a process of its own, so that a parser that crashes, hangs or takes all memory
//! does not touch the app.
//!
//! The child gets, on its input: the length of the header (4 bytes, little endian), the header
//! (JSON with the name and the mime type), and the bytes of the file up to the end of the input. It
//! answers with a `FileText` as JSON on its output. When the header asks for a page of a PDF, the
//! answer is the number of pages (4 bytes, little endian; 0 when the file needs a password) and the
//! picture of the page as PNG, or nothing more when it cannot be drawn. When it asks for a clean web
//! page, the text of the `FileText` is HTML.

#[cfg(windows)]
use super::container::{start, Child};
use super::pdf::draw;
use super::{clean, limit, read, FileText, Limits, Status};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::Path;
#[cfg(not(windows))]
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
    /// The page to draw, and how wide. Without it the text of the file is read.
    draw: Option<(u32, u32)>,
    /// The file is a web page to show, not to read.
    clean: bool,
}

/// A page of a PDF as a picture.
#[derive(Debug, PartialEq, Eq)]
pub struct Drawn {
    /// How many pages the file has.
    pub pages: u32,
    /// Empty when this page cannot be drawn.
    pub png: Vec<u8>,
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
    let mut output = io::stdout().lock();
    if let Some((page, width)) = header.draw {
        let drawn = match draw::page(bytes, page, width) {
            Ok(drawn) => drawn,
            Err(Status::Locked) => Drawn { pages: 0, png: Vec::new() },
            Err(_) => return Err(io::ErrorKind::InvalidData.into()),
        };
        output.write_all(&drawn.pages.to_le_bytes())?;
        output.write_all(&drawn.png)?;
    } else if header.clean {
        serde_json::to_writer(&mut output, &clean(&bytes))?;
    } else {
        serde_json::to_writer(&mut output, &read(&header.name, &header.mime, &bytes))?;
    }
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
    let header = Header { name: name.to_string(), mime: mime.to_string(), draw: None, clean: false };
    text_from_child(program, args, &header, bytes, limits)
}

/// Like `read_in_child`, for a web page that is to be shown: its HTML, cleaned as that of a mail.
pub fn clean_in_child(program: &Path, args: &[&str], bytes: &[u8], limits: &Limits) -> io::Result<FileText> {
    let header = Header { name: String::new(), mime: String::new(), draw: None, clean: true };
    text_from_child(program, args, &header, bytes, limits)
}

fn text_from_child(program: &Path, args: &[&str], header: &Header, bytes: &[u8], limits: &Limits) -> io::Result<FileText> {
    if bytes.len() > limits.file_bytes {
        return Ok(FileText::empty(Status::TooLarge));
    }
    // In JSON a character may take two bytes, and each part has a few more around it.
    let most = limits.text_bytes * 2 + 1024 * 1024;
    let answer = ask(program, args, header, bytes, most, limits.time)?;
    let file = answer.and_then(|answer| serde_json::from_slice::<FileText>(&answer).ok()).filter(|file| {
        let size: usize = file.parts.iter().map(|part| part.text.len()).sum();
        size <= limits.text_bytes
    });
    Ok(file.unwrap_or(FileText::empty(Status::Broken)))
}

/// Like `read_in_child`, for the picture of one page of a PDF (counted from 1), about `width` pixels wide.
pub fn draw_in_child(
    program: &Path,
    args: &[&str],
    bytes: &[u8],
    page: u32,
    width: u32,
    limits: &Limits,
) -> io::Result<Result<Drawn, Status>> {
    if bytes.len() > limits.file_bytes {
        return Ok(Err(Status::TooLarge));
    }
    let header = Header { name: String::new(), mime: String::new(), draw: Some((page, width)), clean: false };
    let answer = ask(program, args, &header, bytes, draw::MOST_BYTES, limits.time)?.unwrap_or_default();
    Ok(match answer.split_first_chunk() {
        Some((&[0, 0, 0, 0], _)) => Err(Status::Locked),
        Some((pages, png)) if png.is_empty() || draw::is_picture(png) => {
            Ok(Drawn { pages: u32::from_le_bytes(*pages), png: png.to_vec() })
        }
        _ => Err(Status::Broken),
    })
}

/// Starts the child and gives it the header and the file. Its answer, or nothing when it crashed,
/// took longer than `time` or answered with more than `most` bytes.
fn ask(program: &Path, args: &[&str], header: &Header, bytes: &[u8], most: usize, time: Duration) -> io::Result<Option<Vec<u8>>> {
    let header = serde_json::to_vec(header)?;
    let deadline = Instant::now() + time;
    let mut child = start(program, args)?;
    let mut input = child.stdin.take().expect("input is piped");
    let output = child.stdout.take().expect("output is piped");
    let too_much = AtomicBool::new(false);

    Ok(std::thread::scope(|scope| {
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
        answer.join().ok().filter(|answer| ended_well && answer.len() <= most)
    }))
}

#[cfg(not(windows))]
fn start(program: &Path, args: &[&str]) -> io::Result<Child> {
    Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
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
