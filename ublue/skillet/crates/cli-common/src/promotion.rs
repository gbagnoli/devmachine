//! Select the workstation-promoted pair from a signed image entry point.
use std::{
    fs::{self, OpenOptions},
    io,
    os::unix::{fs::MetadataExt as _, process::CommandExt as _},
    path::Path,
    process::Command,
};

pub const BUILD_ANCESTRY: &str = include_str!(concat!(env!("OUT_DIR"), "/promotion-ancestry"));
pub const IMAGE_ANCESTRY: &str = "/usr/share/skillet/promotion-ancestry-v1";
pub const STATE_DIR: &str = "/var/lib/skillet/promotion";
pub const SELECTION: &str = "/var/lib/skillet/promotion/current";
pub const BIN_DIR: &str = "/var/usrlocal/bin";

pub fn valid_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Called only by the two normal image entry points, before CLI parsing.
pub fn exec_selected(binary: &str) -> io::Result<()> {
    if std::env::current_exe()? != Path::new("/usr/bin").join(binary) {
        return Ok(());
    }
    let Some(ancestry) = read_optional(Path::new(IMAGE_ANCESTRY))? else {
        return Ok(());
    };
    for _ in 0..2 {
        let Some(selected) = read_selection()? else {
            return Ok(());
        };
        let result = invoke_promotion(binary, &ancestry, &selected);
        if matches!(&result, Err(error) if error.kind() == io::ErrorKind::NotFound) {
            if read_selection()?.as_deref() == Some(&selected) {
                return Ok(());
            }
            continue;
        }
        return result;
    }
    Err(io::Error::other(
        "Skillet promotion changed repeatedly; retry the command",
    ))
}

fn invoke_promotion(binary: &str, ancestry: &str, selected: &str) -> io::Result<()> {
    for directory in ["/var/lib/skillet", STATE_DIR, BIN_DIR] {
        verify_owned(&fs::symlink_metadata(directory)?, true)?;
    }
    let Some((revision, generation, host)) = parse_selection(selected) else {
        return Err(io::Error::other(
            "invalid Skillet promotion selection; roll back the promotion",
        ));
    };
    let retired = Path::new(STATE_DIR).join(format!("retired-{generation}"));
    if retired.try_exists()? {
        return Ok(());
    }
    if contains_revision(ancestry, revision) {
        if nix::unistd::geteuid().is_root() {
            if let Err(error) = record_retirement(&retired) {
                eprintln!("Skillet is using the image build but could not persist promotion retirement: {error}");
            }
        }
        return Ok(());
    }
    let directory = Path::new(BIN_DIR).join(format!(".skillet-promotion-{generation}"));
    let caller = format!("skillet-{host}");
    if binary != "skillet" && binary != caller {
        return Err(io::Error::other(
            "Skillet promotion is for a different host binary",
        ));
    }
    let path = directory.join(binary);
    for (candidate, is_directory) in [
        (directory.clone(), true),
        (directory.join("skillet"), false),
        (directory.join(caller), false),
    ] {
        verify_owned(&fs::symlink_metadata(candidate)?, is_directory)?;
    }
    Err(Command::new(path).args(std::env::args_os().skip(1)).exec())
}

fn record_retirement(path: &Path) -> io::Result<()> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?
        .sync_all()?;
    fs::File::open(STATE_DIR)?.sync_all()
}

fn verify_owned(metadata: &fs::Metadata, directory: bool) -> io::Result<()> {
    if (if directory {
        metadata.is_dir()
    } else {
        metadata.is_file()
    }) && metadata.uid() == 0
        && metadata.mode() & 0o022 == 0
    {
        return Ok(());
    }
    Err(io::Error::other(
        "unsafe Skillet promotion path; roll back the promotion",
    ))
}

fn read_selection() -> io::Result<Option<String>> {
    match fs::symlink_metadata(SELECTION) {
        Ok(metadata) => verify_owned(&metadata, false)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    read_optional(Path::new(SELECTION))
}

fn read_optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn parse_selection(text: &str) -> Option<(&str, &str, &str)> {
    let (revision, pair) = text.trim_end().split_once(' ')?;
    let (generation, host) = pair.split_once(' ')?;
    (valid_hex(revision, 40)
        && valid_hex(generation, 32)
        && skillet_hosts::HostId::parse(host).is_some())
    .then_some((revision, generation, host))
}

pub fn contains_revision(ancestry: &str, revision: &str) -> bool {
    ancestry.lines().any(|entry| entry == revision)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_is_commit_and_generation_and_ancestry_is_exact() {
        let commit = "1234567890abcdef1234567890abcdef12345678";
        let generation = "abcdef1234567890abcdef1234567890";
        assert_eq!(
            parse_selection(&format!("{commit} {generation} joey\n")),
            Some((commit, generation, "joey"))
        );
        assert!(parse_selection(&format!("{commit} ../../usr/bin/skillet")).is_none());
        assert!(contains_revision(&format!("other\n{commit}\n"), commit));
        assert!(!contains_revision(&format!("{commit}a\n"), commit));
    }
}
