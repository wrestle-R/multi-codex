import { MenuBarAvatars } from "./components/menu-bar-avatars"
import { useBalancedAvatars } from "./lib/avatar-templates"
import { invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"
import { orderProfilesByPlan } from "./lib/profile-order"
import { useProfileLimits } from "./components/use-profile-limits"
import { useAppPreferences } from "./lib/app-preferences"
import { RefreshSettingsDialog } from "./components/refresh-settings-dialog"
import { NotificationSettingsDialog } from "./components/notification-settings-dialog"
import { NotificationInbox } from "./components/notification-inbox"
import { useNotifications } from "./components/use-notifications"
import { SettingsMenu } from "./components/settings-menu"
import { initialColorTheme, isLocalColorTheme, type ColorTheme } from "./lib/themes"
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import {
  Add01Icon,
  DownloadSquare01Icon,
  Moon02Icon,
  Refresh01Icon,
  Sun03Icon,
} from "@hugeicons/core-free-icons"
import { HugeiconsIcon } from "@hugeicons/react"
import "./App.css"
import "./Hud.css"
import { ReleaseNotesDialog } from "./components/release-notes-dialog"
import { getAppRelease } from "./lib/desktop-api"
import { version as bundledVersion } from "../package.json"
import { HudSettingsDialog } from "./components/hud-settings-dialog"
import { BrandMark } from "./components/brand-mark"
import { CacheConfirmDialog } from "./components/cache-confirm-dialog"
import { MigrationBackupDialog } from "./components/migration-backup-dialog"
import { SharedStorageQueueDialog } from "./components/shared-storage-queue-dialog"
import { SharedChatCleanupDialog } from "./components/shared-chat-cleanup-dialog"
import { SharedStorageDialog } from "./components/shared-storage-dialog"
import { ChatCleanupDialog } from "./components/chat-cleanup-dialog"
import { UpdateButton } from "./components/update-button"
import { useAppUpdate } from "./components/use-app-update"
import type { ChatScope } from "./lib/types"
import { ConfirmDialog } from "./components/confirm-dialog"
import { LaunchSettingsDialog } from "./components/launch-settings-dialog"
import { DesktopIntegrationDialog } from "./components/desktop-integration-dialog"
import { ProfileDialog } from "./components/profile-dialog"
import { ProfileRow } from "./components/profile-row"
import { ResetExpiryReminder } from "./components/reset-expiry-reminder"
import { ResetCreditsDialog } from "./components/reset-credits-dialog"
import { StorageDialog } from "./components/storage-dialog"
import { WelcomeScreen } from "./components/welcome-screen"
import { WorkspaceDialog } from "./components/workspace-dialog"
import { WorkspacePickerDialog } from "./components/workspace-picker-dialog"
import {
  addProfile,
  beginDeviceLogin,
  cancelDeviceLogin,
  clearProfileCache,
  deleteProfile,
  getDesktopIntegrationStatus,
  discardPlacement,
  getLaunchEnvironment,
  getExecutableSettings,
  getLaunchTargets,
  launchT3Profile,
  saveExecutableSettings,
  getStorageUsage,
  enableNativeHistory,
  importCurrentProfile,
  importDesktopHistory,
  importAccountsIntoT3,
  importRegularNativeHistory,
  installDesktopIntegration,
  launchProfile,
  launchCliProfile,
  launchStandaloneProfile,
  listProfiles,
  subscribeDeviceLogin,
  updateProfile,
} from "./lib/desktop-api"
import type { LaunchMode, LaunchTarget, LaunchTargets, DesktopIntegrationStatus, DeviceLoginEvent, LaunchEnvironment, Profile, ProfileDetails, ProfileLimits, ProfileStorageUsage, StorageUsage } from "./lib/types"
import { formatStorage } from "./lib/formatters"

export { formatStorage } from "./lib/formatters"

type Theme = "light" | "dark"

function enabledLaunchTargets(apps: LaunchTargets | null, mode: LaunchMode): LaunchTarget[] {
  if (!apps) return ['vscode']
  const targets: LaunchTarget[] = []
  if (mode !== 'cli') {
    if (apps.vscodeInstalled && (mode !== 'standalone' || !apps.standaloneInstalled)) targets.push('vscode')
    if (apps.standaloneInstalled && (mode !== 'vscode' || !apps.vscodeInstalled)) targets.push('standalone')
  }
  if (mode !== 'cli' && apps.t3Installed) targets.push('t3')
  if (apps.codexCliAvailable) targets.push('cli')
  return targets
}

function initialTheme(): Theme {
  const saved = localStorage.getItem("multi-codex-theme")
  if (saved === "light" || saved === "dark") return saved
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"
}

export default function App() {
  const preferences = useAppPreferences()
  const [showRefreshSettings, setShowRefreshSettings] = useState(false)
  const [showNotificationSettings, setShowNotificationSettings] = useState(false)
  const [showNotifications, setShowNotifications] = useState(false)
  const [profiles, setProfiles] = useState<Profile[]>([])
  useBalancedAvatars(profiles.map(profile => profile.id))
  const [loading, setLoading] = useState(true)
  const [pageError, setPageError] = useState<string | null>(null)
  const [dialogProfile, setDialogProfile] = useState<Profile | null | undefined>(undefined)
  const [deleteTarget, setDeleteTarget] = useState<Profile | null>(null)
  const [dialogError, setDialogError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [theme, setTheme] = useState<Theme>(initialTheme)
  const [colorTheme, setColorTheme] = useState<ColorTheme>(initialColorTheme)
  const explicitMode = useRef(["light", "dark"].includes(localStorage.getItem("multi-codex-theme") ?? ""))
  const [integrationStatus, setIntegrationStatus] = useState<DesktopIntegrationStatus | null>(null)
  const [showIntegration, setShowIntegration] = useState(false)
  const [integrationBusy, setIntegrationBusy] = useState(false)
  const [integrationError, setIntegrationError] = useState<string | null>(null)
  const [storageUsage, setStorageUsage] = useState<StorageUsage | null>(null)
  const [storageLoading, setStorageLoading] = useState(false)
  const [nativeHistoryBusy, setNativeHistoryBusy] = useState(false)
  const [importingDesktopHistory, setImportingDesktopHistory] = useState<string | null>(null)
  const [storageError, setStorageError] = useState<string | null>(null)
  const [showStorage, setShowStorage] = useState(false)
  const [chatTarget, setChatTarget] = useState<{ profile: ProfileStorageUsage; scope: ChatScope } | null>(null)
  const [backupTarget, setBackupTarget] = useState<ProfileStorageUsage | null>(null)
  const [sharedStorageTarget, setSharedStorageTarget] = useState<ProfileStorageUsage | null>(null)
  const [showSharingQueue, setShowSharingQueue] = useState(false)
  const [sharedChatScope, setSharedChatScope] = useState<ChatScope | null>(null)
  const [storageNotice, setStorageNotice] = useState<string | null>(null)
  const [updating, setUpdating] = useState(false)
  const appUpdate = useAppUpdate(updating, preferences.refreshMinutes)
  const [cacheTarget, setCacheTarget] = useState<ProfileStorageUsage | null>(null)
  const [cacheBusy, setCacheBusy] = useState(false)
  const [cacheError, setCacheError] = useState<string | null>(null)
  const [launchEnvironment, setLaunchEnvironment] = useState<LaunchEnvironment | null>(null)
  const [launchRequest, setLaunchRequest] = useState<{ profile: Profile; workspace: string; target: LaunchTarget } | null>(null)
  const [folderRequest, setFolderRequest] = useState<{ profile: Profile; initialPath: string; target: LaunchTarget } | null>(null)
  const [appVersion, setAppVersion] = useState(bundledVersion)
  const [showReleaseNotes, setShowReleaseNotes] = useState(false)
  const [previousAppVersion, setPreviousAppVersion] = useState<string | null>(null)
  useEffect(() => {
    let active = true
    void getAppRelease().then(release => { if (active) { setAppVersion(release.version); setPreviousAppVersion(release.previousVersion ?? null); setShowReleaseNotes(release.showNotes) } }).catch(() => {})
    return () => { active = false }
  }, [])
  const [showHudSettings, setShowHudSettings] = useState(false)
  useEffect(() => {
    if (!window.__TAURI_INTERNALS__) return
    let active = true; let cleanup: (() => void) | undefined
    void listen("hud-settings", () => setShowHudSettings(true)).then(off => { if (active) cleanup = off; else off() })
    return () => { active = false; cleanup?.() }
  }, [])
  const [showLaunchSettings, setShowLaunchSettings] = useState(false)
  const [launchTargets, setLaunchTargets] = useState<LaunchTargets | null>(null)
  const [launchMode, setLaunchMode] = useState<LaunchMode>('vscode')
  const rowLaunchTargets = enabledLaunchTargets(launchTargets, launchMode)
  const [welcomeNeeded, setWelcomeNeeded] = useState(true)
  const [welcomeReady, setWelcomeReady] = useState(false)
  const [welcomeBusy, setWelcomeBusy] = useState(false)
  const [welcomeError, setWelcomeError] = useState<string | null>(null)
  const [hideDesktopPicker, setHideDesktopPicker] = useState(false)
  const [launchBusy, setLaunchBusy] = useState(false)
  const [launchPreparationError, setLaunchPreparationError] = useState<string | null>(null)
  const [launchError, setLaunchError] = useState<string | null>(null)
  const [placementToken, setPlacementToken] = useState<string | null>(null)
  const launchLock = useRef(false)
  const [creditsTarget, setCreditsTarget] = useState<{ profile: Profile; limits: ProfileLimits } | null>(null)
  const { limitChecks, refreshingAllLimits, handleCheckLimits, handleRefreshAllLimits } = useProfileLimits(profiles, !loading && !pageError, preferences.refreshMinutes)
  const notifications = useNotifications(profiles, limitChecks, appUpdate.version, preferences, !loading && !pageError)
  const unreadNotifications = notifications.items.filter(item => !item.read).length
  const refreshAccount = (profile: Profile) => {
    void appUpdate.check()
    return handleCheckLimits(profile)
  }
  const refreshAll = () => Promise.all([appUpdate.check(), handleRefreshAllLimits()])
  const [deviceLogin, setDeviceLogin] = useState<{ id: string; output: string[] } | null>(null)
  const deviceLoginRef = useRef<typeof deviceLogin>(null)
  const refreshPromiseRef = useRef<Promise<void> | null>(null)

  const refresh = useCallback(() => {
    if (refreshPromiseRef.current) return refreshPromiseRef.current
    const request = (async () => {
      try {
        const next = await listProfiles()
        setProfiles(next)
        setPageError(null)
      } catch (error) {
        setPageError(error instanceof Error ? error.message : String(error))
      } finally {
        setLoading(false)
      }
    })()
    refreshPromiseRef.current = request
    void request.finally(() => {
      if (refreshPromiseRef.current === request) refreshPromiseRef.current = null
    })
    return request
  }, [])

  useEffect(() => {
    let cancelled = false
    let timeout: number | undefined
    const poll = async () => {
      await refresh()
      if (!cancelled) timeout = window.setTimeout(() => void poll(), 2000)
    }
    void poll()
    return () => {
      cancelled = true
      if (timeout !== undefined) window.clearTimeout(timeout)
    }
  }, [refresh])

  useEffect(() => {
    void getDesktopIntegrationStatus().then((status) => {
      setIntegrationStatus(status)
      const dismissedVersion = localStorage.getItem("multi-codex-desktop-dismissed")
      if (status.available && !status.installed && dismissedVersion !== status.version) {
        setShowIntegration(true)
      }
    }).catch(() => undefined)
  }, [])

  useEffect(() => {
    void getLaunchEnvironment().then(setLaunchEnvironment).catch(() => undefined)
  }, [])

  useEffect(() => {
    let active = true
    void Promise.all([getExecutableSettings(), getLaunchTargets()]).then(([settings, targets]) => {
      if (!active) return
      setLaunchTargets(targets)
      setLaunchMode(settings.launchMode ?? 'vscode')
      if (settings.colorTheme && !isLocalColorTheme(initialColorTheme())) setColorTheme(settings.colorTheme)
      setWelcomeNeeded(!settings.onboardingCompleted)
    }).catch(error => { if (active) setWelcomeError(String(error)) }).finally(() => { if (active) setWelcomeReady(true) })
    return () => { active = false }
  }, [])

  async function completeWelcome() {
    setWelcomeBusy(true)
    setWelcomeError(null)
    try {
      const [settings, detectedApps] = await Promise.all([getExecutableSettings(), getLaunchTargets()])
      const mode = detectedApps.vscodeInstalled && detectedApps.standaloneInstalled ? 'both' : settings.launchMode ?? 'vscode'
      await saveExecutableSettings({ ...settings, onboardingCompleted: true, detectedApps, launchMode: mode })
      setLaunchTargets(detectedApps)
      setLaunchMode(mode)
      setWelcomeNeeded(false)
    } catch (error) {
      setWelcomeError(error instanceof Error ? error.message : String(error))
    } finally { setWelcomeBusy(false) }
  }

  const refreshStorage = useCallback(async () => {
    setStorageLoading(true)
    try {
      const usage = await getStorageUsage()
      setStorageUsage(usage)
      setStorageError(null)
    } catch (error) {
      setStorageError(error instanceof Error ? error.message : String(error))
    } finally {
      setStorageLoading(false)
    }
  }, [])

  useEffect(() => {
    let cancelled = false
    let timeout: number | undefined
    const poll = async () => {
      await refreshStorage()
      if (!cancelled) timeout = window.setTimeout(() => void poll(), 5 * 60_000)
    }
    void poll()
    return () => {
      cancelled = true
      if (timeout !== undefined) window.clearTimeout(timeout)
    }
  }, [refreshStorage])

  const applyTheme = useCallback((next: Theme) => {
    explicitMode.current = true
    setTheme(next)
    document.documentElement.classList.toggle("dark", next === "dark")
    document.documentElement.dataset.theme = next
    localStorage.setItem("multi-codex-theme", next)
  }, [])

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark")
    document.documentElement.dataset.theme = theme
  }, [theme])
  useEffect(() => {
    const system = window.matchMedia("(prefers-color-scheme: dark)")
    const followSystem = (event: MediaQueryListEvent) => {
      if (!explicitMode.current) setTheme(event.matches ? "dark" : "light")
    }
    system.addEventListener("change", followSystem)
    return () => system.removeEventListener("change", followSystem)
  }, [])
  useEffect(() => {
    document.documentElement.dataset.palette = colorTheme
    localStorage.setItem("multi-codex-color-theme", colorTheme)
  }, [colorTheme])

  function changeColorTheme(value: ColorTheme) {
    setColorTheme(value)
    if (isLocalColorTheme(value)) return
    void getExecutableSettings().then(settings => saveExecutableSettings({ ...settings, colorTheme: value })).catch(error => setPageError(String(error)))
  }

  const toggleTheme = useCallback(() => {
    applyTheme(document.documentElement.dataset.theme === "dark" ? "light" : "dark")
  }, [applyTheme])

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.repeat || event.key.toLowerCase() !== "d") return
      const target = event.target
      if (target instanceof HTMLElement && (target.isContentEditable || ["input", "textarea", "select"].includes(target.tagName.toLowerCase()))) return
      event.preventDefault()
      toggleTheme()
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [toggleTheme])

  useEffect(() => {
    deviceLoginRef.current = deviceLogin
  }, [deviceLogin])

  useEffect(() => {
    let unlisten: (() => void) | undefined
    void subscribeDeviceLogin((event: DeviceLoginEvent) => {
      setDeviceLogin((current) => {
        if (!current || current.id !== event.id) return current
        return event.output ? { ...current, output: [...current.output, event.output].slice(-12) } : current
      })
      const activeLogin = deviceLoginRef.current
      if (!event.completed || !activeLogin || event.id !== activeLogin.id) return
      setBusy(false)
      if (event.error) setDialogError(event.error)
      else {
        void refresh()
        setDialogProfile(undefined)
        deviceLoginRef.current = null
        setDeviceLogin(null)
      }
    }).then((stop) => { unlisten = stop })
    return () => unlisten?.()
  }, [refresh])

  const orderedProfiles = useMemo(() => orderProfilesByPlan(profiles), [profiles])

  const chatGptProfiles = useMemo(
    () => profiles.filter((profile) => profile.authMode.toLowerCase() === "chatgpt"),
    [profiles],
  )

  async function handleSave(name: string, authJson: string | undefined, details: ProfileDetails) {
    setBusy(true)
    setDialogError(null)
    try {
      if (dialogProfile) await updateProfile(dialogProfile.id, name, authJson, details)
      else if (authJson) await addProfile({ name, authJson, ...details })
      await refresh()
      setDialogProfile(undefined)
    } catch (error) {
      setDialogError(error instanceof Error ? error.message : String(error))
    } finally {
      setBusy(false)
    }
  }

  async function handleImport(name: string, details: ProfileDetails) {
    setBusy(true)
    setDialogError(null)
    try {
      await importCurrentProfile(name, details)
      await refresh()
      setDialogProfile(undefined)
    } catch (error) {
      setDialogError(error instanceof Error ? error.message : String(error))
    } finally {
      setBusy(false)
    }
  }

  async function handleDeviceLogin(name: string, details: ProfileDetails) {
    setBusy(true)
    setDialogError(null)
    try {
      const id = await beginDeviceLogin(name, details, dialogProfile?.id)
      const login = { id, output: [] }
      deviceLoginRef.current = login
      setDeviceLogin(login)
    } catch (error) {
      setDialogError(error instanceof Error ? error.message : String(error))
      setBusy(false)
    }
  }

  async function closeProfileDialog() {
    const activeLogin = deviceLoginRef.current
    deviceLoginRef.current = null
    setDeviceLogin(null)
    setBusy(false)
    setDialogProfile(undefined)
    if (activeLogin) {
      try {
        await cancelDeviceLogin(activeLogin.id)
      } catch {
        // The login may already have completed; the dialog is still safely closed.
      }
    }
  }

  async function handleLaunch(profile: Profile, target: LaunchTarget) {
    setLaunchPreparationError(null)
    try {
      const environment = launchEnvironment ?? await getLaunchEnvironment()
      setLaunchEnvironment(environment)
      const targets = await getLaunchTargets()
      setLaunchTargets(targets)
      if (target === 'vscode' && !targets.vscodeInstalled) throw new Error("VS Code was not found. Install it or set its executable path in Settings.")
      if (target === 'standalone' && !targets.standaloneInstalled) throw new Error("The Codex desktop app is unavailable. Reopen Settings to check the installed apps.")
      if (target === 't3' && !targets.t3Installed) throw new Error("T3 Code desktop was not found. Install it and reopen Multi Codex.")
      if (target === 'cli' && !targets.codexCliAvailable) throw new Error("Codex CLI was not found. Set its executable path in Settings.")
      const settings = await getExecutableSettings()
      setLaunchMode(settings.launchMode ?? 'vscode')
      const skipDesktopPicker = environment.capabilities.backend === "macos" || environment.capabilities.backend === "windows" || Boolean(settings.hideDesktopPicker)
      setHideDesktopPicker(skipDesktopPicker)
      if (target === "standalone" || target === "t3") {
        const request = { profile, target, workspace: environment.defaultWorkspace }
        setFolderRequest(null); setLaunchError(null); setPlacementToken(null); setLaunchRequest(request)
        if (skipDesktopPicker) await completeLaunch(null, request)
      } else {
        setFolderRequest({ profile, target, initialPath: settings.preferredWorkspace || environment.defaultWorkspace })
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      setLaunchPreparationError(message)
      setProfiles((current) => current.map((item) => item.id === profile.id ? { ...item, status: "error", error: message } : item))
    }
    await refresh()
  }

  const menuActions = useRef({ launch: handleLaunch, refresh: refreshAll, add: () => setDialogProfile(null) })
  menuActions.current = { launch: handleLaunch, refresh: refreshAll, add: () => setDialogProfile(null) }
  useEffect(() => {
    if (!(window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__) return
    let disposed = false
    const stops: (() => void)[] = []
    const subscribe = async () => {
      const bindings = await Promise.all([
        listen<{ id: string; target: LaunchTarget }>("account-menu-launch", async ({ payload }) => {
          if (!["vscode", "standalone", "cli", "t3"].includes(payload.target)) return
          const saved = await listProfiles()
          const account = saved.find(profile => profile.id === payload.id)
          if (account) await menuActions.current.launch(account, payload.target)
        }),
        listen("account-menu-refresh", () => void menuActions.current.refresh()),
        listen("account-menu-add", () => menuActions.current.add()),
      ])
      if (disposed) bindings.forEach(stop => stop()); else stops.push(...bindings)
    }
    void subscribe()
    return () => { disposed = true; stops.forEach(stop => stop()) }
  }, [])

  useEffect(() => {
    const native = window.__TAURI_INTERNALS__ as { invoke?: unknown } | undefined
    if (loading || launchTargets?.platform !== "macos" || typeof native?.invoke !== "function") return
    let active = true
    const drain = async () => {
      if (!active) return
      try {
        const actions = await invoke<string[]>("take_menu_bar_actions")
        for (const action of actions) {
          if (action === "add") menuActions.current.add()
          if (action === "refresh") void menuActions.current.refresh()
          if (action === "hud-settings") setShowHudSettings(true)
          if (action === "hud-toggle") void invoke("hud_toggle")
          if (action.startsWith("launch:")) {
            const [, target, id] = action.split(":")
            if (target !== "vscode" && target !== "t3" && target !== "cli") continue
            const account = (await listProfiles()).find(profile => profile.id === id)
            if (account) await menuActions.current.launch(account, target)
          }
        }
      } catch (error) {
        console.error("Could not handle menu bar action", error)
      }
    }
    let unsubscribe: (() => void) | undefined
    void listen("menu-bar-action", () => void drain()).then(unlisten => {
      if (!active) {
        unlisten()
        return
      }
      unsubscribe = unlisten
      void drain()
    }).catch(error => console.error("Could not listen for menu bar actions", error))
    return () => {
      active = false
      unsubscribe?.()
    }
  }, [loading, launchTargets?.platform])

  async function completeFolderSelection(workspace: string) {
    if (!folderRequest) return
    const request = folderRequest
    setFolderRequest(null)
    setLaunchError(null)
    setPlacementToken(null)
    const launch = { profile: request.profile, target: request.target, workspace }
    setLaunchRequest(launch)
    if (hideDesktopPicker) await completeLaunch(null, launch)
  }

  function cancelLaunch() {
    if (launchLock.current) return
    if (placementToken) void discardPlacement(placementToken).catch(() => undefined)
    setLaunchRequest(null)
    setPlacementToken(null)
    setLaunchError(null)
  }

  async function completeLaunch(desktop: string | null, request = launchRequest) {
    if (!request || launchLock.current) return
    launchLock.current = true
    setLaunchBusy(true)
    setLaunchError(null)
    try {
      const launcher = request.target === 't3' ? launchT3Profile : request.target === 'cli' ? launchCliProfile : request.target === 'standalone' ? launchStandaloneProfile : launchProfile
      const result = await launcher(request.profile.id, request.workspace, desktop, placementToken)
      if (result.completed) {
        setLaunchRequest(null)
        setPlacementToken(null)
      } else {
        setPlacementToken(result.retryToken)
        setLaunchError(result.error ?? "Could not verify desktop placement")
      }
    } catch (error) {
      setLaunchError(error instanceof Error ? error.message : String(error))
    } finally {
      launchLock.current = false
      setLaunchBusy(false)
      await refresh()
    }
  }

  async function handleDelete() {
    if (!deleteTarget) return
    setBusy(true)
    setDialogError(null)
    setDeviceLogin(null)
    try {
      await deleteProfile(deleteTarget.id)
      await refresh()
      await refreshStorage()
      setDeleteTarget(null)
    } catch (error) {
      setDialogError(error instanceof Error ? error.message : String(error))
    } finally {
      setBusy(false)
    }
  }

  async function handleImportDesktopHistory(profile: ProfileStorageUsage) {
    if (importingDesktopHistory) return
    setImportingDesktopHistory(profile.id)
    setStorageError(null)
    setStorageNotice(null)
    try {
      const { chats, projects } = await importDesktopHistory(profile.id)
      await refreshStorage()
      setStorageNotice(chats || projects
        ? `Copied ${chats} local chats and ${projects} projects into ${profile.name}.`
        : `There are no new regular Codex chats or projects to copy into ${profile.name}.`)
    } catch (error) {
      setStorageError(error instanceof Error ? error.message : String(error))
    } finally {
      setImportingDesktopHistory(null)
    }
  }

  async function handleClearCache() {
    if (!cacheTarget || cacheBusy) return
    setCacheBusy(true)
    setCacheError(null)
    try {
      await clearProfileCache(cacheTarget.id)
      await refreshStorage()
      setCacheTarget(null)
    } catch (error) {
      setCacheError(error instanceof Error ? error.message : String(error))
    } finally {
      setCacheBusy(false)
    }
  }

  function openAdd() {
    setDialogError(null)
    setDialogProfile(null)
  }

  function dismissIntegration() {
    if (integrationStatus) {
      localStorage.setItem("multi-codex-desktop-dismissed", integrationStatus.version)
    }
    setIntegrationError(null)
    setShowIntegration(false)
  }

  async function handleInstallIntegration(createDesktopShortcut: boolean) {
    setIntegrationBusy(true)
    setIntegrationError(null)
    try {
      const status = await installDesktopIntegration(createDesktopShortcut)
      setIntegrationStatus(status)
      localStorage.removeItem("multi-codex-desktop-dismissed")
      setShowIntegration(false)
    } catch (error) {
      setIntegrationError(error instanceof Error ? error.message : String(error))
    } finally {
      setIntegrationBusy(false)
    }
  }

  if (!loading && !pageError && profiles.length === 0 && welcomeReady && welcomeNeeded) return <WelcomeScreen platform={launchTargets?.platform} busy={welcomeBusy} error={welcomeError} onContinue={() => void completeWelcome()} />

  return (
    <main className="app-shell" aria-busy={updating}>
      {launchTargets?.platform === "macos" && Boolean(window.__TAURI_INTERNALS__) && !loading && !pageError
        && !(import.meta.env.DEV && new URLSearchParams(location.search).get("demo") === "1")
        && <MenuBarAvatars ids={profiles.map(profile => profile.id)} />}
      {preferences.notifications && preferences.expiringResets && <ResetExpiryReminder profiles={profiles.filter(profile => !preferences.mutedAccounts.includes(profile.id))} checks={limitChecks} ready={!loading && !pageError && !refreshingAllLimits && !showReleaseNotes} onView={group => setCreditsTarget({ profile: group.profile, limits: group.limits })} />}
      <header className="topbar">
        <div className="topbar-inner">
          <div className="brand-block">
            <BrandMark />
            <div>
              <strong>Multi Codex</strong>
              <span>Isolated account launcher</span>
            </div>
          </div>
          <div className="topbar-actions">
            <UpdateButton version={appUpdate.version} onCurrent={appUpdate.clear} disabled={busy || cacheBusy || Boolean(chatTarget) || launchBusy || Boolean(deviceLogin) || dialogProfile !== undefined || showLaunchSettings} onBusyChange={setUpdating} />
            {integrationStatus?.available && !integrationStatus.installed ? (
              <button
                className="icon-button integration-button"
                type="button"
                title="Install desktop integration"
                aria-label="Install desktop integration"
                onClick={() => { setIntegrationError(null); setShowIntegration(true) }}
              >
                <HugeiconsIcon icon={DownloadSquare01Icon} size={20} strokeWidth={1.8} />
              </button>
            ) : null}
            <button
              className="icon-button"
              type="button"
              title={`Use ${theme === "dark" ? "light" : "dark"} theme`}
              aria-label={`Theme: ${theme}. Use ${theme === "dark" ? "light" : "dark"} theme`}
              onClick={toggleTheme}
            >
              <HugeiconsIcon icon={theme === "dark" ? Sun03Icon : Moon02Icon} size={21} strokeWidth={1.8} />
            </button>
            <button
              className="button secondary refresh-all-button"
              type="button"
              disabled={updating || refreshingAllLimits}
              onClick={() => void refreshAll()}
            >
              <HugeiconsIcon icon={Refresh01Icon} size={18} strokeWidth={1.8} />
              {refreshingAllLimits ? "Refreshing all" : "Refresh all"}
            </button>
            <button type="button" className="icon-button notification-trigger" aria-label={`Notifications${unreadNotifications ? `, ${unreadNotifications} unread` : ""}`} title="Notifications" disabled={updating} onClick={() => setShowNotifications(true)}><svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9M10 21h4" /></svg>{unreadNotifications > 0 && <span className="notification-count">{unreadNotifications > 9 ? "9+" : unreadNotifications}</span>}</button>
            <SettingsMenu onRefresh={() => setShowRefreshSettings(true)} onNotifications={() => setShowNotificationSettings(true)} colorTheme={colorTheme} onTheme={changeColorTheme} disabled={updating}
              onOrbit={launchTargets?.platform !== "windows" ? () => setShowHudSettings(true) : undefined}
              onLaunch={() => setShowLaunchSettings(true)}
              storage={storageUsage == null ? "Calculating…" : formatStorage(storageUsage.bytes)}
              onStorage={() => { setShowStorage(true); void refreshStorage() }} />
          </div>
          <button className="button primary header-button" type="button" disabled={updating} onClick={openAdd}>
            <HugeiconsIcon icon={Add01Icon} size={19} strokeWidth={1.8} />
            Add account
          </button>
        </div>
      </header>

      <section className="content-area">
        <div className="content-inner">
          <div className="intro-panel">
            <div>
              <span className="eyebrow">Codex profiles</span>
              <h1>One account per workspace.</h1>
              <p>Choose an account, then open your workspace. Your default login stays untouched.</p>
            </div>
          </div>

          {launchPreparationError ? <p className="form-error" role="alert">{launchPreparationError}</p> : null}

          {launchTargets && rowLaunchTargets.length === 0 ? <div className="state-panel launch-requirements" role="status"><p>{launchTargets.standaloneInstalled ? "Isolated standalone launch is awaiting verification for this installed version. Use VS Code from Settings." : "Install VS Code or the supported Codex desktop app to launch your accounts."}</p></div> : null}

          {loading ? (
            <div className="profile-list" aria-label="Loading accounts">
              {[0, 1].map((item) => <div className="profile-row skeleton-row" key={item} />)}
            </div>
          ) : pageError ? (
            <div className="state-panel error-state" role="alert"><h2>Could not load accounts</h2><p>{pageError}</p><button className="button secondary" type="button" onClick={() => void refresh()}>Try again</button></div>
          ) : profiles.length === 0 ? (
            <div className="state-panel empty-state"><BrandMark /><h2>No accounts yet</h2><p>Add an auth JSON or import your current Codex account.</p><button className="button primary" type="button" onClick={openAdd}>Add your first account</button></div>
          ) : (
            <div className="profile-list">
              {orderedProfiles.map((profile) => (
                <ProfileRow
                  key={profile.id}
                  profile={profile}
                  disabled={updating}
                  limits={limitChecks[profile.id]}
                  onCheckLimits={refreshAccount}
                  onLaunch={handleLaunch}
                  launchTargets={rowLaunchTargets}
                  onEdit={(selected) => { setDialogError(null); setDialogProfile(selected) }}
                  onDelete={(selected) => { setDialogError(null); setDeleteTarget(selected) }}
                  onShowResetCredits={(selected, limits) => setCreditsTarget({ profile: selected, limits })}
                />
              ))}
            </div>
          )}

          <footer><button type="button" className="version-label" disabled={updating} title="What’s new" aria-label={`Version ${appVersion}. View what’s new`} onClick={() => setShowReleaseNotes(true)}>v{appVersion}</button></footer>
        </div>
      </section>

      {dialogProfile !== undefined ? (
        <ProfileDialog
          profile={dialogProfile}
          busy={busy}
          error={dialogError}
          loginOutput={deviceLogin?.output.join("\n")}
          deviceLoginActive={Boolean(deviceLogin)}
          onClose={() => void closeProfileDialog()}
          onSave={handleSave}
          onImportCurrent={handleImport}
          onDeviceLogin={handleDeviceLogin}
        />
      ) : null}
      {deleteTarget ? (
        <ConfirmDialog
          profile={deleteTarget}
          busy={busy}
          error={dialogError}
          onCancel={() => setDeleteTarget(null)}
          onConfirm={() => void handleDelete()}
        />
      ) : null}
      {showIntegration ? (
        <DesktopIntegrationDialog
          busy={integrationBusy}
          error={integrationError}
          onDismiss={dismissIntegration}
          onInstall={handleInstallIntegration}
        />
      ) : null}
      {showReleaseNotes && !loading && !pageError && !showLaunchSettings && !showHudSettings && !showRefreshSettings && !showNotificationSettings && !showNotifications && !showIntegration && dialogProfile === undefined && !deleteTarget && !deviceLogin ? <ReleaseNotesDialog platform={launchTargets?.platform} version={appVersion} previousVersion={previousAppVersion} onClose={() => setShowReleaseNotes(false)} /> : null}
      {showRefreshSettings && <RefreshSettingsDialog onClose={() => setShowRefreshSettings(false)} />}
      {showNotificationSettings && <NotificationSettingsDialog profiles={profiles} onClose={() => setShowNotificationSettings(false)} />}
      {showNotifications && <NotificationInbox items={notifications.items} error={notifications.deliveryError} onRead={notifications.markRead} onClear={notifications.clear} onSettings={() => { setShowNotifications(false); setShowNotificationSettings(true) }} onClose={() => setShowNotifications(false)} />}
      {showHudSettings ? <HudSettingsDialog onClose={() => setShowHudSettings(false)} /> : null}
      {showLaunchSettings ? <LaunchSettingsDialog onClose={() => {
        setShowLaunchSettings(false)
        void appUpdate.check(true)
        void Promise.all([getExecutableSettings(), getLaunchTargets()]).then(([settings, apps]) => {
          setLaunchMode(settings.launchMode ?? 'vscode'); setLaunchTargets(apps)
        }).catch(error => setLaunchPreparationError(String(error)))
      }} /> : null}
      {launchRequest ? (
        <WorkspaceDialog
          showDesktopPicker={!hideDesktopPicker}
          appName={launchRequest.target === 't3' ? 'T3 Code' : launchRequest.target === 'cli' ? 'CLI' : launchRequest.target === 'standalone' ? 'Codex' : 'VS Code'}
          profile={launchRequest.profile}
          workspace={launchRequest.workspace}
          busy={launchBusy}
          error={launchError}
          alreadyOpened={placementToken !== null}
          onCancel={cancelLaunch}
          onChoose={(desktop) => void completeLaunch(desktop)}
        />
      ) : null}
      {folderRequest ? (
        <WorkspacePickerDialog
          initialPath={folderRequest.initialPath}
          busy={false}
          onCancel={() => setFolderRequest(null)}
          onChoose={(path) => void completeFolderSelection(path)}
        />
      ) : null}
      {showStorage && !chatTarget && !backupTarget && !sharedStorageTarget ? (
        <StorageDialog
          usage={storageUsage}
          loading={storageLoading || importingDesktopHistory !== null || nativeHistoryBusy}
          onImportAccountsIntoT3={launchTargets?.t3ImportAvailable ? async () => {
            setNativeHistoryBusy(true)
            setStorageNotice(null)
            setStorageError(null)
            try {
              const result = await importAccountsIntoT3()
              await refreshStorage()
              const accountLabel = result.accounts === 1 ? "account is" : "accounts are"
              setStorageNotice(`${result.accounts} Multi Codex ${accountLabel} ready in T3 Code.`)
            } catch (error) {
              await refreshStorage()
              setStorageError(error instanceof Error ? error.message : String(error))
            } finally {
              setNativeHistoryBusy(false)
            }
          } : undefined}
          onImportRegularNativeHistory={async () => {
            setNativeHistoryBusy(true)
            setStorageNotice(null)
            setStorageError(null)
            try {
              const result = await importRegularNativeHistory()
              await refreshStorage()
              setStorageNotice(`Copied ${result.chats} chats and ${result.projects} projects into shared local history.`)
            } catch (error) {
              setStorageError(error instanceof Error ? error.message : String(error))
            } finally {
              setNativeHistoryBusy(false)
            }
          }}
          onEnableNativeHistory={async () => {
            setNativeHistoryBusy(true)
            setStorageNotice(null)
            setStorageError(null)
            try {
              await enableNativeHistory()
              await refreshStorage()
              setStorageNotice("Shared local Codex history is enabled.")
            } catch (error) {
              const message = typeof error === "string" ? error : error instanceof Error ? error.message : "Shared history setup failed."
              await refreshStorage()
              setStorageError(message)
            } finally {
              setNativeHistoryBusy(false)
            }
          }}
          importingDesktopHistory={importingDesktopHistory}
          onImportDesktopHistory={launchTargets?.standaloneInstalled ? handleImportDesktopHistory : undefined}
          error={storageError}
          notice={storageNotice}
          profiles={profiles}
          onClose={() => setShowStorage(false)}
          onRefresh={() => void refreshStorage()}
          onClear={(profile) => { setCacheError(null); setCacheTarget(profile) }}
          onBackup={profile => { setStorageNotice(null); setBackupTarget(profile) }}
          onManageSharing={() => setShowSharingQueue(true)}
          onClearSharedChats={scope => { setStorageNotice(null); setSharedChatScope(scope) }}
          onMigrate={profile => { setStorageNotice(null); setSharedStorageTarget(profile) }}
          onClearChats={(profile, scope) => { setStorageNotice(null); setChatTarget({ profile, scope }) }}
          onDelete={(profile) => { setShowStorage(false); setDialogError(null); setDeleteTarget(profile) }}
        />
      ) : null}
      {showSharingQueue ? <SharedStorageQueueDialog profiles={profiles} onClose={() => { setShowSharingQueue(false); void refreshStorage() }} /> : null}
      {sharedChatScope ? <SharedChatCleanupDialog scope={sharedChatScope} onClose={() => setSharedChatScope(null)} onCompleted={message => { setStorageNotice(message); setSharedChatScope(null); void refreshStorage() }} /> : null}
      {sharedStorageTarget ? <SharedStorageDialog profile={sharedStorageTarget} onClose={() => setSharedStorageTarget(null)} onCompleted={message => {
        setStorageNotice(message); setSharedStorageTarget(null); void refreshStorage()
      }} /> : null}
      {backupTarget ? <MigrationBackupDialog
        profile={backupTarget}
        onClose={() => setBackupTarget(null)}
        onPrepared={() => {
          setStorageNotice(`Verified backup retained for ${backupTarget.name}. Original profile files are kept.`)
          setBackupTarget(null)
          void refreshStorage()
        }}
      /> : null}
      {chatTarget ? <ChatCleanupDialog
        profile={chatTarget.profile}
        scope={chatTarget.scope}
        onClose={() => { setChatTarget(null); void refreshStorage() }}
        onDeleted={result => {
          setStorageNotice(`Deleted ${result.deletedCount} local chats from ${chatTarget.profile.name}. Removed ${formatStorage(result.transcriptBytes)} of transcripts.`)
          setChatTarget(null)
          void refreshStorage()
        }}
      /> : null}
      {cacheTarget ? (
        <CacheConfirmDialog
          profile={cacheTarget}
          busy={cacheBusy}
          error={cacheError}
          onCancel={() => { setCacheError(null); setCacheTarget(null) }}
          onConfirm={() => void handleClearCache()}
        />
      ) : null}
      {creditsTarget ? (
        <ResetCreditsDialog profileName={creditsTarget.profile.name} limits={creditsTarget.limits} onClose={() => setCreditsTarget(null)} />
      ) : null}
    </main>
  )
}
