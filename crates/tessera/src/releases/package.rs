// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Puts the program of a release in the place of the one running.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::extension::http::{download, download_into};

/// The file of a release that is the program, the most of it that is
/// read, and the most of the file beside it that says its checksum.
const PROGRAM: &str = "tessera.exe";
const PROGRAM_LIMIT: u64 = 256 << 20;
const CHECKSUM_LIMIT: u64 = 4096;

/// The checksum a file of checksums names first: 64 digits to the base
/// of 16, in small letters.
fn checksum_named(text: &str) -> Option<String> {
    let word = text.split_whitespace().next()?;
    let usable = word.len() == 64 && word.bytes().all(|byte| byte.is_ascii_hexdigit());
    usable.then(|| word.to_ascii_lowercase())
}

/// The file beside `executable` whose name ends in `word` as well.
fn beside(executable: &Path, word: &str) -> PathBuf {
    let mut name = executable.as_os_str().to_owned();
    name.push(".");
    name.push(word);
    name.into()
}

/// Writes to a file and sums up what was written.
struct Summed {
    file: File,
    sum: Sha256,
}

impl Write for Summed {
    fn write(&mut self, part: &[u8]) -> io::Result<usize> {
        let written = self.file.write(part)?;
        self.sum.update(&part[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Puts `fresh` in the place of `executable`, which may be running, and
/// keeps what was there beside it with `.old` at its name.
fn swap(executable: &Path, fresh: &Path) -> io::Result<()> {
    let old = beside(executable, "old");
    // One from an earlier update may be left.
    let _ = fs::remove_file(&old);
    fs::rename(executable, &old)?;
    fs::rename(fresh, executable).inspect_err(|_| {
        let _ = fs::rename(&old, executable);
    })
}

/// Fetches the program of `release` from `repository` and puts it in the
/// place of `executable`, if it is the file the release says it is.
pub fn fetch(repository: &str, release: &str, executable: &Path) -> Result<(), String> {
    let address = format!("{repository}/releases/download/{release}/{PROGRAM}");
    let said = download(&format!("{address}.sha256"), CHECKSUM_LIMIT)?;
    let wanted = checksum_named(&String::from_utf8_lossy(&said))
        .ok_or("the release names no checksum for the program")?;
    let fresh = beside(executable, "new");
    let fetched = File::create(&fresh)
        .map_err(|error| error.to_string())
        .and_then(|file| {
            let mut summed = Summed {
                file,
                sum: Sha256::new(),
            };
            download_into(&address, PROGRAM_LIMIT, &mut summed)?;
            summed.flush().map_err(|error| error.to_string())?;
            let sum = summed.sum.finalize();
            let got: String = sum.iter().map(|byte| format!("{byte:02x}")).collect();
            match got == wanted {
                true => Ok(()),
                false => Err("the program is not the one the release names".to_owned()),
            }
        })
        .and_then(|()| swap(executable, &fresh).map_err(|error| error.to_string()));
    if fetched.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    fetched
}

/// Deletes the program an update put aside, which could not be deleted
/// while it ran.
pub fn clear(executable: &Path) {
    // There is none but after an update.
    let _ = fs::remove_file(beside(executable, "old"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checksum_is_read_from_its_file() {
        let sum = "AB".repeat(32);
        let named = checksum_named(&format!("{sum}  tessera.exe\n"));
        assert_eq!(named, Some("ab".repeat(32)));
        assert_eq!(checksum_named(""), None);
        assert_eq!(checksum_named("abc tessera.exe"), None);
        assert_eq!(checksum_named(&"zz".repeat(32)), None);
    }

    #[test]
    fn the_new_program_takes_the_place_of_the_old_one() {
        let folder = std::env::temp_dir().join(format!("tessera-swap-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("tessera.exe");
        let fresh = beside(&program, "new");
        fs::write(&program, "old").unwrap();
        fs::write(beside(&program, "old"), "older").unwrap();
        fs::write(&fresh, "new").unwrap();
        swap(&program, &fresh).unwrap();
        assert_eq!(fs::read_to_string(&program).unwrap(), "new");
        assert_eq!(fs::read_to_string(beside(&program, "old")).unwrap(), "old");
        assert!(!fresh.exists());
        // Without a new one the old one stays where it is.
        assert!(swap(&program, &fresh).is_err());
        assert_eq!(fs::read_to_string(&program).unwrap(), "new");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_is_written_is_summed_up() {
        let folder = std::env::temp_dir().join(format!("tessera-sum-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let mut summed = Summed {
            file: File::create(folder.join("file")).unwrap(),
            sum: Sha256::new(),
        };
        summed.write_all(b"abc").unwrap();
        let sum = summed.sum.finalize();
        let sum: String = { sum.iter() }.map(|byte| format!("{byte:02x}")).collect();
        assert!(sum.starts_with("ba7816bf8f01cfea"));
        assert_eq!(fs::read(folder.join("file")).unwrap(), b"abc");
        fs::remove_dir_all(&folder).unwrap();
    }
}
