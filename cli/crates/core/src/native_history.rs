//! On-disk history used directly by native Codex clients.
use crate::{managed_files as files, profiles::Result};
use std::{
    collections::BTreeMap,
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
fn inventory(home: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut entries = BTreeMap::new();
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

fn import_rollouts(
    history: &Path,
    source: &Path,
    existing: &mut BTreeMap<String, PathBuf>,
) -> Result<()> {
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
    }
    Ok(())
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
        let mut existing = BTreeMap::new();
        for home in homes {
            files::directory(root, home)?;
            import_rollouts(stage, home, &mut existing)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "019abb40-5d00-7000-8000-000000000001";

    fn profile(root: &Path, id: &str) -> PathBuf {
        let home = root.join("profiles").join(id).join("codex-home");
        files::directory(root, &home).unwrap();
        home
    }

    fn rollout(home: &Path, id: &str, archived: bool, message: &str) -> PathBuf {
        let directory = if archived {
            "archived_sessions"
        } else {
            "sessions"
        };
        let dir = home.join(directory);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("rollout-2026-11-24T01-02-03-{id}.jsonl"));
        fs::write(&path, format!("{}\n{}\n",
            serde_json::json!({"type":"session_meta","payload":{"id":id}}),
            serde_json::json!({"type":"event_msg","payload":{"type":"user_message","message":message}}),
        )).unwrap();
        path
    }

    #[test]
    fn native_history_merges_archives_and_keeps_credentials_and_originals() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let a = profile(root, "account-a");
        let b = profile(root, "account-b");
        let active = rollout(&a, ID, false, "account A active");
        let archived = rollout(
            &b,
            "019abb40-5d00-7000-8000-000000000002",
            true,
            "account B archived",
        );
        for (home, token) in [(&a, b"credential-a"), (&b, b"credential-b")] {
            fs::write(home.join("auth.json"), token).unwrap();
        }

        enable(root, &[a.clone(), b.clone()], || Ok(())).unwrap();
        let shared = launch_history(root, &b).unwrap().unwrap();
        assert_eq!(status(root).unwrap(), Status::Enabled);
        assert_eq!(fs::read(a.join("auth.json")).unwrap(), b"credential-a");
        assert_eq!(fs::read(b.join("auth.json")).unwrap(), b"credential-b");
        assert!(!shared.join("auth.json").exists());
        assert_eq!(inventory(&shared).unwrap().len(), 2);
        assert_eq!(
            fs::read(b.join("sessions").join(active.file_name().unwrap())).unwrap(),
            fs::read(
                shared
                    .join("retained/account-a/sessions")
                    .join(active.file_name().unwrap())
            )
            .unwrap()
        );
        assert_eq!(
            fs::read(
                a.join("archived_sessions")
                    .join(archived.file_name().unwrap())
            )
            .unwrap(),
            fs::read(
                shared
                    .join("retained/account-b/archived_sessions")
                    .join(archived.file_name().unwrap())
            )
            .unwrap()
        );

        let c = profile(root, "account-c");
        assert_eq!(launch_history(root, &c).unwrap(), Some(shared.clone()));
        assert_eq!(
            fs::canonicalize(c.join("thread-writer-locks")).unwrap(),
            fs::canonicalize(shared.join("thread-writer-locks")).unwrap()
        );
    }

    #[test]
    fn native_history_keeps_divergent_copies_and_stays_isolated() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let a = profile(root, "account-a");
        let b = profile(root, "account-b");
        let left = rollout(&a, ID, false, "account A changes");
        let right = rollout(&b, ID, false, "account B changes");
        let originals = (fs::read(&left).unwrap(), fs::read(&right).unwrap());

        let error = enable(root, &[a.clone(), b.clone()], || Ok(())).unwrap_err();
        assert!(error.contains(ID));
        assert_eq!(status(root).unwrap(), Status::Isolated);
        assert_eq!(fs::read(&left).unwrap(), originals.0);
        assert_eq!(fs::read(&right).unwrap(), originals.1);

        fs::copy(&left, &right).unwrap();
        enable(root, &[a, b], || Ok(())).unwrap();
        assert_eq!(inventory(&root.join(DIRECTORY)).unwrap().len(), 1);
    }

    #[test]
    fn native_history_resumes_after_a_link_setup_interruption() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let a = profile(root, "account-a");
        let b = profile(root, "account-b");
        rollout(&a, ID, false, "retained content");
        let homes = [a.clone(), b.clone()];

        let error = enable(root, &homes, || {
            if fs::symlink_metadata(a.join("sessions")).is_ok_and(|m| files::is_link(&m)) {
                Err("Fixture interrupted after attaching the first account".into())
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert!(error.contains("Fixture interrupted"));
        assert_eq!(status(root).unwrap(), Status::Preparing);
        assert!(launch_history(root, &b).is_err());

        enable(root, &homes, || Ok(())).unwrap();
        enable(root, &homes, || {
            panic!("A repeated enable should be a read")
        })
        .unwrap();
        assert_eq!(status(root).unwrap(), Status::Enabled);
        assert_eq!(inventory(&root.join(DIRECTORY)).unwrap().len(), 1);
    }
}
