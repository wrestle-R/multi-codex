//! Register Multi Codex providers in an existing T3 installation.
use crate::{
    managed_files as files, native_history,
    profiles::{self, ProfileMetadata, Result},
};
use rusqlite::{Connection, ErrorCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const LAUNCHER_DIR: &str = "t3-provider";
const LAUNCHER_CONFIG: &str = "provider-settings.json";
const PROFILE_VARIABLE: &str = "MULTI_CODEX_T3_PROFILE";
const LAUNCHER_NAME: &str = if cfg!(windows) {
    "multi-codex-t3-provider.exe"
} else {
    "multi-codex-t3-provider"
};

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub accounts: usize,
    pub added: usize,
    pub updated: usize,
}

#[derive(Deserialize, Serialize)]
struct LauncherConfig {
    engine: PathBuf,
    data_root: PathBuf,
}

pub(crate) fn t3_home() -> Result<PathBuf> {
    let home = match std::env::var_os("T3CODE_HOME").filter(|path| !path.is_empty()) {
        Some(home) => PathBuf::from(home),
        None => dirs::home_dir()
            .ok_or("Home directory is unavailable")?
            .join(".t3"),
    };
    if !home.is_absolute() {
        return Err("T3CODE_HOME must be an absolute path.".into());
    }
    Ok(home)
}

/// T3 holds this SQLite transaction throughout the server's lifetime. Taking
/// the same lock prevents the server from starting midway through the import.
fn hold_t3_server_lock(home: &Path) -> Result<Connection> {
    let state = home.join("userdata");
    files::directory(home, &state)?;
    let lock = files::checked(home, &state.join("server-owner.sqlite"), true)?;
    if lock.exists() {
        files::regular(home, &lock)?;
    }
    for suffix in ["-journal", "-wal", "-shm"] {
        files::checked(
            home,
            &state.join(format!("server-owner.sqlite{suffix}")),
            true,
        )?;
    }
    let connection = Connection::open(lock).map_err(|_| "Could not open T3's server lock.")?;
    connection
        .busy_timeout(Duration::from_millis(250))
        .map_err(|_| "Could not configure T3's server lock.")?;
    connection
        .execute_batch("BEGIN EXCLUSIVE")
        .map_err(|error| match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
                "Quit T3 Code and stop its background server before importing accounts."
            }
            _ => "Could not acquire T3's server lock.",
        })?;
    // Older T3 versions publish a runtime PID without acquiring the lock.
    let runtime = files::checked(home, &state.join("server-runtime.json"), true)?;
    if let Some(record) = read_object(&runtime)? {
        let pid = record["pid"]
            .as_u64()
            .and_then(|pid| u32::try_from(pid).ok())
            .filter(|pid| *pid != 0)
            .ok_or("T3's server runtime record is invalid.")?;
        let pid = sysinfo::Pid::from_u32(pid);
        let mut processes = sysinfo::System::new();
        processes.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        if processes.process(pid).is_some() {
            return Err(
                "Quit T3 Code and stop its background server before importing accounts.".into(),
            );
        }
    }
    Ok(connection)
}

fn read_object(path: &Path) -> Result<Option<Value>> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(metadata)
            if metadata.is_file()
                && !files::is_link(&metadata)
                && metadata.len() <= 8 * 1024 * 1024 => {}
        _ => return Err("T3 settings or runtime data is linked, invalid or too large.".into()),
    }
    let payload = fs::read(path).map_err(|_| "Could not read T3 settings or runtime data.")?;
    let value: Value = serde_json::from_slice(&payload)
        .map_err(|_| "T3 settings or runtime data is not valid JSON.")?;
    if !value.is_object() {
        return Err("T3 settings or runtime data must be a JSON object.".into());
    }
    Ok(Some(value))
}

fn valid_id(id: &str) -> bool {
    uuid::Uuid::parse_str(id).is_ok_and(|parsed| parsed.to_string() == id)
}

fn provider_id(
    instances: &serde_json::Map<String, Value>,
    profile: &ProfileMetadata,
    home: &Path,
) -> String {
    let generated = format!("multi-codex-{}", profile.id);
    let mut matching = instances.iter().filter(|(_, instance)| {
        let config = &instance["config"];
        instance["driver"] == "codex"
            && config["homePath"].as_str().is_some_and(|path| {
                let path = Path::new(path);
                path == home
                    || (path.file_name() == home.file_name()
                        && path.parent().and_then(Path::file_name)
                            == home.parent().and_then(Path::file_name)
                        && fs::canonicalize(path).is_ok_and(|path| path == home))
            })
            && config["shadowHomePath"]
                .as_str()
                .unwrap_or_default()
                .is_empty()
    });
    if instances.contains_key(&generated) {
        return generated;
    }
    if let Some((id, _)) = matching.next() {
        if matching.next().is_none() {
            return id.clone();
        }
    }
    generated
}

fn configure_providers(
    settings: &mut Value,
    root: &Path,
    accounts: &[ProfileMetadata],
    launcher: &Path,
    history: &Path,
) -> Result<ImportResult> {
    let instances = settings
        .as_object_mut()
        .ok_or("Invalid T3 settings.")?
        .entry("providerInstances")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("T3 provider settings must be a JSON object.")?;
    let mut result = ImportResult {
        accounts: accounts.len(),
        added: 0,
        updated: 0,
    };
    for profile in accounts {
        if !valid_id(&profile.id) {
            return Err("Invalid Multi Codex account ID.".into());
        }
        let home = root.join("profiles").join(&profile.id).join("codex-home");
        // Match already imported entries by their account marker, including an
        // old T3 provider ID adopted on a previous import.
        let id = instances
            .iter()
            .find_map(|(id, entry)| {
                if entry["driver"] != "codex" || entry["config"]["binaryPath"] != json!(launcher) {
                    return None;
                }
                entry["environment"].as_array().and_then(|env| {
                    env.iter()
                        .any(|item| item["name"] == PROFILE_VARIABLE && item["value"] == profile.id)
                        .then(|| id.clone())
                })
            })
            .unwrap_or_else(|| provider_id(instances, profile, &home));
        let previous = instances.get(&id).cloned();
        let mut entry = previous.clone().unwrap_or_else(|| {
            json!({
                "driver": "codex",
                "displayName": format!("Multi Codex · {}", profile.name),
                "enabled": true
            })
        });
        if entry["driver"] != "codex" {
            return Err("A T3 provider ID is already in use by another driver.".into());
        }
        let entry_fields = entry.as_object_mut().ok_or("Invalid T3 provider entry.")?;
        let config = entry_fields
            .entry("config")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or("Invalid T3 Codex provider configuration.")?;
        config.insert("setupMode".into(), json!("existing"));
        config.insert("homePath".into(), json!(history));
        config.insert("shadowHomePath".into(), json!(""));
        config.insert("binaryPath".into(), json!(launcher));
        let environment = entry_fields
            .entry("environment")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("Invalid T3 provider environment.")?;
        environment.retain(|item| item["name"] != PROFILE_VARIABLE);
        environment
            .push(json!({ "name": PROFILE_VARIABLE, "value": profile.id, "sensitive": false }));
        match previous {
            None => result.added += 1,
            Some(previous) if previous != entry => result.updated += 1,
            _ => {}
        }
        instances.insert(id, entry);
    }
    Ok(result)
}

/// Prepare the import while T3 is stopped. The callback enables the shared
/// Codex catalog only after the destination and every provider validate.
pub fn import(
    root: &Path,
    home: &Path,
    accounts: &[ProfileMetadata],
    engine: &Path,
    helper: &Path,
    prepare_history: impl FnOnce() -> Result<()>,
) -> Result<ImportResult> {
    if accounts.is_empty() {
        return Err("Add a Multi Codex account before importing into T3.".into());
    }
    let engine = fs::canonicalize(engine).map_err(|_| "Could not resolve the Codex CLI.")?;
    if !profiles::is_executable_file(&engine) || !profiles::is_executable_file(helper) {
        return Err(
            "The Codex CLI or packaged Multi Codex provider launcher is unavailable.".into(),
        );
    }
    let installed_home = if home.exists() {
        files::root(home)?;
        fs::canonicalize(home).map_err(|_| "Could not resolve T3's home directory.")?
    } else {
        let parent = home.parent().ok_or("Invalid T3 home.")?;
        fs::canonicalize(parent)
            .map_err(|_| "Could not resolve the parent of T3's home directory.")?
            .join(home.file_name().ok_or("Invalid T3 home.")?)
    };
    let root_physical =
        fs::canonicalize(root).map_err(|_| "Could not resolve Multi Codex storage.")?;
    if installed_home.starts_with(&root_physical) || root_physical.starts_with(&installed_home) {
        return Err("T3's home must be separate from Multi Codex storage.".into());
    }
    match fs::create_dir(&installed_home) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => files::root(&installed_home)?,
        Err(_) => return Err("Could not create T3's home directory.".into()),
    }
    let _lock = hold_t3_server_lock(&installed_home)?;
    let path = files::checked(
        &installed_home,
        &installed_home.join("userdata/settings.json"),
        true,
    )?;
    let previous = read_object(&path)?;
    let mut settings = previous.clone().unwrap_or_else(|| json!({}));
    let history = root_physical.join(native_history::DIRECTORY);
    let launcher = root_physical.join(LAUNCHER_DIR).join(LAUNCHER_NAME);
    let result = configure_providers(&mut settings, &root_physical, accounts, &launcher, &history)?;
    prepare_history()?;
    deploy_launcher(&root_physical, &engine, helper)?;
    if previous.as_ref() != Some(&settings) {
        profiles::write_private_file(
            &path,
            &serde_json::to_vec_pretty(&settings).map_err(|_| "Could not encode T3 settings.")?,
        )?;
    }
    Ok(result)
}

fn deploy_launcher(root: &Path, engine: &Path, helper: &Path) -> Result<()> {
    let directory = root.join(LAUNCHER_DIR);
    files::directory(root, &directory)?;
    let launcher = files::checked(root, &directory.join(LAUNCHER_NAME), true)?;
    let config = files::checked(root, &directory.join(LAUNCHER_CONFIG), true)?;
    let payload = serde_json::to_vec(&LauncherConfig {
        engine: engine.into(),
        data_root: root.into(),
    })
    .map_err(|_| "Could not encode the T3 provider launcher settings.")?;
    // Avoid replacing a Windows executable held open by an earlier launch.
    if !launcher.exists() || files::digest(&launcher)? != files::digest(helper)? {
        profiles::write_private_file(
            &launcher,
            &fs::read(helper).map_err(|_| "Could not read the packaged T3 provider launcher.")?,
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&launcher, fs::Permissions::from_mode(0o700))
                .map_err(|_| "Could not protect the T3 provider launcher.")?;
        }
    }
    if fs::read(&config).ok().as_deref() != Some(payload.as_slice()) {
        profiles::write_private_file(&config, &payload)?;
    }
    Ok(())
}

pub(crate) fn run_launcher() -> Result<()> {
    let exe = std::env::current_exe().map_err(|_| "Could not locate the T3 provider launcher.")?;
    if exe.file_name().is_none_or(|name| name != LAUNCHER_NAME) {
        return Ok(());
    }
    let directory = exe.parent().ok_or("Invalid T3 provider launcher path.")?;
    let root = directory
        .parent()
        .ok_or("Invalid T3 provider storage path.")?;
    let config = files::regular(root, &directory.join(LAUNCHER_CONFIG))?;
    let config: LauncherConfig = serde_json::from_slice(
        &fs::read(config).map_err(|_| "Could not read T3 provider launcher settings.")?,
    )
    .map_err(|_| "Invalid T3 provider launcher settings.")?;
    let id =
        std::env::var(PROFILE_VARIABLE).map_err(|_| "T3 did not select a Multi Codex account.")?;
    if config.data_root != root || !valid_id(&id) || !profiles::is_executable_file(&config.engine) {
        return Err("Invalid T3 provider launcher settings or account ID.".into());
    }
    let home = files::checked(
        root,
        &root.join("profiles").join(&id).join("codex-home"),
        false,
    )?;
    files::root(&home)?;
    let auth = files::checked(root, &home.join("auth.json"), true)?;
    if auth.exists() {
        files::regular(root, &auth)?;
    }
    let history = native_history::launch_history(root, &home)?
        .ok_or("Shared native history must be enabled for this T3 provider.")?;
    let mut command = Command::new(config.engine);
    crate::process::codex_home_with_history(&mut command, &home, &history)
        .env_remove(PROFILE_VARIABLE)
        .args(std::env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(format!("Could not start Codex for T3: {}", command.exec()))
    }
    #[cfg(windows)]
    {
        // Windows process discovery cannot read arbitrary child environments.
        // Keep the account busy through the same lease as the editor bridge.
        let path = files::checked(root, &home.join(".extension-session.lock"), true)?;
        let _lease = crate::file_security::lock_file(&path)?;
        fs2::FileExt::lock_shared(&_lease)
            .map_err(|_| "Could not protect the active T3 account.")?;
        let status = crate::process::background(&mut command)
            .status()
            .map_err(|_| "Could not start Codex for T3.")?;
        std::process::exit(status.code().unwrap_or(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "019abb40-5d00-7000-8000-000000000001";
    const B: &str = "019abb40-5d00-7000-8000-000000000002";

    fn account(id: &str, name: &str) -> ProfileMetadata {
        ProfileMetadata {
            id: id.into(),
            name: name.into(),
            auth_mode: "chatgpt".into(),
            notes: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn t3_import_adopts_existing_ids_preserves_other_providers_and_retries() {
        let temporary = tempfile::tempdir().unwrap();
        let root = temporary.path().join("managed");
        let home = temporary.path().join("t3");
        let state = home.join("userdata");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let fixture_executable = std::env::current_exe().unwrap();
        let other = json!({"driver":"opencode","enabled":true,"config":{"keep":"me"}});
        let settings_path = state.join("settings.json");
        let original = json!({"providerInstances":{
            "existing-codex": {"driver":"codex","displayName":"Own label","config":{
                "homePath":root.join("profiles").join(A).join("codex-home"),
                "launchArgs":"--disable plugins",
            }},
            "other":other,
        }, "theme":"keep-theme"});
        fs::write(&settings_path, serde_json::to_vec(&original).unwrap()).unwrap();
        let accounts = [account(A, "Account A"), account(B, "Account B")];
        let installed = import(
            &root,
            &home,
            &accounts,
            &fixture_executable,
            &fixture_executable,
            || Ok(()),
        )
        .unwrap();
        assert_eq!(
            installed,
            ImportResult {
                accounts: 2,
                added: 1,
                updated: 1
            }
        );
        let imported = read_object(&settings_path).unwrap().unwrap();
        let providers = &imported["providerInstances"];
        let a = &providers["existing-codex"];
        let b = &providers[format!("multi-codex-{B}")];
        assert_eq!(a["displayName"], "Own label");
        assert_eq!(a["config"]["launchArgs"], "--disable plugins");
        assert_eq!(a["config"]["homePath"], b["config"]["homePath"]);
        assert_eq!(a["config"]["binaryPath"], b["config"]["binaryPath"]);
        assert_eq!(a["environment"][0]["value"], A);
        assert_eq!(b["environment"][0]["value"], B);
        assert_eq!(providers["other"], other);
        assert_eq!(imported["theme"], "keep-theme");
        assert!(!root.join(LAUNCHER_DIR).join("auth.json").exists());

        let repeated = import(
            &root,
            &home,
            &accounts,
            &fixture_executable,
            &fixture_executable,
            || Ok(()),
        )
        .unwrap();
        assert_eq!(
            repeated,
            ImportResult {
                accounts: 2,
                added: 0,
                updated: 0
            }
        );
        assert_eq!(read_object(&settings_path).unwrap(), Some(imported));
    }

    #[test]
    fn t3_import_leaves_settings_alone_while_the_server_holds_its_lock() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("managed");
        let state = temp.path().join("t3/userdata");
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(&state).unwrap();
        fs::write(state.join("settings.json"), "{}").unwrap();
        let owner = Connection::open(state.join("server-owner.sqlite")).unwrap();
        owner.execute_batch("BEGIN EXCLUSIVE").unwrap();
        let exe = std::env::current_exe().unwrap();
        let outcome = import(
            &root,
            state.parent().unwrap(),
            &[account(A, "A")],
            &exe,
            &exe,
            || panic!("T3 must be closed before changing history"),
        );
        assert!(outcome.unwrap_err().contains("Quit T3 Code"));
        assert_eq!(
            fs::read_to_string(state.join("settings.json")).unwrap(),
            "{}"
        );
        assert!(!root.join(LAUNCHER_DIR).exists());
    }
}
