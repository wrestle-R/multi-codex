//! On-disk history used directly by native Codex clients.
use crate::{managed_files as files, profiles::Result};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const DIRECTORY: &str = "native-history";
pub const SESSION_DIRECTORIES: [&str; 2] = ["sessions", "archived_sessions"];
pub const WRITER_LOCKS: &str = "thread-writer-locks";
const READY: &str = "enabled";
const PREPARING: &str = "preparing";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Isolated,
    Preparing,
    Enabled,
}

pub fn status(root: &Path) -> Result<Status> {
    let history = root.join(DIRECTORY);
    let marker = |name| -> Result<bool> {
        let marker = files::checked(root, &history.join(name), true)?;
        match fs::symlink_metadata(&marker) {
            Ok(_) => files::regular(root, &marker).map(|_| true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(_) => Err("Could not inspect native history setup".into()),
        }
    };
    if marker(READY)? {
        Ok(Status::Enabled)
    } else if marker(PREPARING)? {
        Ok(Status::Preparing)
    } else {
        Ok(Status::Isolated)
    }
}

pub fn sqlite_home(root: &Path) -> Result<Option<PathBuf>> {
    match status(root)? {
        Status::Isolated => Ok(None),
        Status::Preparing => Err("Shared native history setup was interrupted. Close managed clients and retry setup before launching.".into()),
        Status::Enabled => {
            let history = root.join(DIRECTORY);
            for name in SESSION_DIRECTORIES.into_iter().chain([WRITER_LOCKS]) {
                files::root(&files::checked(root, &history.join(name), false)?)?;
            }
            fs::canonicalize(history)
                .map(Some)
                .map_err(|_| "Could not resolve shared native history".into())
        }
    }
}
