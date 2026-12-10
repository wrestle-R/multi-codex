mod lifecycle;

#[cfg(all(test, target_os = "macos"))]
#[path = "../../../cli/crates/core/src/macos_navigation.rs"]
mod macos_navigation;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/storage_inventory.rs"]
mod storage_inventory;
#[cfg(not(test))]
use multi_codex_core::t3;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/t3.rs"]
mod t3;
#[cfg(not(test))]
use multi_codex_core::t3_import;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/t3_import.rs"]
mod t3_import;
#[cfg(not(test))]
use multi_codex_core::settings;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/settings.rs"]
mod settings;
#[cfg(not(test))]
use multi_codex_core::migration;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/migration.rs"]
mod migration;
#[cfg(not(test))]
use multi_codex_core::desktop_environment;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/desktop_environment.rs"]
mod desktop_environment;
#[cfg(not(test))]
use multi_codex_core::profile_layout;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/profile_layout.rs"]
mod profile_layout;
#[cfg(not(test))]
use multi_codex_core::launch_targets;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/launch_targets.rs"]
mod launch_targets;
#[cfg(not(test))]
use multi_codex_core::extension_accounts;
#[cfg(target_os = "linux")]
#[cfg(test)]
#[path = "../../../cli/crates/core/src/application_icons.rs"]
mod application_icons;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/desktop_history.rs"]
mod desktop_history;
#[cfg(not(test))]
use multi_codex_core::native_history;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/extension_accounts.rs"]
mod extension_accounts;
#[cfg(target_os = "linux")]
#[cfg(test)]
#[path = "../../../cli/crates/core/src/linux_desktops.rs"]
mod linux_desktops;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/managed_files.rs"]
mod managed_files;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/native_history.rs"]
mod native_history;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/shared_chat_leases.rs"]
mod shared_chat_leases;
#[cfg(not(test))]
use multi_codex_core::profiles;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/profiles.rs"]
mod profiles;
#[cfg(not(test))]
use multi_codex_core::terminals;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/terminals.rs"]
mod terminals;
#[cfg(unix)]
#[cfg(not(test))]
use multi_codex_core::desktop_integration;
#[cfg(unix)]
#[cfg(test)]
#[path = "../../../cli/crates/core/src/desktop_integration.rs"]
mod desktop_integration;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/shared_chat_import.rs"]
mod shared_chat_import;
#[cfg(windows)]
#[cfg(not(test))]
use multi_codex_core::windows_platform;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/file_security.rs"]
mod file_security;
#[cfg(windows)]
#[cfg(test)]
#[path = "../../../cli/crates/core/src/windows_platform.rs"]
mod windows_platform;
#[cfg(not(test))]
use multi_codex_core::launch;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/launch.rs"]
mod launch;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/shared_chats.rs"]
mod shared_chats;
#[cfg(not(test))]
use multi_codex_core::legacy_cleanup;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/legacy_cleanup.rs"]
mod legacy_cleanup;
#[cfg(not(test))]
use multi_codex_core::process;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/process.rs"]
mod process;
#[cfg(not(test))]
use multi_codex_core::shared_storage_queue;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/shared_storage_queue.rs"]
mod shared_storage_queue;
#[cfg(not(test))]
use multi_codex_core::chat_cleanup;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/chat_cleanup.rs"]
mod chat_cleanup;
#[cfg(not(test))]
use multi_codex_core::profile_restore;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/profile_restore.rs"]
mod profile_restore;
#[cfg(not(test))]
use multi_codex_core::shared_vscode;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/shared_vscode.rs"]
mod shared_vscode;
#[cfg(not(test))]
use multi_codex_core::shared_chat_cleanup;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/managed_launch.rs"]
mod managed_launch;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/managed_settings.rs"]
mod managed_settings;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/shared_chat_cleanup.rs"]
mod shared_chat_cleanup;
#[cfg(not(test))]
use multi_codex_core::usage;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/migration_dependencies.rs"]
mod migration_dependencies;
#[cfg(test)]
#[path = "../../../cli/crates/core/src/usage.rs"]
mod usage;
#[cfg(windows)]
#[cfg(not(test))]
use multi_codex_core::desktop_integration;
#[cfg(any(target_os = "macos", target_os = "linux", test))]
mod account_menu;
mod hud;
mod hud_layer;
mod hud_platform;
#[cfg(target_os = "macos")]
mod menu_bar_avatars;
#[cfg(test)]
use multi_codex_core::hud as hud_model;
#[cfg(test)]
use multi_codex_core::hud_desktop;
#[cfg(test)]
use multi_codex_core::hud_sessions;
#[cfg(all(target_os = "linux", not(test)))]
use multi_codex_core::linux_desktops;
#[cfg(all(windows, test))]
#[path = "../../../cli/crates/core/src/windows_integration.rs"]
mod desktop_integration;
mod release_notes;
mod updater;
mod updater_policy;

pub use extension_accounts::{run_account_helper, run_bridge_launcher};

use desktop_integration::{DesktopIntegration, DesktopIntegrationStatus};
use profiles::{
    default_service, resolve_codex_command, validate_auth_structure, CodexCliRecognizer,
    KeyringSecretStore, ProfileRuntime, ProfileService, ProfileView, SaveProfileInput,
    StorageUsage,
};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, State};
use usage::ProfileLimits;

type AppService = ProfileService<KeyringSecretStore, CodexCliRecognizer>;

struct AppState {
    service: Arc<AppService>,
    launches: Arc<Mutex<launch::LaunchCoordinator>>,
    desktop_integration: DesktopIntegration,
    limit_checks: Arc<Mutex<HashSet<String>>>,
    device_logins: Arc<Mutex<HashMap<String, mpsc::Sender<()>>>>,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchEnvironment {
    default_workspace: String,
    capabilities: desktop_environment::DesktopCapabilities,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceDirectory {
    name: String,
    path: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceDirectoryListing {
    path: String,
    parent_path: Option<String>,
    directories: Vec<WorkspaceDirectory>,
}

fn read_workspace_directories(requested_path: &str) -> Result<WorkspaceDirectoryListing, String> {
    let path = Path::new(requested_path)
        .canonicalize()
        .map_err(|error| format!("Could not open this folder: {error}"))?;
    if !path.is_dir() {
        return Err("The selected path is not a folder".to_string());
    }
    let mut directories = std::fs::read_dir(&path)
        .map_err(|error| format!("Could not read this folder: {error}"))?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            if !file_type.is_dir() {
                return None;
            }
            let entry_path = entry.path().canonicalize().ok()?;
            Some(WorkspaceDirectory {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: entry_path.to_string_lossy().into_owned(),
            })
        })
        .collect::<Vec<_>>();
    directories.sort_by_key(|entry| entry.name.to_lowercase());
    Ok(WorkspaceDirectoryListing {
        path: path.to_string_lossy().into_owned(),
        parent_path: path
            .parent()
            .map(|parent| parent.to_string_lossy().into_owned()),
        directories,
    })
}

#[tauri::command]
async fn list_workspace_directories(path: String) -> Result<WorkspaceDirectoryListing, String> {
    tauri::async_runtime::spawn_blocking(move || read_workspace_directories(&path))
        .await
        .map_err(|_| "Could not read folders".to_string())?
}

#[tauri::command]
async fn import_regular_native_history(
    state: tauri::State<'_, AppState>,
) -> Result<profiles::DesktopHistoryImport, String> {
    let service = state.service.clone();
    tauri::async_runtime::spawn_blocking(move || service.import_regular_native_history())
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_accounts_into_t3(
    state: tauri::State<'_, AppState>,
) -> Result<t3_import::ImportResult, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.import_accounts_into_t3())
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn enable_native_history(
    state: tauri::State<'_, AppState>,
) -> Result<native_history::Status, String> {
    let service = state.service.clone();
    tauri::async_runtime::spawn_blocking(move || service.enable_native_history())
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn set_shared_storage_enabled(
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<shared_storage_queue::Queue, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.set_shared_storage_enabled(enabled))
        .await
        .map_err(|_| "Cannot change shared storage queue".to_string())?
}
#[tauri::command]
async fn get_shared_storage_queue(
    state: State<'_, AppState>,
) -> Result<shared_storage_queue::Queue, String> {
    state.service.shared_storage_queue()
}

#[tauri::command]
async fn prepare_shared_extensions(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<shared_vscode::Generation, String> {
    use tauri::Manager;
    let resource = app
        .path()
        .resource_dir()
        .map_err(|_| "Managed bridge resource is unavailable")?
        .join("managed-vscode/bridge");
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.prepare_shared_extensions(&resource))
        .await
        .map_err(|_| "Could not prepare shared editor extensions".to_string())?
}

#[tauri::command]
async fn migrate_profile_shared_storage(
    id: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<profile_layout::LayoutRecord, String> {
    use tauri::Manager;
    let resource = app
        .path()
        .resource_dir()
        .map_err(|_| "Managed bridge resource is unavailable")?
        .join("managed-vscode/bridge");
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || {
        service.migrate_profile_shared_storage(&id, &resource)
    })
    .await
    .map_err(|_| "Could not migrate profile storage".to_string())?
}

#[tauri::command]
async fn rollback_profile_shared_storage(
    id: String,
    state: State<'_, AppState>,
) -> Result<profile_layout::LayoutRecord, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.rollback_profile_shared_storage(&id))
        .await
        .map_err(|_| "Could not recover profile layout".to_string())?
}

#[tauri::command]
async fn stage_profile_restore(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || {
        service
            .stage_profile_restore(&id)
            .map(|path| path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|_| "Could not stage profile restore".to_string())?
}

#[tauri::command]
async fn preview_shared_generations(
    state: State<'_, AppState>,
) -> Result<shared_vscode::GenerationCleanup, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.preview_shared_generations())
        .await
        .map_err(|_| "Cannot preview unused packages".to_string())?
}
#[tauri::command]
async fn clear_shared_generations(
    preview: shared_vscode::GenerationCleanup,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.clear_shared_generations(preview))
        .await
        .map_err(|_| "Cannot clear unused packages".to_string())?
}

#[tauri::command]
async fn preview_legacy_extensions(
    id: String,
    state: State<'_, AppState>,
) -> Result<legacy_cleanup::Preview, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.preview_legacy_extensions(&id))
        .await
        .map_err(|_| "Cannot preview original extensions".to_string())?
}
#[tauri::command]
async fn clear_legacy_extensions(
    id: String,
    token: String,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.clear_legacy_extensions(&id, &token))
        .await
        .map_err(|_| "Cannot clear original extensions".to_string())?
}

#[tauri::command]
async fn restore_profile_backup(
    id: String,
    state: State<'_, AppState>,
) -> Result<profile_restore::RestoreRecord, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.restore_profile_backup(&id))
        .await
        .map_err(|_| "Could not restore profile backup".to_string())?
}

#[tauri::command]
async fn preview_profile_migration(
    id: String,
    state: State<'_, AppState>,
) -> Result<migration::MigrationPreview, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.preview_profile_migration(&id))
        .await
        .map_err(|_| "Could not preview migration".to_string())?
}

#[tauri::command]
async fn prepare_profile_migration(
    id: String,
    state: State<'_, AppState>,
) -> Result<migration::SnapshotRecord, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.prepare_profile_migration(&id))
        .await
        .map_err(|_| "Could not prepare a migration backup".to_string())?
}

#[tauri::command]
async fn list_profiles(state: State<'_, AppState>) -> Result<Vec<ProfileView>, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.list_profiles())
        .await
        .map_err(|_| "Could not load profiles".to_string())?
}

#[tauri::command]
async fn add_profile(
    input: SaveProfileInput,
    state: State<'_, AppState>,
) -> Result<ProfileView, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.add_profile(input))
        .await
        .map_err(|_| "Could not add the profile".to_string())?
}

#[tauri::command]
async fn import_current_profile(
    name: String,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<ProfileView, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.import_current(name, notes))
        .await
        .map_err(|_| "Could not import the current profile".to_string())?
}

#[tauri::command]
async fn update_profile(
    id: String,
    name: String,
    auth_json: Option<String>,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<ProfileView, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || {
        service.update_profile(&id, name, auth_json, notes)
    })
    .await
    .map_err(|_| "Could not update the profile".to_string())?
}

#[tauri::command]
async fn validate_auth(auth_json: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        validate_auth_structure(&auth_json)?;
        profiles::AuthRecognizer::recognize(&CodexCliRecognizer, &auth_json)?;
        validate_auth_structure(&auth_json)
    })
    .await
    .map_err(|_| "Could not validate the credential".to_string())?
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DeviceLoginEvent {
    id: String,
    output: Option<String>,
    completed: bool,
    error: Option<String>,
}

fn emit_device_login(app: &tauri::AppHandle, event: DeviceLoginEvent) {
    let _ = app.emit("device-login", event);
}

#[tauri::command]
async fn open_device_login_browser() -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        tauri::async_runtime::spawn_blocking(|| {
            let output = process::output(
                Command::new("/usr/bin/open").arg("https://auth.openai.com/codex/device"),
                Duration::from_secs(5),
            )?;
            if !output.status.success() {
                return Err("Could not open the default browser. Copy the sign-in link and open it manually.".into());
            }
            Ok(true)
        }).await.map_err(|_| "Could not open the default browser".to_string())?
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("rundll32.exe")
            .args([
                "url.dll,FileProtocolHandler",
                "https://auth.openai.com/codex/device",
            ])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|_| "Could not open the default browser".to_string())?;
        Ok(true)
    }
    #[cfg(target_os = "linux")]
    Ok(false)
}

#[tauri::command]
fn begin_device_login(
    name: String,
    notes: Option<String>,
    profile_id: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let pending = if let Some(profile_id) = profile_id {
        state
            .service
            .prepare_profile_reauthentication(&profile_id)?
    } else {
        state.service.prepare_device_login(name, notes)?
    };
    let id = pending.id.clone();
    let codex = match resolve_codex_command() {
        Ok(codex) => codex,
        Err(error) => {
            let _ = state.service.abandon_device_login(pending);
            return Err(error);
        }
    };
    let mut child = process::spawn(
        process::isolated_codex_home(&mut Command::new(codex), &pending.codex_home)
            .args(["login", "--device-auth"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .map_err(|_| {
        let _ = state.service.abandon_device_login(pending.clone());
        "Could not start the Codex browser sign-in".to_string()
    })?;
    let (cancel_sender, cancel_receiver) = mpsc::channel();
    {
        let mut logins = state
            .device_logins
            .lock()
            .map_err(|_| "Browser sign-in state is unavailable".to_string())?;
        logins.insert(id.clone(), cancel_sender);
    }
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let service = Arc::clone(&state.service);
    let active_logins = Arc::clone(&state.device_logins);
    let app_handle = app.clone();
    let output_id = id.clone();
    std::thread::spawn(move || {
        let emit_lines =
            |reader: Box<dyn std::io::Read + Send>, app: tauri::AppHandle, id: String| {
                std::thread::spawn(move || {
                    for line in BufReader::new(reader).lines().map_while(Result::ok) {
                        emit_device_login(
                            &app,
                            DeviceLoginEvent {
                                id: id.clone(),
                                output: Some(line),
                                completed: false,
                                error: None,
                            },
                        );
                    }
                })
            };
        if let Some(stdout) = stdout {
            emit_lines(Box::new(stdout), app_handle.clone(), output_id.clone());
        }
        if let Some(stderr) = stderr {
            emit_lines(Box::new(stderr), app_handle.clone(), output_id.clone());
        }
        let mut cancelled = false;
        let status = loop {
            if cancel_receiver.try_recv().is_ok() {
                cancelled = true;
                let _ = child.kill();
                break child.wait();
            }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                Err(error) => break Err(error),
            }
        };
        let result = match status {
            _ if cancelled => {
                let _ = service.abandon_device_login(pending);
                Err("Browser sign-in was cancelled".to_string())
            }
            Ok(status) if status.success() => service.finish_device_login(pending),
            Ok(_) => {
                let _ = service.abandon_device_login(pending);
                Err("Browser sign-in was cancelled or did not complete".to_string())
            }
            Err(_) => {
                let _ = service.abandon_device_login(pending);
                Err("Could not wait for the Codex browser sign-in".to_string())
            }
        };
        if let Ok(mut logins) = active_logins.lock() {
            logins.remove(&output_id);
        }
        match result {
            Ok(_) => emit_device_login(
                &app_handle,
                DeviceLoginEvent {
                    id: output_id,
                    output: None,
                    completed: true,
                    error: None,
                },
            ),
            Err(error) => emit_device_login(
                &app_handle,
                DeviceLoginEvent {
                    id: output_id,
                    output: None,
                    completed: true,
                    error: Some(error),
                },
            ),
        }
    });
    Ok(id)
}

#[tauri::command]
fn cancel_device_login(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let sender = state
        .device_logins
        .lock()
        .map_err(|_| "Browser sign-in state is unavailable".to_string())?
        .remove(&id);
    if let Some(sender) = sender {
        let _ = sender.send(());
    }
    Ok(())
}

#[tauri::command]
async fn get_terminal_options() -> Vec<terminals::TerminalOption> {
    terminals::options()
}

#[tauri::command]
async fn get_executable_settings() -> Result<settings::ExecutableSettings, String> {
    tauri::async_runtime::spawn_blocking(settings::load)
        .await
        .map_err(|_| "Could not read settings".to_string())?
}

#[tauri::command]
async fn save_executable_settings(
    settings: settings::ExecutableSettings,
) -> Result<settings::ExecutableSettings, String> {
    tauri::async_runtime::spawn_blocking(move || crate::settings::save(settings))
        .await
        .map_err(|_| "Could not save settings".to_string())?
}

#[tauri::command]
async fn get_desktop_inventory() -> Result<desktop_environment::DesktopInventory, String> {
    tauri::async_runtime::spawn_blocking(desktop_environment::inventory_with_icons)
        .await
        .map_err(|_| "Could not read desktops".to_string())?
}

#[tauri::command]
async fn launch_profile(
    id: String,
    workspace: String,
    desktop: Option<String>,
    retry_token: Option<String>,
    state: State<'_, AppState>,
) -> Result<launch::LaunchResult, String> {
    let service = Arc::clone(&state.service);
    let launches = Arc::clone(&state.launches);
    tauri::async_runtime::spawn_blocking(move || {
        // Held across snapshot, launch and placement, including retries.
        let home = service.vscode_home(&id)?;
        launch::LaunchCoordinator::execute_serialized(
            &launches,
            launch::LaunchRequest {
                profile: &id,
                workspace: &workspace,
                home: &home,
                desktop: desktop.as_deref(),
                retry: retry_token.as_deref(),
            },
            || service.launch_profile(&id, Path::new(&workspace)),
            &launch::NativeDesktopControl,
        )
    })
    .await
    .map_err(|_| "Could not launch the profile".to_string())?
}

#[tauri::command]
async fn launch_cli_profile(
    id: String,
    workspace: String,
    desktop: Option<String>,
    retry_token: Option<String>,
    state: State<'_, AppState>,
) -> Result<launch::LaunchResult, String> {
    let service = Arc::clone(&state.service);
    let launches = Arc::clone(&state.launches);
    tauri::async_runtime::spawn_blocking(move || {
        let home = service.codex_home(&id)?;
        launch::LaunchCoordinator::execute_serialized(
            &launches,
            launch::LaunchRequest {
                profile: &id,
                workspace: &workspace,
                home: &home,
                desktop: desktop.as_deref(),
                retry: retry_token.as_deref(),
            },
            || service.launch_cli_profile(&id, Path::new(&workspace)),
            &launch::NativeDesktopControl,
        )
    })
    .await
    .map_err(|_| "Could not launch the CLI".to_string())?
}

#[tauri::command]
async fn launch_t3_profile(
    id: String,
    workspace: String,
    desktop: Option<String>,
    retry_token: Option<String>,
    state: State<'_, AppState>,
) -> Result<launch::LaunchResult, String> {
    let service = Arc::clone(&state.service);
    let launches = Arc::clone(&state.launches);
    tauri::async_runtime::spawn_blocking(move || {
        let home = service.desktop_home(&id)?.join("t3/config/t3code-v2");
        launch::LaunchCoordinator::execute_serialized(
            &launches,
            launch::LaunchRequest {
                profile: &id,
                workspace: &workspace,
                home: &home,
                desktop: desktop.as_deref(),
                retry: retry_token.as_deref(),
            },
            || service.launch_t3_profile(&id, Path::new(&workspace)),
            &launch::StandaloneDesktopControl,
        )
    })
    .await
    .map_err(|_| "Could not launch T3 Code".to_string())?
}

#[tauri::command]
async fn launch_standalone_profile(
    id: String,
    workspace: String,
    desktop: Option<String>,
    retry_token: Option<String>,
    state: State<'_, AppState>,
) -> Result<launch::LaunchResult, String> {
    let service = Arc::clone(&state.service);
    let launches = Arc::clone(&state.launches);
    tauri::async_runtime::spawn_blocking(move || {
        let home = service.desktop_home(&id)?;
        launch::LaunchCoordinator::execute_serialized(
            &launches,
            launch::LaunchRequest {
                profile: &id,
                workspace: &workspace,
                home: &home,
                desktop: desktop.as_deref(),
                retry: retry_token.as_deref(),
            },
            || service.launch_standalone_profile(&id, Path::new(&workspace)),
            &launch::StandaloneDesktopControl,
        )
    })
    .await
    .map_err(|_| "Could not launch the Codex app".to_string())?
}

#[tauri::command]
async fn discard_placement(retry_token: String, state: State<'_, AppState>) -> Result<(), String> {
    let launches = Arc::clone(&state.launches);
    tauri::async_runtime::spawn_blocking(move || {
        launches
            .lock()
            .map_err(|_| "Launch coordinator unavailable")?
            .discard(&retry_token);
        Ok(())
    })
    .await
    .map_err(|_| "Could not discard placement".to_string())?
}

#[tauri::command]
async fn delete_profile(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.delete_profile(&id))
        .await
        .map_err(|_| "Could not delete the profile".to_string())?
}

#[tauri::command]
async fn get_runtime_status(
    id: String,
    state: State<'_, AppState>,
) -> Result<ProfileRuntime, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.runtime_status(&id))
        .await
        .map_err(|_| "Could not read profile status".to_string())?
}

#[tauri::command]
async fn get_storage_usage(state: State<'_, AppState>) -> Result<StorageUsage, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.storage_usage())
        .await
        .map_err(|_| "Could not calculate app storage".to_string())?
}

#[tauri::command]
async fn clear_profile_cache(id: String, state: State<'_, AppState>) -> Result<u64, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.clear_profile_cache(&id))
        .await
        .map_err(|_| "Could not clear the profile cache".to_string())?
}

#[tauri::command]
async fn import_desktop_history(
    id: String,
    state: State<'_, AppState>,
) -> Result<profiles::DesktopHistoryImport, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.import_desktop_history(&id))
        .await
        .map_err(|_| "Could not import Desktop history".to_string())?
}

#[tauri::command]
async fn preview_profile_chats(
    id: String,
    scope: chat_cleanup::ChatScope,
    state: State<'_, AppState>,
) -> Result<chat_cleanup::ChatPreview, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.preview_profile_chats(&id, scope))
        .await
        .map_err(|_| "Could not check local chats".to_string())?
}

#[tauri::command]
async fn clear_profile_chats(
    id: String,
    token: String,
    state: State<'_, AppState>,
) -> Result<chat_cleanup::ChatCleanupResult, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.clear_profile_chats(&id, &token))
        .await
        .map_err(|_| "Could not clear local chats".to_string())?
}

#[tauri::command]
async fn preview_shared_chats(
    scope: chat_cleanup::ChatScope,
    state: State<'_, AppState>,
) -> Result<chat_cleanup::ChatPreview, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.preview_shared_chats(scope))
        .await
        .map_err(|_| "Cannot preview shared chats".to_string())?
}
#[tauri::command]
async fn clear_shared_chats(
    token: String,
    state: State<'_, AppState>,
) -> Result<shared_chat_cleanup::CleanupResult, String> {
    let service = Arc::clone(&state.service);
    tauri::async_runtime::spawn_blocking(move || service.clear_shared_chats(&token))
        .await
        .map_err(|_| "Cannot clear shared chats".to_string())?
}

#[tauri::command]
async fn get_launch_environment() -> Result<LaunchEnvironment, String> {
    tauri::async_runtime::spawn_blocking(|| LaunchEnvironment {
        default_workspace: desktop_environment::default_workspace_root()
            .to_string_lossy()
            .into_owned(),
        capabilities: desktop_environment::capabilities(),
    })
    .await
    .map_err(|_| "Could not read launch environment".to_string())
}

#[tauri::command]
async fn check_profile_limits(
    id: String,
    state: State<'_, AppState>,
) -> Result<ProfileLimits, String> {
    {
        let mut checks = state
            .limit_checks
            .lock()
            .map_err(|_| "Limits-check state is unavailable".to_string())?;
        if !checks.insert(id.clone()) {
            return Err("A limits check is already running for this profile".to_string());
        }
    }

    let service = Arc::clone(&state.service);
    let profile_id = id.clone();
    let result =
        tauri::async_runtime::spawn_blocking(move || service.check_profile_limits(&profile_id))
            .await;
    if let Ok(mut checks) = state.limit_checks.lock() {
        checks.remove(&id);
    }
    result.map_err(|_| "Codex limits check could not complete".to_string())?
}

#[tauri::command]
async fn get_launch_targets() -> Result<launch_targets::LaunchTargets, String> {
    tauri::async_runtime::spawn_blocking(launch_targets::detect)
        .await
        .map_err(|_| "Could not detect installed applications".to_string())
}

#[tauri::command]
fn get_desktop_integration_status(
    state: State<'_, AppState>,
) -> Result<DesktopIntegrationStatus, String> {
    Ok(state.desktop_integration.status())
}

#[tauri::command]
async fn install_desktop_integration(
    create_desktop_shortcut: bool,
    state: State<'_, AppState>,
) -> Result<DesktopIntegrationStatus, String> {
    let integration = state.desktop_integration.clone();
    tauri::async_runtime::spawn_blocking(move || integration.install(create_desktop_shortcut))
        .await
        .map_err(|_| "Could not install desktop integration".to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    #[cfg(target_os = "macos")]
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(menu_bar_avatars::ARGUMENT))
    {
        if let Err(error) = menu_bar_avatars::run(context) {
            eprintln!("Could not start menu bar avatars: {error}");
        }
        return;
    }
    #[cfg(target_os = "macos")]
    if menu_bar_avatars::launcher_action(std::env::args().skip(1)).as_deref() == Some("quit") {
        context.config_mut().app.windows.clear();
    }
    // linuxdeploy's GTK hook can force XWayland. Hyprland's actual overlay
    // protocol requires the native Wayland backend, before GTK initializes.
    #[cfg(target_os = "linux")]
    if desktop_environment::backend() == "hyprland" && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::set_var("GDK_BACKEND", "wayland");
    }
    let app = tauri::Builder::default()
        // Claim the process slot before profile services, tray or Orbit are started.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            use tauri::Manager;
            #[cfg(target_os = "macos")]
            if let Some(action) = menu_bar_avatars::launcher_action(_args.into_iter().skip(1)) {
                if matches!(action.as_str(), "quit" | "hud-toggle" | "refresh") {
                    menu_bar_avatars::dispatch(app, action);
                    return;
                }
                menu_bar_avatars::dispatch(app, action);
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            use tauri::Manager;
            #[cfg(target_os = "macos")]
            {
                let action = menu_bar_avatars::launcher_action(std::env::args().skip(1));
                if action.as_deref() == Some("quit") {
                    app.handle().exit(0);
                    return Ok(());
                }
                app.manage(menu_bar_avatars::PendingActions::default());
                if let Some(action) = action {
                    menu_bar_avatars::dispatch(app.handle(), action);
                }
            }
            let service = default_service().unwrap_or_else(|error| {
                eprintln!("Multi Codex could not initialize: {error}");
                std::process::exit(1);
            });
            let desktop_integration = DesktopIntegration::discover().unwrap_or_else(|error| {
                eprintln!("Multi Codex could not initialize desktop integration: {error}");
                std::process::exit(1);
            });
            if desktop_integration.refresh_after_update().is_err() {
                eprintln!("Multi Codex could not refresh its existing shortcuts after an update");
            }
            app.manage(AppState {
                service: Arc::new(service),
                launches: Arc::new(Mutex::new(launch::LaunchCoordinator::default())),
                desktop_integration,
                limit_checks: Arc::new(Mutex::new(HashSet::new())),
                device_logins: Arc::new(Mutex::new(HashMap::new())),
            });
            if let Some(window) = app.get_webview_window("main") {
                let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))?;
                window.set_icon(icon)?;
            }
            #[cfg(target_os = "linux")]
            account_menu::setup(app.handle())?;
            #[cfg(target_os = "macos")]
            if let Err(error) = menu_bar_avatars::start() {
                eprintln!("Could not start the menu bar mascot: {error}");
            }
            hud::setup(app.handle())?;
            let resource = app.path().resource_dir()?.join("managed-vscode/bridge");
            let service = Arc::clone(&app.state::<AppState>().service);
            service.set_managed_bridge(resource)?;
            std::thread::spawn(move || loop {
                let _ = service.process_shared_storage_queue();
                std::thread::sleep(std::time::Duration::from_secs(30));
            });
            Ok(())
        })
        .on_window_event(lifecycle::on_window_event)
        .invoke_handler(tauri::generate_handler![
            #[cfg(target_os = "macos")]
            menu_bar_avatars::save_menu_bar_avatars,
            #[cfg(target_os = "macos")]
            menu_bar_avatars::take_menu_bar_actions,
            hud::hud_snapshot,
            hud::hud_save_settings,
            hud::hud_set_enabled,
            release_notes::get_app_release,
            release_notes::acknowledge_app_release,
            hud::hud_toggle,
            hud::hud_set_expanded,
            hud::hud_open_session,
            hud::hud_acknowledge,
            hud::hud_monitors,
            hud::hud_drag,
            hud::hud_set_input_regions,
            get_desktop_inventory,
            get_executable_settings,
            get_terminal_options,
            save_executable_settings,
            discard_placement,
            list_profiles,
            add_profile,
            import_current_profile,
            update_profile,
            validate_auth,
            begin_device_login,
            open_device_login_browser,
            cancel_device_login,
            launch_profile,
            launch_cli_profile,
            launch_t3_profile,
            launch_standalone_profile,
            delete_profile,
            get_runtime_status,
            get_storage_usage,
            preview_profile_migration,
            prepare_shared_extensions,
            enable_native_history,
            import_accounts_into_t3,
            import_regular_native_history,
            set_shared_storage_enabled,
            get_shared_storage_queue,
            migrate_profile_shared_storage,
            rollback_profile_shared_storage,
            stage_profile_restore,
            restore_profile_backup,
            preview_legacy_extensions,
            preview_shared_generations,
            clear_shared_generations,
            clear_legacy_extensions,
            prepare_profile_migration,
            clear_profile_cache,
            import_desktop_history,
            preview_profile_chats,
            clear_profile_chats,
            preview_shared_chats,
            clear_shared_chats,
            updater::update_app,
            updater::check_app_update,
            updater::get_update_channel,
            updater::set_update_channel,
            get_launch_environment,
            get_launch_targets,
            list_workspace_directories,
            check_profile_limits,
            get_desktop_integration_status,
            install_desktop_integration,
        ])
        .build(context)
        .expect("error while building Multi Codex");
    app.run(|_app, _event| {
        lifecycle::on_run_event(&_event);
        if matches!(_event, tauri::RunEvent::Exit) {
            hud_platform::cleanup();
        }
        #[cfg(target_os = "macos")]
        if matches!(_event, tauri::RunEvent::Reopen { .. }) {
            account_menu::show(_app);
        }
    });
}

#[cfg(test)]
mod workspace_picker_tests {
    use super::read_workspace_directories;
    use std::fs;

    #[test]
    fn lists_only_directories_in_sorted_order_and_canonicalizes_location() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("zebra")).unwrap();
        fs::create_dir(root.path().join("Alpha")).unwrap();
        fs::write(root.path().join("notes.txt"), "not a folder").unwrap();

        let listing = read_workspace_directories(root.path().to_str().unwrap()).unwrap();

        assert_eq!(
            listing.path,
            root.path().canonicalize().unwrap().to_string_lossy()
        );
        assert_eq!(
            listing
                .directories
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            ["Alpha", "zebra"]
        );
        assert_eq!(
            listing.parent_path,
            root.path()
                .canonicalize()
                .unwrap()
                .parent()
                .map(|path| path.to_string_lossy().into_owned())
        );
    }

    #[test]
    fn rejects_missing_and_non_directory_paths() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("file.txt");
        fs::write(&file, "hello").unwrap();
        assert!(read_workspace_directories(root.path().join("missing").to_str().unwrap()).is_err());
        assert_eq!(
            read_workspace_directories(file.to_str().unwrap()).unwrap_err(),
            "The selected path is not a folder"
        );
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_symlinked_directory_entries() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir(outside.path().join("secret")).unwrap();
        symlink(outside.path(), root.path().join("linked")).unwrap();

        let listing = read_workspace_directories(root.path().to_str().unwrap()).unwrap();

        assert!(listing.directories.is_empty());
    }
}

#[cfg(test)]
#[path = "../../../cli/crates/core/src/migration_runtime.rs"]
mod migration_runtime;
