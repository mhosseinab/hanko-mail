//! ZIP files. Every entry is unpacked once and counted before any other code sees the file, as the
//! sizes written in a ZIP file are only claims.

use super::{Limits, Status};
use std::io::{Cursor, Read};
use zip::result::ZipError;
use zip::ZipArchive;

pub type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// Below this size a high ratio is harmless, and normal for small XML files.
const RATIO_FROM: u64 = 10 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

pub fn open(bytes: &[u8]) -> Result<Archive<'_>, Status> {
    ZipArchive::new(Cursor::new(bytes)).map_err(|_| Status::Broken)
}

pub fn names(archive: &Archive) -> Vec<String> {
    archive.file_names().flatten().map(|name| name.into_owned()).collect()
}

pub fn check(archive: &mut Archive, packed: usize, limits: &Limits) -> Result<(), Status> {
    if archive.len() > MAX_ENTRIES {
        return Err(Status::TooLarge);
    }
    let mut total = 0u64;
    let mut buffer = vec![0; 64 * 1024];
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(status)?;
        loop {
            let count = entry.read(&mut buffer).map_err(|_| Status::Broken)?;
            if count == 0 {
                break;
            }
            total += count as u64;
            let ratio = total / (packed as u64).max(1);
            if total > limits.unpacked_bytes || (total > RATIO_FROM && ratio > limits.unpacked_ratio) {
                return Err(Status::TooLarge);
            }
        }
    }
    Ok(())
}

/// The bytes of an entry, or nothing if there is none with this name.
pub fn entry(archive: &mut Archive, name: &str, limits: &Limits) -> Result<Option<Vec<u8>>, Status> {
    let entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(status(error)),
    };
    let mut bytes = Vec::new();
    entry.take(limits.unpacked_bytes).read_to_end(&mut bytes).map_err(|_| Status::Broken)?;
    Ok(Some(bytes))
}

fn status(error: ZipError) -> Status {
    match error {
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => Status::Locked,
        _ => Status::Broken,
    }
}
