pub use crate::desktop_history::ImportReport as DesktopHistoryImport;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
#[cfg(all(test, unix))]
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use toml_edit::{DocumentMut, Value as TomlValue};
use uuid::Uuid;

use crate::usage::{read_profile_limits, ProfileLimits};

const MAX_AUTH_BYTES: usize = 1024 * 1024;
const KEYRING_SERVICE: &str = "multi-codex";

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProfileInput {
    pub name: String,
    pub auth_json: String,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMetadata {
    pub id: String,
    pub name: String,
    pub auth_mode: String,
    #[serde(default)]
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    #[serde(flatten)]
    pub metadata: ProfileMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_tier: Option<String>,
    pub status: RuntimeStatus,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeStatus {
    Idle,
    Running,
    Error,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRuntime {
    pub id: String,
    pub status: RuntimeStatus,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PendingDeviceLogin {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub codex_home: PathBuf,
    root: PathBuf,
    replace_profile_id: Option<String>,
}

#[derive(Clone, Debug)]
struct ProfilePaths {
    codex_home: PathBuf,
    vscode_home: PathBuf,
    desktop_home: PathBuf,
    extensions_dir: PathBuf,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStorageUsage {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub reclaimable_bytes: u64,
    pub running: bool,
    pub breakdown: ProfileStorageBreakdown,
    pub layout: String,
    pub private_catalog_bytes: u64,
    pub private_runtime_bytes: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStorageBreakdown {
    pub codex_bytes: u64,
    pub vscode_bytes: u64,
    pub extensions_bytes: u64,
    pub desktop_bytes: u64,
    pub chat_bytes: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    pub bytes: u64,
    pub reclaimable_bytes: u64,
    pub other_bytes: u64,
    pub profiles: Vec<ProfileStorageUsage>,
    pub shared_extensions_bytes: u64,
    pub shared_chats_bytes: u64,
    pub native_history_bytes: u64,
    pub native_history: crate::native_history::Status,
    pub migration_bytes: u64,
    pub backup_bytes: u64,
}

const RECLAIMABLE_PATHS: &[&[&str]] = &[
    &["vscode-user-data", "CachedExtensionVSIXs"],
    &["vscode-user-data", "Cache"],
    &["vscode-user-data", "CachedData"],
    &["vscode-user-data", "GPUCache"],
    &["vscode-user-data", "Code Cache"],
    &["vscode-user-data", "Crashpad"],
    &["vscode-user-data", "logs"],
    &["codex-home", "cache"],
    &["codex-home", ".tmp"],
    &["codex-home", "tmp"],
    &["codex-home", "log"],
];

#[derive(Default)]
struct RuntimeState {
    statuses: HashMap<String, RuntimeStatus>,
    errors: HashMap<String, String>,
    monitors: HashSet<String>,
}

pub trait SecretStore: Send + Sync + 'static {
    fn set(&self, id: &str, secret: &str) -> Result<()>;
    fn get(&self, id: &str) -> Result<String>;
    fn delete(&self, id: &str) -> Result<()>;
}

pub struct KeyringSecretStore;

#[cfg(any(windows, test))]
#[path = "windows_credentials.rs"]
mod windows_credentials;

impl SecretStore for KeyringSecretStore {
    fn set(&self, id: &str, secret: &str) -> Result<()> {
        #[cfg(windows)]
        return windows_credentials::save(id, secret);
        #[cfg(not(windows))]
        keyring::Entry::new(KEYRING_SERVICE, id)
            .and_then(|entry| entry.set_password(secret))
            .map_err(|_| "The system credential store could not save this credential".to_string())
    }

    fn get(&self, id: &str) -> Result<String> {
        #[cfg(windows)]
        return windows_credentials::load(id);
        #[cfg(not(windows))]
        keyring::Entry::new(KEYRING_SERVICE, id)
            .and_then(|entry| entry.get_password())
            .map_err(|_| "The system credential store could not read this credential".to_string())
    }

    fn delete(&self, id: &str) -> Result<()> {
        #[cfg(windows)]
        return windows_credentials::remove(id);
        #[cfg(not(windows))]
        {
            let entry = keyring::Entry::new(KEYRING_SERVICE, id)
                .map_err(|_| "The system credential store is unavailable".to_string())?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(_) => {
                    Err("The system credential store could not delete this credential".to_string())
                }
            }
        }
    }
}

pub trait AuthRecognizer: Send + Sync + 'static {
    fn recognize(&self, auth_json: &str) -> Result<()>;
}

pub struct CodexCliRecognizer;

impl AuthRecognizer for CodexCliRecognizer {
    fn recognize(&self, auth_json: &str) -> Result<()> {
        let temp = tempfile::Builder::new()
            .prefix("multi-codex-validation-")
            .tempdir()
            .map_err(|error| format!("Could not create a validation directory: {error}"))?;
        set_owner_only_dir(temp.path())?;
        write_private_file(&temp.path().join("auth.json"), auth_json.as_bytes())?;
        write_codex_config(temp.path())?;

        let codex = resolve_codex_command()?;
        let output = crate::process::output(
            crate::process::isolated_codex_home(&mut Command::new(codex), temp.path())
                .args(["login", "status"]),
            Duration::from_secs(20),
        )
        .map_err(|_| "Codex CLI could not validate the account within 20 seconds".to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err("Codex did not recognize this auth JSON as a logged-in account".to_string())
        }
    }
}

pub struct ProfileService<S: SecretStore, R: AuthRecognizer> {
    data_root: PathBuf,
    global_codex_home: PathBuf,
    secrets: Arc<S>,
    recognizer: Arc<R>,
    runtime: Arc<Mutex<RuntimeState>>,
    chat_plans: Mutex<HashMap<String, crate::chat_cleanup::ChatPlan>>,
    managed_bridge: Mutex<Option<PathBuf>>,
}

impl<S: SecretStore, R: AuthRecognizer> ProfileService<S, R> {
    pub fn new(
        data_root: PathBuf,
        global_codex_home: PathBuf,
        _extensions_dir: PathBuf,
        secrets: S,
        recognizer: R,
    ) -> Result<Self> {
        ensure_private_dir(&data_root)?;
        let canonical_data = fs::canonicalize(&data_root)
            .map_err(|error| format!("Could not resolve app data directory: {error}"))?;
        if let Ok(canonical_global) = fs::canonicalize(&global_codex_home) {
            if canonical_data == canonical_global
                || canonical_data.starts_with(&canonical_global)
                || canonical_global.starts_with(&canonical_data)
            {
                return Err("Multi Codex data must be outside the default Codex home".to_string());
            }
        }
        ensure_private_dir(&data_root.join("profiles"))?;
        let service = Self {
            data_root,
            global_codex_home,
            secrets: Arc::new(secrets),
            recognizer: Arc::new(recognizer),
            runtime: Arc::new(Mutex::new(RuntimeState::default())),
            chat_plans: Mutex::new(HashMap::new()),
            managed_bridge: Mutex::new(None),
        };
        Ok(service)
    }

    pub fn list_profile_metadata(&self) -> Result<Vec<ProfileMetadata>> {
        self.load_metadata()
    }

    pub fn list_profiles(&self) -> Result<Vec<ProfileView>> {
        let mut profiles = self.load_metadata()?;
        profiles.sort_by_key(|profile| std::cmp::Reverse(profile.updated_at));
        let (statuses, errors) = {
            let runtime = self
                .runtime
                .lock()
                .map_err(|_| "Runtime state is unavailable")?;
            (runtime.statuses.clone(), runtime.errors.clone())
        };
        let mut views = Vec::with_capacity(profiles.len());
        for metadata in profiles {
            let paths = self.profile_paths(&metadata.id)?;
            let detected = profile_process_running(&paths.vscode_home)
                || profile_process_running(&paths.desktop_home)
                || profile_process_running(&paths.codex_home)
                || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                    &self.data_root,
                    &metadata.id,
                )?
                || self.extension_is_running(&metadata.id)?;
            let status = statuses
                .get(&metadata.id)
                .copied()
                .filter(|status| *status != RuntimeStatus::Running || detected)
                .unwrap_or(if detected {
                    RuntimeStatus::Running
                } else {
                    RuntimeStatus::Idle
                });
            let error = errors.get(&metadata.id).cloned();
            // Avoid a system-keyring round trip on every UI poll. The durable profile credential
            // is also the freshest copy because Codex writes token refreshes into this file.
            let account_tier = self
                .read_persisted_profile_credential(&metadata.id)
                .ok()
                .flatten()
                .and_then(|secret| account_tier_from_auth(&secret));
            views.push(ProfileView {
                metadata,
                account_tier,
                status,
                error,
            });
        }
        Ok(views)
    }

    pub fn add_profile(&self, input: SaveProfileInput) -> Result<ProfileView> {
        let name = validate_name(&input.name)?;
        let notes = validate_notes(input.notes)?;
        let auth_mode = validate_auth_structure(&input.auth_json)?;
        self.recognizer.recognize(&input.auth_json)?;
        let _write_lock = self.metadata_write_lock()?;
        let mut profiles = self.load_metadata()?;
        ensure_unique_name(&profiles, &name, None)?;
        let now = Utc::now();
        let metadata = ProfileMetadata {
            id: Uuid::new_v4().to_string(),
            name,
            auth_mode,
            notes,
            created_at: now,
            updated_at: now,
        };
        self.secrets.set(&metadata.id, &input.auth_json)?;
        if let Err(error) = self.persist_profile_credential(&metadata.id, &input.auth_json) {
            let _ = self.secrets.delete(&metadata.id);
            return Err(error);
        }
        profiles.push(metadata.clone());
        if let Err(error) = self.save_metadata(&profiles) {
            let _ = self.secrets.delete(&metadata.id);
            if let Ok(paths) = self.profile_paths(&metadata.id) {
                let _ = remove_managed_tree(
                    &self.data_root,
                    paths.codex_home.parent().unwrap_or(&paths.codex_home),
                );
            }
            return Err(error);
        }
        Ok(ProfileView {
            metadata,
            account_tier: account_tier_from_auth(&input.auth_json),
            status: RuntimeStatus::Idle,
            error: None,
        })
    }

    pub fn import_current(&self, name: String, notes: Option<String>) -> Result<ProfileView> {
        let auth_path = self.global_codex_home.join("auth.json");
        let metadata = fs::symlink_metadata(&auth_path)
            .map_err(|_| "The current Codex auth file could not be read".to_string())?;
        if !metadata.file_type().is_file() || crate::managed_files::is_link(&metadata) {
            return Err("The current Codex auth path is not a regular file".to_string());
        }
        if metadata.len() as usize > MAX_AUTH_BYTES {
            return Err("The current Codex auth file is too large".to_string());
        }
        let auth_json = fs::read_to_string(&auth_path)
            .map_err(|_| "The current Codex auth file could not be read".to_string())?;
        self.add_profile(SaveProfileInput {
            name,
            auth_json,
            notes,
        })
    }

    pub fn prepare_device_login(
        &self,
        name: String,
        notes: Option<String>,
    ) -> Result<PendingDeviceLogin> {
        let name = validate_name(&name)?;
        let notes = validate_notes(notes)?;
        ensure_unique_name(&self.load_metadata()?, &name, None)?;
        let id = Uuid::new_v4().to_string();
        let root = self.data_root.join("device-logins").join(&id);
        let codex_home = root.join("codex-home");
        ensure_private_managed_dir(&self.data_root, &codex_home)?;
        write_codex_config(&codex_home)?;
        Ok(PendingDeviceLogin {
            id,
            name,
            notes,
            codex_home,
            root,
            replace_profile_id: None,
        })
    }

    pub fn prepare_profile_reauthentication(&self, profile_id: &str) -> Result<PendingDeviceLogin> {
        validate_id(profile_id)?;
        if self.is_running(profile_id)? {
            return Err("Close this profile's app window before signing in again".to_string());
        }
        let profile = self
            .load_metadata()?
            .into_iter()
            .find(|profile| profile.id == profile_id)
            .ok_or_else(|| "Profile not found".to_string())?;
        let id = Uuid::new_v4().to_string();
        let root = self.data_root.join("device-logins").join(&id);
        let codex_home = root.join("codex-home");
        ensure_private_managed_dir(&self.data_root, &codex_home)?;
        write_codex_config(&codex_home)?;
        Ok(PendingDeviceLogin {
            id,
            name: profile.name,
            notes: profile.notes,
            codex_home,
            root,
            replace_profile_id: Some(profile_id.to_string()),
        })
    }

    pub fn finish_device_login(&self, pending: PendingDeviceLogin) -> Result<ProfileView> {
        let auth_json = fs::read_to_string(pending.codex_home.join("auth.json"))
            .map_err(|_| "The browser sign-in did not create a credential".to_string())?;
        let result = if let Some(profile_id) = &pending.replace_profile_id {
            self.update_profile(
                profile_id,
                pending.name.clone(),
                Some(auth_json),
                pending.notes.clone(),
            )
        } else {
            self.add_profile(SaveProfileInput {
                name: pending.name.clone(),
                auth_json,
                notes: pending.notes.clone(),
            })
        };
        let cleanup = remove_managed_tree(&self.data_root, &pending.root);
        match (result, cleanup) {
            (Ok(profile), Ok(())) => Ok(profile),
            (Ok(_), Err(error)) => Err(error),
            (Err(error), _) => Err(error),
        }
    }

    pub fn abandon_device_login(&self, pending: PendingDeviceLogin) -> Result<()> {
        remove_managed_tree(&self.data_root, &pending.root)
    }

    pub fn update_profile(
        &self,
        id: &str,
        name: String,
        auth_json: Option<String>,
        notes: Option<String>,
    ) -> Result<ProfileView> {
        validate_id(id)?;
        let _write_lock = self.metadata_write_lock()?;
        if self.is_running(id)? {
            return Err("Close this profile's app window before editing it".to_string());
        }
        let name = validate_name(&name)?;
        let notes = validate_notes(notes)?;
        let mut profiles = self.load_metadata()?;
        ensure_unique_name(&profiles, &name, Some(id))?;
        let index = profiles
            .iter()
            .position(|profile| profile.id == id)
            .ok_or_else(|| "Profile not found".to_string())?;
        let previous_secret = if auth_json.is_some() {
            Some(self.secrets.get(id)?)
        } else {
            None
        };
        let previous_file_auth = if auth_json.is_some() {
            self.read_persisted_profile_credential(id)?
        } else {
            None
        };
        let auth_mode = if let Some(ref value) = auth_json {
            let mode = validate_auth_structure(value)?;
            self.recognizer.recognize(value)?;
            self.secrets.set(id, value)?;
            if let Err(error) = self.persist_profile_credential(id, value) {
                if let Some(previous) = &previous_secret {
                    let _ = self.secrets.set(id, previous);
                }
                return Err(error);
            }
            mode
        } else {
            profiles[index].auth_mode.clone()
        };
        profiles[index].name = name;
        profiles[index].auth_mode = auth_mode;
        profiles[index].notes = notes;
        profiles[index].updated_at = Utc::now();
        let metadata = profiles[index].clone();
        if let Err(error) = self.save_metadata(&profiles) {
            if let Some(previous) = previous_secret {
                let _ = self.secrets.set(id, &previous);
            }
            match previous_file_auth {
                Some(previous) => {
                    let _ = self.persist_profile_credential(id, &previous);
                }
                None if auth_json.is_some() => {
                    if let Ok(paths) = self.profile_paths(id) {
                        let _ = remove_private_file(&paths.codex_home.join("auth.json"));
                    }
                }
                None => {}
            }
            return Err(error);
        }
        Ok(ProfileView {
            metadata,
            account_tier: self
                .secrets
                .get(id)
                .ok()
                .and_then(|secret| account_tier_from_auth(&secret)),
            status: RuntimeStatus::Idle,
            error: None,
        })
    }

    pub fn delete_profile(&self, id: &str) -> Result<()> {
        validate_id(id)?;
        let _write_lock = self.metadata_write_lock()?;
        if self.is_running(id)? {
            return Err("Close this profile's app window before deleting it".to_string());
        }
        let mut profiles = self.load_metadata()?;
        if !profiles.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".to_string());
        }
        let paths = self.profile_paths(id)?;
        let profile_root = paths.codex_home.parent().unwrap_or(&paths.codex_home);
        // Validate the directory before changing the saved account or keyring. A
        // linked profile must never cause another profile's files to be deleted.
        validate_managed_tree(&self.data_root, profile_root)?;
        let previous_profiles = profiles.clone();
        // A reopened process may not have materialized this account into its
        // credential store yet. Keep the persisted credential for rollback and
        // still allow removal of signed-out accounts with no stored secret.
        let previous_secret = self
            .secrets
            .get(id)
            .ok()
            .or_else(|| read_persisted_credential(&paths.codex_home.join("auth.json")).ok());
        self.secrets.delete(id)?;
        profiles.retain(|profile| profile.id != id);
        if let Err(error) = self.save_metadata(&profiles) {
            if let Some(secret) = &previous_secret {
                let _ = self.secrets.set(id, secret);
            }
            return Err(error);
        }
        #[cfg(target_os = "macos")]
        {
            remove_macos_vscode_alias(&paths.vscode_home, id);
            remove_macos_standalone_aliases(&paths, id);
        }
        if let Err(error) = remove_managed_tree(&self.data_root, profile_root) {
            let secret_restored = previous_secret
                .as_ref()
                .map_or(true, |secret| self.secrets.set(id, secret).is_ok());
            let metadata_restored = self.save_metadata(&previous_profiles).is_ok();
            return Err(if secret_restored && metadata_restored {
                error
            } else {
                format!("{error}; the account record could not be fully restored")
            });
        }
        let mut runtime = self
            .runtime
            .lock()
            .map_err(|_| "Runtime state is unavailable")?;
        runtime.statuses.remove(id);
        runtime.errors.remove(id);
        Ok(())
    }

    fn require_isolated_native_history(&self, action: &str) -> Result<()> {
        if self.native_history_status()? != crate::native_history::Status::Isolated {
            return Err(format!("Shared native history is configured. {action} requires a profile with private history."));
        }
        Ok(())
    }

    pub fn native_history_status(&self) -> Result<crate::native_history::Status> {
        crate::native_history::status(&self.data_root)
    }

    pub fn enable_native_history(&self) -> Result<crate::native_history::Status> {
        let _write_lock = self.metadata_write_lock()?;
        self.enable_native_history_locked()
    }

    fn enable_native_history_locked(&self) -> Result<crate::native_history::Status> {
        if self.native_history_status()? == crate::native_history::Status::Enabled {
            return Ok(crate::native_history::Status::Enabled);
        }
        let profiles = self.load_metadata()?;
        let layouts = crate::profile_layout::LayoutStore::open(&self.data_root)?;
        for profile in &profiles {
            if layouts.record(&profile.id)?.is_some_and(|layout| {
                !matches!(layout.phase, crate::profile_layout::LayoutPhase::RolledBack)
            }) {
                return Err("Recover or roll back the VS Code shared storage layout before enabling native history. Its library is kept.".into());
            }
        }
        let homes = profiles
            .iter()
            .map(|profile| {
                self.profile_paths(&profile.id)
                    .map(|paths| paths.codex_home)
            })
            .collect::<Result<Vec<_>>>()?;
        crate::native_history::enable(&self.data_root, &homes, || {
            self.require_all_native_clients_closed(&profiles)
        })?;
        self.native_history_status()
    }

    pub fn import_accounts_into_t3(&self) -> Result<crate::t3_import::ImportResult> {
        if !crate::t3::can_import() {
            return Err("Install T3 Code on this computer before importing accounts.".into());
        }
        let engine = resolve_interactive_codex_command()?;
        let home = crate::t3_import::t3_home()?;
        let resource = self
            .managed_bridge
            .lock()
            .map_err(|_| "Managed resources unavailable")?
            .clone()
            .ok_or("The packaged T3 provider launcher is unavailable.")?;
        let helper = resource.join("bin").join(if cfg!(windows) {
            "multi-codex-account-helper.exe"
        } else {
            "multi-codex-account-helper"
        });
        let _write_lock = self.metadata_write_lock()?;
        let profiles = self.load_metadata()?;
        crate::t3_import::import(&self.data_root, &home, &profiles, &engine, &helper, || {
            self.enable_native_history_locked().map(|_| ())
        })
    }

    fn require_all_native_clients_closed(&self, profiles: &[ProfileMetadata]) -> Result<()> {
        for profile in profiles {
            let id = &profile.id;
            crate::profile_restore::ensure_ready(&self.data_root, id)?;
            if self.is_running(id)? {
                return Err("Close all managed Codex, VS Code, and T3 Code sessions before changing shared native history.".into());
            }
        }
        Ok(())
    }

    pub fn import_regular_native_history(&self) -> Result<DesktopHistoryImport> {
        let _write_lock = self.metadata_write_lock()?;
        let history = crate::native_history::sqlite_home(&self.data_root)?
            .ok_or("Enable shared native history before importing regular Codex chats.")?;
        self.require_all_native_clients_closed(&self.load_metadata()?)?;
        let backend = crate::launch_targets::bundled_standalone_cli()
            .or_else(|| resolve_codex_command().ok())
            .ok_or("Install the Codex app or CLI before importing its history.")?;
        crate::desktop_history::import(&self.global_codex_home, &history, Some(&backend))
    }

    pub fn launch_cli_profile(&self, id: &str, workspace: &Path) -> Result<()> {
        self.launch_cli_profile_with_terminal(id, workspace, crate::settings::load()?.cli_terminal)
    }

    pub fn launch_cli_profile_with_terminal(
        &self,
        id: &str,
        workspace: &Path,
        terminal: crate::terminals::Terminal,
    ) -> Result<()> {
        let codex = resolve_interactive_codex_command()?;
        self.launch_cli_profile_using_terminal(id, workspace, &codex, terminal)
    }

    #[cfg(test)]
    fn launch_cli_profile_with_command(
        &self,
        id: &str,
        workspace: &Path,
        codex: &Path,
    ) -> Result<()> {
        self.launch_cli_profile_using_terminal(
            id,
            workspace,
            codex,
            crate::settings::load()?.cli_terminal,
        )
    }

    fn launch_cli_profile_using_terminal(
        &self,
        id: &str,
        workspace: &Path,
        codex: &Path,
        preference: crate::terminals::Terminal,
    ) -> Result<()> {
        let _write_lock = self.metadata_write_lock()?;
        crate::profile_restore::ensure_ready(&self.data_root, id)?;
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".into());
        }
        self.current_profile_credential(id)?;
        let workspace = canonical_workspace(workspace)?;
        let paths = self.profile_paths(id)?;
        let shared = crate::native_history::launch_history(&self.data_root, &paths.codex_home)?;
        let history = shared.as_deref().unwrap_or(&paths.codex_home);
        #[cfg(unix)]
        let args = cli_arguments(codex, &paths.codex_home, history, &workspace);
        let (terminal, binary) = crate::terminals::choose(preference)?;
        #[cfg(target_os = "linux")]
        {
            crate::terminals::launch(terminal, &binary, &args, &workspace)
        }
        #[cfg(windows)]
        {
            crate::windows_platform::launch_cli(
                terminal,
                &binary,
                codex,
                &paths.codex_home,
                history,
                &workspace,
            )
        }
        #[cfg(target_os = "macos")]
        {
            if terminal != crate::terminals::Terminal::Terminal {
                return crate::terminals::launch(terminal, &binary, &args, &workspace);
            }
            let shell = args
                .iter()
                .map(|arg| format!("'{}'", arg.replace('\'', "'\\''")))
                .collect::<Vec<_>>()
                .join(" ");
            // Launch Services opens a private command file without requiring
            // Apple Events automation permission. It contains paths, no secrets,
            // and removes itself before executing the isolated CLI.
            let script = paths
                .codex_home
                .join(format!("cli-launch-{}.command", Uuid::new_v4()));
            write_private_file(
                &script,
                format!("#!/bin/sh\nrm -f -- \"$0\"\nexec {shell}\n").as_bytes(),
            )?;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o700))
                .map_err(|_| "Could not prepare the Terminal launch file".to_string())?;
            let output = crate::process::output(
                Command::new("/usr/bin/open")
                    .args(["-a", "Terminal"])
                    .arg(&script),
                Duration::from_secs(10),
            );
            let output = match output {
                Ok(output) => output,
                Err(error) => {
                    let _ = fs::remove_file(&script);
                    return Err(error);
                }
            };
            if !output.status.success() {
                let _ = fs::remove_file(&script);
                return Err("Could not open Terminal for this account.".into());
            }
            Ok(())
        }
    }

    pub fn launch_profile(&self, id: &str, workspace: &Path) -> Result<()> {
        let code = resolve_command("code")?;
        self.launch_profile_with_command(id, workspace, &code)
    }

    fn launch_profile_with_command(&self, id: &str, workspace: &Path, code: &Path) -> Result<()> {
        let _write_lock = self.metadata_write_lock()?;
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".to_string());
        }
        let workspace = canonical_workspace(workspace)?;
        crate::profile_restore::ensure_ready(&self.data_root, id)?;
        let paths = self.profile_paths(id)?;
        ensure_private_managed_dir(&self.data_root, &paths.codex_home)?;
        ensure_private_managed_dir(&self.data_root, &paths.vscode_home)?;
        let shared_catalog =
            crate::profile_layout::LayoutStore::open(&self.data_root)?.selected_catalog(id)?;
        if shared_catalog.is_none() {
            ensure_private_managed_dir(&self.data_root, &paths.extensions_dir)?;
        }
        write_codex_config(&paths.codex_home)?;
        let auth_path = paths.codex_home.join("auth.json");
        self.current_profile_credential(id)?;
        let launch_workspace = create_launch_workspace(
            &self.data_root,
            paths
                .vscode_home
                .parent()
                .ok_or("Profile directory unavailable")?,
            &workspace,
        )?;

        let mut command = build_vscode_command_with(
            code,
            &paths.codex_home,
            &{
                #[cfg(target_os = "macos")]
                {
                    macos_vscode_alias(&paths.vscode_home, id)?
                }
                #[cfg(not(target_os = "macos"))]
                {
                    paths.vscode_home.clone()
                }
            },
            shared_catalog.as_deref().unwrap_or(&paths.extensions_dir),
            &launch_workspace,
        );
        let history = crate::native_history::launch_history(&self.data_root, &paths.codex_home)?;
        if let Some(history) = &history {
            command.env("CODEX_SQLITE_HOME", history);
        }
        if shared_catalog.is_some() {
            command
                .env("MULTI_CODEX_MANAGED_DATA_ROOT", &self.data_root)
                .env("MULTI_CODEX_GLOBAL_HOME", &self.global_codex_home)
                .env(
                    "MULTI_CODEX_BRIDGE_RUNTIME",
                    crate::managed_launch::runtime_home(&self.data_root, id),
                )
                .env("MULTI_CODEX_SHARED_CHATS", "1")
                .env("MULTI_CODEX_PROFILE_ID", id);
        } else {
            for key in [
                "MULTI_CODEX_MANAGED_DATA_ROOT",
                "MULTI_CODEX_GLOBAL_HOME",
                "MULTI_CODEX_BRIDGE_RUNTIME",
                "MULTI_CODEX_SHARED_CHATS",
                "MULTI_CODEX_PROFILE_ID",
            ] {
                command.env_remove(key);
            }
        }
        let child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                if let Some(directory) = launch_workspace.parent() {
                    let _ = remove_managed_tree(&self.data_root, directory);
                }
                let message = format!("Could not launch VS Code: {error}");
                self.set_error(id, message.clone());
                return Err(message);
            }
        };

        {
            let mut runtime = self
                .runtime
                .lock()
                .map_err(|_| "Runtime state is unavailable")?;
            runtime
                .statuses
                .insert(id.to_string(), RuntimeStatus::Running);
            runtime.errors.remove(id);
        }

        // The `code` helper returns after forwarding a window request, so its lifetime does not
        // represent the isolated VS Code window. Reap it separately and monitor the profile's
        // user-data directory instead. The durable auth file stays available for every window.
        std::thread::spawn(move || {
            let mut child = child;
            let _ = child.wait();
        });
        self.start_profile_monitor(id, paths.vscode_home, paths.desktop_home, auth_path)?;
        Ok(())
    }

    pub fn data_directory(&self) -> &Path {
        &self.data_root
    }

    /// Focus/reopen uses the exact same Electron single-instance directory.
    /// Focusing a running account never restores or rewrites its credentials.
    pub fn open_desktop_session(
        &self,
        id: &str,
        thread: Option<&str>,
        workspace: &Path,
    ) -> Result<()> {
        validate_id(id)?;
        if let Some(thread) = thread {
            validate_id(thread)?;
        }
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".into());
        }
        let paths = self.profile_paths(id)?;
        let binary = crate::launch_targets::resolve_standalone()?;
        #[cfg(target_os = "macos")]
        {
            // Electron can rewrite argv after focus/activation. Resolve the
            // main executable and exact user-data environment before deciding
            // this is a cold launch; a live account must never restore auth.
            if let Some(pid) = macos_desktop_pid(&binary, &paths.desktop_home) {
                crate::managed_files::checked(&self.data_root, &paths.desktop_home, false)?;
                return crate::macos_navigation::open(pid, thread);
            }
            if profile_process_running(&paths.desktop_home) {
                return Err(
                    "The account's Codex window is starting or closing. Retry in a moment.".into(),
                );
            }
            return self.launch_standalone_with_thread(id, workspace, &binary, thread);
        }
        #[cfg(not(target_os = "macos"))]
        {
            if !profile_process_running(&paths.desktop_home) {
                return self.launch_standalone_with_thread(id, workspace, &binary, thread);
            }
            let workspace = if workspace.is_dir() {
                canonical_workspace(workspace)?
            } else {
                dirs::home_dir().ok_or("Home directory unavailable")?
            };
            let (codex_home, desktop_home) = (paths.codex_home, paths.desktop_home);
            let mut command =
                build_standalone_command(&binary, &codex_home, &desktop_home, &workspace);
            if let Some(thread) = thread {
                command.arg(format!("codex://threads/{thread}"));
            }
            let mut child = command
                .spawn()
                .map_err(|_| "Could not open the account's Codex chat")?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        }
    }

    fn attach_hud_observer(&self, command: &mut Command, id: &str) -> Result<()> {
        if !matches!(
            crate::desktop_environment::backend(),
            "macos" | "hyprland" | "gnome" | "kde"
        ) {
            return Ok(());
        }
        let resource = self
            .managed_bridge
            .lock()
            .map_err(|_| "Managed resources unavailable")?
            .clone();
        let Some(resource) = resource else {
            return Ok(());
        };
        let helper = resource.join("bin/multi-codex-account-helper");
        let Some(engine) = crate::launch_targets::bundled_standalone_cli() else {
            return Ok(());
        };
        if !is_executable_file(&helper) {
            return Ok(());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = self
                .data_root
                .join("hud/launchers")
                .join(format!("{id}.sh"));
            ensure_private_dir(path.parent().unwrap())?;
            let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "'\"'\"'"));
            let script = format!(
                "#!/bin/sh\nexec {} --hud-proxy {} {} '{}' \"$@\"\n",
                quote(&helper),
                quote(&engine),
                quote(&self.data_root),
                id
            );
            write_private_file(&path, script.as_bytes())?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
                .map_err(|_| "Could not enable Desktop observer")?;
            command.env("CODEX_CLI_PATH", path);
            let mut observer = Command::new(&helper);
            observer
                .arg("--hud-desktop")
                .arg(command.get_program())
                .arg(&self.data_root)
                .arg(id)
                .args(command.get_args());
            for (key, value) in command.get_envs() {
                if let Some(value) = value {
                    observer.env(key, value);
                } else {
                    observer.env_remove(key);
                }
            }
            if let Some(directory) = command.get_current_dir() {
                observer.current_dir(directory);
            }
            observer
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            *command = observer;
        }
        Ok(())
    }

    pub fn launch_t3_profile(&self, id: &str, workspace: &Path) -> Result<()> {
        let binary = crate::t3::resolve()?;
        let codex = resolve_interactive_codex_command()?;
        let _write_lock = self.metadata_write_lock()?;
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".into());
        }
        let workspace = canonical_workspace(workspace)?;
        crate::profile_restore::ensure_ready(&self.data_root, id)?;
        let paths = self.profile_paths(id)?;
        self.current_profile_credential(id)?;
        let home = paths.desktop_home.join("t3");
        // Do not rewrite a running backend's provider configuration.
        if !profile_process_running(&home) {
            crate::t3::prepare(&self.data_root, &home, &paths.codex_home, &codex)?;
        }
        let history = crate::native_history::launch_history(&self.data_root, &paths.codex_home)?;
        let mut command = crate::t3::command(&binary, &home, &paths.codex_home, &workspace);
        if let Some(history) = history {
            command.env("CODEX_SQLITE_HOME", history);
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("Could not launch T3 Code: {error}"))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        self.start_profile_monitor(
            id,
            paths.vscode_home,
            paths.desktop_home,
            paths.codex_home.join("auth.json"),
        )?;
        Ok(())
    }

    pub fn launch_standalone_profile(&self, id: &str, workspace: &Path) -> Result<()> {
        let binary = crate::launch_targets::resolve_standalone()?;
        self.launch_standalone_with_command(id, workspace, &binary)
    }

    fn launch_standalone_with_command(
        &self,
        id: &str,
        workspace: &Path,
        binary: &Path,
    ) -> Result<()> {
        self.launch_standalone_with_thread(id, workspace, binary, None)
    }

    fn launch_standalone_with_thread(
        &self,
        id: &str,
        workspace: &Path,
        binary: &Path,
        thread: Option<&str>,
    ) -> Result<()> {
        let _write_lock = self.metadata_write_lock()?;
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".into());
        }
        let workspace = canonical_workspace(workspace)?;
        crate::profile_restore::ensure_ready(&self.data_root, id)?;
        let paths = self.profile_paths(id)?;
        ensure_private_managed_dir(&self.data_root, &paths.codex_home)?;
        ensure_private_managed_dir(&self.data_root, &paths.desktop_home)?;
        write_codex_config(&paths.codex_home)?;
        self.current_profile_credential(id)?;
        #[cfg(target_os = "macos")]
        let (codex_home, desktop_home) = {
            let uid = unsafe { libc::geteuid() };
            (
                macos_vscode_alias_in(
                    &PathBuf::from(format!("/tmp/multi-codex-codex-{uid}")),
                    &paths.codex_home,
                    id,
                )?,
                macos_vscode_alias_in(
                    &PathBuf::from(format!("/tmp/multi-codex-desktop-{uid}")),
                    &paths.desktop_home,
                    id,
                )?,
            )
        };
        #[cfg(not(target_os = "macos"))]
        let (codex_home, desktop_home) = (paths.codex_home.clone(), paths.desktop_home.clone());
        let shared = crate::native_history::launch_history(&self.data_root, &paths.codex_home)?;
        let mut command = build_standalone_command(binary, &codex_home, &desktop_home, &workspace);
        if let Some(history) = shared {
            command.env("CODEX_SQLITE_HOME", history);
        }
        self.attach_hud_observer(&mut command, id)?;
        if let Some(thread) = thread {
            command.arg(format!("codex://threads/{thread}"));
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("Could not launch the Codex app: {error}"))?;
        {
            let mut runtime = self
                .runtime
                .lock()
                .map_err(|_| "Runtime state is unavailable")?;
            runtime
                .statuses
                .insert(id.to_string(), RuntimeStatus::Running);
            runtime.errors.remove(id);
        }
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        self.start_profile_monitor(
            id,
            paths.vscode_home,
            paths.desktop_home,
            paths.codex_home.join("auth.json"),
        )?;
        Ok(())
    }

    pub fn runtime_status(&self, id: &str) -> Result<ProfileRuntime> {
        validate_id(id)?;
        let paths = self.profile_paths(id)?;
        let detected = profile_process_running(&paths.vscode_home)
            || profile_process_running(&paths.desktop_home)
            || profile_process_running(&paths.codex_home);
        let runtime = self
            .runtime
            .lock()
            .map_err(|_| "Runtime state is unavailable")?;
        let status = runtime.statuses.get(id).copied().unwrap_or(if detected {
            RuntimeStatus::Running
        } else {
            RuntimeStatus::Idle
        });
        Ok(ProfileRuntime {
            id: id.to_string(),
            status,
            error: runtime.errors.get(id).cloned(),
        })
    }

    pub fn check_profile_limits(&self, id: &str) -> Result<ProfileLimits> {
        validate_id(id)?;
        let profile = self
            .load_metadata()?
            .into_iter()
            .find(|profile| profile.id == id)
            .ok_or_else(|| "Profile not found".to_string())?;
        if !profile.auth_mode.eq_ignore_ascii_case("chatgpt") {
            return Err("Live limits are available only for ChatGPT accounts".to_string());
        }
        // Usage can rotate tokens. Reuse extension locks so another client
        // cannot refresh, replace or delete this account before the child exits.
        let _lease = self.extension_lease(id)?;
        let _credential_lock = self.extension_credential_lock(id)?;
        self.current_profile_credential(id)?;
        let paths = self.profile_paths(id)?;
        let result = read_profile_limits(&paths.codex_home);

        // Codex can refresh and rotate credentials while serving the limits request. Always copy
        // that durable result back to the keyring, even when the limits request itself failed.
        if let Ok(refreshed) = read_persisted_credential(&paths.codex_home.join("auth.json")) {
            self.secrets.set(id, &refreshed)?;
        }
        result
    }

    pub fn storage_usage(&self) -> Result<StorageUsage> {
        let inventory = crate::storage_inventory::Inventory::scan(&self.data_root)
            .map_err(|_| "Could not measure allocated app storage")?;
        let bytes = inventory.total();
        let mut profile_bytes = 0_u64;
        let mut reclaimable_bytes = 0_u64;
        let mut profiles = Vec::new();
        for profile in self.load_metadata()? {
            let root = self.data_root.join("profiles").join(&profile.id);
            let size = if root.exists() {
                inventory.under(&root)
            } else {
                0
            };
            let cache_roots: Vec<_> = RECLAIMABLE_PATHS
                .iter()
                .map(|parts| {
                    parts
                        .iter()
                        .fold(root.clone(), |path, part| path.join(part))
                })
                .collect();
            let reclaimable = if self.is_running(&profile.id)? {
                0
            } else {
                inventory.reclaimable(&cache_roots)
            };
            let size_if_present = |path: PathBuf| -> Result<u64> { Ok(inventory.under(&path)) };
            let breakdown = ProfileStorageBreakdown {
                codex_bytes: size_if_present(root.join("codex-home"))?,
                vscode_bytes: size_if_present(root.join("vscode-user-data"))?,
                extensions_bytes: size_if_present(root.join("vscode-extensions"))?,
                desktop_bytes: size_if_present(root.join("desktop-data"))?,
                chat_bytes: size_if_present(root.join("codex-home/sessions"))?
                    + size_if_present(root.join("codex-home/archived_sessions"))?,
            };
            let running = self.is_running(&profile.id)?;
            profile_bytes = profile_bytes.saturating_add(size);
            reclaimable_bytes = reclaimable_bytes.saturating_add(reclaimable);
            profiles.push(ProfileStorageUsage {
                id: profile.id.clone(),
                name: profile.name,
                bytes: size,
                reclaimable_bytes: reclaimable,
                running,
                breakdown,
                layout: if crate::profile_restore::record(&self.data_root, &profile.id)?
                    .is_some_and(|record| record.phase != "complete")
                {
                    "needsRestore".into()
                } else {
                    crate::profile_layout::LayoutStore::open(&self.data_root)?
                        .record(&profile.id)?
                        .map(|record| match record.phase {
                            crate::profile_layout::LayoutPhase::Committed => "shared",
                            crate::profile_layout::LayoutPhase::RolledBack => "legacy",
                            _ => "needsRecovery",
                        })
                        .unwrap_or("legacy")
                        .into()
                },
                private_catalog_bytes: size_if_present(root.join("extension-catalogs"))?,
                private_runtime_bytes: size_if_present(root.join("bridge-runtime"))?,
            });
        }
        profiles.sort_by_key(|profile| std::cmp::Reverse(profile.bytes));
        let size_if_present = |path: PathBuf| -> Result<u64> { Ok(inventory.under(&path)) };
        let shared_extensions_bytes = size_if_present(self.data_root.join("shared-vscode"))?;
        let shared_chats_bytes = size_if_present(self.data_root.join("shared-chats"))?;
        let native_history_bytes =
            size_if_present(self.data_root.join(crate::native_history::DIRECTORY))?;
        let migration_bytes = size_if_present(self.data_root.join("migrations"))?;
        let backups = self
            .data_root
            .parent()
            .ok_or("Backup parent is unavailable")?
            .join("multi-codex-backups");
        let backup_bytes = if backups.exists() {
            crate::storage_inventory::Inventory::scan(&backups)
                .map_err(|_| "Could not measure backup storage")?
                .total()
        } else {
            0
        };
        Ok(StorageUsage {
            bytes,
            reclaimable_bytes,
            other_bytes: bytes
                .saturating_sub(profile_bytes)
                .saturating_sub(shared_extensions_bytes)
                .saturating_sub(shared_chats_bytes)
                .saturating_sub(native_history_bytes)
                .saturating_sub(migration_bytes),
            profiles,
            shared_extensions_bytes,
            shared_chats_bytes,
            native_history_bytes,
            native_history: self.native_history_status()?,
            migration_bytes,
            backup_bytes,
        })
    }

    pub fn clear_profile_cache(&self, id: &str) -> Result<u64> {
        let _write_lock = self.metadata_write_lock()?;
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".to_string());
        }
        if self.is_running(id)? {
            return Err("Close this profile's app windows before clearing its cache".to_string());
        }
        let root = self.data_root.join("profiles").join(id);
        let cache_roots: Vec<_> = RECLAIMABLE_PATHS
            .iter()
            .map(|parts| {
                parts
                    .iter()
                    .fold(root.clone(), |path, part| path.join(part))
            })
            .collect();
        let reclaimed = crate::storage_inventory::Inventory::scan(&self.data_root)
            .map_err(|_| "Could not measure clearable cache")?
            .reclaimable(&cache_roots);
        for components in RECLAIMABLE_PATHS {
            let path = components
                .iter()
                .fold(root.clone(), |path, component| path.join(component));
            remove_managed_tree(&self.data_root, &path)?;
        }
        Ok(reclaimed)
    }

    // Serialize with profile launches, credential refresh, and extension leases.
    // Keep all guards alive until the local app-server has exited.
    fn closed_profile_guard(&self, id: &str, action: &str) -> Result<(File, File, File)> {
        validate_id(id)?;
        let metadata = self.metadata_write_lock()?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".into());
        }
        if self.is_running(id)? {
            return Err(format!(
                "Close this profile's VS Code, Codex Desktop, and CLI sessions before {action}."
            ));
        }
        crate::profile_restore::ensure_ready(&self.data_root, id)?;
        let paths = self.profile_paths(id)?;
        ensure_private_managed_dir(&self.data_root, &paths.codex_home)?;
        let credential = self.extension_credential_lock(id)?;
        let lease =
            crate::file_security::lock_file(&paths.codex_home.join(".extension-session.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lease)
            .map_err(|_| "This account is in use. Close its sessions before changing storage.")?;
        Ok((metadata, credential, lease))
    }

    pub fn preview_profile_migration(
        &self,
        id: &str,
    ) -> Result<crate::migration::MigrationPreview> {
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".into());
        }
        let store = crate::migration::MigrationStore::open(&self.data_root)?;
        if crate::profile_restore::record(&self.data_root, id)?
            .is_some_and(|record| record.phase != "complete")
        {
            return store.preview_restore(id, self.is_running(id)?);
        }
        store.preview(id, self.is_running(id)?)
    }

    pub fn prepare_shared_extensions(
        &self,
        bridge_package: &Path,
    ) -> Result<crate::shared_vscode::Generation> {
        self.prepare_shared_extensions_with_code(bridge_package, &resolve_command("code")?)
    }
    fn prepare_shared_extensions_with_code(
        &self,
        bridge_package: &Path,
        code: &Path,
    ) -> Result<crate::shared_vscode::Generation> {
        crate::managed_launch::editor_runtime(code)?;
        let store = crate::shared_vscode::ExtensionStore::open(&self.data_root)?;
        store.initialize(code, bridge_package, || {
            let _guard = self.metadata_write_lock()?;
            for profile in self.load_metadata()? {
                let layout = crate::profile_layout::LayoutStore::open(&self.data_root)?.record(&profile.id)?;
                if layout.is_some_and(|record| record.phase == crate::profile_layout::LayoutPhase::Committed) && self.is_running(&profile.id)? {
                    return Err("Close managed profile sessions before publishing editor extension maintenance".into());
                }
            }
            Ok(())
        })
    }

    pub fn migrate_profile_shared_storage(
        &self,
        id: &str,
        bridge_package: &Path,
    ) -> Result<crate::profile_layout::LayoutRecord> {
        self.migrate_profile_shared_storage_with_code(id, bridge_package, &resolve_command("code")?)
    }
    fn migrate_profile_shared_storage_with_code(
        &self,
        id: &str,
        bridge_package: &Path,
        code: &Path,
    ) -> Result<crate::profile_layout::LayoutRecord> {
        validate_id(id)?;
        self.require_isolated_native_history("setting up the VS Code shared storage layout")?;
        let layouts = crate::profile_layout::LayoutStore::open(&self.data_root)?;
        if let Some(record) = layouts.record(id)? {
            if record.phase != crate::profile_layout::LayoutPhase::Committed
                && record.phase != crate::profile_layout::LayoutPhase::RolledBack
            {
                return Err("Recover the interrupted storage migration before retrying".into());
            }
        }
        {
            let _guards =
                self.closed_profile_guard(id, "retaining stale runtime entries before migration")?;
            crate::migration_runtime::retain(&self.data_root, id)?;
        }
        let preview = self.preview_profile_migration(id)?;
        if preview.running {
            return Err("Close this profile's sessions before migrating its storage".into());
        }
        if !preview.external_links.is_empty() {
            return Err("Linked profile entries need complete recovery coverage before migration; the original layout is retained".into());
        }
        if preview.available_app_bytes < preview.required_app_bytes
            || preview.available_backup_bytes < preview.required_backup_bytes
        {
            return Err("There is not enough free space for the verified backup and migration staging. Current profile data is retained".into());
        }
        let generation = self
            .prepare_shared_extensions_with_code(bridge_package, code)
            .map_err(|error| format!("Shared migration package preparation failed: {error}"))?;
        if let Some(record) = layouts.record(id)? {
            if record.phase == crate::profile_layout::LayoutPhase::Committed
                && record.generation.id == generation.id
                && layouts.selected_catalog(id).is_ok()
            {
                return Ok(record);
            }
        }
        let _guards = self.closed_profile_guard(id, "migrating shared storage")?;
        let profile = self
            .load_metadata()?
            .into_iter()
            .find(|profile| profile.id == id)
            .ok_or("Profile not found")?;
        let paths = self.profile_paths(id)?;
        ensure_private_managed_dir(&self.data_root, &paths.vscode_home.join("User"))?;
        if layouts
            .record(id)?
            .is_none_or(|record| record.phase != crate::profile_layout::LayoutPhase::Committed)
        {
            ensure_private_managed_dir(&self.data_root, &paths.extensions_dir)?;
        }
        let closed = || {
            if profile_process_running(&paths.vscode_home)
                || profile_process_running(&paths.desktop_home)
                || profile_process_running(&paths.codex_home)
                || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                    &self.data_root,
                    id,
                )?
            {
                return Err("A profile client started during migration. Its original data and backup have been retained".into());
            }
            Ok(())
        };
        closed()?;
        let store = crate::shared_vscode::ExtensionStore::open(&self.data_root)?;
        let settings = crate::managed_launch::prepare(
            &self.data_root,
            &self.global_codex_home,
            id,
            &generation,
            code,
        )?;
        let snapshot = crate::migration::MigrationStore::open(&self.data_root)?
            .prepare(
                id,
                &serde_json::to_vec(&profile).map_err(|_| "Could not encode profile metadata")?,
                &closed,
            )
            .map_err(|error| format!("Shared migration backup verification failed: {error}"))?;
        crate::shared_chat_import::import_snapshot(
            &self.data_root,
            &crate::managed_launch::engine(&store, &generation)?,
            &snapshot,
            &closed,
        )
        .map_err(|error| format!("Shared migration history import failed: {error}"))?;
        layouts
            .commit(&snapshot, &generation, &settings, closed)
            .map_err(|error| format!("Shared migration layout activation failed: {error}"))
    }

    pub fn rollback_profile_shared_storage(
        &self,
        id: &str,
    ) -> Result<crate::profile_layout::LayoutRecord> {
        let _guards = self.closed_profile_guard(id, "recovering the legacy layout")?;
        let paths = self.profile_paths(id)?;
        crate::profile_layout::LayoutStore::open(&self.data_root)?.rollback(id, || {
            if profile_process_running(&paths.vscode_home)
                || profile_process_running(&paths.desktop_home)
                || profile_process_running(&paths.codex_home)
                || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                    &self.data_root,
                    id,
                )?
            {
                Err("Close profile clients before completing storage recovery".into())
            } else {
                Ok(())
            }
        })
    }

    pub fn restore_profile_backup(
        &self,
        id: &str,
    ) -> Result<crate::profile_restore::RestoreRecord> {
        self.require_isolated_native_history("restoring a private profile backup")?;
        let pending = crate::profile_restore::record(&self.data_root, id)?
            .is_some_and(|record| record.phase != "complete");
        let (_metadata_guard, profile_guards) = if pending {
            (self.metadata_write_lock()?, None)
        } else {
            let (metadata, credential, session) =
                self.closed_profile_guard(id, "restoring a profile backup")?;
            (metadata, Some((credential, session)))
        };
        let profile_guards = std::cell::RefCell::new(profile_guards);
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Profile not found".into());
        }
        // A new restore already holds the closed-profile session lock. Checking
        // that same lock here would mistake our own guard for a running client.
        if pending && self.is_running(id)? {
            return Err("Close this account's sessions before restoring its backup".into());
        }
        let paths = self.profile_paths(id)?;
        if !pending
            && self.read_persisted_profile_credential(id)?.is_none()
            && !paths.codex_home.join(".multi-codex-signed-out").exists()
        {
            // Materialize the latest keychain credential before staging a restore.
            // Otherwise an older backup auth file could replace a newer login when
            // the current file is missing. Missing keychain access must stop restore.
            self.current_profile_credential(id)?;
        }
        crate::profile_restore::activate_with_before_transition(
            &self.data_root,
            id,
            || {
                if profile_process_running(&paths.vscode_home)
                    || profile_process_running(&paths.desktop_home)
                    || profile_process_running(&paths.codex_home)
                    || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                        &self.data_root,
                        id,
                    )?
                {
                    Err("Close all profile clients before restoring. Current data and shared chats are retained".into())
                } else {
                    Ok(())
                }
            },
            || {
                // Windows refuses a directory move while its children are open.
                // Close only our old-profile handles after the recovery journal is
                // durable; retain the outer metadata guard through the entire swap.
                #[cfg(windows)]
                drop(profile_guards.borrow_mut().take());
                #[cfg(not(windows))]
                let _ = &profile_guards;
                Ok(())
            },
        )
    }

    pub fn stage_profile_restore(&self, id: &str) -> Result<PathBuf> {
        let _guards = self.closed_profile_guard(id, "staging a restore")?;
        let paths = self.profile_paths(id)?;
        let target = self
            .data_root
            .join("migrations/restores")
            .join(Uuid::new_v4().to_string());
        crate::migration::MigrationStore::open(&self.data_root)?.stage_restore(id, &target, || {
            if profile_process_running(&paths.vscode_home) || profile_process_running(&paths.desktop_home) || profile_process_running(&paths.codex_home) {
                return Err("A profile client started; restore remains staged and no current data has been replaced".into());
            }
            Ok(())
        })?;
        Ok(target)
    }

    pub fn prepare_profile_migration(&self, id: &str) -> Result<crate::migration::SnapshotRecord> {
        // Same account/credential/session guards as destructive private-history operations.
        let _guards = self.closed_profile_guard(id, "preparing a migration backup")?;
        crate::migration_runtime::retain(&self.data_root, id)?;
        let profile = self
            .load_metadata()?
            .into_iter()
            .find(|profile| profile.id == id)
            .ok_or("Profile not found")?;
        let paths = self.profile_paths(id)?;
        let closed = || {
            if profile_process_running(&paths.vscode_home)
                || profile_process_running(&paths.desktop_home)
                || profile_process_running(&paths.codex_home)
                || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                    &self.data_root,
                    id,
                )?
            {
                return Err(
                    "A profile client started during backup. Close its sessions and retry".into(),
                );
            }
            Ok(())
        };
        crate::migration::MigrationStore::open(&self.data_root)?.prepare(
            id,
            &serde_json::to_vec(&profile).map_err(|_| "Could not record profile metadata")?,
            closed,
        )
    }

    fn generation_consumers_closed(&self) -> Result<()> {
        for profile in self.load_metadata()? {
            if self.is_running(&profile.id)? {
                return Err(
                    "Close all account sessions before clearing shared package versions".into(),
                );
            }
        }
        Ok(())
    }
    pub fn preview_shared_generations(&self) -> Result<crate::shared_vscode::GenerationCleanup> {
        let _guard = self.metadata_write_lock()?;
        crate::shared_vscode::ExtensionStore::open(&self.data_root)?
            .preview_cleanup(|| self.generation_consumers_closed())
    }
    fn generation_native_consumers_closed(&self) -> Result<()> {
        for profile in self.load_metadata()? {
            let paths = self.profile_paths(&profile.id)?;
            if profile_process_running(&paths.vscode_home)
                || profile_process_running(&paths.desktop_home)
                || profile_process_running(&paths.codex_home)
                || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                    &self.data_root,
                    &profile.id,
                )?
            {
                return Err(
                    "An account client started during package cleanup; retry after it closes"
                        .into(),
                );
            }
        }
        Ok(())
    }
    pub fn clear_shared_generations(
        &self,
        preview: crate::shared_vscode::GenerationCleanup,
    ) -> Result<u64> {
        let _guard = self.metadata_write_lock()?;
        let mut leases = Vec::new();
        for profile in self.load_metadata()? {
            let paths = self.profile_paths(&profile.id)?;
            ensure_private_managed_dir(&self.data_root, &paths.codex_home)?;
            let lease =
                crate::file_security::lock_file(&paths.codex_home.join(".extension-session.lock"))?;
            fs2::FileExt::try_lock_exclusive(&lease)
                .map_err(|_| "An account is active. Check package cleanup again")?;
            leases.push(lease);
        }
        crate::shared_vscode::ExtensionStore::open(&self.data_root)?
            .clear_unused(&preview, || self.generation_native_consumers_closed())
    }

    pub fn preview_legacy_extensions(&self, id: &str) -> Result<crate::legacy_cleanup::Preview> {
        let _guards = self.closed_profile_guard(id, "previewing original extension cleanup")?;
        crate::legacy_cleanup::preview(&self.data_root, id)
    }
    pub fn clear_legacy_extensions(&self, id: &str, token: &str) -> Result<u64> {
        let _guards = self.closed_profile_guard(id, "clearing original extensions")?;
        let paths = self.profile_paths(id)?;
        crate::legacy_cleanup::clear(&self.data_root, id, token, || {
            if profile_process_running(&paths.vscode_home)
                || profile_process_running(&paths.desktop_home)
                || profile_process_running(&paths.codex_home)
                || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                    &self.data_root,
                    id,
                )?
            {
                Err("Close this profile's sessions before clearing original extensions".into())
            } else {
                Ok(())
            }
        })
    }

    pub fn confirm_shared_launch(&self, id: &str) -> Result<()> {
        validate_id(id)?;
        crate::profile_layout::LayoutStore::open(&self.data_root)?.confirm_launch(id)
    }

    pub fn set_managed_bridge(&self, bridge: PathBuf) -> Result<()> {
        *self
            .managed_bridge
            .lock()
            .map_err(|_| "Managed resource state unavailable")? = Some(bridge);
        Ok(())
    }
    pub fn shared_storage_queue(&self) -> Result<crate::shared_storage_queue::Queue> {
        crate::shared_storage_queue::load(&self.data_root)
    }
    pub fn set_shared_storage_enabled(
        &self,
        enabled: bool,
    ) -> Result<crate::shared_storage_queue::Queue> {
        if enabled {
            self.require_isolated_native_history("enabling the VS Code shared storage queue")?;
        }
        let path = self.data_root.join("migrations/sharing-queue.lock");
        let _lock = crate::file_security::exclusive_lock(
            crate::file_security::lock_file(&path)?,
            "Storage queue is busy. Retry when its current account finishes",
        )?;
        let mut queue = self.shared_storage_queue()?;
        queue.enabled = enabled;
        if enabled {
            queue.profiles.retain(|_, status| status.state == "ready");
        }
        crate::shared_storage_queue::save(&self.data_root, &queue)?;
        Ok(queue)
    }
    pub fn process_shared_storage_queue(&self) -> Result<crate::shared_storage_queue::Queue> {
        let mut queue = self.shared_storage_queue()?;
        if !queue.enabled {
            return Ok(queue);
        }
        let path = self.data_root.join("migrations/sharing-queue.lock");
        let _lock = crate::file_security::exclusive_lock(
            crate::file_security::lock_file(&path)?,
            "A storage migration queue is already running",
        )?;
        // Reload the policy under the lock so disabling cannot race a new pass.
        queue = self.shared_storage_queue()?;
        if !queue.enabled {
            return Ok(queue);
        }
        let bridge = self
            .managed_bridge
            .lock()
            .map_err(|_| "Managed resource state unavailable")?
            .clone()
            .ok_or("Managed bridge resource unavailable")?;
        let profiles = self.load_metadata()?;
        queue
            .profiles
            .retain(|id, _| profiles.iter().any(|profile| &profile.id == id));
        for profile in profiles {
            let id = &profile.id;
            if queue.profiles.get(id).is_some_and(|status| {
                status.state == "needsAttention" && status.version == env!("CARGO_PKG_VERSION")
            }) {
                continue;
            }
            if queue
                .profiles
                .get(id)
                .is_some_and(|status| status.state == "ready")
            {
                if crate::profile_layout::LayoutStore::open(&self.data_root)?
                    .catalog_structure(id)
                    .is_ok_and(|catalog| catalog.is_some())
                {
                    continue;
                }
            }
            let (state, reason) = if self.is_running(id)? {
                (
                    "deferred",
                    Some("Close this account's sessions to finish sharing".into()),
                )
            } else {
                match self.migrate_profile_shared_storage(id, &bridge) {
                    Ok(_) => ("ready", None),
                    Err(error)
                        if error.contains("Close managed profile sessions")
                            || error.contains("profile client started")
                            || error.starts_with("Close this profile") =>
                    {
                        ("deferred", Some(error))
                    }
                    Err(error) => ("needsAttention", Some(error)),
                }
            };
            queue.profiles.insert(
                id.clone(),
                crate::shared_storage_queue::Status {
                    state: state.into(),
                    reason,
                    version: env!("CARGO_PKG_VERSION").into(),
                },
            );
            crate::shared_storage_queue::save(&self.data_root, &queue)?;
        }
        Ok(queue)
    }

    pub fn preview_shared_chats(
        &self,
        scope: crate::chat_cleanup::ChatScope,
    ) -> Result<crate::chat_cleanup::ChatPreview> {
        crate::shared_chat_cleanup::preview(&self.data_root, scope)
    }
    pub fn clear_shared_chats(
        &self,
        token: &str,
    ) -> Result<crate::shared_chat_cleanup::CleanupResult> {
        let _guard = self.metadata_write_lock()?;
        crate::shared_chat_cleanup::clear(&self.data_root, token)
    }

    pub fn import_desktop_history(&self, id: &str) -> Result<DesktopHistoryImport> {
        let backend = crate::launch_targets::bundled_standalone_cli()
            .ok_or("Install a supported Codex Desktop before importing its history")?;
        self.import_desktop_history_with_backend(id, Some(&backend))
    }

    fn import_desktop_history_with_backend(
        &self,
        id: &str,
        backend: Option<&Path>,
    ) -> Result<DesktopHistoryImport> {
        let _guards = self.closed_profile_guard(id, "importing Desktop history")?;
        self.require_isolated_native_history("importing regular Codex history into one account")?;
        let home = self.profile_paths(id)?.codex_home;
        crate::desktop_history::import(&self.global_codex_home, &home, backend)
    }

    pub fn preview_profile_chats(
        &self,
        id: &str,
        scope: crate::chat_cleanup::ChatScope,
    ) -> Result<crate::chat_cleanup::ChatPreview> {
        let _guards = self.closed_profile_guard(id, "clearing chats")?;
        self.require_isolated_native_history("clearing one account’s native chats")?;
        let home = self.profile_paths(id)?.codex_home;
        let plan = crate::chat_cleanup::preview(&resolve_codex_command()?, &home, id, scope)?;
        let preview = plan.preview.clone();
        let directory = self.data_root.join("chat-cleanup-previews");
        crate::managed_files::directory(&self.data_root, &directory)?;
        plan.save(&directory.join(format!("{}.json", preview.token)))?;
        let mut plans = self
            .chat_plans
            .lock()
            .map_err(|_| "Chat cleanup state is unavailable")?;
        plans.retain(|_, existing| !existing.expired() && existing.profile_id != id);
        if plans.len() >= 32 {
            plans.clear();
        }
        plans.insert(preview.token.clone(), plan);
        Ok(preview)
    }

    pub fn clear_profile_chats(
        &self,
        id: &str,
        token: &str,
    ) -> Result<crate::chat_cleanup::ChatCleanupResult> {
        let _guards = self.closed_profile_guard(id, "clearing chats")?;
        self.require_isolated_native_history("clearing one account’s native chats")?;
        let token_id = Uuid::parse_str(token).map_err(|_| "Invalid deletion preview token")?;
        if token_id.to_string() != token {
            return Err("Invalid deletion preview token".into());
        }
        let directory = self.data_root.join("chat-cleanup-previews");
        crate::managed_files::directory(&self.data_root, &directory)?;
        let path = crate::managed_files::checked(
            &self.data_root,
            &directory.join(format!("{token}.json")),
            false,
        )?;
        let plan = crate::chat_cleanup::ChatPlan::load(&path)?;
        if plan.profile_id != id || plan.expired() {
            return Err(
                "The deletion preview expired or belongs to another profile. Check it again."
                    .into(),
            );
        }
        fs::remove_file(&path).map_err(|_| "Could not consume deletion preview")?;
        self.chat_plans
            .lock()
            .map_err(|_| "Chat cleanup state unavailable")?
            .remove(token);
        crate::chat_cleanup::clear(
            &resolve_codex_command()?,
            &self.profile_paths(id)?.codex_home,
            plan,
        )
    }

    fn load_metadata(&self) -> Result<Vec<ProfileMetadata>> {
        read_metadata(&self.data_root.join("profiles.json"))
    }

    fn metadata_write_lock(&self) -> Result<File> {
        let path = self.data_root.join(".profiles.lock");
        if let Ok(metadata) = fs::symlink_metadata(&path) {
            if !metadata.is_file() || crate::managed_files::is_link(&metadata) {
                return Err("Account lock must be a regular file".into());
            }
        }
        let file = crate::file_security::lock_file(&path)?;
        fs2::FileExt::lock_exclusive(&file).map_err(|_| "Could not lock account changes")?;
        Ok(file)
    }

    pub fn extension_credential(&self, id: &str) -> Result<String> {
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Account not found".into());
        }
        self.current_profile_credential(id)
    }

    pub fn extension_lease(&self, id: &str) -> Result<File> {
        let _write_lock = self.metadata_write_lock()?;
        // A restore may start while this caller waits for the metadata lock.
        crate::profile_restore::ensure_ready(&self.data_root, id)?;
        validate_id(id)?;
        if !self.load_metadata()?.iter().any(|profile| profile.id == id) {
            return Err("Account not found".into());
        }
        let paths = self.profile_paths(id)?;
        ensure_private_managed_dir(&self.data_root, &paths.codex_home)?;
        let path = paths.codex_home.join(".extension-session.lock");
        if let Ok(metadata) = fs::symlink_metadata(&path) {
            if !metadata.is_file() || crate::managed_files::is_link(&metadata) {
                return Err("Extension lease must be a regular file".into());
            }
        }
        let file = crate::file_security::lock_file(&path)?;
        fs2::FileExt::lock_shared(&file)
            .map_err(|_| "Could not protect the active extension account")?;
        Ok(file)
    }

    fn extension_is_running(&self, id: &str) -> Result<bool> {
        let path = self
            .profile_paths(id)?
            .codex_home
            .join(".extension-session.lock");
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Ok(metadata) if metadata.is_file() && !crate::managed_files::is_link(&metadata) => {}
            _ => return Err("Extension lease must be a regular file".into()),
        }
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|_| "Could not inspect extension account lease")?;
        Ok(fs2::FileExt::try_lock_exclusive(&file).is_err())
    }

    pub fn extension_credential_lock(&self, id: &str) -> Result<File> {
        validate_id(id)?;
        let path = self
            .profile_paths(id)?
            .codex_home
            .join(".extension-credential.lock");
        if let Ok(metadata) = fs::symlink_metadata(&path) {
            if !metadata.is_file() || crate::managed_files::is_link(&metadata) {
                return Err("Credential lock must be a regular file".into());
            }
        }
        let file = crate::file_security::lock_file(&path)?;
        fs2::FileExt::try_lock_exclusive(&file)
            .map_err(|_| "Another window is refreshing this account. Retry in a moment.")?;
        Ok(file)
    }

    fn save_metadata(&self, profiles: &[ProfileMetadata]) -> Result<()> {
        atomic_write_metadata(&self.data_root, profiles)
    }

    fn profile_paths(&self, id: &str) -> Result<ProfilePaths> {
        validate_id(id)?;
        let base = self.data_root.join("profiles").join(id);
        if base == self.global_codex_home || base.starts_with(&self.global_codex_home) {
            return Err("Refusing to use the default Codex home".to_string());
        }
        Ok(ProfilePaths {
            codex_home: base.join("codex-home"),
            vscode_home: base.join("vscode-user-data"),
            desktop_home: base.join("desktop-data"),
            extensions_dir: base.join("vscode-extensions"),
        })
    }

    pub fn vscode_home(&self, id: &str) -> Result<PathBuf> {
        Ok(self.profile_paths(id)?.vscode_home)
    }

    pub fn codex_home(&self, id: &str) -> Result<PathBuf> {
        Ok(self.profile_paths(id)?.codex_home)
    }

    pub fn desktop_home(&self, id: &str) -> Result<PathBuf> {
        Ok(self.profile_paths(id)?.desktop_home)
    }

    fn is_running(&self, id: &str) -> Result<bool> {
        let paths = self.profile_paths(id)?;
        if profile_process_running(&paths.vscode_home)
            || profile_process_running(&paths.desktop_home)
            || profile_process_running(&paths.codex_home)
            || crate::shared_chat_leases::ThreadLeases::profile_has_live_writer(
                &self.data_root,
                id,
            )?
            || self.extension_is_running(id)?
        {
            return Ok(true);
        }
        let runtime = self
            .runtime
            .lock()
            .map_err(|_| "Runtime state is unavailable")?;
        Ok(matches!(
            runtime.statuses.get(id),
            Some(RuntimeStatus::Running)
        ))
    }

    fn persist_profile_credential(&self, id: &str, credential: &str) -> Result<()> {
        validate_id(id)?;
        validate_auth_structure(credential)?;
        let paths = self.profile_paths(id)?;
        ensure_private_managed_dir(&self.data_root, &paths.codex_home)?;
        write_codex_config(&paths.codex_home)?;
        let auth_path = paths.codex_home.join("auth.json");
        match fs::symlink_metadata(&auth_path) {
            Ok(metadata) if crate::managed_files::is_link(&metadata) || !metadata.is_file() => {
                return Err("The isolated profile credential is not a regular file".to_string());
            }
            Ok(_) | Err(_) => {}
        }
        write_private_file(&auth_path, credential.as_bytes())?;
        remove_private_file(&paths.codex_home.join(".multi-codex-signed-out"))
    }

    fn read_persisted_profile_credential(&self, id: &str) -> Result<Option<String>> {
        validate_id(id)?;
        let auth_path = self.profile_paths(id)?.codex_home.join("auth.json");
        match fs::symlink_metadata(&auth_path) {
            Ok(_) => read_persisted_credential(&auth_path).map(Some),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("Could not inspect the isolated profile credential".to_string()),
        }
    }

    fn current_profile_credential(&self, id: &str) -> Result<String> {
        crate::profile_restore::ensure_ready(&self.data_root, id)?;
        if let Some(credential) = self.read_persisted_profile_credential(id)? {
            remove_private_file(
                &self
                    .profile_paths(id)?
                    .codex_home
                    .join(".multi-codex-signed-out"),
            )?;
            self.secrets.set(id, &credential)?;
            return Ok(credential);
        }
        let paths = self.profile_paths(id)?;
        if paths.codex_home.join(".multi-codex-signed-out").exists()
            || profile_process_running(&paths.desktop_home)
            || profile_process_running(&paths.codex_home)
        {
            return Err("This account is signed out. Sign in again from Edit before launching or checking limits.".into());
        }
        let credential = self.secrets.get(id)?;
        self.persist_profile_credential(id, &credential)?;
        Ok(credential)
    }

    fn start_profile_monitor(
        &self,
        id: &str,
        vscode_home: PathBuf,
        desktop_home: PathBuf,
        auth_path: PathBuf,
    ) -> Result<()> {
        let should_start = {
            let mut runtime = self
                .runtime
                .lock()
                .map_err(|_| "Runtime state is unavailable")?;
            runtime.monitors.insert(id.to_string())
        };
        if !should_start {
            return Ok(());
        }

        let runtime = Arc::clone(&self.runtime);
        let secrets = Arc::clone(&self.secrets);
        let profile_id = id.to_string();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(20);
            let mut detected = false;
            while Instant::now() < deadline {
                if profile_process_running(&vscode_home) || profile_process_running(&desktop_home) {
                    detected = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            if detected {
                while profile_process_running(&vscode_home)
                    || profile_process_running(&desktop_home)
                {
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
            let sync = if detected {
                match read_persisted_credential(&auth_path) {
                    Ok(credential) => secrets.set(&profile_id, &credential),
                    Err(error) => {
                        // Retain the keyring backup, but do not silently resurrect a
                        // deliberate desktop logout during a later usage check.
                        if !auth_path.exists() && desktop_home.exists() {
                            if let Some(home) = auth_path.parent() {
                                let _ = write_private_file(
                                    &home.join(".multi-codex-signed-out"),
                                    b"signed-out\n",
                                );
                            }
                        }
                        Err(error)
                    }
                }
            } else {
                Err("The app did not start an isolated profile window. The saved credential was retained.".to_string())
            };
            if let Ok(mut state) = runtime.lock() {
                state.monitors.remove(&profile_id);
                if let Err(error) = sync {
                    state
                        .statuses
                        .insert(profile_id.clone(), RuntimeStatus::Error);
                    state.errors.insert(profile_id.clone(), error);
                } else {
                    state
                        .statuses
                        .insert(profile_id.clone(), RuntimeStatus::Idle);
                    state.errors.remove(&profile_id);
                }
            }
        });
        Ok(())
    }

    fn set_error(&self, id: &str, message: String) {
        if let Ok(mut runtime) = self.runtime.lock() {
            runtime
                .statuses
                .insert(id.to_string(), RuntimeStatus::Error);
            runtime.errors.insert(id.to_string(), message);
        }
    }
}

fn account_tier_from_auth(auth_json: &str) -> Option<String> {
    let auth = serde_json::from_str::<Value>(auth_json).ok()?;
    let tokens = auth.get("tokens")?.as_object()?;
    for key in ["access_token", "id_token"] {
        let Some(token) = tokens.get(key).and_then(Value::as_str) else {
            continue;
        };
        let Some(payload) = token.split('.').nth(1) else {
            continue;
        };
        let Ok(bytes) = URL_SAFE_NO_PAD.decode(payload) else {
            continue;
        };
        let Ok(claims) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let Some(plan) = claims
            .get("https://api.openai.com/auth")
            .and_then(|auth| auth.get("chatgpt_plan_type"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let tier = match plan.to_ascii_lowercase().as_str() {
            "free" => "Free",
            "plus" => "Plus",
            "pro" => "Pro",
            "go" => "Go",
            "team" => "Team",
            "business" => "Business",
            "enterprise" => "Enterprise",
            _ => continue,
        };
        return Some(tier.to_string());
    }
    None
}

pub fn write_codex_config(codex_home: &Path) -> Result<()> {
    let path = codex_home.join("config.toml");
    let existing = match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() && !crate::managed_files::is_link(&metadata) => {
            fs::read_to_string(&path)
                .map_err(|error| format!("Could not read the profile Codex config: {error}"))?
        }
        Ok(_) => return Err("The profile Codex config is not a regular file".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            "# Managed by Multi Codex. Keep each profile's Codex login isolated.\n".into()
        }
        Err(error) => {
            return Err(format!(
                "Could not inspect the profile Codex config: {error}"
            ))
        }
    };
    let mut config = existing
        .parse::<DocumentMut>()
        .map_err(|error| format!("The profile Codex config is invalid: {error}"))?;
    let updated = if let Some(item) = config.get_mut("cli_auth_credentials_store") {
        if item.as_str() == Some("file") {
            return set_owner_only_file(&path);
        }
        let previous = item
            .as_value_mut()
            .ok_or("The profile Codex credential setting must be a value")?;
        let decoration = previous.decor().clone();
        let mut replacement = TomlValue::from("file");
        *replacement.decor_mut() = decoration;
        *previous = replacement;
        config.to_string()
    } else {
        // Keep a leading user comment block above the managed root-level key.
        // Inserting through DocumentMut would move a file's opening comments below it.
        let mut insert_at = 0;
        for line in existing.split_inclusive('\n') {
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                insert_at += line.len();
            } else {
                break;
            }
        }
        let mut updated = String::with_capacity(existing.len() + 45);
        updated.push_str(&existing[..insert_at]);
        if insert_at > 0 && !updated.ends_with('\n') {
            updated.push('\n');
        }
        updated.push_str("cli_auth_credentials_store = \"file\"\n");
        updated.push_str(&existing[insert_at..]);
        updated
            .parse::<DocumentMut>()
            .map_err(|error| format!("Could not preserve the profile Codex config: {error}"))?;
        updated
    };
    write_private_file(&path, updated.as_bytes())
}

#[cfg(unix)]
fn cli_arguments(codex: &Path, home: &Path, history: &Path, workspace: &Path) -> Vec<String> {
    // Terminal applications may inherit the launcher's credential overrides.
    // Remove those before selecting the account's private homes.
    let mut removed = std::collections::BTreeSet::from([
        "OPENAI_API_KEY".to_string(),
        "OPENAI_BASE_URL".to_string(),
        "OPENAI_ORG_ID".to_string(),
        "OPENAI_ORGANIZATION".to_string(),
        "CODEX_API_KEY".to_string(),
        "CODEX_HOME".to_string(),
        "CODEX_SQLITE_HOME".to_string(),
        "CODEX_ELECTRON_USER_DATA_PATH".to_string(),
        "NODE_OPTIONS".to_string(),
        "ELECTRON_RUN_AS_NODE".to_string(),
    ]);
    removed.extend(env::vars_os().filter_map(|(key, _)| {
        let name = key.to_string_lossy();
        (crate::process::is_codex_override(&key) || name.starts_with("VSCODE_"))
            .then(|| name.into_owned())
    }));
    let mut args = vec!["/usr/bin/env".into()];
    for name in removed {
        args.extend(["-u".into(), name]);
    }
    args.extend([
        format!("CODEX_HOME={}", home.display()),
        format!("CODEX_SQLITE_HOME={}", history.display()),
        codex.to_string_lossy().into_owned(),
        "-C".into(),
        workspace.to_string_lossy().into_owned(),
    ]);
    args
}

fn canonical_workspace(workspace: &Path) -> Result<PathBuf> {
    let canonical = fs::canonicalize(workspace)
        .map_err(|_| "The selected workspace could not be opened".to_string())?;
    if !canonical.is_dir() {
        return Err("The selected workspace is not a directory".to_string());
    }
    Ok(canonical)
}

pub fn default_service() -> Result<ProfileService<KeyringSecretStore, CodexCliRecognizer>> {
    let home = dirs::home_dir().ok_or_else(|| "Home directory is unavailable".to_string())?;
    let data_root = crate::settings::data_root()?;
    let codex_home = crate::settings::global_codex_home(
        &home,
        env::var_os("CODEX_HOME"),
        &crate::settings::load()?,
    )?;
    ProfileService::new(
        data_root,
        codex_home,
        home.join(".vscode/extensions"),
        KeyringSecretStore,
        CodexCliRecognizer,
    )
}

pub fn validate_auth_structure(auth_json: &str) -> Result<String> {
    if auth_json.is_empty() {
        return Err("Auth JSON is required".to_string());
    }
    if auth_json.len() > MAX_AUTH_BYTES {
        return Err("Auth JSON must be smaller than 1 MiB".to_string());
    }
    let value: Value =
        serde_json::from_str(auth_json).map_err(|_| "Auth JSON is not valid JSON".to_string())?;
    let object = value
        .as_object()
        .ok_or_else(|| "Auth JSON must contain a JSON object".to_string())?;
    let mode = object
        .get("auth_mode")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "Auth JSON is missing a recognized auth_mode".to_string())?;
    let has_api_key = object
        .get("OPENAI_API_KEY")
        .and_then(Value::as_str)
        .is_some_and(|value| !value.is_empty());
    let has_token = object
        .get("tokens")
        .and_then(Value::as_object)
        .is_some_and(|tokens| {
            ["access_token", "refresh_token", "id_token"]
                .iter()
                .any(|key| {
                    tokens
                        .get(*key)
                        .and_then(Value::as_str)
                        .is_some_and(|value| !value.is_empty())
                })
        });
    if !has_api_key && !has_token {
        return Err("Auth JSON does not contain a Codex credential".to_string());
    }
    Ok(display_auth_mode(mode))
}

fn display_auth_mode(mode: &str) -> String {
    match mode.to_ascii_lowercase().as_str() {
        "chatgpt" => "ChatGPT".to_string(),
        "apikey" | "api_key" => "API key".to_string(),
        _ => mode.to_string(),
    }
}

fn validate_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Profile name must be between 1 and 64 characters".to_string());
    }
    if name.chars().any(char::is_control) {
        return Err("Profile name contains unsupported characters".to_string());
    }
    Ok(name.to_string())
}

fn validate_notes(notes: Option<String>) -> Result<Option<String>> {
    let notes = notes
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if notes
        .as_ref()
        .is_some_and(|value| value.chars().count() > 500)
    {
        return Err("Notes must be 500 characters or fewer".to_string());
    }
    Ok(notes)
}

fn validate_id(id: &str) -> Result<()> {
    match Uuid::parse_str(id) {
        Ok(parsed) if parsed.to_string() == id => Ok(()),
        _ => Err("Invalid profile identifier".to_string()),
    }
}

fn ensure_unique_name(
    profiles: &[ProfileMetadata],
    name: &str,
    except_id: Option<&str>,
) -> Result<()> {
    if profiles.iter().any(|profile| {
        Some(profile.id.as_str()) != except_id && profile.name.eq_ignore_ascii_case(name)
    }) {
        Err("A profile with this name already exists".to_string())
    } else {
        Ok(())
    }
}

fn read_metadata(path: &Path) -> Result<Vec<ProfileMetadata>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let bytes =
        fs::read(path).map_err(|error| format!("Could not read profile metadata: {error}"))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("Profile metadata is invalid: {error}"))
}

fn atomic_write_metadata(root: &Path, profiles: &[ProfileMetadata]) -> Result<()> {
    ensure_private_dir(root)?;
    let temp_path = root.join(format!(".profiles-{}.tmp", Uuid::new_v4()));
    let destination = root.join("profiles.json");
    let bytes = serde_json::to_vec_pretty(profiles)
        .map_err(|error| format!("Could not encode profile metadata: {error}"))?;
    write_private_file(&temp_path, &bytes)?;
    fs::rename(&temp_path, &destination)
        .map_err(|error| format!("Could not save profile metadata: {error}"))?;
    crate::file_security::sync_directory(root)?;
    Ok(())
}

fn ensure_private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)
        .map_err(|error| format!("Could not create {}: {error}", path.display()))?;
    set_owner_only_dir(path)
}

fn directory_size(path: &Path) -> Result<u64> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Could not inspect app storage: {error}"))?;
    if crate::managed_files::is_link(&metadata) {
        return Ok(0);
    }
    if metadata.is_file() {
        return Ok(metadata.len());
    }
    if !metadata.is_dir() {
        return Ok(0);
    }
    let mut total = 0_u64;
    for entry in
        fs::read_dir(path).map_err(|error| format!("Could not read app storage: {error}"))?
    {
        let entry = entry.map_err(|error| format!("Could not read app storage: {error}"))?;
        total = total.saturating_add(directory_size(&entry.path())?);
    }
    Ok(total)
}

fn reclaimable_size(profile_root: &Path) -> Result<u64> {
    let mut total = 0_u64;
    for components in RECLAIMABLE_PATHS {
        let path = components
            .iter()
            .fold(profile_root.to_path_buf(), |path, component| {
                path.join(component)
            });
        match fs::symlink_metadata(&path) {
            Ok(_) => total = total.saturating_add(directory_size(&path)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not inspect app storage: {error}")),
        }
    }
    Ok(total)
}

pub fn set_owner_only_dir(path: &Path) -> Result<()> {
    crate::file_security::protect(path, true)
}

fn set_owner_only_file(path: &Path) -> Result<()> {
    crate::file_security::protect(path, false)
}

fn read_persisted_credential(path: &Path) -> Result<String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| "Could not inspect the isolated profile credential".to_string())?;
    if !metadata.file_type().is_file() || crate::managed_files::is_link(&metadata) {
        return Err("The isolated profile credential is not a regular file".to_string());
    }
    if metadata.len() as usize > MAX_AUTH_BYTES {
        return Err("The isolated profile credential is too large".to_string());
    }
    set_owner_only_file(path)?;
    let credential = fs::read_to_string(path)
        .map_err(|_| "Could not read the isolated profile credential".to_string())?;
    validate_auth_structure(&credential)?;
    Ok(credential)
}

fn ensure_private_managed_dir(root: &Path, path: &Path) -> Result<()> {
    ensure_private_dir(root)?;
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| format!("Could not resolve app data directory: {error}"))?;
    if path == root || !path.starts_with(root) {
        return Err("Refusing to access a path outside Multi Codex data".to_string());
    }
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "Invalid managed profile path".to_string())?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if crate::managed_files::is_link(&metadata) || !metadata.is_dir() => {
                return Err("Refusing to access a linked or invalid profile directory".to_string());
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&current)
                    .map_err(|error| format!("Could not create profile directory: {error}"))?;
            }
            Err(error) => return Err(format!("Could not inspect profile directory: {error}")),
        }
        set_owner_only_dir(&current)?;
        let canonical_current = fs::canonicalize(&current)
            .map_err(|error| format!("Could not resolve profile directory: {error}"))?;
        if canonical_current == canonical_root || !canonical_current.starts_with(&canonical_root) {
            return Err("Refusing to access a path outside Multi Codex data".to_string());
        }
    }
    Ok(())
}

pub fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or("Protected file has no parent directory")?;
    ensure_private_dir(parent)?;
    match fs::symlink_metadata(path) {
        Ok(metadata) if crate::managed_files::is_link(&metadata) || !metadata.is_file() => {
            return Err("Refusing to replace a linked or invalid protected file".into());
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect protected file: {error}")),
    }
    let mut temp = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| format!("Could not create protected temporary file: {error}"))?;
    crate::file_security::protect(temp.path(), false)?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|error| format!("Could not write protected file: {error}"))?;
    temp.persist(path)
        .map_err(|error| format!("Could not replace protected file: {}", error.error))?;
    crate::file_security::sync_directory(parent)
}

fn remove_private_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Could not remove isolated credential: {error}")),
    }
}

fn validate_managed_tree(root: &Path, path: &Path) -> Result<bool> {
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| format!("Could not resolve app data directory: {error}"))?;
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "Refusing to delete a path outside Multi Codex data".to_string())?;
    if relative.as_os_str().is_empty() {
        return Err("Refusing to delete a path outside Multi Codex data".to_string());
    }
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err("Refusing to delete an invalid profile path".to_string());
        };
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if crate::managed_files::is_link(&metadata) || !metadata.is_dir() => {
                return Err("Refusing to delete a linked or invalid profile directory".to_string());
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(format!("Could not inspect profile directory: {error}")),
        }
        let canonical_current = fs::canonicalize(&current)
            .map_err(|error| format!("Could not resolve profile directory: {error}"))?;
        if canonical_current == canonical_root || !canonical_current.starts_with(&canonical_root) {
            return Err("Refusing to delete a path outside Multi Codex data".to_string());
        }
    }
    Ok(true)
}

fn remove_managed_tree(root: &Path, path: &Path) -> Result<()> {
    if !validate_managed_tree(root, path)? {
        return Ok(());
    }
    // Remove the checked entry, not its canonical target. The Unix directory
    // walker also avoids following symlinks found inside the tree.
    fs::remove_dir_all(path)
        .map_err(|error| format!("Could not delete isolated profile data: {error}"))
}

// VS Code can reuse an already-open folder even with --new-window. A separate
// single-folder workspace gives every launch its own window identity. Keep the
// descriptor for VS Code session restore; project files and profile homes stay put.
pub fn create_launch_workspace(
    data_root: &Path,
    profile_root: &Path,
    workspace: &Path,
) -> Result<PathBuf> {
    let directory = profile_root
        .join("launch-workspaces")
        .join(Uuid::new_v4().to_string());
    ensure_private_managed_dir(data_root, &directory)?;
    let mut name = workspace
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Workspace")
        .to_string();
    while name.len() > 160 {
        name.pop();
    }
    let path = directory.join(format!("{name}.code-workspace"));
    let contents = serde_json::to_vec_pretty(&serde_json::json!({
        "folders": [{ "path": workspace.to_str().ok_or("Workspace path is not valid UTF-8")? }]
    }))
    .map_err(|error| error.to_string())?;
    write_private_file(&path, &contents)?;
    Ok(path)
}

fn build_vscode_command_with(
    code: &Path,
    codex_home: &Path,
    vscode_home: &Path,
    extensions_dir: &Path,
    workspace: &Path,
) -> Command {
    #[cfg(target_os = "macos")]
    let native_code = fs::canonicalize(code).ok().and_then(|cli| {
        if !cli.ends_with("Contents/Resources/app/bin/code") {
            return None;
        }
        let native = cli.ancestors().nth(4)?.join("MacOS/Code");
        is_executable_file(&native).then_some(native)
    });
    #[cfg(target_os = "macos")]
    let code = native_code.as_deref().unwrap_or(code);
    let mut command = Command::new(code);
    crate::process::isolated_codex_home(&mut command, codex_home)
        .arg("--new-window")
        .arg("--user-data-dir")
        .arg(vscode_home)
        .arg("--extensions-dir")
        .arg(extensions_dir)
        .arg(workspace)
        .env_remove("VSCODE_IPC_HOOK_CLI")
        .env_remove("VSCODE_PID")
        .env_remove("VSCODE_CWD");
    #[cfg(target_os = "macos")]
    command
        .env_remove("VSCODE_ESM_ENTRYPOINT")
        .env_remove("VSCODE_IPC_HOOK");
    command
}

fn build_standalone_command(
    binary: &Path,
    codex_home: &Path,
    desktop_home: &Path,
    workspace: &Path,
) -> Command {
    let mut command = Command::new(binary);
    // Keep the user's HOME and browser profile; isolate Codex state and Electron
    // data explicitly. Never forward this request to an unscoped global app.
    for (key, _) in env::vars_os() {
        let name = key.to_string_lossy();
        if name.starts_with("VSCODE_") {
            command.env_remove(key);
        }
    }
    crate::process::isolated_codex_home(&mut command, codex_home)
        .env("CODEX_ELECTRON_USER_DATA_PATH", desktop_home)
        .arg(format!("--user-data-dir={}", desktop_home.display()))
        .current_dir(workspace)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    command
}

pub fn resolve_command(name: &str) -> Result<PathBuf> {
    let settings = crate::settings::load()?;
    let configured = match name {
        "code" => settings.code_path,
        "codex" => settings.codex_path,
        _ => None,
    };
    if let Some(path) = configured {
        let path = PathBuf::from(path);
        if is_executable_file(&path) {
            return Ok(path);
        }
        return Err(format!(
            "The saved {name} executable is unavailable. Update its path in Launch settings."
        ));
    }
    let home = dirs::home_dir().unwrap_or_default();
    resolve_command_with(name, env::var_os("PATH").as_deref(), &home).ok_or_else(|| {
        format!("{name} was not found. Install it or set its executable path in Launch settings.")
    })
}

pub fn resolve_codex_command() -> Result<PathBuf> {
    resolve_command("codex").or_else(|error| {
        if crate::settings::load()?.codex_path.is_some() {
            return Err(error);
        }
        crate::launch_targets::bundled_standalone_cli().ok_or(error)
    })
}

// The VS Code extension's helper binary supports app-server calls but can lack
// the local package needed for an interactive CLI. Keep its discovery for usage
// queries while choosing a complete installation for terminal launches.
pub fn resolve_interactive_codex_command() -> Result<PathBuf> {
    let settings = crate::settings::load()?;
    if let Some(path) = settings.codex_path {
        let path = PathBuf::from(path);
        if is_executable_file(&path) && !is_extension_cli(&path) {
            return Ok(path);
        }
        return Err("The saved Codex executable is unavailable or belongs to the VS Code extension. Install the full Codex CLI and update its path in Launch settings.".into());
    }
    let home = dirs::home_dir().unwrap_or_default();
    interactive_codex_with(env::var_os("PATH").as_deref(), &home)
        .or_else(crate::launch_targets::bundled_standalone_cli)
        .ok_or_else(|| "A complete Codex CLI installation is required. Install the Codex CLI and set its executable path in Launch settings.".into())
}

fn is_extension_cli(path: &Path) -> bool {
    path.components().any(|part| {
        part.as_os_str()
            .to_string_lossy()
            .starts_with("openai.chatgpt-")
    }) || fs::canonicalize(path).is_ok_and(|canonical| {
        canonical.components().any(|part| {
            part.as_os_str()
                .to_string_lossy()
                .starts_with("openai.chatgpt-")
        })
    })
}

fn interactive_codex_with(path: Option<&OsStr>, home: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(found) =
        crate::windows_platform::resolve("codex", path, home).filter(|p| !is_extension_cli(p))
    {
        return Some(found);
    }
    let paths = path
        .map(env::split_paths)
        .into_iter()
        .flatten()
        .map(|directory| directory.join("codex"));
    #[cfg(target_os = "macos")]
    let platform_paths = [
        PathBuf::from("/opt/homebrew/bin/codex"),
        PathBuf::from("/usr/local/bin/codex"),
    ];
    #[cfg(not(target_os = "macos"))]
    let platform_paths: [PathBuf; 0] = [];
    paths
        .chain([
            home.join(".local/bin/codex"),
            home.join(".npm-global/bin/codex"),
        ])
        .chain(platform_paths)
        .find(|candidate| is_executable_file(candidate) && !is_extension_cli(candidate))
}

#[cfg(test)]
fn require_codex_command(path: Option<&OsStr>, home: &Path) -> Result<PathBuf> {
    resolve_command_with("codex", path, home).ok_or_else(|| {
        "Codex CLI was not found. Install Codex or the OpenAI VS Code extension, then reopen Multi Codex".to_string()
    })
}

fn resolve_command_with(name: &str, path: Option<&OsStr>, home: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(found) = crate::windows_platform::resolve(name, path, home) {
        return Some(found);
    }
    if let Some(candidate) = path.and_then(|paths| {
        env::split_paths(paths)
            .map(|directory| directory.join(name))
            .find(|candidate| is_executable_file(candidate))
    }) {
        return Some(candidate);
    }

    if name == "codex" {
        let candidates = [
            Some(home.join(".local/bin/codex")),
            find_extension_codex(home),
        ];
        if let Some(candidate) = candidates
            .into_iter()
            .flatten()
            .find(|candidate| is_executable_file(candidate))
        {
            return Some(candidate);
        }
    }

    #[cfg(target_os = "macos")]
    {
        let candidates = match name {
            "code" => vec![
                PathBuf::from(
                    "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code",
                ),
                home.join("Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"),
            ],
            "codex" => vec![
                PathBuf::from("/opt/homebrew/bin/codex"),
                PathBuf::from("/usr/local/bin/codex"),
            ],
            _ => Vec::new(),
        };
        if let Some(path) = candidates
            .into_iter()
            .find(|candidate| is_executable_file(candidate))
        {
            return Some(path);
        }
    }

    None
}

pub fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    return fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    #[cfg(windows)]
    return path.is_file()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
}

fn find_extension_codex(home: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    const PLATFORM: &str = "windows-x86_64";
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    const PLATFORM: &str = "linux-x86_64";
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    const PLATFORM: &str = "linux-aarch64";
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    const PLATFORM: &str = "darwin-x86_64";
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    const PLATFORM: &str = "darwin-arm64";
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64")
    )))]
    const PLATFORM: &str = "unsupported";

    find_extension_codex_for_platform(home, PLATFORM)
}

fn find_extension_codex_for_platform(home: &Path, platform: &str) -> Option<PathBuf> {
    // Extension package suffixes (darwin-arm64) differ from the bundled CLI
    // directories (macos-aarch64). Keep the old layouts as fallbacks.
    let directories: &[&str] = match platform {
        "darwin-arm64" => &["macos-aarch64", "darwin-arm64"],
        "darwin-x86_64" => &["macos-x86_64", "darwin-x86_64"],
        _ => std::slice::from_ref(&platform),
    };
    let extensions = home.join(".vscode/extensions");
    let mut versions = fs::read_dir(&extensions)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("openai.chatgpt-")
        })
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    versions.sort();
    versions
        .into_iter()
        .rev()
        .flat_map(|extension| {
            directories.iter().map(move |directory| {
                extension
                    .join("bin")
                    .join(directory)
                    .join(if directory.starts_with("windows-") {
                        "codex.exe"
                    } else {
                        "codex"
                    })
            })
        })
        .find(|candidate| is_executable_file(candidate))
}

fn arguments_use_profile(arguments: &[Vec<u8>], vscode_home: &Path) -> bool {
    let expected = vscode_home.as_os_str().as_encoded_bytes();
    // Electron can rewrite argv and leave the user-data path as a standalone
    // argument. Match whole arguments, never substrings or a flattened ps line.
    let exact = arguments.iter().any(|arg| {
        arg == expected
            || arg
                .strip_prefix(b"--user-data-dir=")
                .is_some_and(|value| value == expected)
    });
    #[cfg(target_os = "macos")]
    {
        if exact {
            return true;
        }
        let Ok(expected) = fs::canonicalize(vscode_home) else {
            return false;
        };
        arguments.iter().any(|arg| {
            let value = arg.strip_prefix(b"--user-data-dir=").unwrap_or(arg);
            std::str::from_utf8(value)
                .ok()
                .and_then(|path| fs::canonicalize(path).ok())
                .is_some_and(|path| path == expected)
        })
    }
    #[cfg(not(target_os = "macos"))]
    exact
}

#[cfg(target_os = "macos")]
fn macos_vscode_alias(vscode_home: &Path, id: &str) -> Result<PathBuf> {
    // Darwin sockets are limited to 103 bytes. Keep durable data in its
    // original location and give VS Code a short, private runtime alias.
    // SAFETY: geteuid has no arguments and does not mutate memory.
    let uid = unsafe { libc::geteuid() };
    macos_vscode_alias_in(
        &PathBuf::from(format!("/tmp/multi-codex-{uid}")),
        vscode_home,
        id,
    )
}

#[cfg(target_os = "macos")]
fn remove_macos_vscode_alias(vscode_home: &Path, id: &str) {
    // Remove only our symlink, never the profile data it points to.
    let uid = unsafe { libc::geteuid() };
    remove_macos_alias(
        &PathBuf::from(format!("/tmp/multi-codex-{uid}")),
        vscode_home,
        id,
    );
}

#[cfg(target_os = "macos")]
fn remove_macos_standalone_aliases(paths: &ProfilePaths, id: &str) {
    let uid = unsafe { libc::geteuid() };
    remove_macos_alias(
        &PathBuf::from(format!("/tmp/multi-codex-codex-{uid}")),
        &paths.codex_home,
        id,
    );
    remove_macos_alias(
        &PathBuf::from(format!("/tmp/multi-codex-desktop-{uid}")),
        &paths.desktop_home,
        id,
    );
}

#[cfg(target_os = "macos")]
fn remove_macos_alias(root: &Path, vscode_home: &Path, id: &str) {
    let alias = root.join(id);
    if fs::canonicalize(vscode_home)
        .ok()
        .is_some_and(|target| fs::read_link(&alias).is_ok_and(|path| path == target))
    {
        let _ = fs::remove_file(alias);
    }
}

#[cfg(target_os = "macos")]
fn macos_vscode_alias_in(root: &Path, vscode_home: &Path, id: &str) -> Result<PathBuf> {
    use std::os::unix::fs::{symlink, MetadataExt};
    validate_id(id)?;
    match fs::create_dir(root) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => {
            return Err(format!(
                "Could not create the Mac launch directory: {error}"
            ))
        }
    }
    let metadata =
        fs::symlink_metadata(root).map_err(|_| "Could not inspect the Mac launch directory")?;
    // SAFETY: geteuid only returns the current effective user ID.
    if !metadata.is_dir()
        || crate::managed_files::is_link(&metadata)
        || metadata.uid() != unsafe { libc::geteuid() }
    {
        return Err(
            "The Mac launch directory must be a directory owned by the current user".into(),
        );
    }
    set_owner_only_dir(root)?;
    let target = fs::canonicalize(vscode_home)
        .map_err(|_| "Could not resolve the profile data directory")?;
    let alias = root.join(id);
    match fs::symlink_metadata(&alias) {
        Ok(metadata)
            if crate::managed_files::is_link(&metadata)
                && fs::read_link(&alias).is_ok_and(|path| path == target) => {}
        Ok(_) => return Err("The Mac profile launch alias points to unexpected data".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => symlink(target, &alias)
            .map_err(|error| format!("Could not create the Mac profile launch alias: {error}"))?,
        Err(_) => return Err("Could not inspect the Mac profile launch alias".into()),
    }
    Ok(alias)
}

pub fn process_uses_profile(pid: u32, vscode_home: &Path) -> bool {
    #[cfg(windows)]
    if crate::windows_platform::process_uses_home(pid, vscode_home) {
        return true;
    }
    if vscode_home
        .file_name()
        .is_some_and(|name| name == "codex-home")
    {
        let expected = format!("CODEX_HOME={}", vscode_home.display());
        #[cfg(target_os = "linux")]
        let environment = fs::read(format!("/proc/{pid}/environ")).ok();
        #[cfg(target_os = "macos")]
        let environment = macos_process_info(pid);
        #[cfg(windows)]
        let environment: Option<Vec<u8>> = None;
        if environment.is_some_and(|bytes| {
            bytes
                .split(|byte| *byte == 0)
                .any(|entry| entry == expected.as_bytes())
        }) {
            return true;
        }
    }
    if process_arguments(pid).is_some_and(|args| arguments_use_profile(&args, vscode_home)) {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        profile_data_open_by_process(pid, vscode_home, Path::new("/proc"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

pub fn window_process_uses_profile(pid: u32, vscode_home: &Path) -> bool {
    if process_uses_profile(pid, vscode_home) {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        // Wayland may attribute an Electron surface to its GPU child. Only walk
        // ancestors of a supported profile app executable, never an arbitrary application's PID.
        if !is_profile_app_process(&Path::new("/proc").join(pid.to_string())) {
            return false;
        }
        let mut current = pid;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..16 {
            if current <= 1 || !seen.insert(current) {
                break;
            }
            let Some(parent) = fs::read_to_string(format!("/proc/{current}/status"))
                .ok()
                .and_then(|status| {
                    status
                        .lines()
                        .find_map(|line| line.strip_prefix("PPid:")?.trim().parse::<u32>().ok())
                })
            else {
                break;
            };
            if process_uses_profile(parent, vscode_home) {
                return true;
            }
            current = parent;
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn is_profile_app_process(process: &Path) -> bool {
    fs::read_link(process.join("exe"))
        .ok()
        .and_then(|exe| {
            exe.file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
        })
        .is_some_and(|name| {
            matches!(
                name.as_str(),
                "code"
                    | "code-insiders"
                    | "code-oss"
                    | "codium"
                    | "vscodium"
                    | "chatgpt"
                    | "codex"
                    | "t3code"
                    | "t3-code"
                    | "t3code-desktop"
            )
        })
}

#[cfg(target_os = "linux")]
fn profile_data_open_by_process(pid: u32, vscode_home: &Path, proc_root: &Path) -> bool {
    let process = proc_root.join(pid.to_string());
    if !is_profile_app_process(&process) {
        return false;
    }
    let Ok(home) = vscode_home.canonicalize() else {
        return false;
    };
    let locks = [
        home.join("Local Storage/leveldb/LOCK"),
        home.join("Service Worker/Database/LOCK"),
        // Codex desktop uses Chromium's Default profile. Its Electron main
        // process rewrites argv into one flattened title, but keeps this exact
        // per-instance database lock open for the lifetime of the window.
        home.join("Default/Local Storage/leveldb/LOCK"),
        home.join("Default/Partitions/codex-browser-app/Service Worker/Database/LOCK"),
    ];
    // Electron's process title can replace every argv boundary. Its open profile
    // database locks still identify the user-data directory exactly; never parse
    // that flattened title or use a substring to guess which profile owns it.
    fs::read_dir(process.join("fd"))
        .ok()
        .is_some_and(|entries| {
            entries.flatten().any(|entry| {
                fs::read_link(entry.path())
                    .ok()
                    .is_some_and(|path| locks.contains(&path))
            })
        })
}

#[cfg(target_os = "linux")]
fn process_arguments(pid: u32) -> Option<Vec<Vec<u8>>> {
    Some(
        fs::read(format!("/proc/{pid}/cmdline"))
            .ok()?
            .split(|b| *b == 0)
            .filter(|a| !a.is_empty())
            .map(|a| a.to_vec())
            .collect(),
    )
}

#[cfg(target_os = "macos")]
fn process_arguments(pid: u32) -> Option<Vec<Vec<u8>>> {
    parse_macos_arguments(&macos_process_info(pid)?)
}

#[cfg(target_os = "macos")]
fn macos_process_info(pid: u32) -> Option<Vec<u8>> {
    // KERN_PROCARGS2 preserves argument boundaries, including spaces and Unicode.
    let mut mib = [
        libc::CTL_KERN,
        libc::KERN_PROCARGS2,
        i32::try_from(pid).ok()?,
    ];
    let mut size = 0usize;
    // SAFETY: mib has three initialized integers; size is writable; this first
    // call only asks for the required buffer length.
    if unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            std::ptr::null_mut(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0
        || size > 4 * 1024 * 1024
    {
        return None;
    }
    let mut bytes = vec![0u8; size];
    // SAFETY: bytes is allocated to size bytes and sysctl cannot write beyond it.
    if unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            bytes.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return None;
    }
    bytes.truncate(size);
    Some(bytes)
}

#[cfg(any(target_os = "macos", test))]
fn parse_macos_arguments(bytes: &[u8]) -> Option<Vec<Vec<u8>>> {
    let count = i32::from_ne_bytes(bytes.get(..4)?.try_into().ok()?);
    if !(1..=65536).contains(&count) {
        return None;
    }
    let mut offset = 4 + bytes.get(4..)?.iter().position(|b| *b == 0)? + 1;
    while bytes.get(offset) == Some(&0) {
        offset += 1;
    }
    let mut arguments = Vec::new();
    for _ in 0..count {
        let remaining = bytes.get(offset..)?;
        let end = remaining.iter().position(|b| *b == 0)?;
        arguments.push(remaining[..end].to_vec());
        offset += end + 1;
    }
    Some(arguments)
}

fn profile_process_running(home: &Path) -> bool {
    if profile_process_running_exact(home) {
        return true;
    }
    if home
        .file_name()
        .is_some_and(|name| name == "desktop-data" || name == "t3")
    {
        let t3_home = if home.file_name().is_some_and(|name| name == "t3") {
            home.to_path_buf()
        } else {
            home.join("t3")
        };
        return ["t3code-v2", "t3code", "T3 Code (Alpha)"]
            .iter()
            .any(|name| profile_process_running_exact(&t3_home.join("config").join(name)));
    }
    false
}

#[cfg(target_os = "linux")]
fn profile_process_running_exact(vscode_home: &Path) -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .any(|pid| process_uses_profile(pid, vscode_home))
}

#[cfg(target_os = "macos")]
fn macos_desktop_pid(binary: &Path, home: &Path) -> Option<u32> {
    use std::os::unix::ffi::OsStrExt;
    let binary = binary.canonicalize().ok()?;
    let home = home.canonicalize().ok()?;
    let output = crate::process::output(
        Command::new("/bin/ps").args(["-axo", "pid="]),
        Duration::from_secs(3),
    )
    .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .find(|pid| {
            let mut buffer = [0u8; 4096];
            // SAFETY: proc_pidpath writes at most the provided initialized buffer.
            let length = unsafe {
                libc::proc_pidpath(*pid as i32, buffer.as_mut_ptr().cast(), buffer.len() as u32)
            };
            if length <= 0 {
                return false;
            }
            let end = buffer
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(buffer.len());
            let executable = Path::new(std::ffi::OsStr::from_bytes(&buffer[..end]));
            if executable.canonicalize().ok().as_ref() != Some(&binary) {
                return false;
            }
            process_uses_profile(*pid, &home)
                || macos_process_info(*pid).is_some_and(|bytes| {
                    bytes
                        .split(|byte| *byte == 0)
                        .filter_map(|entry| entry.strip_prefix(b"CODEX_ELECTRON_USER_DATA_PATH="))
                        .any(|value| {
                            Path::new(std::ffi::OsStr::from_bytes(value))
                                .canonicalize()
                                .ok()
                                .as_ref()
                                == Some(&home)
                        })
                })
        })
}

#[cfg(target_os = "macos")]
fn profile_process_running_exact(vscode_home: &Path) -> bool {
    let Ok(output) = crate::process::output(
        Command::new("/bin/ps").args(["-axo", "pid="]),
        Duration::from_secs(3),
    ) else {
        return false;
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .any(|pid| process_uses_profile(pid, vscode_home))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    #[cfg(target_os = "linux")]
    fn identifies_rewritten_electron_titles_by_exact_open_profile_locks() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let profile = root.path().join("Profile A 工具/vscode-user-data");
        fs::create_dir_all(profile.join("Local Storage/leveldb")).unwrap();
        let lock = profile.join("Local Storage/leveldb/LOCK");
        fs::write(&lock, "").unwrap();
        let proc_root = root.path().join("proc");
        let process = proc_root.join("42");
        fs::create_dir_all(process.join("fd")).unwrap();
        symlink("/usr/share/code/code", process.join("exe")).unwrap();
        symlink(&lock, process.join("fd/8")).unwrap();
        assert!(profile_data_open_by_process(42, &profile, &proc_root));
        let other = root.path().join("Profile A 工具 copy/vscode-user-data");
        fs::create_dir_all(&other).unwrap();
        assert!(!profile_data_open_by_process(42, &other, &proc_root));
        fs::remove_file(process.join("fd/8")).unwrap();
        symlink(profile.join("notes.txt"), process.join("fd/8")).unwrap();
        assert!(!profile_data_open_by_process(42, &profile, &proc_root));
        fs::remove_file(process.join("fd/8")).unwrap();
        symlink(&lock, process.join("fd/8")).unwrap();
        fs::remove_file(process.join("exe")).unwrap();
        symlink("/usr/bin/backup-tool", process.join("exe")).unwrap();
        assert!(!profile_data_open_by_process(42, &profile, &proc_root));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn identifies_standalone_electron_by_its_default_profile_lock() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("Disposable A 測試/desktop-data");
        let lock = home.join("Default/Local Storage/leveldb/LOCK");
        fs::create_dir_all(lock.parent().unwrap()).unwrap();
        fs::write(&lock, b"").unwrap();
        let process = root.path().join("proc/42");
        fs::create_dir_all(process.join("fd")).unwrap();
        symlink("/usr/lib/chatgpt/ChatGPT", process.join("exe")).unwrap();
        symlink(&lock, process.join("fd/7")).unwrap();

        assert!(profile_data_open_by_process(
            42,
            &home,
            &root.path().join("proc")
        ));
        assert!(!profile_data_open_by_process(
            42,
            &root.path().join("Disposable A 測試 copy/desktop-data"),
            &root.path().join("proc")
        ));
    }

    #[test]
    fn process_arguments_match_whole_paths_and_do_not_match_other_profiles() {
        let home = Path::new("/Users/A B/工具/vscode-user-data");
        assert!(arguments_use_profile(
            &[home.as_os_str().as_encoded_bytes().to_vec()],
            home
        ));
        assert!(arguments_use_profile(
            &[format!("--user-data-dir={}", home.display()).into_bytes()],
            home
        ));
        assert!(!arguments_use_profile(
            &[format!("{}-other", home.display()).into_bytes()],
            home
        ));
        assert!(!arguments_use_profile(
            &[format!("prefix {} suffix", home.display()).into_bytes()],
            home
        ));
    }
    #[test]
    fn macos_argument_parser_preserves_spaces_and_excludes_environment() {
        let mut raw = 3i32.to_ne_bytes().to_vec();
        raw.extend_from_slice(
            b"/Applications/Code\0\0code\0--user-data-dir\0/Users/A B/profile\0SECRET=value\0",
        );
        let args = parse_macos_arguments(&raw).unwrap();
        assert_eq!(args.len(), 3);
        assert_eq!(args[2], b"/Users/A B/profile");
        assert!(parse_macos_arguments(&raw[..5]).is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_detects_live_profile_process_with_spaces() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("A B/工具/vscode-user-data");
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read line", "multi-codex-process-test"])
            .arg(format!("--user-data-dir={}", home.display()))
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let matched = process_uses_profile(child.id(), &home);
        let other_matched = process_uses_profile(child.id(), &temp.path().join("other"));
        let _ = child.kill();
        let _ = child.wait();
        assert!(matched);
        assert!(!other_matched);
    }

    use std::collections::HashMap;
    use std::os::unix::fs::symlink;
    use std::sync::Mutex;
    use tempfile::TempDir;

    #[derive(Default)]
    struct MemorySecrets(Mutex<HashMap<String, String>>);

    impl SecretStore for MemorySecrets {
        fn set(&self, id: &str, secret: &str) -> Result<()> {
            self.0
                .lock()
                .unwrap()
                .insert(id.to_string(), secret.to_string());
            Ok(())
        }
        fn get(&self, id: &str) -> Result<String> {
            self.0
                .lock()
                .unwrap()
                .get(id)
                .cloned()
                .ok_or_else(|| "missing secret".to_string())
        }
        fn delete(&self, id: &str) -> Result<()> {
            self.0.lock().unwrap().remove(id);
            Ok(())
        }
    }

    struct AcceptAuth;
    impl AuthRecognizer for AcceptAuth {
        fn recognize(&self, _auth_json: &str) -> Result<()> {
            Ok(())
        }
    }

    fn fixture() -> (TempDir, ProfileService<MemorySecrets, AcceptAuth>) {
        fixture_with_temp(tempfile::tempdir().unwrap())
    }
    fn fixture_with_temp(temp: TempDir) -> (TempDir, ProfileService<MemorySecrets, AcceptAuth>) {
        let root = temp.path().join("data/multi-codex");
        let service = ProfileService::new(
            root,
            temp.path().join("home/.codex"),
            temp.path().join("home/.vscode/extensions"),
            MemorySecrets::default(),
            AcceptAuth,
        )
        .unwrap();
        (temp, service)
    }

    #[test]
    fn automatic_storage_setup_defers_active_accounts_and_respects_a_saved_pause() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("queued fixture")).unwrap();
        let id = &profile.metadata.id;
        assert!(service.shared_storage_queue().unwrap().enabled);
        service
            .set_managed_bridge(PathBuf::from("unused-while-active"))
            .unwrap();
        let lease = service.extension_lease(id).unwrap();
        let queued = service.process_shared_storage_queue().unwrap();
        assert_eq!(queued.profiles[id].state, "deferred");
        assert!(crate::profile_layout::LayoutStore::open(&service.data_root)
            .unwrap()
            .record(id)
            .unwrap()
            .is_none());
        service.set_shared_storage_enabled(false).unwrap();
        drop(lease);
        assert!(!service.process_shared_storage_queue().unwrap().enabled);
        assert!(service
            .profile_paths(id)
            .unwrap()
            .codex_home
            .join("auth.json")
            .exists());
    }

    #[test]
    fn migration_backups_recheck_account_leases_and_survive_account_deletion() {
        let (_temp, service) = fixture();
        let profile = service
            .add_profile(sample_input("Migration account"))
            .unwrap();
        let id = &profile.metadata.id;
        let lease = service.extension_lease(id).unwrap();
        assert!(service.preview_profile_migration(id).unwrap().running);
        assert!(service.prepare_profile_migration(id).is_err());
        drop(lease);
        let snapshot = service.prepare_profile_migration(id).unwrap();
        let store = crate::migration::MigrationStore::open(&service.data_root).unwrap();
        store.verify(&snapshot).unwrap();
        let backup = store.snapshot_data(&snapshot).unwrap();
        service.delete_profile(id).unwrap();
        assert!(backup.join("codex-home/auth.json").exists());
        store.verify(&snapshot).unwrap();
    }

    #[test]
    fn backup_restore_preserves_latest_keychain_login_and_current_sign_out() {
        let (_temp, service) = fixture();
        let profile = service
            .add_profile(sample_input("Restore account"))
            .unwrap();
        let id = &profile.metadata.id;
        let home = service.profile_paths(id).unwrap().codex_home;
        service.prepare_profile_migration(id).unwrap();
        let mut latest: serde_json::Value = serde_json::from_str(&sample_auth()).unwrap();
        latest["tokens"]["access_token"] = "latest inert credential".into();
        let latest = latest.to_string();
        service
            .update_profile(id, profile.metadata.name, Some(latest.clone()), None)
            .unwrap();
        fs::remove_file(home.join("auth.json")).unwrap();
        service.restore_profile_backup(id).unwrap();
        assert_eq!(service.current_profile_credential(id).unwrap(), latest);
        assert_eq!(service.secrets.get(id).unwrap(), latest);

        fs::remove_file(home.join("auth.json")).unwrap();
        write_private_file(&home.join(".multi-codex-signed-out"), b"signed-out\n").unwrap();
        service.restore_profile_backup(id).unwrap();
        assert!(!home.join("auth.json").exists());
        assert!(service.current_profile_credential(id).is_err());
        assert_eq!(service.secrets.get(id).unwrap(), latest);
    }

    #[test]
    fn backup_restore_refuses_missing_current_login_without_displacing_work() {
        let (_temp, service) = fixture();
        let profile = service
            .add_profile(sample_input("Restore account"))
            .unwrap();
        let id = &profile.metadata.id;
        let home = service.profile_paths(id).unwrap().codex_home;
        service.prepare_profile_migration(id).unwrap();
        fs::write(home.join("later-work"), "retain latest work").unwrap();
        fs::remove_file(home.join("auth.json")).unwrap();
        service.secrets.delete(id).unwrap();
        assert!(service.restore_profile_backup(id).is_err());
        assert!(home.join("later-work").exists());
        assert!(!home.join("auth.json").exists());
        assert!(crate::profile_restore::record(&service.data_root, id)
            .unwrap()
            .is_none());
    }

    #[test]
    fn extension_leases_protect_accounts_and_release_when_the_handle_closes() {
        let (_temp, service) = fixture();
        let profile = service
            .add_profile(sample_input("Extension account"))
            .unwrap();
        let lease = service.extension_lease(&profile.metadata.id).unwrap();
        assert_eq!(
            service.list_profiles().unwrap()[0].status,
            RuntimeStatus::Running
        );
        assert!(service.delete_profile(&profile.metadata.id).is_err());
        assert!(service
            .update_profile(&profile.metadata.id, "Changed".into(), None, None)
            .is_err());
        assert!(service.clear_profile_cache(&profile.metadata.id).is_err());
        drop(lease);
        assert_eq!(
            service.list_profiles().unwrap()[0].status,
            RuntimeStatus::Idle
        );
        service.delete_profile(&profile.metadata.id).unwrap();
        assert!(service.list_profiles().unwrap().is_empty());
    }

    #[test]
    fn desktop_usage_refuses_a_peer_credential_refresh_before_starting_a_backend() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Shared account")).unwrap();
        let credential_lock = service
            .extension_credential_lock(&profile.metadata.id)
            .unwrap();
        let before = fs::read(
            service
                .profile_paths(&profile.metadata.id)
                .unwrap()
                .codex_home
                .join("auth.json"),
        )
        .unwrap();
        assert!(service
            .check_profile_limits(&profile.metadata.id)
            .unwrap_err()
            .contains("Another window is refreshing"));
        assert_eq!(
            fs::read(
                service
                    .profile_paths(&profile.metadata.id)
                    .unwrap()
                    .codex_home
                    .join("auth.json")
            )
            .unwrap(),
            before
        );
        drop(credential_lock);
        service.delete_profile(&profile.metadata.id).unwrap();
    }
    #[test]
    fn concurrent_account_additions_preserve_every_record() {
        let (_temp, service) = fixture();
        let service = Arc::new(service);
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|index| {
                let service = Arc::clone(&service);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    service
                        .add_profile(sample_input(&format!("Account {index}")))
                        .unwrap();
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(service.list_profiles().unwrap().len(), 8);
    }

    #[test]
    fn extension_lease_and_metadata_locks_reject_symlinks() {
        use std::os::unix::fs::symlink;
        let (temp, service) = fixture();
        let profile = service
            .add_profile(sample_input("Protected account"))
            .unwrap();
        let outside = temp.path().join("outside-lock");
        fs::write(&outside, "untouched").unwrap();
        let lease = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home
            .join(".extension-session.lock");
        symlink(&outside, lease).unwrap();
        assert!(service.extension_lease(&profile.metadata.id).is_err());
        let metadata_lock = service.data_root.join(".profiles.lock");
        fs::remove_file(&metadata_lock).unwrap();
        symlink(&outside, metadata_lock).unwrap();
        assert!(service.add_profile(sample_input("Blocked write")).is_err());
        assert_eq!(fs::read_to_string(outside).unwrap(), "untouched");
    }

    #[test]
    fn cli_process_blocks_profile_deletion_and_cache_cleanup() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("CLI test")).unwrap();
        let paths = service.profile_paths(&profile.metadata.id).unwrap();
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read line"])
            .env("CODEX_HOME", &paths.codex_home)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let detected = service.list_profiles().unwrap()[0].status;
        let deletion = service.delete_profile(&profile.metadata.id);
        let cleanup = service.clear_profile_cache(&profile.metadata.id);
        drop(child.stdin.take());
        child.wait().unwrap();
        assert_eq!(detected, RuntimeStatus::Running);
        assert!(deletion.is_err());
        assert!(cleanup.is_err());
    }

    #[test]
    fn interactive_cli_skips_extension_helpers_and_symlinks_to_them() {
        let root = tempfile::tempdir().unwrap();
        let extension_dir = root.path().join("openai.chatgpt-test/bin");
        let alias_dir = root.path().join("aliases");
        let installed = root.path().join(".local/bin/codex");
        fs::create_dir_all(&extension_dir).unwrap();
        fs::create_dir_all(&alias_dir).unwrap();
        fs::create_dir_all(installed.parent().unwrap()).unwrap();
        let extension = extension_dir.join("codex");
        write_executable(&extension, b"#!/bin/sh\nexit 0\n");
        std::os::unix::fs::symlink(&extension, alias_dir.join("codex")).unwrap();
        let paths = env::join_paths([&alias_dir, &extension_dir]).unwrap();
        assert!(interactive_codex_with(Some(&paths), root.path()).is_none());
        write_executable(&installed, b"#!/bin/sh\nexit 0\n");
        assert_eq!(
            interactive_codex_with(Some(&paths), root.path()).unwrap(),
            installed
        );
    }

    #[test]
    fn cli_launch_preserves_paths_and_isolates_both_homes() {
        let temp = tempfile::tempdir().unwrap();
        let workspace = temp.path().join("Client's workspace 工具");
        let home = temp.path().join("isolated account");
        fs::create_dir_all(&workspace).unwrap();
        fs::create_dir_all(&home).unwrap();
        let codex = temp.path().join("fake codex");
        write_executable(&codex, b"#!/bin/sh\ntest -z \"${OPENAI_API_KEY+x}\" || exit 1\ntest -z \"${CODEX_API_KEY+x}\" || exit 1\nprintf '%s\\n' \"$CODEX_HOME\" \"$CODEX_SQLITE_HOME\" \"$1\" \"$2\" > cli-capture\n");
        let terminal = temp.path().join("fake terminal");
        write_executable(&terminal, b"#!/bin/sh\nshift\nexec \"$@\"\n");
        let status = Command::new(&terminal)
            .arg("-e")
            .args(cli_arguments(&codex, &home, &home, &workspace))
            .env("OPENAI_API_KEY", "inherited-test-sentinel")
            .env("CODEX_API_KEY", "inherited-test-sentinel")
            .current_dir(&workspace)
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(
            fs::read_to_string(workspace.join("cli-capture")).unwrap(),
            format!(
                "{}\n{}\n-C\n{}\n",
                home.display(),
                home.display(),
                workspace.display()
            )
        );
    }

    fn sample_auth() -> String {
        r#"{"auth_mode":"chatgpt","tokens":{"access_token":"test-only"}}"#.to_string()
    }

    fn sample_input(name: &str) -> SaveProfileInput {
        SaveProfileInput {
            name: name.into(),
            auth_json: sample_auth(),
            notes: None,
        }
    }

    fn write_executable(path: &Path, contents: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[test]
    fn validates_supported_shapes_without_exposing_values() {
        assert_eq!(validate_auth_structure(&sample_auth()).unwrap(), "ChatGPT");
        assert!(validate_auth_structure("[]").is_err());
        assert!(validate_auth_structure(r#"{"auth_mode":"chatgpt"}"#).is_err());
    }

    #[test]
    fn derives_a_supported_chatgpt_plan_without_exposing_the_credential() {
        let claims = serde_json::json!({
            "https://api.openai.com/auth": { "chatgpt_plan_type": "plus" }
        });
        let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
        let auth = format!(
            r#"{{"auth_mode":"chatgpt","tokens":{{"access_token":"header.{payload}.signature"}}}}"#
        );
        assert_eq!(account_tier_from_auth(&auth).as_deref(), Some("Plus"));
        assert_eq!(
            account_tier_from_auth(r#"{"auth_mode":"chatgpt","tokens":{}}"#),
            None
        );
    }

    #[test]
    fn rejects_traversal_identifiers_and_outside_deletes() {
        let (temp, service) = fixture();
        assert!(service.profile_paths("../../.codex").is_err());
        let outside = temp.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        assert!(remove_managed_tree(&service.data_root, &outside).is_err());
        assert!(outside.exists());
    }

    #[test]
    fn metadata_and_directories_are_owner_only() {
        let (_temp, service) = fixture();
        service.add_profile(sample_input("Personal")).unwrap();
        let metadata = service.data_root.join("profiles.json");
        assert_eq!(
            fs::metadata(&metadata).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&service.data_root)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert!(!fs::read_dir(&service.data_root)
            .unwrap()
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().ends_with(".tmp")));
    }

    #[test]
    fn storage_usage_counts_managed_files_without_following_symlinks() {
        let (temp, service) = fixture();
        let first = service.data_root.join("profiles/first.bin");
        let nested = service.data_root.join("profiles/nested/second.bin");
        fs::create_dir_all(nested.parent().unwrap()).unwrap();
        fs::write(&first, vec![0_u8; 11]).unwrap();
        fs::write(&nested, vec![0_u8; 17]).unwrap();
        let outside = temp.path().join("outside.bin");
        fs::write(&outside, vec![0_u8; 1_000]).unwrap();
        symlink(&outside, service.data_root.join("profiles/outside-link")).unwrap();

        assert_eq!(
            service.storage_usage().unwrap().bytes,
            crate::storage_inventory::Inventory::scan(&service.data_root)
                .unwrap()
                .total()
        );
    }

    #[test]
    fn storage_breakdown_reports_profile_and_reclaimable_bytes() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let root = service
            .data_root
            .join("profiles")
            .join(&profile.metadata.id);
        let cache = root.join("vscode-user-data/CachedExtensionVSIXs");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("cached.vsix"), vec![0_u8; 31]).unwrap();
        let usage = service.storage_usage().unwrap();
        let item = usage
            .profiles
            .iter()
            .find(|item| item.id == profile.metadata.id)
            .unwrap();
        assert_eq!(
            item.reclaimable_bytes,
            crate::storage_inventory::Inventory::scan(&service.data_root)
                .unwrap()
                .reclaimable(&[cache.clone()])
        );
        assert!(item.bytes >= item.reclaimable_bytes);
        assert_eq!(usage.reclaimable_bytes, item.reclaimable_bytes);
    }

    #[test]
    fn cache_cleanup_preserves_credentials_sessions_settings_and_extensions() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let root = service
            .data_root
            .join("profiles")
            .join(&profile.metadata.id);
        let cache = root.join("vscode-user-data/CachedExtensionVSIXs");
        let settings = root.join("vscode-user-data/User/settings.json");
        let extension = root.join("vscode-extensions/openai.chatgpt-test/extension.js");
        let session = root.join("codex-home/sessions/2026/session.jsonl");
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        fs::create_dir_all(extension.parent().unwrap()).unwrap();
        fs::create_dir_all(session.parent().unwrap()).unwrap();
        fs::write(cache.join("cached.vsix"), vec![0_u8; 31]).unwrap();
        fs::write(&settings, "settings").unwrap();
        fs::write(&extension, "extension").unwrap();
        fs::write(&session, "session").unwrap();

        let expected = service.storage_usage().unwrap().reclaimable_bytes;
        assert!(expected > 0);
        assert_eq!(
            service.clear_profile_cache(&profile.metadata.id).unwrap(),
            expected
        );
        assert!(!cache.exists());
        assert!(settings.exists());
        assert!(extension.exists());
        assert!(session.exists());
        assert!(root.join("codex-home/auth.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn runtime_retention_never_touches_a_busy_profile() {
        use std::os::unix::net::UnixListener;
        let (_temporary, service) = fixture_with_temp(
            tempfile::Builder::new()
                .prefix("mc")
                .tempdir_in("/tmp")
                .unwrap(),
        );
        let profile = service
            .add_profile(sample_input("Busy runtime fixture"))
            .unwrap();
        let paths = service.profile_paths(&profile.metadata.id).unwrap();
        fs::create_dir_all(paths.codex_home.join("ipc")).unwrap();
        let socket = paths.codex_home.join("ipc/ipc.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        service
            .runtime
            .lock()
            .unwrap()
            .statuses
            .insert(profile.metadata.id.clone(), RuntimeStatus::Running);
        assert!(service
            .prepare_profile_migration(&profile.metadata.id)
            .unwrap_err()
            .contains("Close this profile"));
        assert!(service
            .migrate_profile_shared_storage_with_code(
                &profile.metadata.id,
                Path::new("/unused-bridge"),
                Path::new("/unused-editor")
            )
            .unwrap_err()
            .contains("Close this profile"));
        assert!(socket.exists());
        assert!(!service
            .data_root
            .join("migrations/retained-runtime")
            .exists());
        drop(listener);
    }

    #[test]
    fn chat_cleanup_refuses_an_active_account_before_starting_codex() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        service
            .runtime
            .lock()
            .unwrap()
            .statuses
            .insert(profile.metadata.id.clone(), RuntimeStatus::Running);
        let error = service
            .preview_profile_chats(&profile.metadata.id, crate::chat_cleanup::ChatScope::All)
            .unwrap_err();
        assert!(error.contains("Close this profile"));
        assert!(service
            .clear_profile_chats(&profile.metadata.id, "untrusted-token")
            .unwrap_err()
            .contains("Close this profile"));
        assert!(service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home
            .join("auth.json")
            .exists());
    }

    #[test]
    fn cache_cleanup_refuses_symlink_escapes() {
        let (temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let root = service
            .data_root
            .join("profiles")
            .join(&profile.metadata.id);
        let outside = temp.path().join("outside-cache");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep"), "safe").unwrap();
        let cache = root.join("vscode-user-data/CachedExtensionVSIXs");
        fs::create_dir_all(cache.parent().unwrap()).unwrap();
        symlink(&outside, &cache).unwrap();

        assert!(service.clear_profile_cache(&profile.metadata.id).is_err());
        assert!(outside.join("keep").exists());
    }

    #[test]
    fn cache_cleanup_cannot_follow_a_link_into_another_profile() {
        let (_temp, service) = fixture();
        let first = service.add_profile(sample_input("First")).unwrap();
        let second = service.add_profile(sample_input("Second")).unwrap();
        let second_home = service
            .data_root
            .join("profiles")
            .join(&second.metadata.id)
            .join("codex-home");
        let second_credential = fs::read(second_home.join("auth.json")).unwrap();
        let session = second_home.join("sessions/keep.jsonl");
        fs::create_dir_all(session.parent().unwrap()).unwrap();
        fs::write(&session, b"keep session").unwrap();
        let first_cache = service
            .data_root
            .join("profiles")
            .join(&first.metadata.id)
            .join("vscode-user-data/CachedExtensionVSIXs");
        fs::create_dir_all(first_cache.parent().unwrap()).unwrap();
        symlink(&second_home, &first_cache).unwrap();

        assert!(service.clear_profile_cache(&first.metadata.id).is_err());
        assert_eq!(
            fs::read(second_home.join("auth.json")).unwrap(),
            second_credential
        );
        assert_eq!(fs::read(&session).unwrap(), b"keep session");
        assert!(service
            .list_profiles()
            .unwrap()
            .iter()
            .any(|profile| profile.metadata.id == second.metadata.id));
    }

    #[test]
    fn profile_deletion_rejects_a_link_before_removing_account_record() {
        let (_temp, service) = fixture();
        let first = service.add_profile(sample_input("First")).unwrap();
        let second = service.add_profile(sample_input("Second")).unwrap();
        let first_root = service.data_root.join("profiles").join(&first.metadata.id);
        let second_root = service.data_root.join("profiles").join(&second.metadata.id);
        let second_credential = fs::read(second_root.join("codex-home/auth.json")).unwrap();
        fs::remove_dir_all(&first_root).unwrap();
        symlink(&second_root, &first_root).unwrap();

        assert!(service.delete_profile(&first.metadata.id).is_err());
        assert_eq!(
            fs::read(second_root.join("codex-home/auth.json")).unwrap(),
            second_credential
        );
        assert!(service.secrets.get(&first.metadata.id).is_ok());
        let records = service.load_metadata().unwrap();
        assert!(records
            .iter()
            .any(|profile| profile.id == first.metadata.id));
        assert!(records
            .iter()
            .any(|profile| profile.id == second.metadata.id));
    }

    #[test]
    fn cache_cleanup_refuses_running_profiles() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        service
            .runtime
            .lock()
            .unwrap()
            .statuses
            .insert(profile.metadata.id.clone(), RuntimeStatus::Running);
        assert_eq!(
            service
                .clear_profile_cache(&profile.metadata.id)
                .unwrap_err(),
            "Close this profile's app windows before clearing its cache"
        );
    }

    #[test]
    fn standalone_process_blocks_mutation_even_without_launcher_runtime_state() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Desktop test")).unwrap();
        let home = service.desktop_home(&profile.metadata.id).unwrap();
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read line", "disposable-desktop-test"])
            .arg(format!("--user-data-dir={}", home.display()))
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let running = service.list_profiles().unwrap()[0].status;
        let cache_blocked = service.clear_profile_cache(&profile.metadata.id).is_err();
        let deletion_blocked = service.delete_profile(&profile.metadata.id).is_err();
        let edit_blocked = service
            .update_profile(&profile.metadata.id, "Changed".into(), None, None)
            .is_err();
        drop(child.stdin.take());
        let _ = child.wait();
        assert_eq!(running, RuntimeStatus::Running);
        assert!(cache_blocked && deletion_blocked && edit_blocked);
        assert_eq!(service.load_metadata().unwrap()[0].name, "Desktop test");
        assert_eq!(
            service
                .read_persisted_profile_credential(&profile.metadata.id)
                .unwrap()
                .unwrap(),
            sample_auth()
        );
    }

    #[test]
    fn signed_out_marker_prevents_keyring_restore_and_reauthentication_clears_it() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Desktop test")).unwrap();
        let home = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home;
        fs::remove_file(home.join("auth.json")).unwrap();
        write_private_file(&home.join(".multi-codex-signed-out"), b"signed-out\n").unwrap();
        assert!(service
            .current_profile_credential(&profile.metadata.id)
            .unwrap_err()
            .contains("signed out"));
        assert!(!home.join("auth.json").exists());
        assert_eq!(
            service.secrets.get(&profile.metadata.id).unwrap(),
            sample_auth()
        );
        service
            .update_profile(
                &profile.metadata.id,
                profile.metadata.name,
                Some(sample_auth()),
                None,
            )
            .unwrap();
        assert!(!home.join(".multi-codex-signed-out").exists());
        assert_eq!(
            service
                .current_profile_credential(&profile.metadata.id)
                .unwrap(),
            sample_auth()
        );
    }

    #[test]
    fn desktop_history_import_copies_active_and_archived_chats_without_overwriting() {
        let (temp, service) = fixture();
        let profile = service
            .add_profile(sample_input("Desktop history"))
            .unwrap();
        let home = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home;
        let source = &service.global_codex_home;
        fs::create_dir_all(source).unwrap();
        fs::write(source.join("auth.json"), b"unmanaged authentication").unwrap();
        let project = temp.path().join("Imported project");
        fs::create_dir(&project).unwrap();
        let transcript = |id: &str, message: &str| {
            format!(
                "{}\n{}\n",
                serde_json::json!({"timestamp":"2026-11-24T01:02:03Z","type":"session_meta","payload":{"id":id,"timestamp":"2026-11-24T01:02:03Z","cwd":project,"originator":"Codex Desktop","cli_version":"0.172.0","source":"vscode","model_provider":"openai"}}),
                serde_json::json!({"timestamp":"2026-11-24T01:02:04Z","type":"event_msg","payload":{"type":"user_message","message":message}})
            )
        };
        let managed_project = "019abb40-5d00-7000-8000-000000000004";
        let regular_project = "019abb40-5d00-7000-8000-000000000005";
        let regular_native_project = "019abb40-5d00-7000-8000-000000000006";
        let source_state = serde_json::json!({
            "local-projects": {
                regular_project: {
                    "id":regular_project,"name":"Imported project","rootPaths":[project],"createdAt":1,"updatedAt":1,
                    "chatGptBacking":{"accountId":"regular-account"}
                }
            },
            "project-order":[regular_project],
            "electron-account-renderer-state-v1":{"accountId":"regular-account"}
        });
        let state_path = ".codex-global-state.json";
        let target_state = serde_json::json!({
            "local-projects": {
                managed_project: {"id":managed_project,"name":"Managed project","rootPaths":[],"createdAt":1,"updatedAt":1}
            },
            "project-order":[managed_project],
            "electron-account-renderer-state-v1":{"accountId":"managed-account"}
        });
        fs::write(
            source.join(state_path),
            serde_json::to_vec(&source_state).unwrap(),
        )
        .unwrap();
        fs::write(
            home.join(state_path),
            serde_json::to_vec(&target_state).unwrap(),
        )
        .unwrap();

        let active = "019abb40-5d00-7000-8000-000000000001";
        let archived = "019abb40-5d00-7000-8000-000000000002";
        let conflict = "019abb40-5d00-7000-8000-000000000003";
        {
            let database = rusqlite::Connection::open(source.join("state_5.sqlite")).unwrap();
            database.execute_batch(
                "CREATE TABLE projects (id TEXT, name TEXT, position INTEGER, created_at_ms INTEGER, updated_at_ms INTEGER);
                 CREATE TABLE project_roots (project_id TEXT, position INTEGER, path TEXT);
                 CREATE TABLE threads (id TEXT, project_id TEXT);"
            ).unwrap();
            database
                .execute(
                    "INSERT INTO projects VALUES (?1, 'Native source project', 0, 1, 1)",
                    [regular_native_project],
                )
                .unwrap();
            database
                .execute(
                    "INSERT INTO project_roots VALUES (?1, 0, ?2)",
                    [regular_native_project, project.to_str().unwrap()],
                )
                .unwrap();
            database
                .execute(
                    "INSERT INTO threads VALUES (?1, ?2)",
                    [active, regular_native_project],
                )
                .unwrap();
        }
        let filename = |id| format!("rollout-2026-11-24T01-02-03-{id}.jsonl");
        let active_path = Path::new("sessions/2026/11/24").join(filename(active));
        let archived_path = Path::new("archived_sessions").join(filename(archived));
        let conflict_path = Path::new("sessions/2026/11/24").join(filename(conflict));
        for (relative, id) in [
            (&active_path, active),
            (&archived_path, archived),
            (&conflict_path, conflict),
        ] {
            fs::create_dir_all(source.join(relative).parent().unwrap()).unwrap();
            fs::write(
                source.join(relative),
                transcript(id, "unmanaged conversation"),
            )
            .unwrap();
        }
        let saved_conflict = home.join("archived_sessions").join(filename(conflict));
        fs::create_dir_all(saved_conflict.parent().unwrap()).unwrap();
        fs::write(
            &saved_conflict,
            transcript(conflict, "managed conversation"),
        )
        .unwrap();
        let backend =
            std::env::var_os("MULTI_CODEX_TEST_DESKTOP_HISTORY_BACKEND").map(PathBuf::from);
        if let Some(backend) = &backend {
            // Start once before the import to finalize SQLite's initial scan.
            let mut server = crate::chat_cleanup::LocalServer::start(backend, &home).unwrap();
            let listed = server
                .request("thread/list", serde_json::json!({"useStateDbOnly":true}))
                .unwrap();
            assert!(listed["data"].as_array().unwrap().is_empty());
        }
        let imported = service
            .import_desktop_history_with_backend(&profile.metadata.id, backend.as_deref())
            .unwrap();
        assert_eq!((imported.chats, imported.projects), (2, 2));
        let state: serde_json::Value =
            serde_json::from_slice(&fs::read(home.join(state_path)).unwrap()).unwrap();
        assert_eq!(
            state["project-order"],
            serde_json::json!([managed_project, regular_project, regular_native_project])
        );
        assert_eq!(
            state["thread-project-assignments"][active]["projectId"],
            regular_native_project
        );
        assert!(state["local-projects"][regular_project]["chatGptBacking"].is_null());
        assert_eq!(
            state["electron-account-renderer-state-v1"],
            target_state["electron-account-renderer-state-v1"]
        );
        assert_eq!(
            fs::read(source.join(state_path)).unwrap(),
            serde_json::to_vec(&source_state).unwrap()
        );
        if let Some(backend) = &backend {
            let mut server = crate::chat_cleanup::LocalServer::start(backend, &home).unwrap();
            let listed = server
                .request("thread/list", serde_json::json!({"useStateDbOnly":true}))
                .unwrap();
            let imported = listed["data"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["id"] == active)
                .expect("native desktop index contains the copied chat");
            assert_eq!(imported["preview"], "unmanaged conversation");
            let project_id = imported["projectId"]
                .as_str()
                .expect("native chat has its project");
            let project = server
                .request("project/read", serde_json::json!({"projectId":project_id}))
                .unwrap();
            assert_eq!(project["project"]["name"], "Native source project");
            let listed = server
                .request(
                    "thread/list",
                    serde_json::json!({"archived":true,"useStateDbOnly":true}),
                )
                .unwrap();
            assert!(listed["data"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == archived));
        }
        for path in [&active_path, &archived_path] {
            assert_eq!(
                fs::read(home.join(path)).unwrap(),
                fs::read(source.join(path)).unwrap()
            );
        }
        assert_eq!(
            service
                .import_desktop_history_with_backend(&profile.metadata.id, backend.as_deref())
                .unwrap()
                .chats,
            0
        );
        assert!(!home.join(conflict_path).exists());
        assert_eq!(
            fs::read_to_string(saved_conflict).unwrap(),
            transcript(conflict, "managed conversation")
        );
        assert_eq!(
            fs::read_to_string(home.join("auth.json")).unwrap(),
            sample_auth()
        );
        assert_eq!(
            fs::read(source.join("auth.json")).unwrap(),
            b"unmanaged authentication"
        );
    }

    #[test]
    fn native_history_standalone_launch_keeps_login_home_and_shares_catalog() {
        let (temp, service) = fixture();
        let a = service.add_profile(sample_input("Native A")).unwrap();
        let b = service.add_profile(sample_input("Native B")).unwrap();
        service.enable_native_history().unwrap();
        let workspace = temp.path().join("Shared project 工具");
        fs::create_dir(&workspace).unwrap();
        let launcher = temp.path().join("desktop-capture");
        write_executable(&launcher, b"#!/bin/sh\nprintf '%s\\n' \"$CODEX_HOME\" \"$CODEX_SQLITE_HOME\" > \"$CODEX_HOME/capture.tmp\"\nmv \"$CODEX_HOME/capture.tmp\" \"$CODEX_HOME/capture\"\n");

        let history = service.data_root.join(crate::native_history::DIRECTORY);
        for profile in [a, b] {
            let id = &profile.metadata.id;
            service
                .launch_standalone_with_command(id, &workspace, &launcher)
                .unwrap();
            let home = service.codex_home(id).unwrap();
            let capture = home.join("capture");
            let deadline = Instant::now() + Duration::from_secs(3);
            while !capture.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            let output = fs::read_to_string(capture).unwrap();
            let actual: Vec<_> = output
                .lines()
                .map(|line| fs::canonicalize(line).unwrap())
                .collect();
            assert_eq!(
                actual,
                [
                    fs::canonicalize(home).unwrap(),
                    fs::canonicalize(&history).unwrap()
                ]
            );
        }
    }

    #[test]
    fn standalone_launcher_reuses_auth_without_changing_global_or_vscode_data() {
        let (temp, service) = fixture();
        let profile = service.add_profile(sample_input("Desktop test")).unwrap();
        let paths = service.profile_paths(&profile.metadata.id).unwrap();
        fs::create_dir_all(&service.global_codex_home).unwrap();
        fs::write(
            service.global_codex_home.join("auth.json"),
            b"global-sentinel",
        )
        .unwrap();
        let workspace = temp.path().join("Project with spaces 工具");
        fs::create_dir(&workspace).unwrap();
        let launcher = temp.path().join("desktop");
        write_executable(&launcher, b"#!/bin/sh\nprintf '%s\\n' \"$CODEX_HOME\" \"$CODEX_ELECTRON_USER_DATA_PATH\" \"$CODEX_SQLITE_HOME\" \"$PWD\" \"$@\" > \"$CODEX_HOME/launch-test.tmp\"\nmv \"$CODEX_HOME/launch-test.tmp\" \"$CODEX_HOME/launch-test\"\n");
        service
            .launch_standalone_with_command(&profile.metadata.id, &workspace, &launcher)
            .unwrap();
        let output = paths.codex_home.join("launch-test");
        let deadline = Instant::now() + Duration::from_secs(3);
        while !output.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let text = fs::read_to_string(output).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(
            fs::canonicalize(lines[0]).unwrap(),
            fs::canonicalize(&paths.codex_home).unwrap()
        );
        assert_eq!(
            fs::canonicalize(lines[1]).unwrap(),
            fs::canonicalize(&paths.desktop_home).unwrap()
        );
        assert_eq!(
            fs::canonicalize(lines[2]).unwrap(),
            fs::canonicalize(&paths.codex_home).unwrap()
        );
        assert_eq!(
            fs::canonicalize(lines[3]).unwrap(),
            fs::canonicalize(&workspace).unwrap()
        );
        assert_eq!(
            lines.len(),
            5,
            "Desktop must not receive an open-project argument"
        );
        assert!(!paths.vscode_home.exists());
        assert_eq!(
            fs::read(service.global_codex_home.join("auth.json")).unwrap(),
            b"global-sentinel"
        );
        assert_eq!(
            fs::read_to_string(paths.codex_home.join("auth.json")).unwrap(),
            sample_auth()
        );
        #[cfg(target_os = "macos")]
        remove_macos_standalone_aliases(&paths, &profile.metadata.id);
    }

    #[test]
    fn credential_is_materialized_privately_and_persists_between_launches() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let codex_home = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home;
        let auth_path = codex_home.join("auth.json");
        assert_eq!(fs::read_to_string(&auth_path).unwrap(), sample_auth());
        assert_eq!(
            fs::metadata(&auth_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            service
                .current_profile_credential(&profile.metadata.id)
                .unwrap(),
            sample_auth()
        );
        assert!(auth_path.exists());
    }

    #[test]
    fn persisted_credential_is_preferred_and_synchronized_to_the_keyring() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let auth_path = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home
            .join("auth.json");
        let refreshed = r#"{"auth_mode":"chatgpt","tokens":{"access_token":"refreshed"}}"#;
        write_private_file(&auth_path, refreshed.as_bytes()).unwrap();

        assert_eq!(
            service
                .current_profile_credential(&profile.metadata.id)
                .unwrap(),
            refreshed
        );
        assert_eq!(
            service.secrets.get(&profile.metadata.id).unwrap(),
            refreshed
        );
    }

    #[test]
    fn browser_reauthentication_replaces_only_the_existing_profiles_credential() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let pending = service
            .prepare_profile_reauthentication(&profile.metadata.id)
            .unwrap();
        let replacement =
            r#"{"auth_mode":"chatgpt","tokens":{"access_token":"fresh-browser-session"}}"#;
        write_private_file(
            &pending.codex_home.join("auth.json"),
            replacement.as_bytes(),
        )
        .unwrap();

        let updated = service.finish_device_login(pending).unwrap();

        assert_eq!(updated.metadata.id, profile.metadata.id);
        assert_eq!(updated.metadata.name, profile.metadata.name);
        assert_eq!(service.load_metadata().unwrap().len(), 1);
        assert_eq!(
            service.secrets.get(&profile.metadata.id).unwrap(),
            replacement
        );
        assert_eq!(
            service
                .read_persisted_profile_credential(&profile.metadata.id)
                .unwrap()
                .as_deref(),
            Some(replacement)
        );
    }

    #[test]
    fn updating_a_profile_replaces_the_persisted_credential() {
        let (_temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let replacement = r#"{"auth_mode":"chatgpt","tokens":{"access_token":"replacement"}}"#;
        service
            .update_profile(
                &profile.metadata.id,
                "Work".into(),
                Some(replacement.into()),
                None,
            )
            .unwrap();

        let auth_path = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home
            .join("auth.json");
        assert_eq!(fs::read_to_string(auth_path).unwrap(), replacement);
        assert_eq!(
            service.secrets.get(&profile.metadata.id).unwrap(),
            replacement
        );
    }

    #[test]
    fn repeat_launches_use_new_windows_and_keep_the_profile_credential() {
        let (temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let workspace = temp.path().join("workspace 工具 with spaces");
        fs::create_dir(&workspace).unwrap();
        let launcher = temp.path().join("bin/code");
        write_executable(
            &launcher,
            b"#!/bin/sh\nfor arg; do last=\"$arg\"; done\nprintf '%s\\n' \"$last\" >> \"$(dirname \"$0\")/launches\"\nsh -c 'sleep 1' multi-codex-profile \"$@\" &\n",
        );

        service
            .launch_profile_with_command(&profile.metadata.id, &workspace, &launcher)
            .unwrap();
        service
            .launch_profile_with_command(&profile.metadata.id, &workspace, &launcher)
            .unwrap();

        let launches = temp.path().join("bin/launches");
        let deadline = Instant::now() + Duration::from_secs(2);
        let requests = loop {
            let requests = fs::read_to_string(&launches).unwrap_or_default();
            if requests.lines().count() == 2 {
                break requests;
            }
            assert!(
                Instant::now() < deadline,
                "the fake launcher did not receive both window requests"
            );
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(requests.lines().count(), 2);
        let descriptors: Vec<_> = requests.lines().map(PathBuf::from).collect();
        assert_ne!(descriptors[0], descriptors[1]);
        for descriptor in descriptors {
            assert_eq!(descriptor.extension().unwrap(), "code-workspace");
            let contents: serde_json::Value =
                serde_json::from_slice(&fs::read(&descriptor).unwrap()).unwrap();
            assert_eq!(
                contents["folders"][0]["path"],
                workspace.canonicalize().unwrap().to_str().unwrap()
            );
            assert_eq!(
                fs::metadata(&descriptor).unwrap().permissions().mode() & 0o777,
                0o600
            );
            assert_eq!(
                fs::metadata(descriptor.parent().unwrap())
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o700
            );
        }
        assert_eq!(fs::read_dir(&workspace).unwrap().count(), 0);

        std::thread::sleep(Duration::from_millis(1200));
        let auth_path = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home
            .join("auth.json");
        assert_eq!(fs::read_to_string(auth_path).unwrap(), sample_auth());
    }

    #[test]
    fn failed_launch_keeps_the_persisted_profile_credential() {
        let (temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let workspace = temp.path().join("workspace");
        fs::create_dir(&workspace).unwrap();
        let missing_launcher = temp.path().join("missing-code");

        assert!(service
            .launch_profile_with_command(&profile.metadata.id, &workspace, &missing_launcher)
            .is_err());
        let auth_path = service
            .profile_paths(&profile.metadata.id)
            .unwrap()
            .codex_home
            .join("auth.json");
        assert_eq!(fs::read_to_string(auth_path).unwrap(), sample_auth());
        let launch_root = service
            .data_root
            .join("profiles")
            .join(&profile.metadata.id)
            .join("launch-workspaces");
        assert_eq!(fs::read_dir(launch_root).unwrap().count(), 0);
    }

    #[test]
    fn launch_workspaces_refuse_symlink_escapes() {
        let (temp, service) = fixture();
        let profile = service.add_profile(sample_input("Work")).unwrap();
        let profile_root = service
            .data_root
            .join("profiles")
            .join(&profile.metadata.id);
        let outside = temp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, profile_root.join("launch-workspaces")).unwrap();
        assert!(create_launch_workspace(&service.data_root, &profile_root, &outside).is_err());
        assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
    }

    #[test]
    fn delete_removes_only_selected_profile_data_and_secret() {
        let (_temp, service) = fixture();
        let first = service.add_profile(sample_input("First")).unwrap();
        let second = service.add_profile(sample_input("Second")).unwrap();
        let first_home = service
            .profile_paths(&first.metadata.id)
            .unwrap()
            .codex_home;
        let second_home = service
            .profile_paths(&second.metadata.id)
            .unwrap()
            .codex_home;
        ensure_private_managed_dir(&service.data_root, &first_home).unwrap();
        ensure_private_managed_dir(&service.data_root, &second_home).unwrap();
        service.delete_profile(&first.metadata.id).unwrap();
        assert!(!first_home.exists());
        assert!(second_home.exists());
        assert!(service.secrets.get(&first.metadata.id).is_err());
        assert!(service.secrets.get(&second.metadata.id).is_ok());
    }

    #[test]
    fn launch_arguments_keep_state_isolated() {
        let temp = tempfile::tempdir().unwrap();
        let codex = temp.path().join("codex");
        let vscode = temp.path().join("vscode");
        let extensions = temp.path().join("extensions");
        let workspace = temp.path().join("workspace");
        let command = build_vscode_command_with(&codex, &codex, &vscode, &extensions, &workspace);
        let args: Vec<_> = command.get_args().map(|value| value.to_owned()).collect();
        assert!(args.iter().any(|argument| argument == "--new-window"));
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--user-data-dir" && pair[1] == vscode.as_os_str()));
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--extensions-dir" && pair[1] == extensions.as_os_str()));
        assert!(args
            .iter()
            .any(|argument| argument == workspace.as_os_str()));
        assert!(!args.iter().any(|argument| argument == "--wait"));
        assert_eq!(
            command
                .get_envs()
                .find(|(key, _)| *key == "CODEX_HOME")
                .unwrap()
                .1
                .unwrap(),
            codex.as_os_str()
        );
        assert_eq!(
            command
                .get_envs()
                .find(|(key, _)| *key == "CODEX_SQLITE_HOME")
                .unwrap()
                .1
                .unwrap(),
            codex.as_os_str()
        );
        for key in [
            "VSCODE_IPC_HOOK_CLI",
            "VSCODE_PID",
            "VSCODE_CWD",
            "ELECTRON_RUN_AS_NODE",
        ] {
            assert!(command
                .get_envs()
                .any(|(name, value)| name == key && value.is_none()));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_launch_uses_native_app_instead_of_detached_cli() {
        let temp = tempfile::tempdir().unwrap();
        let contents = temp.path().join("Visual Studio Code.app/Contents");
        let cli = contents.join("Resources/app/bin/code");
        let native = contents.join("MacOS/Code");
        write_executable(&cli, b"#!/bin/sh\nexit 0\n");
        write_executable(&native, b"native");
        let command = build_vscode_command_with(
            &cli,
            Path::new("/codex"),
            Path::new("/data"),
            Path::new("/extensions"),
            Path::new("/workspace"),
        );
        assert_eq!(
            command.get_program(),
            native.canonicalize().unwrap().as_os_str()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_launch_clears_inherited_electron_entrypoint() {
        let command = build_vscode_command_with(
            Path::new("/code"),
            Path::new("/codex"),
            Path::new("/data"),
            Path::new("/extensions"),
            Path::new("/workspace"),
        );
        for key in ["VSCODE_ESM_ENTRYPOINT", "VSCODE_IPC_HOOK"] {
            assert!(
                command
                    .get_envs()
                    .any(|(name, value)| name == key && value.is_none()),
                "{key} must not route the new app into the parent extension host"
            );
        }
    }

    #[test]
    fn profile_config_forces_file_based_credentials() {
        let temp = tempfile::tempdir().unwrap();
        write_codex_config(temp.path()).unwrap();
        assert_eq!(
            fs::read_to_string(temp.path().join("config.toml")).unwrap(),
            "# Managed by Multi Codex. Keep each profile's Codex login isolated.\ncli_auth_credentials_store = \"file\"\n"
        );
    }

    #[test]
    fn profile_config_preserves_preferences_comments_and_sections() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let original = "# My Codex preferences\nmodel = \"gpt-6\"\ncli_auth_credentials_store = \"keyring\" # credential setting\n\n[features]\nexperimental = true\n";
        fs::write(&path, original).unwrap();
        write_codex_config(temp.path()).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        let parsed = saved.parse::<DocumentMut>().unwrap();
        assert_eq!(parsed["cli_auth_credentials_store"].as_str(), Some("file"));
        assert_eq!(parsed["model"].as_str(), Some("gpt-6"));
        assert_eq!(parsed["features"]["experimental"].as_bool(), Some(true));
        assert!(saved.contains("# My Codex preferences"));
        assert!(saved.contains("# credential setting"));
        write_codex_config(temp.path()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), saved);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn profile_config_adds_missing_root_setting_without_moving_header_or_tables() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(
            &path,
            "# Project-specific preferences\nmodel = \"gpt-6\"\n\n[features]\nexperimental = true\n",
        )
        .unwrap();
        write_codex_config(temp.path()).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.starts_with(
            "# Project-specific preferences\ncli_auth_credentials_store = \"file\"\n"
        ));
        let parsed = saved.parse::<DocumentMut>().unwrap();
        assert_eq!(parsed["model"].as_str(), Some("gpt-6"));
        assert_eq!(parsed["features"]["experimental"].as_bool(), Some(true));
    }

    #[test]
    fn profile_config_rejects_invalid_or_linked_file_without_overwriting_it() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let invalid = "[features\n";
        fs::write(&path, invalid).unwrap();
        assert!(write_codex_config(temp.path()).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        fs::remove_file(&path).unwrap();

        let outside = temp.path().join("outside-config.toml");
        fs::write(&outside, "model = \"keep-me\"\n").unwrap();
        symlink(&outside, &path).unwrap();
        assert!(write_codex_config(temp.path()).is_err());
        assert_eq!(
            fs::read_to_string(&outside).unwrap(),
            "model = \"keep-me\"\n"
        );
        assert!(fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[test]
    fn protected_file_write_is_atomic_private_and_rejects_symlink_targets() {
        use std::io::Read;

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("auth.json");
        fs::write(&path, b"previous-credential").unwrap();
        let mut previous = File::open(&path).unwrap();
        write_private_file(&path, b"new-credential").unwrap();
        let mut old_contents = String::new();
        previous.read_to_string(&mut old_contents).unwrap();
        assert_eq!(old_contents, "previous-credential");
        assert_eq!(fs::read(&path).unwrap(), b"new-credential");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let outside_auth = temp.path().join("outside-auth");
        fs::write(&outside_auth, b"keep-auth").unwrap();
        fs::remove_file(&path).unwrap();
        symlink(&outside_auth, &path).unwrap();
        assert!(write_private_file(&path, b"replacement-auth").is_err());
        assert_eq!(fs::read(&outside_auth).unwrap(), b"keep-auth");

        let outside = temp.path().join("outside-marker");
        fs::write(&outside, b"keep-me").unwrap();
        let marker = temp.path().join(".multi-codex-signed-out");
        symlink(&outside, &marker).unwrap();
        assert!(write_private_file(&marker, b"signed-out\n").is_err());
        assert_eq!(fs::read(&outside).unwrap(), b"keep-me");
    }

    #[test]
    fn finds_codex_bundled_with_the_newest_vscode_extension() {
        let temp = tempfile::tempdir().unwrap();
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        let platform = "linux-x86_64";
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        let platform = "linux-aarch64";
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        let platform = "darwin-x86_64";
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        let platform = "darwin-arm64";
        let older = temp
            .path()
            .join(".vscode/extensions/openai.chatgpt-1.0.0/bin")
            .join(platform)
            .join("codex");
        let newest = temp
            .path()
            .join(".vscode/extensions/openai.chatgpt-2.0.0/bin")
            .join(platform)
            .join("codex");
        write_executable(&older, b"old");
        write_executable(&newest, b"new");
        assert_eq!(find_extension_codex(temp.path()), Some(newest));
    }

    #[test]
    fn resolves_extension_codex_when_desktop_path_is_restricted() {
        let temp = tempfile::tempdir().unwrap();
        let path_dir = temp.path().join("desktop-path");
        fs::create_dir(&path_dir).unwrap();
        let path = env::join_paths([&path_dir]).unwrap();
        let extension = temp
            .path()
            .join(".vscode/extensions/openai.chatgpt-1.0.0/bin")
            .join(if cfg!(target_arch = "aarch64") {
                if cfg!(target_os = "macos") {
                    "darwin-arm64"
                } else {
                    "linux-aarch64"
                }
            } else if cfg!(target_os = "macos") {
                "darwin-x86_64"
            } else {
                "linux-x86_64"
            })
            .join("codex");
        write_executable(&extension, b"codex");

        assert_eq!(
            resolve_command_with("codex", Some(path.as_os_str()), temp.path()),
            Some(extension)
        );
    }

    #[test]
    fn skips_non_executable_candidates_and_returns_actionable_error() {
        let temp = tempfile::tempdir().unwrap();
        let path_dir = temp.path().join("bin");
        fs::create_dir(&path_dir).unwrap();
        fs::write(path_dir.join("codex"), b"not executable").unwrap();
        let path = env::join_paths([&path_dir]).unwrap();

        let error = require_codex_command(Some(path.as_os_str()), temp.path()).unwrap_err();
        assert_eq!(
            error,
            "Codex CLI was not found. Install Codex or the OpenAI VS Code extension, then reopen Multi Codex"
        );
    }

    #[test]
    fn finds_current_macos_extension_layouts() {
        for (platform, directory) in [
            ("darwin-arm64", "macos-aarch64"),
            ("darwin-x86_64", "macos-x86_64"),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let binary = temp
                .path()
                .join(".vscode/extensions/openai.chatgpt-26.930.51102/bin")
                .join(directory)
                .join("codex");
            write_executable(&binary, b"codex");
            assert_eq!(
                find_extension_codex_for_platform(temp.path(), platform),
                Some(binary)
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires a local Codex installation and signed-in account"]
    fn macos_live_import_and_limits_use_isolated_credentials() {
        let home = dirs::home_dir().unwrap();
        let source = crate::settings::global_codex_home(
            &home,
            env::var_os("CODEX_HOME"),
            &crate::settings::load().unwrap(),
        )
        .unwrap()
        .join("auth.json");
        let original = fs::read(&source).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let global = temp.path().join("global");
        fs::create_dir(&global).unwrap();
        write_private_file(&global.join("auth.json"), &original).unwrap();
        let service = ProfileService::new(
            temp.path().join("data"),
            global,
            home.join(".vscode/extensions"),
            MemorySecrets::default(),
            CodexCliRecognizer,
        )
        .unwrap();
        let profile = service
            .import_current("Mac smoke test".into(), None)
            .unwrap();
        assert_eq!(service.list_profiles().unwrap().len(), 1);
        let paths = service.profile_paths(&profile.metadata.id).unwrap();
        crate::usage::read_profile_limits(&paths.codex_home).unwrap();
        service.delete_profile(&profile.metadata.id).unwrap();
        assert!(service.list_profiles().unwrap().is_empty());
        assert!(
            fs::read(source).unwrap() == original,
            "Global credentials changed"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "opens a disposable native Terminal tab"]
    fn macos_live_cli_launch_is_isolated() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp
            .path()
            .canonicalize()
            .unwrap()
            .join("Client's paths 工具");
        let service = ProfileService::new(
            root.join("data"),
            root.join("global"),
            root.join("extensions"),
            MemorySecrets::default(),
            AcceptAuth,
        )
        .unwrap();
        fs::create_dir_all(&service.global_codex_home).unwrap();
        fs::write(
            service.global_codex_home.join("auth.json"),
            b"global-sentinel",
        )
        .unwrap();
        let profile = service.add_profile(sample_input("Terminal smoke")).unwrap();
        let peer = service.add_profile(sample_input("Untouched peer")).unwrap();
        let paths = service.profile_paths(&profile.metadata.id).unwrap();
        let peer_auth = service
            .profile_paths(&peer.metadata.id)
            .unwrap()
            .codex_home
            .join("auth.json");
        let original = fs::read(paths.codex_home.join("auth.json")).unwrap();
        let peer_original = fs::read(&peer_auth).unwrap();
        let workspace = root.join("Project's folder 工具");
        fs::create_dir_all(&workspace).unwrap();
        let codex = root.join("fake codex");
        write_executable(&codex, b"#!/bin/sh\ntest -z \"${OPENAI_API_KEY+x}\" || exit 1\ntest -z \"${CODEX_API_KEY+x}\" || exit 1\nprintf '%s\\n' \"$$\" \"$CODEX_HOME\" \"$CODEX_SQLITE_HOME\" \"$1\" \"$2\" > \"$2/cli-capture\"\nexec /bin/sleep 30\n");
        service
            .launch_cli_profile_with_command(&profile.metadata.id, &workspace, &codex)
            .unwrap();
        let capture = workspace.join("cli-capture");
        let deadline = Instant::now() + Duration::from_secs(15);
        while !capture.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        let captured = fs::read_to_string(capture).expect("Terminal did not run the isolated CLI");
        let pid = captured.lines().next().unwrap().parse::<u32>().unwrap();
        // The fixture writes its marker before exec. macOS can briefly fail
        // process inspection while that PID changes from the shell to sleep.
        let deadline = Instant::now() + Duration::from_secs(15);
        while !process_uses_profile(pid, &paths.codex_home) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        let detected = process_uses_profile(pid, &paths.codex_home);
        let running = service
            .list_profiles()
            .unwrap()
            .into_iter()
            .find(|listed| listed.metadata.id == profile.metadata.id)
            .unwrap()
            .status
            == RuntimeStatus::Running;
        let deletion = service.delete_profile(&profile.metadata.id);
        let cleanup = service.clear_profile_cache(&profile.metadata.id);
        // Kill only the PID written by this disposable fixture.
        Command::new("/bin/kill")
            .args(["-TERM", &pid.to_string()])
            .status()
            .unwrap();
        assert_eq!(
            captured,
            format!(
                "{pid}\n{}\n{}\n-C\n{}\n",
                paths.codex_home.display(),
                paths.codex_home.display(),
                workspace.display()
            )
        );
        assert!(
            detected && running && deletion.is_err() && cleanup.is_err(),
            "CLI guards: detected={detected}, running={running}, deletion_blocked={}, cleanup_blocked={}",
            deletion.is_err(), cleanup.is_err()
        );
        assert!(!fs::read_dir(&paths.codex_home).unwrap().any(|entry| entry
            .unwrap()
            .path()
            .extension()
            .is_some_and(|extension| extension == "command")));
        assert_eq!(
            fs::read(paths.codex_home.join("auth.json")).unwrap(),
            original
        );
        assert_eq!(fs::read(peer_auth).unwrap(), peer_original);
        assert_eq!(
            fs::read(service.global_codex_home.join("auth.json")).unwrap(),
            b"global-sentinel"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires access to the native macOS Keychain"]
    fn macos_live_keychain_round_trip() {
        let id = Uuid::new_v4().to_string();
        let store = KeyringSecretStore;
        store.set(&id, "multi-codex-test-credential").unwrap();
        let result = store.get(&id);
        store.delete(&id).unwrap();
        assert_eq!(result.unwrap(), "multi-codex-test-credential");
        assert!(store.get(&id).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "opens disposable Codex desktop windows; requires the verified desktop installation"]
    fn macos_live_standalone_launch_is_detected() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp
            .path()
            .canonicalize()
            .unwrap()
            .join("Mac profile paths with spaces 工具");
        let service = ProfileService::new(
            root.join("Library/Application Support/multi-codex"),
            root.join("global"),
            root.join("extensions"),
            MemorySecrets::default(),
            AcceptAuth,
        )
        .unwrap();
        fs::create_dir_all(&service.global_codex_home).unwrap();
        fs::write(
            service.global_codex_home.join("auth.json"),
            b"global-sentinel",
        )
        .unwrap();
        let profile = service
            .add_profile(SaveProfileInput {
                name: "Disposable desktop smoke".into(),
                notes: None,
                auth_json:
                    r#"{"auth_mode":"apikey","OPENAI_API_KEY":"disposable-fixture-not-a-real-key"}"#
                        .into(),
            })
            .unwrap();
        let paths = service.profile_paths(&profile.metadata.id).unwrap();
        let original = fs::read(paths.codex_home.join("auth.json")).unwrap();
        let workspace = root.join("Project with spaces 工具");
        fs::create_dir_all(&workspace).unwrap();
        let inspector_source = root.join("window.swift");
        fs::write(&inspector_source, "import CoreGraphics\nimport Foundation\nlet pid = Int32(CommandLine.arguments[1])!\nlet windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly,.excludeDesktopElements], kCGNullWindowID) as? [[String:Any]] ?? []\nexit(windows.contains { ($0[kCGWindowOwnerPID as String] as? Int32) == pid && ($0[kCGWindowLayer as String] as? Int) == 0 } ? 0 : 1)\n").unwrap();
        let inspector = root.join("window-inspector");
        assert!(Command::new("/usr/bin/swiftc")
            .arg(&inspector_source)
            .arg("-o")
            .arg(&inspector)
            .status()
            .unwrap()
            .success());
        assert!(
            crate::launch_targets::bundled_standalone_cli().is_some(),
            "Desktop-only installations must provide the bundled CLI"
        );
        for attempt in 1..=2 {
            service
                .launch_standalone_profile(&profile.metadata.id, &workspace)
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(60);
            let mut visible = false;
            while Instant::now() < deadline {
                let output = Command::new("/bin/ps")
                    .args(["-axo", "pid="])
                    .output()
                    .unwrap();
                visible = String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .filter_map(|s| s.trim().parse::<u32>().ok())
                    .filter(|pid| process_uses_profile(*pid, &paths.desktop_home))
                    .any(|pid| {
                        Command::new(&inspector)
                            .arg(pid.to_string())
                            .status()
                            .is_ok_and(|s| s.success())
                    });
                if visible {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            let listed_running =
                service.list_profiles().unwrap()[0].status == RuntimeStatus::Running;
            let cleanup_blocked = service.clear_profile_cache(&profile.metadata.id).is_err();
            // Restrict termination to the fresh test profile's exact data path.
            let output = Command::new("/bin/ps")
                .args(["-axo", "pid="])
                .output()
                .unwrap();
            for pid in String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|s| s.trim().parse::<u32>().ok())
            {
                if process_uses_profile(pid, &paths.desktop_home) {
                    let _ = Command::new("/bin/kill")
                        .args(["-TERM", &pid.to_string()])
                        .status();
                }
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            while service.is_running(&profile.metadata.id).unwrap() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(100));
            }
            assert!(
                visible && listed_running && cleanup_blocked,
                "Desktop startup {attempt} did not pass visible-window/running/cache guards"
            );
            assert_eq!(
                fs::read(service.global_codex_home.join("auth.json")).unwrap(),
                b"global-sentinel"
            );
            assert_eq!(
                fs::read(paths.codex_home.join("auth.json")).unwrap(),
                original
            );
            assert!(!paths.vscode_home.exists());
        }
        remove_macos_standalone_aliases(&paths, &profile.metadata.id);
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "opens and closes a disposable native VS Code window"]
    fn macos_live_vscode_launch_is_detected() {
        let temp = tempfile::tempdir().unwrap();
        // macOS exposes /var as a symlink to /private/var; VS Code normalizes
        // its user-data path. Use canonical test paths like the installed app.
        let root = temp.path().canonicalize().unwrap();
        let service = ProfileService::new(
            root.join("data"),
            root.join("global"),
            root.join("extensions"),
            MemorySecrets::default(),
            AcceptAuth,
        )
        .unwrap();
        let workspace = temp.path().join("Mac workspace with spaces");
        fs::create_dir(&workspace).unwrap();
        let profile = service
            .add_profile(sample_input("Mac launch test"))
            .unwrap();
        let paths = service.profile_paths(&profile.metadata.id).unwrap();
        let code = resolve_command("code").unwrap();
        let native = build_vscode_command_with(
            &code,
            &paths.codex_home,
            &paths.vscode_home,
            &paths.extensions_dir,
            &workspace,
        )
        .get_program()
        .to_string_lossy()
        .replace('\'', "'\\''");
        let quiet_launcher = root.join("quiet-code");
        write_executable(
            &quiet_launcher,
            format!("#!/bin/sh\nexec '{native}' \"$@\" >/dev/null 2>&1\n").as_bytes(),
        );
        service
            .launch_profile_with_command(&profile.metadata.id, &workspace, &quiet_launcher)
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        let mut pids = Vec::new();
        while pids.is_empty() && std::time::Instant::now() < deadline {
            let output = Command::new("/bin/ps")
                .args(["-axo", "pid="])
                .output()
                .unwrap();
            pids = String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(|line| line.trim().parse::<u32>().ok())
                .filter(|pid| process_uses_profile(*pid, &paths.vscode_home))
                .filter(|pid| {
                    process_arguments(*pid).is_some_and(|args| {
                        args.first().is_some_and(|arg| {
                            String::from_utf8_lossy(arg).contains(".app/Contents/MacOS/")
                        }) && !args
                            .iter()
                            .any(|arg| String::from_utf8_lossy(arg).ends_with("/out/cli.js"))
                    })
                })
                .collect();
            if pids.is_empty() {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        let detected = !pids.is_empty();
        // A briefly spawned Electron process can still exit before showing a
        // window (for example with an inherited extension-host entrypoint).
        std::thread::sleep(Duration::from_secs(3));
        // The CLI bootstraps a separate main PID; inspect the current process
        // inventory rather than assuming the first PID stays alive.
        let output = Command::new("/bin/ps")
            .args(["-axo", "pid="])
            .output()
            .unwrap();
        pids = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.trim().parse::<u32>().ok())
            .filter(|pid| process_uses_profile(*pid, &paths.vscode_home))
            .collect();
        let stayed_running = !pids.is_empty();
        // Cold startup on a hosted Mac can take longer than process bootstrap.
        // Require renderer initialization, but give the new window its own deadline.
        let renderer_deadline = Instant::now() + Duration::from_secs(30);
        let initialized_window = loop {
            if fs::read_dir(paths.vscode_home.join("logs"))
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| entry.path().join("window1/renderer.log").is_file())
            {
                break true;
            }
            if Instant::now() >= renderer_deadline {
                break false;
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        if !initialized_window {
            // This fixture uses only synthetic credentials. Keep startup diagnostics
            // in the job log before its temporary directory is removed.
            for entry in fs::read_dir(paths.vscode_home.join("logs"))
                .ok()
                .into_iter()
                .flatten()
                .flatten()
            {
                if let Ok(log) = fs::read_to_string(entry.path().join("main.log")) {
                    eprintln!("Disposable VS Code startup log:\n{log}");
                }
            }
        }
        let listed_running = service.list_profiles().unwrap()[0].status == RuntimeStatus::Running;
        for pid in pids {
            if !process_arguments(pid).is_some_and(|args| {
                args.first()
                    .is_some_and(|arg| arg.ends_with(b"/MacOS/Code"))
            }) {
                continue;
            }
            Command::new("/bin/kill")
                .args(["-TERM", &pid.to_string()])
                .status()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            while process_uses_profile(pid, &paths.vscode_home) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        remove_macos_vscode_alias(&paths.vscode_home, &profile.metadata.id);
        assert!(detected, "Native VS Code profile process was not found");
        assert!(
            stayed_running,
            "Native VS Code exited before window startup"
        );
        assert!(
            initialized_window,
            "VS Code did not initialize a renderer window"
        );
        assert!(listed_running, "Launched profile was not listed as running");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_alias_preserves_profile_data_and_rejects_wrong_targets() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("profile data");
        fs::create_dir(&data).unwrap();
        fs::write(data.join("settings"), b"saved").unwrap();
        let root = temp.path().join("runtime");
        let id = Uuid::new_v4().to_string();
        let alias = macos_vscode_alias_in(&root, &data, &id).unwrap();
        assert_eq!(fs::read(alias.join("settings")).unwrap(), b"saved");
        assert!(arguments_use_profile(
            &[format!("--user-data-dir={}", alias.display()).into_bytes()],
            &data
        ));
        assert_eq!(macos_vscode_alias_in(&root, &data, &id).unwrap(), alias);
        fs::remove_file(&alias).unwrap();
        symlink(temp.path(), &alias).unwrap();
        assert!(macos_vscode_alias_in(&root, &data, &id).is_err());
        let malicious_root = temp.path().join("linked runtime");
        symlink(&root, &malicious_root).unwrap();
        assert!(macos_vscode_alias_in(&malicious_root, &data, &id).is_err());
        assert_eq!(fs::read(data.join("settings")).unwrap(), b"saved");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn resolves_current_macos_extension_without_shell_path() {
        let temp = tempfile::tempdir().unwrap();
        let directory = if cfg!(target_arch = "aarch64") {
            "macos-aarch64"
        } else {
            "macos-x86_64"
        };
        let binary = temp
            .path()
            .join(".vscode/extensions/openai.chatgpt-26.930.51102/bin")
            .join(directory)
            .join("codex");
        write_executable(&binary, b"#!/bin/sh\nexit 0\n");
        assert_eq!(
            resolve_command_with("codex", Some(OsStr::new("/usr/bin:/bin")), temp.path()),
            Some(binary)
        );
    }

    #[test]
    fn recognizes_both_macos_extension_architectures() {
        for platform in ["darwin-x86_64", "darwin-arm64"] {
            let temp = tempfile::tempdir().unwrap();
            let binary = temp
                .path()
                .join(".vscode/extensions/openai.chatgpt-1.0.0/bin")
                .join(platform)
                .join("codex");
            write_executable(&binary, b"codex");
            assert_eq!(
                find_extension_codex_for_platform(temp.path(), platform),
                Some(binary)
            );
        }
    }

    #[test]
    fn managed_directory_creation_rejects_symlink_escapes() {
        let (temp, service) = fixture();
        let id = Uuid::new_v4().to_string();
        let outside = temp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let profile_link = service.data_root.join("profiles").join(&id);
        symlink(&outside, &profile_link).unwrap();
        let result =
            ensure_private_managed_dir(&service.data_root, &profile_link.join("codex-home"));
        assert!(result.is_err());
        assert!(!outside.join("codex-home").exists());
    }

    #[test]
    fn importing_current_auth_never_changes_the_source_file() {
        let (temp, service) = fixture();
        fs::create_dir_all(&service.global_codex_home).unwrap();
        let source = service.global_codex_home.join("auth.json");
        write_private_file(&source, sample_auth().as_bytes()).unwrap();
        let before = fs::read(&source).unwrap();
        let mode_before = fs::metadata(&source).unwrap().permissions().mode() & 0o777;
        service.import_current("Current".into(), None).unwrap();
        assert_eq!(fs::read(&source).unwrap(), before);
        assert_eq!(
            fs::metadata(&source).unwrap().permissions().mode() & 0o777,
            mode_before
        );
        assert!(temp.path().exists());
    }

    #[test]
    fn optional_notes_are_validated_and_persisted() {
        let (_temp, service) = fixture();
        let mut input = sample_input("Tracked");
        input.notes = Some("  Resets after the billing cycle  ".into());
        let profile = service.add_profile(input).unwrap();
        assert_eq!(
            profile.metadata.notes.as_deref(),
            Some("Resets after the billing cycle")
        );

        let stored = service.list_profiles().unwrap().remove(0).metadata;
        assert_eq!(stored.notes, profile.metadata.notes);
    }

    #[test]
    fn old_metadata_without_optional_fields_remains_compatible() {
        let (_temp, service) = fixture();
        let id = Uuid::new_v4().to_string();
        let metadata = format!(
            r#"[{{"id":"{id}","name":"Legacy","authMode":"ChatGPT","createdAt":"2026-09-01T00:00:00Z","updatedAt":"2026-09-01T00:00:00Z"}}]"#
        );
        write_private_file(
            &service.data_root.join("profiles.json"),
            metadata.as_bytes(),
        )
        .unwrap();
        let profile = service.list_profiles().unwrap().remove(0);
        assert_eq!(profile.metadata.name, "Legacy");
        assert_eq!(profile.metadata.notes, None);
    }

    #[test]
    fn legacy_manual_usage_fields_are_ignored() {
        let (_temp, service) = fixture();
        let id = Uuid::new_v4().to_string();
        let metadata = format!(
            r#"[{{"id":"{id}","name":"Legacy","authMode":"ChatGPT","requestsRemaining":125,"resetDate":"2026-09-30","notes":"Keep this","createdAt":"2026-09-01T00:00:00Z","updatedAt":"2026-09-01T00:00:00Z"}}]"#
        );
        write_private_file(
            &service.data_root.join("profiles.json"),
            metadata.as_bytes(),
        )
        .unwrap();
        let profile = service.list_profiles().unwrap().remove(0);
        assert_eq!(profile.metadata.notes.as_deref(), Some("Keep this"));
    }
}

#[cfg(windows)]
fn process_arguments(pid: u32) -> Option<Vec<Vec<u8>>> {
    crate::windows_platform::process_arguments(pid)
}
#[cfg(windows)]
fn profile_process_running_exact(home: &Path) -> bool {
    crate::windows_platform::profile_running(home)
}

#[cfg(all(test, windows))]
#[path = "profiles_windows_tests.rs"]
mod windows_tests;

#[cfg(test)]
#[path = "profiles_shared_native_tests.rs"]
mod shared_native_tests;
