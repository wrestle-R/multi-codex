import { invoke } from "@tauri-apps/api/core"
import type { ChatCleanupResult, ChatPreview, ChatScope, UpdateProgress } from "./types"
import type { TerminalOption, LaunchTargets, DesktopInventory, ExecutableSettings, LaunchResult, DesktopIntegrationStatus, DeviceLoginEvent, LaunchEnvironment, Profile, ProfileDetails, ProfileLimits, SaveProfileInput, StorageUsage, WorkspaceDirectoryListing } from "./types"

// Development-only demo mode lets native screenshot captures use fictional accounts.
// Packaged builds always use native IPC; no user data is read for demo captures.
const demoCapture = import.meta.env.DEV && new URLSearchParams(window.location.search).get("demo") === "1"
const isTauri = typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__) && !demoCapture

let demoProfiles: Profile[] = [
  {
    id: "demo-personal",
    name: "Personal",
    authMode: "ChatGPT",
    notes: "Personal projects and experiments",
    createdAt: "2026-09-01T09:30:00Z",
    updatedAt: "2026-09-04T08:10:00Z",
    accountTier: "Free",
    status: "idle",
  },
  {
    id: "demo-work",
    name: "Work",
    authMode: "ChatGPT",
    notes: "Client work",
    createdAt: "2026-09-02T11:20:00Z",
    updatedAt: "2026-09-04T07:45:00Z",
    accountTier: "Plus",
    status: "running",
  },
  {
    id: "demo-studio",
    name: "Studio",
    authMode: "ChatGPT",
    notes: "Shared projects and experiments",
    createdAt: "2026-09-03T11:20:00Z",
    updatedAt: "2026-09-04T07:30:00Z",
    accountTier: "Go",
    status: "idle",
  },
  {
    id: "demo-lab",
    name: "Lab",
    authMode: "ChatGPT",
    notes: "Long-running experiments",
    createdAt: "2026-09-05T09:00:00Z",
    updatedAt: "2026-09-05T09:00:00Z",
    accountTier: "Pro",
    status: "idle",
  },
]

const wait = () => new Promise((resolve) => window.setTimeout(resolve, 120))

const demoUpdateListeners = new Set<(event: UpdateProgress) => void>()

export async function checkAppUpdate(): Promise<string | null> {
  if (isTauri) return invoke("check_app_update")
  return null
}

export async function subscribeAppUpdate(listener: (event: UpdateProgress) => void): Promise<() => void> {
  if (isTauri) {
    const { listen } = await import("@tauri-apps/api/event")
    return listen<UpdateProgress>("app-update-progress", event => listener(event.payload))
  }
  demoUpdateListeners.add(listener)
  return () => { demoUpdateListeners.delete(listener) }
}

export async function updateApp(): Promise<"current" | "restarting"> {
  if (isTauri) return invoke("update_app")
  for (const phase of ["checking", "downloading", "installing", "current"] as const) {
    await new Promise(resolve => window.setTimeout(resolve, 650))
    for (const listener of demoUpdateListeners) listener({ phase, downloaded: phase === "downloading" ? 54 : 0, total: phase === "downloading" ? 100 : null, version: null })
  }
  return "current"
}

export async function listProfiles(): Promise<Profile[]> {
  if (isTauri) return invoke<Profile[]>("list_profiles")
  await wait()
  return structuredClone(demoProfiles)
}

export async function addProfile(input: SaveProfileInput): Promise<Profile> {
  if (isTauri) return invoke<Profile>("add_profile", { input })
  JSON.parse(input.authJson)
  const profile: Profile = {
    id: crypto.randomUUID(),
    name: input.name.trim(),
    authMode: "ChatGPT",
    notes: input.notes,
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    status: "idle",
  }
  demoProfiles = [...demoProfiles, profile]
  return profile
}

export async function importCurrentProfile(name: string, details: ProfileDetails): Promise<Profile> {
  if (isTauri) return invoke<Profile>("import_current_profile", { name, ...details })
  return addProfile({
    name,
    authJson: '{"auth_mode":"chatgpt","tokens":{"access_token":"demo"}}',
    ...details,
  })
}

export async function beginDeviceLogin(name: string, details: ProfileDetails, profileId?: string): Promise<string> {
  if (isTauri) return invoke<string>("begin_device_login", { name, ...details, profileId })
  return crypto.randomUUID()
}

export async function cancelDeviceLogin(id: string): Promise<void> {
  if (isTauri) return invoke("cancel_device_login", { id })
}

export async function openDeviceLoginBrowser(): Promise<void> {
  if (isTauri && await invoke<boolean>("open_device_login_browser")) return
  window.open("https://auth.openai.com/codex/device", "_blank", "noopener,noreferrer")
}

export async function subscribeDeviceLogin(listener: (event: DeviceLoginEvent) => void): Promise<() => void> {
  if (!isTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<DeviceLoginEvent>("device-login", (event) => listener(event.payload))
}

export async function updateProfile(
  id: string,
  name: string,
  authJson?: string,
  details: ProfileDetails = {},
): Promise<Profile> {
  if (isTauri) return invoke<Profile>("update_profile", { id, name, authJson, ...details })
  if (authJson) JSON.parse(authJson)
  const updatedAt = new Date().toISOString()
  demoProfiles = demoProfiles.map((profile) =>
    profile.id === id ? { ...profile, name: name.trim(), ...details, updatedAt } : profile,
  )
  return demoProfiles.find((profile) => profile.id === id)!
}

export async function listWorkspaceDirectories(path: string): Promise<WorkspaceDirectoryListing> {
  if (isTauri) return invoke<WorkspaceDirectoryListing>("list_workspace_directories", { path })
  return {
    path,
    parentPath: path === "/home/rdp/Desktop/code" ? "/home/rdp/Desktop" : null,
    directories: [],
  }
}

export async function launchProfile(id: string, workspace: string, desktop: string | null, retryToken: string | null = null): Promise<LaunchResult> {
  if (isTauri) return invoke("launch_profile", { id, workspace, desktop, retryToken })
  demoProfiles = demoProfiles.map((profile) =>
    profile.id === id ? { ...profile, status: "running" } : profile,
  )
  return { completed: true, error: null, retryToken: null }
}

export async function launchT3Profile(id: string, workspace: string, desktop: string | null, retryToken: string | null = null): Promise<LaunchResult> {
  if (isTauri) return invoke("launch_t3_profile", { id, workspace, desktop, retryToken })
  return { completed: true, error: null, retryToken: null }
}

export async function launchStandaloneProfile(id: string, workspace: string, desktop: string | null, retryToken: string | null = null): Promise<LaunchResult> {
  if (isTauri) return invoke("launch_standalone_profile", { id, workspace, desktop, retryToken })
  return { completed: true, error: null, retryToken: null }
}

export async function launchCliProfile(id: string, workspace: string, desktop: string | null, retryToken: string | null = null): Promise<LaunchResult> {
  if (isTauri) return invoke("launch_cli_profile", { id, workspace, desktop, retryToken })
  return { completed: true, error: null, retryToken: null }
}

export async function deleteProfile(id: string): Promise<void> {
  if (isTauri) return invoke("delete_profile", { id })
  demoProfiles = demoProfiles.filter((profile) => profile.id !== id)
}

export async function checkProfileLimits(id: string): Promise<ProfileLimits> {
  if (isTauri) return invoke<ProfileLimits>("check_profile_limits", { id })
  await wait()
  const profile = demoProfiles.find((item) => item.id === id)
  if (!profile) throw new Error("Profile not found")
  if (profile.authMode.toLowerCase() !== "chatgpt") {
    throw new Error("Live limits are available only for ChatGPT accounts")
  }
  const now = Math.floor(Date.now() / 1000)
  return {
    fiveHour: profile.accountTier === "Free" ? null : { remainingPercent: id === "demo-work" ? 52 : 78, resetsAt: now + 2 * 60 * 60 },
    weekly: profile.accountTier === "Free" ? null : { remainingPercent: id === "demo-work" ? 73 : 90, resetsAt: now + 4 * 24 * 60 * 60 },
    monthly: profile.accountTier === "Free" ? { remainingPercent: 72, resetsAt: now + 12 * 24 * 60 * 60 } : null,
    resetCreditsAvailable: 2,
    resetCredits: [
      { id: "demo-credit-1", status: "available", resetType: "codexRateLimits", grantedAt: now - 3600, expiresAt: now + 2 * 24 * 60 * 60, title: "Usage reset" },
      { id: "demo-credit-2", status: "available", resetType: "codexRateLimits", grantedAt: now - 3600, expiresAt: now + 5 * 24 * 60 * 60, title: "Usage reset" },
    ],
    checkedAt: new Date().toISOString(),
  }
}

export async function getStorageUsage(): Promise<StorageUsage> {
  if (isTauri) return invoke<StorageUsage>("get_storage_usage")
  await wait()
  return {
    bytes: 9_876_543_210,
    reclaimableBytes: 2_143_000_000,
    otherBytes: 12_000,
    profiles: demoProfiles.map((profile, index) => ({
      id: profile.id,
      name: profile.name,
      bytes: index === 0 ? 3_900_000_000 : index === 1 ? 3_100_000_000 : 2_876_531_210,
      reclaimableBytes: index === 0 ? 980_000_000 : index === 1 ? 720_000_000 : 443_000_000,
      running: profile.status === "running",
      breakdown: { codexBytes: 900_000_000, vscodeBytes: 1_100_000_000, extensionsBytes: 1_400_000_000, desktopBytes: 200_000_000, chatBytes: 450_000_000 },
    })),
  }
}

export async function clearProfileCache(id: string): Promise<number> {
  if (isTauri) return invoke<number>("clear_profile_cache", { id })
  const usage = await getStorageUsage()
  return usage.profiles.find((profile) => profile.id === id)?.reclaimableBytes ?? 0
}

export async function importDesktopHistory(id: string): Promise<{ chats: number; projects: number }> {
  if (isTauri) return invoke("import_desktop_history", { id })
  await wait()
  return { chats: 0, projects: 0 }
}

const demoChatPlans = new Map<string, { id: string; count: number; transcriptBytes: number }>()
const demoClearedChats = new Set<string>()

export async function previewProfileChats(id: string, scope: ChatScope): Promise<ChatPreview> {
  if (isTauri) return invoke("preview_profile_chats", { id, scope })
  await wait()
  const token = crypto.randomUUID()
  const cleared = demoClearedChats.has(`${id}:${scope}`) || demoClearedChats.has(`${id}:all`)
  const count = cleared ? 0 : scope === "all" ? 24 : 8
  const transcriptBytes = cleared ? 0 : scope === "all" ? 450_000_000 : 150_000_000
  demoChatPlans.set(token, { id, count, transcriptBytes })
  return { token, count, transcriptBytes, protectedCount: 0 }
}

export async function clearProfileChats(id: string, token: string): Promise<ChatCleanupResult> {
  if (isTauri) return invoke("clear_profile_chats", { id, token })
  await wait()
  const plan = demoChatPlans.get(token)
  if (!plan || plan.id !== id) throw new Error("Check the chat deletion preview again.")
  demoChatPlans.delete(token)
  demoClearedChats.add(`${id}:${plan.count === 24 ? "all" : "olderThan30Days"}`)
  return { deletedCount: plan.count, transcriptBytes: plan.transcriptBytes }
}

export async function getLaunchEnvironment(): Promise<LaunchEnvironment> {
  if (isTauri) return invoke<LaunchEnvironment>("get_launch_environment")
  return { defaultWorkspace: "/home/rdp/Desktop/code", capabilities: (await getDesktopInventory()).capabilities }
}

export async function getDesktopIntegrationStatus(): Promise<DesktopIntegrationStatus> {
  if (isTauri) return invoke<DesktopIntegrationStatus>("get_desktop_integration_status")
  return {
    available: false,
    installed: true,
    desktopShortcut: false,
    version: "development",
    source: "package",
  }
}

export async function installDesktopIntegration(
  createDesktopShortcut: boolean,
): Promise<DesktopIntegrationStatus> {
  if (isTauri) {
    return invoke<DesktopIntegrationStatus>("install_desktop_integration", {
      createDesktopShortcut,
    })
  }
  return {
    available: true,
    installed: true,
    desktopShortcut: createDesktopShortcut,
    version: "development",
    source: "appimage",
  }
}

export async function getDesktopInventory(): Promise<DesktopInventory> {
  if (isTauri) return invoke("get_desktop_inventory")
  return {
    protocolVersion: 1,
    capabilities: { backend: "preview", enumerateDesktops: true, enumerateWindows: true, moveWindows: true, reason: null },
    desktops: Array.from({ length: 10 }, (_, index) => ({
      id: `preview:${index + 1}`,
      name: `Desktop ${index + 1}`,
      monitor: "Main display",
      current: index === 5,
      windows: index === 0 ? [{ id: "browser", pid: 1, application: "Zen Browser", title: "Documentation" }]
        : index === 3 ? [{ id: "code", pid: 2, application: "Visual Studio Code", title: "Project — Visual Studio Code" }, { id: "reference", pid: 3, application: "Firefox", title: "API reference" }]
        : index === 4 ? [{ id: "code-second", pid: 4, application: "Visual Studio Code", title: "Welcome — Visual Studio Code" }]
        : index === 5 ? [{ id: "launcher", pid: 5, application: "Multi Codex", title: "Accounts" }]
        : [],
    })),
  }
}

export async function discardPlacement(retryToken: string): Promise<void> {
  if (isTauri) await invoke("discard_placement", { retryToken })
}

export async function getExecutableSettings(): Promise<ExecutableSettings> {
  if (isTauri) return invoke("get_executable_settings")
  return JSON.parse(localStorage.getItem("multi-codex-executables") ?? '{"codePath":null,"codexPath":null,"globalCodexHome":null,"launchMode":"both"}')
}

export async function getTerminalOptions(): Promise<TerminalOption[]> {
  if (isTauri) return invoke("get_terminal_options")
  return [
    { id: "automatic", label: "Automatic", available: true },
    { id: "konsole", label: "Konsole", available: true },
    { id: "kitty", label: "Kitty", available: true },
    { id: "ghostty", label: "Ghostty", available: false },
  ]
}

export async function saveExecutableSettings(settings: ExecutableSettings): Promise<ExecutableSettings> {
  if (isTauri) return invoke("save_executable_settings", { settings })
  localStorage.setItem("multi-codex-executables", JSON.stringify(settings))
  return settings
}

// Always query the native platform and current installation state; saved detection is a snapshot.
export async function getLaunchTargets(): Promise<LaunchTargets> {
  if (isTauri) return invoke<LaunchTargets>("get_launch_targets")
  return { platform: "linux", vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: true, standaloneVersion: "26.930.51102" }
}

export async function previewProfileMigration(id: string): Promise<import("./types").MigrationPreview> {
  if (isTauri) return invoke("preview_profile_migration", { id })
  await wait()
  const profile = demoProfiles.find(profile => profile.id === id)
  if (!profile) throw new Error("Profile not found")
  return { profileId: id, sourceBytes: 1_500_000_000, entries: 2000, requiredBackupBytes: 1_600_000_000,
    availableBackupBytes: 20_000_000_000, externalLinks: [], running: profile.status === "running", snapshot: null }
}

export async function prepareProfileMigration(id: string): Promise<import("./types").MigrationSnapshot> {
  if (isTauri) return invoke("prepare_profile_migration", { id })
  const preview = await previewProfileMigration(id)
  if (preview.running) throw new Error("Close this profile's sessions before preparing a backup")
  return { schema: 1, profileId: id, snapshotId: crypto.randomUUID(), state: "verified", sourceDigest: "demo", metadataDigest: "demo",
    sourceBytes: preview.sourceBytes, entries: preview.entries, createdAt: new Date().toISOString(), verifiedAt: new Date().toISOString() }
}

export async function migrateProfileSharedStorage(id: string): Promise<import("./types").SharedStorageLayout> {
  if (isTauri) return invoke("migrate_profile_shared_storage", { id })
  throw new Error("Shared storage migration requires the installed desktop app")
}

export async function rollbackProfileSharedStorage(id: string): Promise<import("./types").SharedStorageLayout> {
  if (isTauri) return invoke("rollback_profile_shared_storage", { id })
  throw new Error("Layout recovery requires the installed desktop app")
}

export async function restoreProfileBackup(id: string): Promise<{ phase: string }> {
  if (!isTauri) throw new Error("Profile restore requires the desktop app.")
  return invoke("restore_profile_backup", { id })
}

export async function previewSharedChats(scope: ChatScope): Promise<ChatPreview> {
  if (!isTauri) throw new Error("Shared chat cleanup requires the desktop app.")
  return invoke("preview_shared_chats", { scope })
}
export async function clearSharedChats(token: string): Promise<{ deletedCount: number; reclaimedBytes: number }> {
  if (!isTauri) throw new Error("Shared chat cleanup requires the desktop app.")
  return invoke("clear_shared_chats", { token })
}

export async function importRegularNativeHistory(): Promise<{ chats: number; projects: number }> {
  if (!isTauri) throw new Error("Shared native history requires the installed desktop app.")
  return invoke("import_regular_native_history")
}

export async function importAccountsIntoT3(): Promise<{ accounts: number; added: number; updated: number }> {
  if (!isTauri) throw new Error("Importing into T3 requires the installed desktop app.")
  return invoke("import_accounts_into_t3")
}

export async function enableNativeHistory(): Promise<import("./types").NativeHistoryStatus> {
  if (!isTauri) throw new Error("Shared native history requires the installed desktop app.")
  return invoke("enable_native_history")
}

export async function getSharedStorageQueue(): Promise<import("./types").SharedStorageQueue> {
  if (isTauri) return invoke("get_shared_storage_queue")
  return { schema: 1, enabled: false, profiles: {} }
}
export async function setSharedStorageEnabled(enabled: boolean): Promise<import("./types").SharedStorageQueue> {
  if (!isTauri) throw new Error("Shared storage queue requires the desktop app.")
  return invoke("set_shared_storage_enabled", { enabled })
}
export async function previewLegacyExtensions(id: string): Promise<{ token: string; bytes: number }> {
  if (!isTauri) throw new Error("Original extension cleanup requires the desktop app.")
  return invoke("preview_legacy_extensions", { id })
}
export async function clearLegacyExtensions(id: string, token: string): Promise<number> {
  if (!isTauri) throw new Error("Original extension cleanup requires the desktop app.")
  return invoke("clear_legacy_extensions", { id, token })
}

export interface GenerationCleanup { digest: string; generations: string[]; bytes: number }
export async function previewSharedGenerations(): Promise<GenerationCleanup> {
  if (!isTauri) throw new Error("Shared package cleanup requires the desktop app.")
  return invoke("preview_shared_generations")
}
export async function clearSharedGenerations(preview: GenerationCleanup): Promise<number> {
  if (!isTauri) throw new Error("Shared package cleanup requires the desktop app.")
  return invoke("clear_shared_generations", { preview })
}

export type AppRelease = { version: string; showNotes: boolean; previousVersion?: string | null }
export async function getAppRelease(): Promise<AppRelease> {
  if (isTauri) return invoke("get_app_release")
  const { version } = await import("../../package.json")
  return { version, previousVersion: new URLSearchParams(window.location.search).get("previousVersion"), showNotes: import.meta.env.DEV && new URLSearchParams(window.location.search).get("releaseNotes") === "1" }
}
export async function acknowledgeAppRelease(): Promise<void> {
  if (isTauri) await invoke("acknowledge_app_release")
}
