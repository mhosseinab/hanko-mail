//! The parent's side: whatever the child does, the caller gets an answer in time.

use super::common::*;
use hankomail_lib::extract::child::{read_in_child, ARGUMENT};
use hankomail_lib::extract::{FileText, Limits, Status};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The app itself, which is one of these children when it is told so.
pub const CHILD: &str = env!("CARGO_BIN_EXE_hankomail");

/// The program in `examples/bad_child.rs`. It is an example and not one of the programs of this
/// package, since the installers hold all of those.
pub fn bad_child() -> PathBuf {
    let path = Path::new(CHILD).parent().unwrap().join("examples").join(format!("bad_child{}", std::env::consts::EXE_SUFFIX));
    assert!(path.exists(), "build it first: cargo build --example bad_child");
    path
}

fn bad(how: &str, time: u64, bytes: &[u8]) -> (FileText, Duration) {
    let limits = Limits { time: Duration::from_millis(time), ..Limits::default() };
    let start = Instant::now();
    let file = read_in_child(&bad_child(), &[how], "a.txt", "text/plain", bytes, &limits).unwrap();
    (file, start.elapsed())
}

#[test]
fn the_child_reads_a_file_and_its_name_and_type() {
    let limits = Limits::default();
    let read = |name: &str, mime: &str, bytes: &[u8]| {
        read_in_child(Path::new(CHILD), &[ARGUMENT], name, mime, bytes, &limits).unwrap()
    };
    let file = read("a.pdf", "", &fixture("chromium.pdf"));
    assert_eq!((file.status, file.parts.len()), (Status::Read, 5));
    assert_eq!(read("Grüße.csv", "", b"a;b").parts[0].text, "| a | b |");
    assert_eq!(read("notes", "text/plain", b"hi").parts[0].text, "hi");
    assert_eq!(read("a.txt", "", b"").status, Status::Read);
    assert_eq!(read("a.pdf", "", &fixture("locked.pdf")).status, Status::Locked);
}

#[test]
fn a_file_past_the_size_limit_starts_no_child() {
    let bytes = vec![0; 25 * 1024 * 1024 + 1];
    let file = read_in_child(Path::new("/no/such/program"), &[], "a", "", &bytes, &Limits::default());
    assert_eq!(file.unwrap().status, Status::TooLarge);
}

#[test]
fn a_program_that_does_not_start_is_an_error_and_not_a_broken_file() {
    let file = read_in_child(Path::new("/no/such/program"), &[], "a", "", b"x", &Limits::default());
    assert!(file.is_err());
}

#[test]
fn a_child_that_hangs_is_killed() {
    let (file, took) = bad("hang", 300, b"x");
    assert_eq!(file, FileText { status: Status::Broken, parts: vec![] });
    assert!((300..2_000).contains(&took.as_millis()), "{took:?}");
}

#[test]
fn a_child_that_never_reads_does_not_block_the_parent() {
    // Far more than a pipe holds.
    let (file, took) = bad("hang", 300, &vec![b'a'; 20_000_000]);
    assert_eq!(file.status, Status::Broken);
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn a_child_that_crashes_is_a_broken_file() {
    for how in ["abort", "panic", "exit"] {
        assert_eq!(bad(how, 5_000, b"x").0.status, Status::Broken, "{how}");
    }
    // It wrote a good answer and then crashed: the answer is not trusted.
    assert_eq!(bad("answer-then-abort", 5_000, b"x").0.status, Status::Broken);
}

#[test]
fn garbage_and_endless_output_are_a_broken_file() {
    assert_eq!(bad("garbage", 5_000, b"x").0.status, Status::Broken);
    let (file, took) = bad("endless", 10_000, b"x");
    assert_eq!(file.status, Status::Broken);
    assert!(took < Duration::from_secs(8), "stopped by size, not by time: {took:?}");
    // A well-formed answer with more text than the limit allows.
    assert_eq!(bad("too-much-text", 5_000, b"x").0.status, Status::Broken);
}

#[test]
fn a_child_that_closes_its_output_and_stays_is_killed() {
    let (file, took) = bad("close-and-hang", 300, b"x");
    assert_eq!(file.status, Status::Broken);
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[cfg(unix)]
#[test]
fn a_child_that_takes_memory_without_end_is_stopped() {
    let (file, took) = bad("eat-memory", 15_000, b"x");
    assert_eq!(file.status, Status::Broken);
    assert!(took < Duration::from_secs(10), "stopped by memory, not by time: {took:?}");
    #[cfg(target_os = "linux")]
    assert_eq!(bad("try-memory", 15_000, b"x").0.parts[0].text, "refused");
}

// A user namespace may show an unmapped root as the overflow UID. Ask the same
// kernel what a known non-dumpable process looks like in this namespace.
#[cfg(target_os = "linux")]
fn reference_owners() -> (u32, u32) {
    let output = std::process::Command::new(bad_child()).arg("protected-owner").output().unwrap();
    assert!(output.status.success(), "could not measure the protected process owner");
    let (before, after) = std::str::from_utf8(&output.stdout).unwrap().trim().split_once(' ').unwrap();
    (before.parse().unwrap(), after.parse().unwrap())
}

#[cfg(target_os = "linux")]
#[test]
fn an_unprotected_child_has_a_different_owner_for_non_root_users() {
    let (before, after) = reference_owners();
    if before == 0 {
        assert_eq!(after, 0);
    } else {
        assert_ne!(before, after);
    }
}

// A crash leaves no copy of the child's memory, and of the file in it, even where crashes go to
// a program, which does not keep to the size limit of zero.
#[cfg(target_os = "linux")]
#[test]
fn a_child_that_crashes_leaves_no_copy_of_its_memory() {
    use std::os::unix::fs::MetadataExt;
    let (_, protected) = reference_owners();
    let mut child = std::process::Command::new(bad_child()).arg("limited-hang").spawn().unwrap();
    let proc = format!("/proc/{}/status", child.id());
    let start = Instant::now();
    while std::fs::metadata(&proc).unwrap().uid() != protected && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let owner = std::fs::metadata(&proc).unwrap().uid();
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(owner, protected, "the kernel may copy the child's memory when it crashes");
}

#[cfg(unix)]
#[test]
fn a_child_cannot_open_files_or_connections() {
    assert_eq!(bad("open", 5_000, b"x").0.parts[0].text, "refused refused");
}

#[cfg(unix)]
#[test]
fn the_kernel_refuses_a_child_files_connections_and_programs() {
    let file = bad("break-out", 5_000, b"x").0;
    assert_eq!(file.parts.first().map(|part| part.text.as_str()), Some("refused refused refused still here"));
}

#[test]
fn a_child_reaches_neither_the_files_of_the_user_nor_the_network() {
    let path = std::env::temp_dir().join(format!("hankomail-private-{}.txt", std::process::id()));
    std::fs::write(&path, "private").unwrap();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    // What is refused to the child is open to everyone else.
    assert!(std::fs::File::open(&path).is_ok() && std::net::TcpStream::connect(address).is_ok());

    let file = bad("reach", 10_000, format!("{}\n{address}", path.display()).as_bytes()).0;
    std::fs::remove_file(&path).unwrap();
    assert_eq!(file.parts.first().map(|part| part.text.as_str()), Some("refused refused refused"));
    assert!(!PathBuf::from(format!("{}.new", path.display())).exists());
}

/// The child sets these limits itself, from inside the container that the app started it in.
#[cfg(windows)]
#[test]
fn a_child_in_its_container_still_has_its_limits() {
    for how in ["try-memory", "start-program"] {
        let file = bad(how, 10_000, b"x").0;
        assert_eq!(file.parts.first().map(|part| part.text.as_str()), Some("refused"), "{how}");
    }
}

/// Something a parser needs and the child may not do would make every file of that kind broken.
#[test]
fn a_child_reads_every_kind_of_file_as_the_app_would() {
    let rows = format!("<row r=\"1\">{}</row>", cell("A1", "Rent"));
    let table = r#"<table:table table:name="a"><table:table-row><table:table-cell office:value-type="string"><text:p>Rent</text:p></table:table-cell></table:table-row></table:table>"#;
    for (name, bytes) in [
        ("a.pdf", fixture("chromium.pdf")),
        ("a.docx", docx(&paragraph("Rent"), &[])),
        ("a.xlsx", xlsx(&[("Costs", &rows)])),
        ("a.xls", xls("Costs", &[(0, 0, "Rent")], &[(1, 0, 12.5)])),
        ("a.ods", ods(table)),
        ("a.html", b"<h1>Rent</h1><p>Due in May</p>".to_vec()),
        ("a.csv", b"Rent;12\nPower;3".to_vec()),
        ("a.txt", "Rent ".repeat(300_000).into_bytes()),
    ] {
        let file = read_in_child(Path::new(CHILD), &[ARGUMENT], name, "", &bytes, &Limits::default()).unwrap();
        assert_eq!(file.status, Status::Read, "{name}");
        assert!(file == hankomail_lib::extract::read(name, "", &bytes), "{name}");
    }
}

/// The way for macOS, where the system does not keep a memory limit. It works on Linux as well.
#[cfg(unix)]
#[test]
fn a_child_that_watches_its_memory_is_stopped() {
    let (file, took) = bad("eat-watched-memory", 15_000, b"x");
    assert_eq!(file.status, Status::Broken);
    assert!(took < Duration::from_secs(10), "stopped by memory, not by time: {took:?}");
}

/// Two small numbers in the file ask for a hundred million cells.
#[cfg(target_os = "linux")]
#[test]
fn a_sheet_that_repeats_its_cells_without_end_is_stopped() {
    let table = r#"<table:table table:name="a"><table:table-row table:number-rows-repeated="9000"><table:table-cell table:number-columns-repeated="9000" office:value-type="string"><text:p>w</text:p></table:table-cell></table:table-row></table:table>"#;
    let start = Instant::now();
    let file = read_in_child(Path::new(CHILD), &[ARGUMENT], "a.ods", "", &ods(table), &Limits::default()).unwrap();
    assert!(matches!(file.status, Status::TooLarge | Status::Broken), "{:?}", file.status);
    assert!(start.elapsed() < Duration::from_secs(15), "{:?}", start.elapsed());
}

/// A name and a file content must not be readable in the list of processes.
#[cfg(target_os = "linux")]
#[test]
fn nothing_about_the_file_is_in_the_arguments_or_the_environment() {
    let limits = Limits::default();
    let file = read_in_child(&bad_child(), &["tell"], "geheim.txt", "text/x-geheim", b"geheim", &limits);
    let told = &file.unwrap().parts[0].text;
    assert!(told.contains("tell") && !told.contains("geheim"), "{told}");
}

/// Thirty forms that draw the next one ten times each, which would take longer than the universe lasts.
pub fn form_fan() -> Vec<u8> {
    let mut forms: Vec<Vec<u8>> = (0..29)
        .map(|i| stream(&format!("/Type /XObject /Subtype /Form /BBox [0 0 595 842] /Resources << /XObject << /X {} 0 R >> >>", i + 7), b"/X Do ".repeat(10).as_slice()))
        .collect();
    forms.push(stream("/Type /XObject /Subtype /Form /BBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >>", b"BT /F1 10 Tf (end) Tj ET"));
    one_page("/XObject << /X 6 0 R >>", b"BT /F1 10 Tf 50 700 Td (Start) Tj ET /X Do", &forms)
}

/// A page whose drawing unpacks to four gigabytes of spaces.
pub fn packed_spaces() -> Vec<u8> {
    // One block of 16 MB that refers to nothing before it, 256 times over.
    let mut block = Vec::with_capacity(1024 * 1024);
    let mut packer = flate2::Compress::new(flate2::Compression::best(), false);
    packer.compress_vec(&vec![b' '; 16 * 1024 * 1024], &mut block, flate2::FlushCompress::Full).unwrap();
    assert_eq!(packer.total_in(), 16 * 1024 * 1024);
    let packed = [&[0x78, 0xda][..], &block.repeat(256), &[0x03, 0x00]].concat();
    pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 4 0 R >>".to_vec(),
        stream("/Filter /FlateDecode", &packed),
    ])
}

fn read_pdf_in_child(bytes: &[u8]) -> FileText {
    let start = Instant::now();
    let file = read_in_child(Path::new(CHILD), &[ARGUMENT], "a.pdf", "", bytes, &Limits::default()).unwrap();
    assert!(start.elapsed() < Duration::from_secs(21), "{:?}", start.elapsed());
    file
}

#[test]
fn a_pdf_with_forms_that_fan_out_ends_in_time_with_the_text_before_them() {
    let file = read_pdf_in_child(&form_fan());
    assert_eq!((file.status, file.parts[0].text.lines().next()), (Status::Partial, Some("Start")));
    assert_eq!(read_pdf_in_child(&fixture("chromium.pdf")).status, Status::Read);
}

#[cfg(unix)]
#[test]
fn a_pdf_that_unpacks_to_gigabytes_is_ended_and_the_next_one_is_read() {
    assert_eq!(read_pdf_in_child(&packed_spaces()), FileText { status: Status::Broken, parts: vec![] });
    assert_eq!(read_pdf_in_child(&fixture("chromium.pdf")).status, Status::Read);
}
