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

/// Inventory retained native transcripts by ID before attaching any writable link.
fn inventory(home: &Path) -> Result<std::collections::BTreeMap<String, PathBuf>> {
    let mut entries = std::collections::BTreeMap::new();
    for name in SESSION_DIRECTORIES {
        for path in crate::shared_chat_import::rollouts(home, &home.join(name))? {
            let id = crate::shared_chat_import::rollout_id(&path)?;
            if entries.insert(id, path).is_some() {
                return Err(
                    "Shared history setup found two copies of a thread in one Codex home.".into(),
                );
            }
        }
    }
    Ok(entries)
}

fn import_rollouts(history: &Path, source: &Path) -> Result<usize> {
    let mut existing = inventory(history)?;
    let mut count = 0;
    for (id, file) in inventory(source)? {
        let relative = file
            .strip_prefix(source)
            .map_err(|_| "Invalid native history source path")?;
        if let Some(previous) = existing.get(&id) {
            let same_archive = previous.starts_with(history.join("archived_sessions"))
                == relative.starts_with("archived_sessions");
            if !same_archive || files::digest(previous)? != files::digest(&file)? {
                return Err(format!(
                    "Thread {id} has conflicting local copies. Setup stopped and kept both originals."
                ));
            }
            continue;
        }
        let destination = history.join(relative);
        crate::desktop_history::copy_transcript(&file, history, &destination)?;
        existing.insert(id, destination);
        count += 1;
    }
    Ok(count)
}

fn link_directories(root: &Path, history: &Path, home: &Path, retain: bool) -> Result<()> {
    use crate::file_security::sync_directory;

    let profile = home.parent().ok_or("Invalid credential home")?;
    let profile_id = profile.file_name().ok_or("Missing credential profile")?;
    let backup = history.join("retained").join(profile_id);
    files::directory(root, home)?;

    for name in SESSION_DIRECTORIES.into_iter().chain([WRITER_LOCKS]) {
        let entry = home.join(name);
        let target = files::checked(root, &history.join(name), false)?;
        let metadata = match fs::symlink_metadata(&entry) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return Err("Could not inspect the profile's native history".into()),
        };
        if let Some(metadata) = metadata {
            if files::is_link(&metadata) {
                if fs::canonicalize(&entry).is_ok_and(|entry| {
                    fs::canonicalize(&target).is_ok_and(|target| entry == target)
                }) {
                    continue;
                }
                return Err(
                    "The profile's native history entry has an unexpected link target.".into(),
                );
            }
            if !metadata.is_dir() || !retain {
                return Err(
                    "A private native history directory already exists. Its contents are kept."
                        .into(),
                );
            }
            files::directory(root, &backup)?;
            let retained = files::checked(root, &backup.join(name), true)?;
            if retained.exists() {
                return Err(
                    "Both private and retained history folders exist. Setup kept both.".into(),
                );
            }
            fs::rename(&entry, retained)
                .map_err(|_| "Could not retain the private history folder")?;
            sync_directory(&backup)?;
            sync_directory(home)?;
        }
        files::package_link(&target, &entry)
            .map_err(|_| "Could not link the private account to shared native history")?;
        sync_directory(home)?;
    }
    Ok(())
}

pub fn launch_history(root: &Path, home: &Path) -> Result<Option<PathBuf>> {
    let Some(history) = sqlite_home(root)? else {
        return Ok(None);
    };
    // Use the app-data spelling for owned-path validation, then give every
    // engine a single physical spelling for the shared SQLite files.
    link_directories(root, &root.join(DIRECTORY), home, false)?;
    Ok(Some(history))
}

/// Called with the account metadata lock held and all managed clients stopped.
pub fn enable(root: &Path, homes: &[PathBuf], check_closed: impl Fn() -> Result<()>) -> Result<()> {
    if status(root)? == Status::Enabled {
        return Ok(());
    }
    check_closed()?;
    let history = root.join(DIRECTORY);
    if status(root)? == Status::Isolated {
        let staged = tempfile::Builder::new()
            .prefix("native-history-setup-")
            .tempdir_in(root)
            .map_err(|_| "Could not stage shared native history")?;
        let stage = staged.path();
        crate::profiles::set_owner_only_dir(stage)?;
        for name in SESSION_DIRECTORIES.into_iter().chain([WRITER_LOCKS]) {
            files::directory(root, &stage.join(name))?;
        }
        for home in homes {
            files::directory(root, home)?;
            import_rollouts(stage, home)?;
        }
        check_closed()?;
        crate::profiles::write_private_file(&stage.join(PREPARING), b"1\n")?;
        fs::rename(stage, &history).map_err(|_| "Could not publish the staged native history")?;
        crate::file_security::sync_directory(root)?;
    }
    for home in homes {
        check_closed()?;
        link_directories(root, &history, home, true)?;
    }
    check_closed()?;
    // A single rename commits setup. Launchers reject the preparing state.
    fs::rename(history.join(PREPARING), history.join(READY))
        .map_err(|_| "Could not finish shared native history setup")?;
    crate::file_security::sync_directory(&history)
}
