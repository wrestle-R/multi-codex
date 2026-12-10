import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react"
import userEvent from "@testing-library/user-event"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import App, { formatStorage } from "./App"
import { limitsCacheKey } from "./lib/limits-cache"
import { defaultHudSettings } from "./lib/hud"
import type { Profile, UpdateProgress } from "./lib/types"

const api = vi.hoisted(() => ({
  getAppRelease: vi.fn(),
  acknowledgeAppRelease: vi.fn(),
  getDesktopInventory: vi.fn(),
  discardPlacement: vi.fn(),
  getExecutableSettings: vi.fn(),
  saveExecutableSettings: vi.fn(),
  listProfiles: vi.fn(),
  addProfile: vi.fn(),
  beginDeviceLogin: vi.fn(),
  openDeviceLoginBrowser: vi.fn(),
  cancelDeviceLogin: vi.fn(),
  listWorkspaceDirectories: vi.fn(),
  clearProfileCache: vi.fn(),
  previewProfileChats: vi.fn(),
  previewProfileMigration: vi.fn(),
  prepareProfileMigration: vi.fn(),
  migrateProfileSharedStorage: vi.fn(),
  rollbackProfileSharedStorage: vi.fn(),
  clearProfileChats: vi.fn(),
  subscribeAppUpdate: vi.fn(),
  checkAppUpdate: vi.fn(),
  updateApp: vi.fn(),
  importCurrentProfile: vi.fn(),
  updateProfile: vi.fn(),
  checkProfileLimits: vi.fn(),
  subscribeDeviceLogin: vi.fn(),
  launchProfile: vi.fn(),
  launchStandaloneProfile: vi.fn(),
  launchCliProfile: vi.fn(),
  launchT3Profile: vi.fn(),
  deleteProfile: vi.fn(),
  getDesktopIntegrationStatus: vi.fn(),
  getLaunchEnvironment: vi.fn(),
  getLaunchTargets: vi.fn(),
  getTerminalOptions: vi.fn(),
  getStorageUsage: vi.fn(),
  getSharedStorageQueue: vi.fn(),
  enableNativeHistory: vi.fn(),
  importRegularNativeHistory: vi.fn(),
  installDesktopIntegration: vi.fn(),
}))

vi.mock("./lib/desktop-api", () => api)
const orbitApi = vi.hoisted(() => ({ call: vi.fn() }))
vi.mock("./lib/hud", async importOriginal => ({ ...await importOriginal<typeof import("./lib/hud")>(), hudCall: orbitApi.call }))
const menuEvents = vi.hoisted(() => new Map<string, (event: any) => unknown>())
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async (name: string, handler: (event: any) => unknown) => {
  menuEvents.set(name, handler)
  return () => menuEvents.delete(name)
}) }))


const profile: Profile = {
  id: "2c7f23ba-b2c0-4f67-a963-7749cc13f1e2",
  name: "Personal",
  authMode: "ChatGPT",
  createdAt: "2026-09-01T09:30:00Z",
  updatedAt: "2026-09-04T08:10:00Z",
  status: "idle",
}

let deviceLoginListener: ((event: { id: string; output?: string; completed: boolean; error?: string }) => void) | undefined

beforeEach(() => {
  menuEvents.clear()
  orbitApi.call.mockReset().mockImplementation(async (method: string) => method === "hud_snapshot" ? { settings: defaultHudSettings, accounts: [] } : method === "hud_monitors" ? [] : undefined)
  api.getAppRelease.mockReset().mockResolvedValue({ version: "1.7.0", showNotes: false })
  api.acknowledgeAppRelease.mockReset().mockResolvedValue(undefined)
  localStorage.clear()
  api.getTerminalOptions.mockReset().mockResolvedValue([{ id: "automatic", label: "Automatic", available: true }, { id: "konsole", label: "Konsole", available: true }, { id: "kitty", label: "Kitty", available: true }, { id: "ghostty", label: "Ghostty", available: false }])
  api.listProfiles.mockReset().mockResolvedValue([profile])
  api.addProfile.mockReset().mockResolvedValue(profile)
  api.beginDeviceLogin.mockReset().mockResolvedValue("device-login")
  api.openDeviceLoginBrowser.mockReset().mockResolvedValue(undefined)
  api.cancelDeviceLogin.mockReset().mockResolvedValue(undefined)
  api.listWorkspaceDirectories.mockReset().mockImplementation(async (path: string) => ({ path, parentPath: "/home/rdp/Desktop", directories: [] }))
  api.clearProfileCache.mockReset().mockResolvedValue(256_000_000)
  api.previewProfileChats.mockReset().mockResolvedValue({ token: "chat-preview", count: 2, transcriptBytes: 10_485_760, protectedCount: 0 })
  api.clearProfileChats.mockReset().mockResolvedValue({ deletedCount: 2, transcriptBytes: 10_485_760 })
  api.subscribeAppUpdate.mockReset().mockResolvedValue(() => undefined)
  api.checkAppUpdate.mockReset().mockResolvedValue(null)
  api.updateApp.mockReset().mockResolvedValue("current")
  api.importCurrentProfile.mockReset().mockResolvedValue(profile)
  api.updateProfile.mockReset().mockResolvedValue(profile)
  api.checkProfileLimits.mockReset().mockResolvedValue({
    fiveHour: { remainingPercent: 76, resetsAt: 1788597000 },
    weekly: { remainingPercent: 43, resetsAt: 1788998400 },
    monthly: null,
    resetCreditsAvailable: 2,
    resetCredits: [
      { id: "credit-1", status: "available", resetType: "codexRateLimits", grantedAt: 1788500000, expiresAt: 1893456000, title: "Usage reset" },
    ],
    checkedAt: "2026-09-05T04:30:00Z",
  })
  api.launchProfile.mockReset().mockResolvedValue({ completed: true, error: null, retryToken: null })
  api.launchCliProfile.mockReset().mockResolvedValue({ completed: true, error: null, retryToken: null })
  api.launchStandaloneProfile.mockReset().mockResolvedValue({ completed: true, error: null, retryToken: null })
  api.discardPlacement.mockReset().mockResolvedValue(undefined)
  api.getExecutableSettings.mockReset().mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null })
  api.saveExecutableSettings.mockReset().mockImplementation(async settings => settings)
  api.getDesktopInventory.mockReset().mockResolvedValue({
    protocolVersion: 1,
    capabilities: { backend: "hyprland", enumerateDesktops: true, enumerateWindows: true, moveWindows: true, reason: null },
    desktops: [
      { id: "hyprland:7", name: "Desktop 7", monitor: "Main display", current: false, windows: [{ id: "window", pid: 42, application: "Visual Studio Code", title: "Project — Code" }] },
      { id: "hyprland:12", name: "Desktop 12", monitor: "Other display", current: true, windows: [] },
    ],
  })
  deviceLoginListener = undefined
  api.subscribeDeviceLogin.mockReset().mockImplementation(async (listener) => {
    deviceLoginListener = listener
    return () => undefined
  })
  api.deleteProfile.mockReset().mockResolvedValue(undefined)
  api.getDesktopIntegrationStatus.mockReset().mockResolvedValue({
    available: false,
    installed: true,
    desktopShortcut: false,
    version: "0.2.0",
    source: "package",
  })
  api.getStorageUsage.mockReset().mockResolvedValue({
    bytes: 9_876_543_210,
    reclaimableBytes: 256_000_000,
    otherBytes: 1_024,
    profiles: [{ id: profile.id, name: profile.name, bytes: 9_876_542_186, reclaimableBytes: 256_000_000, running: false }],
  })
  api.enableNativeHistory.mockReset().mockResolvedValue("enabled")
  api.importRegularNativeHistory.mockReset().mockResolvedValue({ chats: 2, projects: 1 })
  api.getLaunchTargets.mockReset().mockResolvedValue({ platform: "linux", vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: false, standaloneVerified: false })
  api.getLaunchEnvironment.mockReset().mockResolvedValue({ defaultWorkspace: "/home/rdp/Desktop/code", capabilities: { backend: "hyprland", enumerateDesktops: true, enumerateWindows: true, moveWindows: true, reason: null } })
  api.installDesktopIntegration.mockReset().mockResolvedValue({
    available: true,
    installed: true,
    desktopShortcut: true,
    version: "0.2.0",
    source: "appimage",
  })
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: vi.fn().mockImplementation(() => ({
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  })
})

afterEach(() => { cleanup(); vi.unstubAllGlobals() })

describe("Multi Codex", () => {
  it("formats storage using compact binary units", () => {
    expect(formatStorage(0)).toBe("0 B")
    expect(formatStorage(9_876_543_210)).toBe("9.2 GiB")
  })

  it("loads profiles and exposes profile actions", async () => {
    render(<App />)
    expect(await screen.findByRole("heading", { name: "Personal" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Edit Personal" })).toBeEnabled()
    expect(screen.getByRole("button", { name: "Delete Personal" })).toBeEnabled()
    expect(screen.getByRole("button", { name: "VS Code" })).toBeEnabled()
  })

  it("opens the in-app folder picker at the preferred folder before the desktop chooser", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    expect(await screen.findByRole("dialog", { name: "Choose a folder" })).toBeInTheDocument()
    expect(api.listWorkspaceDirectories).toHaveBeenCalledWith("/home/rdp/Desktop/code")
    await user.click(screen.getByRole("button", { name: "Choose this folder" }))
    await user.click(await screen.findByRole("button", { name: /Current desktop/ }))
    await waitFor(() => expect(api.launchProfile).toHaveBeenCalledWith(profile.id, "/home/rdp/Desktop/code", null, null))
  })

  it("forwards a stable Hyprland desktop identifier after folder selection", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
    await user.click(await screen.findByRole("button", { name: "Open on Desktop 7" }))
    await waitFor(() => expect(api.launchProfile).toHaveBeenCalledWith(profile.id, "/home/rdp/Desktop/code", "hyprland:7", null))
  })

  it("shows ten desktops with grouped application icons and returns to accounts after placement", async () => {
    api.getDesktopInventory.mockResolvedValue({
      protocolVersion: 1,
      capabilities: { backend: "hyprland", enumerateDesktops: true, enumerateWindows: true, moveWindows: true, reason: null },
      desktops: Array.from({ length: 10 }, (_, index) => ({
        id: `hyprland:${index + 1}`, name: `Desktop ${index + 1}`, monitor: "Main display", current: index === 5,
        windows: index === 3 ? [
          { id: "code-one", pid: 42, application: "Visual Studio Code", title: "First project", icon: "data:image/png;base64,test" },
          { id: "code-two", pid: 42, application: "Visual Studio Code", title: "Second project", icon: "data:image/png;base64,test" },
        ] : [],
      })),
    })
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
    const grid = await screen.findByLabelText("Available desktops")
    await waitFor(() => expect(within(grid).getAllByRole("button")).toHaveLength(10))
    const fourth = within(grid).getByRole("button", { name: "Open on Desktop 4" })
    expect(fourth).toHaveTextContent("2 windows")
    expect(within(fourth).getAllByRole("img", { name: "Visual Studio Code" })).toHaveLength(1)
    expect(await screen.findByText("First project")).toBeVisible()
    fireEvent.error(within(fourth).getByRole("img"))
    expect(within(fourth).getByRole("img")).toHaveTextContent("V")
    await user.click(within(grid).getByRole("button", { name: "Open on Desktop 10" }))
    await waitFor(() => expect(api.launchProfile).toHaveBeenCalledWith(profile.id, "/home/rdp/Desktop/code", "hyprland:10", null))
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Choose a desktop" })).not.toBeInTheDocument())
    expect(screen.getByRole("heading", { name: "Personal" })).toBeVisible()
  })

  it("shows window titles and empty desktops, keeping placement failures retryable", async () => {
    const user = userEvent.setup()
    api.launchProfile.mockResolvedValueOnce({ completed: false, error: "Permission denied", retryToken: "placement-1" })
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
    expect(await screen.findByText("Project — Code")).toBeInTheDocument()
    expect(screen.getByText("No open windows")).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Open on Desktop 7" }))
    expect(await screen.findByRole("alert")).toHaveTextContent("Permission denied")
    expect(screen.getByRole("dialog", { name: "Choose a desktop" })).toBeInTheDocument()
    api.getDesktopInventory.mockResolvedValue({
      protocolVersion: 1,
      capabilities: { backend: "hyprland", enumerateDesktops: true, enumerateWindows: true, moveWindows: true, reason: null },
      desktops: [{ id: "hyprland:12", name: "Desktop 12", monitor: "Other display", current: true, windows: [] }],
    })
    await user.click(screen.getByRole("button", { name: "Refresh desktops" }))
    expect(await screen.findByText("The selected desktop disappeared. Choose another destination.")).toBeInTheDocument()
    expect(screen.queryByRole("button", { name: "Open on Desktop 7" })).not.toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Open on Desktop 12" }))
    await waitFor(() => expect(api.launchProfile).toHaveBeenLastCalledWith(profile.id, "/home/rdp/Desktop/code", "hyprland:12", "placement-1"))
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Choose a desktop" })).not.toBeInTheDocument())
  })

  it("keeps the dialog open and disables actions while a launch is pending", async () => {
    const user = userEvent.setup()
    let finish: ((value: { completed: boolean; error: null; retryToken: null }) => void) | undefined
    api.launchProfile.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
    await user.click(await screen.findByRole("button", { name: "Open on Desktop 7" }))
    expect(screen.getByRole("dialog", { name: "Choose a desktop" })).toBeInTheDocument()
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled()
    expect(screen.getByRole("button", { name: "Open on Desktop 7" })).toBeDisabled()
    finish?.({ completed: true, error: null, retryToken: null })
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Choose a desktop" })).not.toBeInTheDocument())
  })

  it("launches on Mac without opening or polling the desktop picker", async () => {
    api.getLaunchTargets.mockResolvedValue({ platform: "macos", vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: false, standaloneVerified: false })
    const user = userEvent.setup()
    api.getLaunchEnvironment.mockResolvedValue({ defaultWorkspace: "/Users/test/Projects", capabilities: { backend: "macos", enumerateDesktops: false, enumerateWindows: false, moveWindows: false, reason: null } })
    api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, preferredWorkspace: "/Users/test/My Projects" })
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
    await waitFor(() => expect(api.launchProfile).toHaveBeenCalledWith(profile.id, "/Users/test/My Projects", null, null))
    expect(api.getDesktopInventory).not.toHaveBeenCalled()
    expect(screen.queryByRole("dialog", { name: "Choose a desktop" })).not.toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Launch settings/ }))
    expect(screen.queryByLabelText("Show desktop picker before launching")).not.toBeInTheDocument()
  })

  it("saves the Linux desktop preference and retries a failed direct launch", async () => {
    const user = userEvent.setup()
    api.launchProfile.mockRejectedValueOnce(new Error("VS Code unavailable"))
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Launch settings/ }))
    const toggle = await screen.findByLabelText("Show desktop picker before launching")
    await waitFor(() => expect(toggle).toBeEnabled())
    await user.click(toggle)
    await user.type(screen.getByLabelText("Preferred folder"), "/home/test/Projects")
    await user.click(screen.getByRole("button", { name: "Save settings" }))
    await waitFor(() => expect(api.saveExecutableSettings).toHaveBeenCalledWith(expect.objectContaining({ hideDesktopPicker: true, preferredWorkspace: "/home/test/Projects" })))
    api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, hideDesktopPicker: true, preferredWorkspace: "/home/test/Projects" })
    await user.click(screen.getByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
    expect(await screen.findByRole("alert")).toHaveTextContent("VS Code unavailable")
    expect(api.getDesktopInventory).not.toHaveBeenCalled()
    await user.click(screen.getByRole("button", { name: "Try again" }))
    await waitFor(() => expect(api.launchProfile).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument())
  })

  it("saves explicit tool paths through launch settings", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Launch settings/ }))
    await user.click(await screen.findByText("Advanced"))
    const input = await screen.findByLabelText("VS Code executable")
    await waitFor(() => expect(input).toBeEnabled())
    await user.type(input, "/Applications/Custom Code.app/bin/code")
    await user.click(screen.getByRole("button", { name: "Save settings" }))
    await waitFor(() => expect(api.saveExecutableSettings).toHaveBeenCalledWith({ codePath: "/Applications/Custom Code.app/bin/code", codexPath: null, globalCodexHome: null }))
  })

  it("navigates folders in the in-app picker and uses the selected directory", async () => {
    const user = userEvent.setup()
    api.listWorkspaceDirectories.mockImplementation(async (path: string) => ({
      path,
      parentPath: "/home/rdp/Desktop/code",
      directories: path.endsWith("/code") ? [{ name: "sample-project", path: `${path}/sample-project` }] : [],
    }))
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: /sample-project/ }))
    expect(await screen.findByText("No subfolders here. You can choose this folder.")).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Choose this folder" }))
    await user.click(await screen.findByRole("button", { name: /Current desktop/ }))
    await waitFor(() => expect(api.launchProfile).toHaveBeenCalledWith(profile.id, "/home/rdp/Desktop/code/sample-project", null, null))
  })

  it("cancels folder selection without launching or showing the desktop chooser", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "VS Code" }))
    await user.click(await screen.findByRole("button", { name: "Cancel" }))
    expect(api.launchProfile).not.toHaveBeenCalled()
    expect(screen.queryByRole("dialog", { name: "Choose a folder" })).not.toBeInTheDocument()
    expect(screen.queryByRole("dialog", { name: "Choose a desktop" })).not.toBeInTheDocument()
  })

  it("starts browser device-code sign-in without asking for credential JSON", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "Add account" }))
    await user.type(screen.getByLabelText("Profile name"), "Work")
    expect(screen.queryByLabelText("Auth JSON")).not.toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Get sign-in code" }))
    await waitFor(() => expect(api.beginDeviceLogin).toHaveBeenCalledWith("Work", { notes: undefined }, undefined))
  })

  it("reconnects an existing profile without replacing its profile identity", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "Edit Personal" }))
    await user.click(screen.getByRole("button", { name: "Sign in again" }))
    await waitFor(() => expect(api.beginDeviceLogin).toHaveBeenCalledWith(
      "Personal",
      { notes: undefined },
      profile.id,
    ))
  })

  it("formats device sign-in details and cancels the pending login from the close button", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "Add account" }))
    await user.type(screen.getByLabelText("Profile name"), "Work")
    await user.click(screen.getByRole("button", { name: "Get sign-in code" }))
    await waitFor(() => expect(api.beginDeviceLogin).toHaveBeenCalled())
    deviceLoginListener?.({
      id: "device-login",
      output: "\u001b[90mOpen https://auth.openai.com/codex/device\u001b[0m\nCode: \u001b[94mCGNT-02M3R\u001b[0m",
      completed: false,
    })
    expect(await screen.findByRole("button", { name: "Copy link" })).toBeEnabled()
    expect(screen.getByText("CGNT-02M3R")).toBeInTheDocument()
    await user.click(screen.getByRole("button", { name: "Close" }))
    await waitFor(() => expect(api.cancelDeviceLogin).toHaveBeenCalledWith("device-login"))
    expect(screen.queryByRole("dialog", { name: "Add account" })).not.toBeInTheDocument()
  })

  it("shows a recoverable error when the native browser cannot open", async () => {
    api.openDeviceLoginBrowser.mockRejectedValue(new Error("Could not open the default browser"))
    const user = userEvent.setup()
    render(<App />)
    await screen.findByRole("heading", { name: "Personal" })
    await user.click(screen.getByRole("button", { name: "Add account" }))
    await user.type(screen.getByLabelText("Profile name"), "Work")
    await user.click(screen.getByRole("button", { name: "Get sign-in code" }))
    await waitFor(() => expect(deviceLoginListener).toBeDefined())
    deviceLoginListener?.({ id: "device-login", output: "https://auth.openai.com/codex/device TEST-1234", completed: false })
    await user.click(await screen.findByRole("button", { name: "Open browser" }))
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not open the default browser")
    expect(screen.getByRole("link", { name: "https://auth.openai.com/codex/device" })).toBeInTheDocument()
  })

  it("shows saved notes without obsolete manual usage fields", async () => {
    api.listProfiles.mockResolvedValue([{ ...profile, notes: "Use for personal work" }])
    render(<App />)
    const row = await screen.findByTestId(`profile-${profile.id}`)
    expect(row).toHaveTextContent("Use for personal work")
    expect(row).not.toHaveTextContent("requests left")
  })

  it("requires both a profile name and pasted JSON", async () => {
    const user = userEvent.setup()
    render(<App />)
    await screen.findByRole("heading", { name: "Personal" })
    await user.click(screen.getByRole("button", { name: "Add account" }))
    await user.click(screen.getByRole("button", { name: "Paste JSON" }))
    const submit = within(screen.getByRole("dialog")).getByRole("button", { name: "Add account" })
    expect(submit).toBeDisabled()
    await user.type(screen.getByLabelText("Profile name"), "Work")
    expect(submit).toBeDisabled()
    await user.type(screen.getByLabelText("Auth JSON"), "{{}")
    expect(submit).toBeEnabled()
  })

  it("saves pasted credentials through the native boundary", async () => {
    const user = userEvent.setup()
    render(<App />)
    await screen.findByRole("heading", { name: "Personal" })
    await user.click(screen.getByRole("button", { name: "Add account" }))
    await user.click(screen.getByRole("button", { name: "Paste JSON" }))
    await user.type(screen.getByLabelText("Profile name"), "Work")
    fireEvent.change(screen.getByLabelText("Auth JSON"), { target: { value: '{"auth_mode":"chatgpt"}' } })
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add account" }))
    await waitFor(() => expect(api.addProfile).toHaveBeenCalledWith({
      name: "Work",
      authJson: '{"auth_mode":"chatgpt"}',
      notes: undefined,
    }))
  })

  it("imports the current account without requesting credential text", async () => {
    const user = userEvent.setup()
    render(<App />)
    await screen.findByRole("heading", { name: "Personal" })
    await user.click(screen.getByRole("button", { name: "Add account" }))
    await user.click(screen.getByRole("button", { name: "Import current" }))
    await user.type(screen.getByLabelText("Profile name"), "Current")
    expect(screen.queryByLabelText("Auth JSON")).not.toBeInTheDocument()
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add account" }))
    await waitFor(() => expect(api.importCurrentProfile).toHaveBeenCalledWith("Current", {
      notes: undefined,
    }))
  })

  it("saves optional notes without manual usage inputs", async () => {
    const user = userEvent.setup()
    render(<App />)
    await screen.findByRole("heading", { name: "Personal" })
    await user.click(screen.getByRole("button", { name: "Edit Personal" }))
    expect(screen.queryByLabelText(/Requests remaining/)).not.toBeInTheDocument()
    expect(screen.queryByLabelText(/Reset date/)).not.toBeInTheDocument()
    await user.type(screen.getByLabelText(/Notes/), "Use for personal work")
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Save changes" }))
    await waitFor(() => expect(api.updateProfile).toHaveBeenCalledWith(
      profile.id,
      "Personal",
      undefined,
      {
        notes: "Use for personal work",
      },
    ))
  })

  it("checks and displays live 5-hour, weekly, and reset-credit limits", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: /^(Check limits|Refresh)$/ }))
    await waitFor(() => expect(api.checkProfileLimits).toHaveBeenCalledWith(profile.id))
    const row = screen.getByTestId(`profile-${profile.id}`)
    expect(row).toHaveTextContent("76% left")
    expect(row).toHaveTextContent("43% left")
    expect(row).toHaveTextContent("Reset credits")
    expect(row).toHaveTextContent("2")
    expect(screen.getByRole("progressbar", { name: "5-hour usage remaining" })).toHaveAttribute("aria-valuenow", "76")
  })

  it("opens reset-credit expiry details returned by Codex", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: /^(Check limits|Refresh)$/ }))
    await user.click(await screen.findByRole("button", { name: `Show reset-credit expiry for ${profile.name}` }))
    const dialog = screen.getByRole("dialog", { name: "Reset credits" })
    expect(dialog).toHaveTextContent("Usage reset")
    expect(dialog).toHaveTextContent(/Expires/)
  })

  it("explains when Codex returns a reset-credit count without expiry rows", async () => {
    api.checkProfileLimits.mockResolvedValue({ fiveHour: null, weekly: null, monthly: null, resetCreditsAvailable: 2, resetCredits: null, checkedAt: "2026-09-05T04:30:00Z" })
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: /^(Check limits|Refresh)$/ }))
    await user.click(await screen.findByRole("button", { name: `Show reset-credit expiry for ${profile.name}` }))
    expect(screen.getByRole("dialog", { name: "Reset credits" })).toHaveTextContent("did not provide expiry details")
  })

  it("shows per-profile storage and confirms safe cache cleanup", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Storage.*See what/ }))
    const storage = await screen.findByRole("dialog", { name: "Profile storage" })
    expect(storage).toHaveTextContent("Personal")
    expect(storage).toHaveTextContent("Safe to clear")
    await user.click(within(storage).getByRole("button", { name: /Clear 244 MiB/ }))
    const confirmation = screen.getByRole("alertdialog", { name: /Clear 244 MiB from Personal/ })
    expect(confirmation).toHaveTextContent("Credentials, conversations, settings, skills, plugins, and installed extensions stay intact")
    await user.click(within(confirmation).getByRole("button", { name: "Clear cache" }))
    await waitFor(() => expect(api.clearProfileCache).toHaveBeenCalledWith(profile.id))
  })

  it("imports regular Codex chats and projects from the shared history controls", async () => {
    const usage = {
      bytes: 500, reclaimableBytes: 100, otherBytes: 0,
      profiles: [{ id: profile.id, name: profile.name, bytes: 500, reclaimableBytes: 100, running: false }],
    }
    api.getStorageUsage.mockResolvedValue({ ...usage, nativeHistory: "isolated" })
    api.enableNativeHistory.mockImplementation(async () => {
      api.getStorageUsage.mockResolvedValue({ ...usage, nativeHistory: "enabled" })
      return "enabled"
    })
    api.getLaunchTargets.mockResolvedValue({ platform: "macos", standaloneInstalled: true, standaloneVerified: true })
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Storage.*See what/ }))
    await user.click(await screen.findByText("Details", { exact: true }))
    expect(screen.queryByRole("button", { name: "Copy regular Codex history" })).not.toBeInTheDocument()

    await user.click(screen.getByText("Shared local Codex history"))
    await user.click(screen.getByRole("button", { name: "Set up shared local history" }))
    await user.click(screen.getByRole("button", { name: "Share local chats" }))
    await user.click(await screen.findByRole("button", { name: "Import regular Codex chats and projects" }))
    expect(api.importRegularNativeHistory).toHaveBeenCalledOnce()
    expect(await screen.findByText("Imported 2 chats and 1 project into shared local history.")).toBeVisible()
  })

  it("groups legacy VS Code storage and keeps profile repair and restore reachable", async () => {
    api.getStorageUsage.mockResolvedValue({
      bytes: 500, reclaimableBytes: 100, otherBytes: 0,
      profiles: [{ id: profile.id, name: profile.name, bytes: 500, reclaimableBytes: 100, running: false, layout: "shared" }],
    })
    api.getSharedStorageQueue.mockResolvedValueOnce({ enabled: false, profiles: {} })
    api.previewProfileMigration.mockResolvedValueOnce({ running: false, externalLinks: [], snapshot: { state: "verified" } })
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Storage.*See what/ }))
    const profileSummary = await screen.findByText("Details", { exact: true })
    await user.click(profileSummary)
    expect(within(profileSummary.parentElement!).queryByRole("button", { name: /Shared storage and recovery/ })).not.toBeInTheDocument()
    const advanced = screen.getByText("Shared files and advanced options")
    await user.click(advanced)
    const legacySummary = within(advanced.parentElement!).getByText("Legacy VS Code storage")
    const legacy = legacySummary.parentElement!
    expect(legacy).not.toHaveAttribute("open")
    await user.click(legacySummary)
    expect(legacy).toHaveAttribute("open")
    await user.click(within(legacy).getByRole("button", { name: "Manage sharing" }))
    const queue = await screen.findByRole("dialog", { name: "Set up all accounts" })
    await user.click(within(queue).getByRole("button", { name: "Close" }))
    await user.click(within(legacy).getByRole("button", { name: "Shared storage and recovery for Personal" }))
    const recovery = await screen.findByRole("dialog", { name: "Recover the original layout" })
    await waitFor(() => expect(within(recovery).getByRole("button", { name: "Repair shared storage" })).toBeEnabled())
    expect(within(recovery).getByRole("button", { name: "Restore backup" })).toBeEnabled()
  })

  it.each([
    ["Clear all chats for Personal", "all"],
    ["Clear chats older than 30 days for Personal", "olderThan30Days"],
  ] as const)("previews and confirms %s without deleting the account", async (label, scope) => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Storage.*See what/ }))
    await user.click(screen.getByText("Details", { exact: true }))
    await user.click(screen.getByRole("button", { name: label }))
    const confirm = await screen.findByRole("alertdialog")
    await waitFor(() => expect(confirm).toHaveTextContent("2 chats selected"))
    expect(api.previewProfileChats).toHaveBeenCalledWith(profile.id, scope)
    expect(api.clearProfileChats).not.toHaveBeenCalled()
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }))
    expect(api.clearProfileChats).not.toHaveBeenCalled()
    await user.click(screen.getByText("Details", { exact: true }))
    await user.click(screen.getByRole("button", { name: label }))
    await user.click(await screen.findByRole("button", { name: "Delete selected chats" }))
    await waitFor(() => expect(api.clearProfileChats).toHaveBeenCalledWith(profile.id, "chat-preview"))
    await screen.findByText(/Deleted 2 local chats from Personal/)
    expect(api.deleteProfile).not.toHaveBeenCalled()
    expect(api.getStorageUsage.mock.calls.length).toBeGreaterThan(1)
  })

  it("blocks chat cleanup while a profile is in use", async () => {
    api.getStorageUsage.mockResolvedValue({ bytes: 500, reclaimableBytes: 100, otherBytes: 0, profiles: [{ id: profile.id, name: profile.name, bytes: 500, reclaimableBytes: 100, running: true }] })
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Storage.*See what/ }))
    await user.click(screen.getByText("Details", { exact: true }))
    expect(screen.getByRole("button", { name: "Clear all chats for Personal" })).toBeDisabled()
    expect(screen.getByRole("button", { name: "Clear chats older than 30 days for Personal" })).toBeDisabled()
    expect(api.previewProfileChats).not.toHaveBeenCalled()
  })

  it("requires a new preview after a chat cleanup failure", async () => {
    api.clearProfileChats.mockRejectedValue(new Error("Chat history changed. Check the deletion preview again."))
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Storage.*See what/ }))
    await user.click(screen.getByText("Details", { exact: true }))
    await user.click(screen.getByRole("button", { name: "Clear all chats for Personal" }))
    await user.click(await screen.findByRole("button", { name: "Delete selected chats" }))
    await screen.findByRole("alert")
    expect(screen.getByRole("button", { name: "Delete selected chats" })).toBeDisabled()
    await user.click(screen.getByRole("button", { name: "Check again" }))
    await waitFor(() => expect(api.previewProfileChats).toHaveBeenCalledTimes(2))
  })

  it("checks quietly on startup and discovers updates on all-account and individual refresh", async () => {
    api.checkAppUpdate.mockRejectedValueOnce(new Error("offline")).mockResolvedValueOnce("1.5.1").mockResolvedValue(null)
    const user = userEvent.setup()
    render(<App />)
    await screen.findByText("Personal")
    await waitFor(() => expect(api.checkAppUpdate).toHaveBeenCalledTimes(1))
    expect(screen.queryByRole("button", { name: "Update Multi Codex" })).not.toBeInTheDocument()
    expect(screen.queryByText("Couldn’t update")).not.toBeInTheDocument()
    expect(api.updateApp).not.toHaveBeenCalled()
    await user.click(await screen.findByRole("button", { name: "Refresh all" }))
    expect(await screen.findByRole("button", { name: "Update Multi Codex" })).toHaveAttribute("title", "Install Multi Codex v1.5.1")
    await user.click(screen.getByRole("button", { name: "Refresh" }))
    await waitFor(() => expect(api.checkAppUpdate).toHaveBeenCalledTimes(3))
    expect(screen.queryByRole("button", { name: "Update Multi Codex" })).not.toBeInTheDocument()
  })

  it("retains an available update through offline checks and retries on reconnect", async () => {
    api.checkAppUpdate.mockResolvedValueOnce("1.5.1").mockRejectedValueOnce(new Error("offline")).mockResolvedValue(null)
    render(<App />)
    await screen.findByRole("button", { name: "Update Multi Codex" })
    act(() => window.dispatchEvent(new Event("online")))
    await waitFor(() => expect(api.checkAppUpdate).toHaveBeenCalledTimes(2))
    expect(screen.getByRole("button", { name: "Update Multi Codex" })).toBeVisible()
    act(() => document.dispatchEvent(new Event("visibilitychange")))
    await waitFor(() => expect(screen.queryByRole("button", { name: "Update Multi Codex" })).not.toBeInTheDocument())
    expect(api.updateApp).not.toHaveBeenCalled()
  })

  it("runs an update from the top bar and reports an available retry on failure", async () => {
    api.checkAppUpdate.mockResolvedValue("1.5.1")
    api.updateApp.mockRejectedValueOnce(new Error("Cannot reach the update service right now."))
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "Update Multi Codex" }))
    await screen.findByRole("alert")
    expect(api.updateApp).toHaveBeenCalledTimes(1)
    await user.click(screen.getByRole("button", { name: "Try again" }))
    await waitFor(() => expect(screen.queryByRole("button", { name: "Update Multi Codex" })).not.toBeInTheDocument())
    expect(api.updateApp).toHaveBeenCalledTimes(2)
  })

  it("shows real update progress and prevents repeated update or account actions", async () => {
    api.checkAppUpdate.mockResolvedValue("1.5.1")
    let progressListener: ((event: UpdateProgress) => void) | undefined
    let complete: ((value: "restarting") => void) | undefined
    api.subscribeAppUpdate.mockImplementation(async listener => { progressListener = listener; return () => undefined })
    api.updateApp.mockImplementation(() => new Promise(resolve => { complete = resolve }))
    const user = userEvent.setup()
    render(<App />)
    const update = await screen.findByRole("button", { name: "Update Multi Codex" })
    await user.click(update)
    fireEvent.click(update)
    expect(api.updateApp).toHaveBeenCalledTimes(1)
    expect(screen.getByRole("button", { name: "Add account" })).toBeDisabled()
    act(() => progressListener?.({ phase: "downloading", downloaded: 25, total: 100, version: "1.5.0" }))
    expect(screen.getByRole("button", { name: "Downloading 25%" })).toBeDisabled()
    expect(screen.getByRole("progressbar", { name: "Update progress" })).toHaveAttribute("aria-valuenow", "25")
    act(() => progressListener?.({ phase: "installing", downloaded: 0, total: null, version: "1.5.0" }))
    expect(screen.getByText("Verifying and installing")).toBeVisible()
    await act(async () => complete?.("restarting"))
    expect(screen.getByText("Restarting Multi Codex")).toBeVisible()
  })

  it("disables cache cleanup while a profile is running", async () => {
    api.getStorageUsage.mockResolvedValue({
      bytes: 1_000,
      reclaimableBytes: 500,
      otherBytes: 0,
      profiles: [{ id: profile.id, name: profile.name, bytes: 1_000, reclaimableBytes: 500, running: true }],
    })
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Settings" }))
    await user.click(screen.getByRole("button", { name: /Storage.*See what/ }))
    expect(await screen.findByRole("button", { name: "In use" })).toBeDisabled()
  })

  it("displays the monthly window returned for a free account", async () => {
    api.listProfiles.mockResolvedValue([{ ...profile, accountTier: "Free" }])
    api.checkProfileLimits.mockResolvedValue({
      fiveHour: null,
      weekly: null,
      monthly: { remainingPercent: 37, resetsAt: 1792841898 },
      resetCreditsAvailable: 0,
      checkedAt: "2026-09-27T17:00:00Z",
    })
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: /^(Check limits|Refresh)$/ }))
    const row = await screen.findByLabelText(`Live limits for ${profile.name}`)
    expect(row).toHaveTextContent("Monthly")
    expect(row).toHaveTextContent("37% left")
    expect(row).not.toHaveTextContent("Unavailable")
  })

  it("refreshes all ChatGPT accounts while keeping unavailable limits valid", async () => {
    const second = { ...profile, id: "second", name: "Second", accountTier: "Plus" }
    api.listProfiles.mockResolvedValue([{ ...profile, accountTier: "Free" }, second])
    api.checkProfileLimits.mockImplementation(async id => id === profile.id
      ? { fiveHour: null, weekly: null, monthly: null, resetCreditsAvailable: 0, checkedAt: "2026-09-05T04:30:00Z" }
      : { fiveHour: { remainingPercent: 50, resetsAt: null }, weekly: null, monthly: null, resetCreditsAvailable: null, checkedAt: "2026-09-05T04:30:00Z" })
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "Refresh all" }))
    await waitFor(() => expect(api.checkProfileLimits).toHaveBeenCalledWith(profile.id))
    expect(api.checkProfileLimits).toHaveBeenCalledWith(second.id)
    expect(screen.getByTestId(`profile-${profile.id}`)).toHaveTextContent("Free account limits not reported")
    expect(screen.getByTestId(`profile-${profile.id}`)).toHaveTextContent("Free")
    expect(screen.getByTestId(`profile-${second.id}`)).toHaveTextContent("Plus")
  })

  it("does not render a plan badge when the plan is unavailable", async () => {
    render(<App />)
    const row = await screen.findByTestId(`profile-${profile.id}`)
    expect(row.querySelector(".account-tier")).toBeNull()
  })

  it("shows unavailable when the service omits optional limit values", async () => {
    api.checkProfileLimits.mockResolvedValue({
      fiveHour: null,
      weekly: null,
      monthly: null,
      resetCreditsAvailable: null,
      checkedAt: "2026-09-05T04:30:00Z",
    })
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: /^(Check limits|Refresh)$/ }))
    const row = await screen.findByLabelText(`Live limits for ${profile.name}`)
    expect(row.textContent?.match(/Unavailable/g)).toHaveLength(3)
  })

  it("keeps limit errors scoped to the selected profile", async () => {
    api.checkProfileLimits.mockRejectedValue(new Error("Codex limits check timed out"))
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: /^(Check limits|Refresh)$/ }))
    expect(await screen.findByText("Codex limits check timed out")).toBeInTheDocument()
  })

  it("prevents duplicate checks while allowing a later refresh", async () => {
    let resolveCheck: ((value: unknown) => void) | undefined
    api.checkProfileLimits.mockReturnValueOnce(new Promise((resolve) => { resolveCheck = resolve }))
    const user = userEvent.setup()
    render(<App />)
    const button = await screen.findByRole("button", { name: "Checking" })
    await user.click(button)
    expect(screen.getByRole("button", { name: "Checking" })).toBeDisabled()
    expect(api.checkProfileLimits).toHaveBeenCalledTimes(1)
    resolveCheck?.({
      fiveHour: null,
      weekly: null,
      monthly: null,
      resetCreditsAvailable: 0,
      checkedAt: "2026-09-05T04:30:00Z",
    })
    await user.click(await screen.findByRole("button", { name: /^(Check limits|Refresh)$/ }))
    expect(api.checkProfileLimits).toHaveBeenCalledTimes(2)
  })

  it("marks live limits unavailable for API-key profiles", async () => {
    api.listProfiles.mockResolvedValue([{ ...profile, authMode: "API key" }])
    render(<App />)
    expect(await screen.findByRole("button", { name: "Unavailable" })).toBeDisabled()
    expect(api.checkProfileLimits).not.toHaveBeenCalled()
  })

  it("requires explicit confirmation before deletion", async () => {
    const user = userEvent.setup()
    render(<App />)
    await screen.findByRole("heading", { name: "Personal" })
    await user.click(screen.getByRole("button", { name: "Delete Personal" }))
    expect(screen.getByRole("alertdialog")).toHaveTextContent("Delete Personal?")
    expect(api.deleteProfile).not.toHaveBeenCalled()
    const cancel = screen.getByRole("button", { name: "Cancel" })
    await waitFor(() => expect(cancel).toHaveFocus())
    await user.tab({ shift: true })
    expect(screen.getByRole("button", { name: "Delete account" })).toHaveFocus()
    await user.tab()
    expect(cancel).toHaveFocus()
    await user.click(screen.getByRole("button", { name: "Delete account" }))
    await waitFor(() => expect(api.deleteProfile).toHaveBeenCalledWith(profile.id))
  })

  it("toggles and persists the Portfolio-style light and dark themes", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(screen.getByRole("button", { name: "Theme: light. Use dark theme" }))
    expect(document.documentElement).toHaveClass("dark")
    expect(localStorage.getItem("multi-codex-theme")).toBe("dark")
    await user.keyboard("d")
    expect(document.documentElement).not.toHaveClass("dark")
    expect(localStorage.getItem("multi-codex-theme")).toBe("light")
  })

  it("does not use the D theme shortcut while editing a field", async () => {
    const user = userEvent.setup()
    render(<App />)
    await user.click(await screen.findByRole("button", { name: "Add account" }))
    const input = screen.getByLabelText("Profile name")
    await user.click(input)
    await user.keyboard("d")
    expect(input).toHaveValue("d")
    expect(document.documentElement).not.toHaveClass("dark")
  })

  it("renders a recoverable loading error", async () => {
    api.listProfiles.mockRejectedValueOnce(new Error("keyring unavailable"))
    const user = userEvent.setup()
    render(<App />)
    expect(await screen.findByRole("heading", { name: "Could not load accounts" })).toBeInTheDocument()
    expect(screen.getByRole("alert").textContent).toContain("keyring unavailable")
    await user.click(screen.getByRole("button", { name: "Try again" }))
    expect(await screen.findByRole("heading", { name: "Personal" })).toBeInTheDocument()
  })

  it("offers desktop integration on the first portable AppImage launch", async () => {
    api.getDesktopIntegrationStatus.mockResolvedValue({
      available: true,
      installed: false,
      desktopShortcut: false,
      version: "0.2.0",
      source: "appimage",
    })
    const user = userEvent.setup()
    render(<App />)
    const dialog = await screen.findByRole("dialog", { name: "Add Multi Codex to your apps?" })
    expect(within(dialog).getByRole("checkbox", { name: /Create Desktop shortcut/ })).toBeChecked()
    await user.click(within(dialog).getByRole("button", { name: "Not now" }))
    expect(localStorage.getItem("multi-codex-desktop-dismissed")).toBe("0.2.0")
    expect(screen.getByRole("button", { name: "Install desktop integration" })).toBeEnabled()
  })

  it("installs desktop integration with the selected shortcut preference", async () => {
    api.getDesktopIntegrationStatus.mockResolvedValue({
      available: true,
      installed: false,
      desktopShortcut: false,
      version: "0.2.0",
      source: "appimage",
    })
    api.installDesktopIntegration.mockResolvedValue({
      available: true,
      installed: true,
      desktopShortcut: false,
      version: "0.2.0",
      source: "appimage",
    })
    const user = userEvent.setup()
    render(<App />)
    const dialog = await screen.findByRole("dialog", { name: "Add Multi Codex to your apps?" })
    await user.click(within(dialog).getByRole("checkbox", { name: /Create Desktop shortcut/ }))
    await user.click(within(dialog).getByRole("button", { name: "Install" }))
    await waitFor(() => expect(api.installDesktopIntegration).toHaveBeenCalledWith(false))
    expect(screen.queryByRole("dialog", { name: "Add Multi Codex to your apps?" })).not.toBeInTheDocument()
  })

  it("keeps the integration dialog open when installation fails", async () => {
    api.getDesktopIntegrationStatus.mockResolvedValue({
      available: true,
      installed: false,
      desktopShortcut: false,
      version: "0.2.0",
      source: "appimage",
    })
    api.installDesktopIntegration.mockRejectedValue(new Error("desktop directory is read-only"))
    const user = userEvent.setup()
    render(<App />)
    const dialog = await screen.findByRole("dialog", { name: "Add Multi Codex to your apps?" })
    await user.click(within(dialog).getByRole("button", { name: "Install" }))
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("desktop directory is read-only")
  })

  it("reopens desktop integration after dismissing it", async () => {
    api.getDesktopIntegrationStatus.mockResolvedValue({
      available: true,
      installed: false,
      desktopShortcut: false,
      version: "0.2.0",
      source: "appimage",
    })
    const user = userEvent.setup()
    render(<App />)
    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Not now" }))
    await user.click(screen.getByRole("button", { name: "Install desktop integration" }))
    expect(screen.getByRole("dialog", { name: "Add Multi Codex to your apps?" })).toBeInTheDocument()
  })
})

it("welcomes a new user without settings and saves setup before continuing", async () => {
  const user = userEvent.setup()
  api.listProfiles.mockResolvedValue([])
  render(<App />)
  expect(await screen.findByRole("heading", { name: "Welcome to Multi Codex." })).toBeInTheDocument()
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument()
  expect(screen.queryByText("Open accounts with")).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Get started" }))
  expect(await screen.findByRole("heading", { name: "No accounts yet" })).toBeInTheDocument()
  expect(api.saveExecutableSettings).toHaveBeenCalledWith(expect.objectContaining({ onboardingCompleted: true, detectedApps: expect.objectContaining({ platform: "linux", vscodeInstalled: true }) }))
  cleanup()
  api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, onboardingCompleted: true })
  render(<App />)
  expect(await screen.findByRole("heading", { name: "No accounts yet" })).toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "Get started" })).not.toBeInTheDocument()
})

it("keeps the welcome screen recoverable when saving setup fails", async () => {
  const user = userEvent.setup()
  api.listProfiles.mockResolvedValue([])
  api.saveExecutableSettings.mockRejectedValueOnce(new Error("Settings disk unavailable"))
  render(<App />)
  await user.click(await screen.findByRole("button", { name: "Get started" }))
  expect(await screen.findByRole("alert")).toHaveTextContent("Settings disk unavailable")
  expect(screen.getByRole("heading", { name: "Welcome to Multi Codex." })).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Get started" }))
  expect(await screen.findByRole("heading", { name: "No accounts yet" })).toBeInTheDocument()
})

it("uses the existing picker for a preferred folder without launching or saving until confirmed", async () => {
  const user = userEvent.setup()
  api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, preferredWorkspace: "/home/test/Projects" })
  api.listWorkspaceDirectories.mockImplementation(async (path: string) => ({ path, parentPath: "/home/test", directories: path.endsWith("Projects") ? [{ name: "Client work", path: `${path}/Client work` }] : [] }))
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  await waitFor(() => expect(screen.getByRole("button", { name: "Browse" })).toBeEnabled())
  await user.click(screen.getByRole("button", { name: "Browse" }))
  await user.click(await screen.findByRole("button", { name: /Client work/ }))
  await user.click(screen.getByRole("button", { name: "Choose this folder" }))
  expect(screen.getByLabelText("Preferred folder")).toHaveValue("/home/test/Projects/Client work")
  expect(api.saveExecutableSettings).not.toHaveBeenCalled()
  expect(api.launchProfile).not.toHaveBeenCalled()
  await user.click(screen.getByRole("button", { name: "Browse" }))
  await screen.findByRole("button", { name: "Choose this folder" })
  await user.keyboard("{Escape}")
  expect(screen.getByRole("dialog", { name: "Settings" })).toBeInTheDocument()
  expect(screen.getByLabelText("Preferred folder")).toHaveValue("/home/test/Projects/Client work")
  await user.click(screen.getByRole("button", { name: "Save settings" }))
  await waitFor(() => expect(api.saveExecutableSettings).toHaveBeenCalledWith(expect.objectContaining({ preferredWorkspace: "/home/test/Projects/Client work" })))
})

it.each([[true, false], [false, true], [false, false]])("hides the whole app-choice section for installation state %s / %s", async (vscodeInstalled, standaloneInstalled) => {
  const user = userEvent.setup()
  api.getLaunchTargets.mockResolvedValue({ platform: "linux", vscodeInstalled, codexCliAvailable: false, standaloneInstalled, standaloneVerified: false })
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  await waitFor(() => expect(screen.getByRole("button", { name: "Save settings" })).toBeEnabled())
  expect(screen.getByText("Open accounts with")).toBeInTheDocument()
  expect(screen.getByRole("radio", { name: "CLI only" })).toBeDisabled()
})

it("allows an installed Codex build without per-version approval", async () => {
  const user = userEvent.setup()
  api.getLaunchTargets.mockResolvedValue({ platform: "linux", vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: false })
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  expect(await screen.findByText("Open accounts with")).toBeInTheDocument()
  expect(screen.getByRole("radio", { name: "VS Code" })).toBeChecked()
  expect(screen.getByRole("radio", { name: "Codex" })).toBeEnabled()
  expect(screen.getByRole("radio", { name: "All available" })).toBeEnabled()
  expect(screen.queryByText(/has not passed account-isolation verification/)).not.toBeInTheDocument()
})

it("hides the Linux toggle during detection and on Mac after detection", async () => {
  const user = userEvent.setup()
  let detect: ((value: unknown) => void) | undefined
  api.getLaunchTargets.mockImplementation(() => new Promise(resolve => { detect = resolve }))
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  expect(screen.queryByLabelText("Show desktop picker before launching")).not.toBeInTheDocument()
  detect?.({ platform: "macos", vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: false, standaloneVerified: false })
  await waitFor(() => expect(screen.getByRole("button", { name: "Save settings" })).toBeEnabled())
  expect(screen.queryByLabelText("Show desktop picker before launching")).not.toBeInTheDocument()
})

it("rechecks installed apps before launch and prevents a stale installation from launching", async () => {
  const user = userEvent.setup()
  render(<App />)
  await screen.findByRole("heading", { name: "Personal" })
  await waitFor(() => expect(api.getLaunchTargets).toHaveBeenCalled())
  api.getLaunchTargets.mockResolvedValue({ platform: "linux", vscodeInstalled: false, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: false })
  await user.click(screen.getByRole("button", { name: "VS Code" }))
  await waitFor(() => expect(api.getLaunchTargets.mock.calls.length).toBeGreaterThan(1))
  expect(api.launchProfile).not.toHaveBeenCalled()
  expect(screen.queryByRole("dialog", { name: "Choose a folder" })).not.toBeInTheDocument()
  expect(await screen.findByRole("button", { name: "CLI" })).toBeEnabled()
})

it("does not overwrite saved settings when detection fails", async () => {
  const user = userEvent.setup()
  api.getLaunchTargets.mockRejectedValue(new Error("Detection unavailable"))
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  expect(await screen.findByRole("alert")).toHaveTextContent("Detection unavailable")
  expect(screen.getByRole("button", { name: "Save settings" })).toBeDisabled()
  expect(api.saveExecutableSettings).not.toHaveBeenCalled()
})

it('routes both launch buttons to their own native commands', async () => {
  const user = userEvent.setup()
  api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, launchMode: 'both', hideDesktopPicker: true })
  api.getLaunchTargets.mockResolvedValue({ platform: 'linux', vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: true })
  render(<App />)
  await user.click(await screen.findByRole('button', { name: 'Codex' }))
  expect(screen.queryByRole('button', { name: 'Choose this folder' })).not.toBeInTheDocument()
  await waitFor(() => expect(api.launchStandaloneProfile).toHaveBeenCalledWith(profile.id, '/home/rdp/Desktop/code', null, null))
  expect(api.launchProfile).not.toHaveBeenCalled()
  await user.click(await screen.findByRole('button', { name: 'VS Code' }))
  await user.click(await screen.findByRole('button', { name: 'Choose this folder' }))
  await waitFor(() => expect(api.launchProfile).toHaveBeenCalledWith(profile.id, '/home/rdp/Desktop/code', null, null))
})

it('saves Both and updates the account buttons without restarting', async () => {
  const user = userEvent.setup()
  let settings = { codePath: null, codexPath: null, globalCodexHome: null, launchMode: 'vscode', hideDesktopPicker: true }
  api.getExecutableSettings.mockImplementation(async () => settings)
  api.saveExecutableSettings.mockImplementation(async value => { settings = value; return value })
  api.getLaunchTargets.mockResolvedValue({ platform: 'linux', vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: true })
  render(<App />)
  await user.click(screen.getByRole('button', { name: 'Settings' }))
  await user.click(screen.getByRole('button', { name: /Launch settings/ }))
  await user.click(await screen.findByRole('radio', { name: 'All available' }))
  await user.click(screen.getByRole('button', { name: 'Save settings' }))
  expect(await screen.findByRole('button', { name: 'Codex' })).toBeEnabled()
  expect(screen.getByRole('button', { name: 'VS Code' })).toBeEnabled()
  expect(settings.launchMode).toBe('both')
})

it('uses the only installed app on Mac and hides choices and desktops', async () => {
  const user = userEvent.setup()
  api.getLaunchTargets.mockResolvedValue({ platform: 'macos', vscodeInstalled: false, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: true })
  api.getLaunchEnvironment.mockResolvedValue({ defaultWorkspace: '/Users/Test/Project', capabilities: { backend: 'macos', enumerateDesktops: false, enumerateWindows: false, moveWindows: false, reason: null } })
  render(<App />)
  await screen.findByRole('heading', { name: 'Personal' })
  await user.click(screen.getByRole('button', { name: 'Settings' }))
  await user.click(screen.getByRole('button', { name: /Launch settings/ }))
  await waitFor(() => expect(screen.getByRole('button', { name: 'Save settings' })).toBeEnabled())
  expect(screen.getByRole('radio', { name: 'CLI only' })).toBeEnabled()
  expect(screen.queryByLabelText('Show desktop picker before launching')).not.toBeInTheDocument()
  await user.click(screen.getByRole('button', { name: 'Cancel' }))
  await user.click(screen.getByRole('button', { name: 'Codex' }))
  expect(screen.queryByRole('button', { name: 'Choose this folder' })).not.toBeInTheDocument()
  await waitFor(() => expect(api.launchStandaloneProfile).toHaveBeenCalledWith(profile.id, '/Users/Test/Project', null, null))
  expect(api.getDesktopInventory).not.toHaveBeenCalled()
  expect(api.launchProfile).not.toHaveBeenCalled()
})

it('does not switch apps when the clicked standalone installation disappears', async () => {
  const user = userEvent.setup()
  api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, launchMode: 'both' })
  api.getLaunchTargets.mockResolvedValue({ platform: 'linux', vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: true })
  render(<App />)
  await screen.findByRole('button', { name: 'Codex' })
  api.getLaunchTargets.mockResolvedValue({ platform: 'linux', vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: false, standaloneVerified: false })
  await user.click(screen.getByRole('button', { name: 'Codex' }))
  await screen.findAllByText(/Codex desktop app is unavailable/)
  expect(api.launchStandaloneProfile).not.toHaveBeenCalled()
  expect(api.launchProfile).not.toHaveBeenCalled()
})

 it("launches the CLI in the chosen folder on the selected desktop", async () => {
  const user = userEvent.setup()
  render(<App />)
  await user.click(await screen.findByRole("button", { name: "CLI" }))
  await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
  await user.click(await screen.findByRole("button", { name: "Open on Desktop 7" }))
  await waitFor(() => expect(api.launchCliProfile).toHaveBeenCalledWith(profile.id, "/home/rdp/Desktop/code", "hyprland:7", null))
  expect(api.launchProfile).not.toHaveBeenCalled()
  expect(api.launchStandaloneProfile).not.toHaveBeenCalled()
  expect(api.getDesktopInventory).toHaveBeenCalled()
 })
 it("shows CLI launch errors and allows another attempt", async () => {
  const user = userEvent.setup()
  api.launchCliProfile.mockRejectedValueOnce(new Error("No terminal installed"))
  render(<App />)
  await user.click(await screen.findByRole("button", { name: "CLI" }))
  await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
  await user.click(await screen.findByRole("button", { name: /Current desktop/ }))
  expect(await screen.findByText("No terminal installed")).toBeInTheDocument()
 })

it("keeps nine palettes across modes and reloads through quick settings", async () => {
  const user = userEvent.setup()
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  const quick = screen.getByRole("dialog", { name: "Quick settings" })
  expect(quick.querySelectorAll(".theme-option")).toHaveLength(9)
  for (const palette of ["Midnight", "Coffee", "Graphite"]) {
    await user.click(within(quick).getByRole("button", { name: palette }))
    expect(document.documentElement.dataset.palette).toBe(palette.toLowerCase())
  }
  await user.keyboard("{Escape}")
  expect(screen.queryByRole("dialog", { name: "Quick settings" })).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Theme: light. Use dark theme" }))
  expect(document.documentElement).toHaveClass("dark")
  expect(document.documentElement.dataset.palette).toBe("graphite")
  cleanup()
  expect(api.saveExecutableSettings).not.toHaveBeenCalled()
  api.getExecutableSettings.mockResolvedValue({ colorTheme: "orange" })
  render(<App />)
  await waitFor(() => expect(document.documentElement.dataset.palette).toBe("graphite"))
})

const savedUsage = {
  fiveHour: { remainingPercent: 42, resetsAt: 1893456000 }, weekly: null, monthly: null,
  resetCreditsAvailable: 1, resetCredits: null, checkedAt: "2026-10-05T09:30:00Z",
}

it("shows saved usage while startup refresh runs, then persists fresh results", async () => {
  localStorage.setItem(limitsCacheKey, JSON.stringify({ [profile.id]: savedUsage }))
  let finish: ((value: typeof savedUsage) => void) | undefined
  api.checkProfileLimits.mockImplementation(() => new Promise(resolve => { finish = resolve }))
  render(<App />)
  expect(await screen.findByText("42% left")).toBeInTheDocument()
  expect(await screen.findByText("Updating usage…")).toBeInTheDocument()
  expect(screen.getByRole("button", { name: "Checking" })).toBeDisabled()
  finish?.({ ...savedUsage, fiveHour: { ...savedUsage.fiveHour, remainingPercent: 89 }, checkedAt: "2026-10-06T09:30:00Z" })
  expect(await screen.findByText("89% left")).toBeInTheDocument()
  await waitFor(() => expect(JSON.parse(localStorage.getItem(limitsCacheKey)!)[profile.id].fiveHour.remainingPercent).toBe(89))
  cleanup()
  api.checkProfileLimits.mockImplementation(() => new Promise(() => {}))
  render(<App />)
  expect(await screen.findByText("89% left")).toBeInTheDocument()
})

it("keeps saved usage after startup refresh fails and removes deleted accounts from storage", async () => {
  localStorage.setItem(limitsCacheKey, JSON.stringify({ [profile.id]: savedUsage, deleted: savedUsage }))
  api.checkProfileLimits.mockRejectedValue(new Error("Refresh unavailable"))
  render(<App />)
  expect(await screen.findByText("Refresh unavailable")).toBeInTheDocument()
  expect(screen.getByText("42% left")).toBeInTheDocument()
  expect(screen.getByText("Showing last saved usage")).toBeInTheDocument()
  await waitFor(() => expect(Object.keys(JSON.parse(localStorage.getItem(limitsCacheKey)!))).toEqual([profile.id]))
})

it("refreshes automatically once and ignores malformed saved usage", async () => {
  localStorage.setItem(limitsCacheKey, "{broken")
  render(<App />)
  expect(await screen.findByText("76% left")).toBeInTheDocument()
  expect(api.checkProfileLimits).toHaveBeenCalledTimes(1)
  await waitFor(() => expect(localStorage.getItem(limitsCacheKey)).toContain('"remainingPercent":76'))
})

it("uses Orange by default and follows system mode until explicitly changed", async () => {
  const user = userEvent.setup()
  let systemChanged: ((event: { matches: boolean }) => void) | undefined
  vi.mocked(window.matchMedia).mockImplementation(query => ({
    matches: query === "(prefers-color-scheme: dark)",
    addEventListener: (_type: string, listener: unknown) => { systemChanged = listener as typeof systemChanged },
    removeEventListener: vi.fn(),
  } as unknown as MediaQueryList))
  render(<App />)
  expect(document.documentElement.dataset.palette).toBe("orange")
  expect(screen.getByRole("button", { name: "Theme: dark. Use light theme" })).toBeInTheDocument()
  expect(localStorage.getItem("multi-codex-theme")).toBeNull()
  systemChanged?.({ matches: false })
  await waitFor(() => expect(document.documentElement).not.toHaveClass("dark"))
  await user.click(screen.getByRole("button", { name: "Theme: light. Use dark theme" }))
  systemChanged?.({ matches: false })
  expect(document.documentElement).toHaveClass("dark")
  expect(localStorage.getItem("multi-codex-theme")).toBe("dark")
})

it("orders displayed accounts Pro, Plus, Go, then Free without changing same-plan order", async () => {
  api.listProfiles.mockResolvedValue([
    { ...profile, id: "free-one", name: "Free one", accountTier: "Free" },
    { ...profile, id: "go", name: "Go account", accountTier: "Go" },
    { ...profile, id: "plus", name: "Plus account", accountTier: "Plus" },
    { ...profile, id: "free-two", name: "Free two", accountTier: "Free" },
    { ...profile, id: "pro", name: "Pro account", accountTier: "Pro" },
  ])
  render(<App />)
  await screen.findByRole("heading", { name: "Pro account" })
  expect([...document.querySelectorAll(".profile-heading h2")].map(heading => heading.textContent)).toEqual([
    "Pro account", "Plus account", "Go account", "Free one", "Free two",
  ])
})


it("saves a selected CLI terminal without changing the account or executable settings", async () => {
  const user = userEvent.setup()
  api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: "/home/test/.local/bin/codex", globalCodexHome: null, cliTerminal: "konsole", launchMode: "cli" })
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  const terminal = await screen.findByRole("combobox", { name: "CLI terminal" })
  await waitFor(() => expect(terminal).toHaveTextContent("Konsole"))
  await user.click(terminal)
  const list = screen.getByRole("listbox", { name: "CLI terminal" })
  expect(within(list).getAllByRole("option")).toHaveLength(3)
  expect(within(list).queryByRole("option", { name: /Ghostty/ })).not.toBeInTheDocument()
  await user.click(within(list).getByRole("option", { name: /Kitty/ }))
  await user.click(screen.getByRole("button", { name: "Save settings" }))
  expect(api.saveExecutableSettings).toHaveBeenCalledWith(expect.objectContaining({ cliTerminal: "kitty", codexPath: "/home/test/.local/bin/codex", launchMode: "cli" }))
})

it("preserves a saved terminal preference when it is no longer installed", async () => {
  const user = userEvent.setup()
  api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, cliTerminal: "ghostty" })
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  const terminal = await screen.findByRole("combobox", { name: "CLI terminal" })
  await waitFor(() => expect(terminal).toHaveTextContent("Ghostty"))
  expect(terminal).toHaveTextContent("Unavailable")
  await user.click(terminal)
  expect(screen.queryByRole("option", { name: /Ghostty/ })).not.toBeInTheDocument()
  await user.keyboard("{Escape}")
  await user.click(screen.getByRole("button", { name: "Save settings" }))
  expect(api.saveExecutableSettings).toHaveBeenCalledWith(expect.objectContaining({ cliTerminal: "ghostty" }))
})

it("supports terminal keyboard selection and Escape without dismissing settings", async () => {
  const user = userEvent.setup()
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  const terminal = await screen.findByRole("combobox", { name: "CLI terminal" })
  await waitFor(() => expect(terminal).toBeEnabled())
  terminal.focus()
  await user.keyboard("{ArrowDown}{End}{Enter}")
  expect(terminal).toHaveTextContent("Kitty")
  expect(screen.queryByRole("listbox")).not.toBeInTheDocument()
  await user.keyboard("{Enter}ko{Enter}")
  expect(terminal).toHaveTextContent("Konsole")
  await user.keyboard("{Enter}{ArrowUp}{Escape}")
  expect(terminal).toHaveTextContent("Konsole")
  expect(terminal).toHaveFocus()
  expect(screen.getByRole("dialog", { name: "Settings" })).toBeInTheDocument()
  await user.keyboard("{Enter}")
  await user.click(screen.getByLabelText("Preferred folder"))
  expect(screen.queryByRole("listbox")).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Save settings" }))
  expect(api.saveExecutableSettings).toHaveBeenCalledWith(expect.objectContaining({ cliTerminal: "konsole" }))
})

it("explains missing terminals without silently replacing an unavailable saved preference", async () => {
  const user = userEvent.setup()
  api.getTerminalOptions.mockResolvedValue([{ id: "automatic", label: "Automatic", available: false }, { id: "kitty", label: "Kitty", available: false }])
  api.getExecutableSettings.mockResolvedValue({ codePath: null, codexPath: null, globalCodexHome: null, cliTerminal: "terminal" })
  render(<App />)
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  const terminal = await screen.findByRole("combobox", { name: "CLI terminal" })
  await waitFor(() => expect(terminal).toBeEnabled())
  expect(terminal).toHaveTextContent("Unavailable")
  expect(api.saveExecutableSettings).not.toHaveBeenCalled()
  await user.click(terminal)
  expect(within(screen.getByRole("listbox")).getAllByRole("option")).toHaveLength(1)
  await user.click(screen.getByRole("option", { name: /Automatic/ }))
  expect(screen.getByText("No supported terminal found. Install one, then reopen settings.")).toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Save settings" }))
  expect(api.saveExecutableSettings).toHaveBeenCalledWith(expect.objectContaining({ cliTerminal: "automatic" }))
})

it("groups expiring resets at the top, opens account details, and keeps the dismissal limit after remount", async () => {
  const user = userEvent.setup()
  const now = Date.now()
  api.listProfiles.mockResolvedValue([profile, { ...profile, id: "second", name: "Work" }])
  api.checkProfileLimits.mockResolvedValue({ fiveHour: null, weekly: null, monthly: null, resetCreditsAvailable: 2, resetCredits: [
    { id: "soon", status: "available", expiresAt: (now + 60 * 60_000) / 1000, grantedAt: 0, resetType: "codexRateLimits" },
    { id: "tomorrow", status: "available", expiresAt: (now + 36 * 60 * 60_000) / 1000, grantedAt: 0, resetType: "codexRateLimits" },
  ], checkedAt: new Date(now).toISOString() })
  const first = render(<App />)
  const reminder = await screen.findByRole("complementary", { name: "Expiring usage resets" })
  expect(within(reminder).getByText("4 resets across 2 accounts expire within 48 hours.")).toBeInTheDocument()
  await user.click(within(reminder).getByRole("button", { name: "View resets" }))
  await user.click(within(reminder).getByRole("button", { name: /Work/ }))
  expect(await screen.findByRole("dialog", { name: "Reset credits" })).toBeInTheDocument()
  expect(screen.queryByRole("complementary", { name: "Expiring usage resets" })).not.toBeInTheDocument()
  first.unmount()
  render(<App />)
  await screen.findByRole("heading", { name: "Work" })
  await new Promise(resolve => setTimeout(resolve, 300))
  expect(screen.queryByRole("complementary", { name: "Expiring usage resets" })).not.toBeInTheDocument()
})


it.each(["vscode", "standalone", "cli"] as const)("Mac account menu reuses folder preferences and launch guards for %s", async target => {
  vi.stubGlobal("__TAURI_INTERNALS__", {})
  const user = userEvent.setup()
  api.getLaunchTargets.mockResolvedValue({ platform: "macos", vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: true })
  api.getLaunchEnvironment.mockResolvedValue({ defaultWorkspace: "/Users/test/Projects", capabilities: { backend: "macos", enumerateDesktops: false, enumerateWindows: false, moveWindows: false, reason: null } })
  api.getExecutableSettings.mockResolvedValue({ preferredWorkspace: "/Users/test/Client project", launchMode: "vscode" })
  const view = render(<App />)
  await waitFor(() => expect(menuEvents.has("account-menu-launch")).toBe(true))
  await act(async () => { await menuEvents.get("account-menu-launch")!({ payload: { id: profile.id, target } }) })
  if (target === "standalone") {
    expect(screen.queryByRole("button", { name: "Choose this folder" })).not.toBeInTheDocument()
  } else {
    expect(api.launchProfile).not.toHaveBeenCalled()
    expect(api.launchStandaloneProfile).not.toHaveBeenCalled()
    expect(api.launchCliProfile).not.toHaveBeenCalled()
    await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
  }
  const launcher = target === "vscode" ? api.launchProfile : target === "standalone" ? api.launchStandaloneProfile : api.launchCliProfile
  await waitFor(() => expect(launcher).toHaveBeenCalledWith(profile.id, target === "standalone" ? "/Users/test/Projects" : "/Users/test/Client project", null, null))
  expect(api.getDesktopInventory).not.toHaveBeenCalled()
  view.unmount()
  expect(menuEvents.size).toBe(0)
})

it("Mac menu refresh checks every saved account without opening a launch dialog", async () => {
  vi.stubGlobal("__TAURI_INTERNALS__", {})
  const peer = { ...profile, id: "00000000-0000-4000-8000-000000000001", name: "Work" }
  api.listProfiles.mockResolvedValue([profile,peer])
  render(<App />)
  await waitFor(() => expect(api.checkProfileLimits).toHaveBeenCalledTimes(2))
  await waitFor(() => expect(screen.getByRole("button", { name: "Refresh all" })).not.toBeDisabled())
  api.checkProfileLimits.mockClear()
  await act(async () => { menuEvents.get("account-menu-refresh")!({ payload: null }) })
  await waitFor(() => expect(api.checkProfileLimits).toHaveBeenCalledTimes(2))
  expect(api.checkProfileLimits).toHaveBeenCalledWith(profile.id)
  expect(api.checkProfileLimits).toHaveBeenCalledWith(peer.id)
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument()
})


it("keeps Orbit controls inside Orbit and preserves its other preferences", async () => {
  const user = userEvent.setup()
  render(<App />)
  await screen.findByText("Personal")
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  await screen.findByRole("dialog", { name: "Settings" })
  expect(screen.queryByRole("checkbox", { name: /Enable Orbit/ })).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Cancel" }))
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Orbit.*Companions/ }))
  const toggle = await screen.findByRole("checkbox", { name: /Enable Orbit/ })
  await waitFor(() => expect(toggle).not.toBeDisabled())
  await user.click(toggle)
  await user.click(screen.getByRole("button", { name: "Save settings" }))
  await waitFor(() => expect(orbitApi.call).toHaveBeenCalledWith("hud_save_settings", { settings: { ...defaultHudSettings, enabled: false } }))
})

it("shows grouped notes after upgrade, saves dismissal and reopens them from the version", async () => {
  api.getAppRelease.mockResolvedValue({ version: "1.7.0", showNotes: true })
  const user = userEvent.setup()
  render(<App />)
  const notes = await screen.findByRole("dialog", { name: "What’s new" })
  expect(within(notes).getByRole("region", { name: "Release 1.7.0" })).toBeVisible()
  await user.click(within(notes).getByRole("button", { name: "Got it" }))
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "What’s new" })).not.toBeInTheDocument())
  expect(api.acknowledgeAppRelease).toHaveBeenCalledTimes(1)
  await user.click(screen.getByRole("button", { name: /Version 1.7.0/ }))
  expect(await screen.findByRole("dialog", { name: "What’s new" })).toBeVisible()
})

it("keeps release notes available when saving their receipt fails", async () => {
  api.getAppRelease.mockResolvedValue({ version: "1.7.0", showNotes: true })
  api.acknowledgeAppRelease.mockRejectedValueOnce(new Error("disk unavailable"))
  const user = userEvent.setup()
  render(<App />)
  await user.click(await screen.findByRole("button", { name: "Got it" }))
  expect(await screen.findByRole("alert")).toHaveTextContent("Could not save your preference")
  await user.click(screen.getByRole("button", { name: "Got it" }))
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "What’s new" })).not.toBeInTheDocument())
})

it("persists the selected release channel and refreshes availability after saving", async () => {
  const user = userEvent.setup()
  render(<App />)
  await screen.findByText("Personal")
  await user.click(screen.getByRole("button", { name: "Settings" }))
  await user.click(screen.getByRole("button", { name: /Launch settings/ }))
  const channel = await screen.findByRole("combobox", { name: "Release channel" })
  await waitFor(() => expect(channel).toBeEnabled())
  expect(channel).toHaveValue("stable")
  const checks = api.checkAppUpdate.mock.calls.length
  await user.selectOptions(channel, "all")
  await user.click(screen.getByRole("button", { name: "Save settings" }))
  await waitFor(() => expect(orbitApi.call).toHaveBeenCalledWith("set_update_channel", { channel: "all" }))
  await waitFor(() => expect(api.checkAppUpdate.mock.calls.length).toBeGreaterThan(checks))
})

it("shows every skipped release and preserves the range when reopened", async () => {
  api.getAppRelease.mockResolvedValue({ version: "1.7.1", previousVersion: "1.6.1", showNotes: true })
  const user = userEvent.setup()
  render(<App />)
  const notes = await screen.findByRole("dialog", { name: "What’s new" })
  expect(within(notes).getByRole("region", { name: "Release 1.7.1" })).toBeVisible()
  expect(within(notes).getByRole("region", { name: "Release 1.7.0" })).toBeVisible()
  expect(within(notes).queryByRole("region", { name: "Release 1.6.1" })).not.toBeInTheDocument()
  await user.click(within(notes).getByRole("button", { name: "Got it" }))
  await user.click(screen.getByRole("button", { name: /Version 1.7.1/ }))
  const reopened = await screen.findByRole("dialog", { name: "What’s new" })
  expect(within(reopened).getByRole("region", { name: "Release 1.7.0" })).toBeVisible()
})

it("Desktop skips project selection while preserving the enabled Linux desktop chooser", async () => {
  const user = userEvent.setup()
  api.getExecutableSettings.mockResolvedValue({ launchMode: "both", hideDesktopPicker: false })
  api.getLaunchTargets.mockResolvedValue({ platform: "linux", vscodeInstalled: true, codexCliAvailable: true, standaloneInstalled: true, standaloneVerified: true })
  render(<App />)
  await user.click(await screen.findByRole("button", { name: "Codex" }))
  expect(screen.queryByRole("button", { name: "Choose this folder" })).not.toBeInTheDocument()
  expect(api.launchStandaloneProfile).not.toHaveBeenCalled()
  await user.click(await screen.findByRole("button", { name: /Current desktop/ }))
  await waitFor(() => expect(api.launchStandaloneProfile).toHaveBeenCalledWith(profile.id, "/home/rdp/Desktop/code", null, null))
})


it('shows T3 desktop for detected installations and routes through its own launch command', async () => {
  api.getLaunchTargets.mockResolvedValue({ platform: 'linux', vscodeInstalled: false, codexCliAvailable: true, standaloneInstalled: false, standaloneVerified: false, t3Installed: true })
  render(<App />)
  const buttons = await screen.findAllByRole('button', { name: 'T3' })
  expect(buttons.length).toBeGreaterThan(0)
  api.launchT3Profile.mockResolvedValue({ completed: true, error: null, retryToken: null })
  fireEvent.click(buttons[0])
  fireEvent.click(await screen.findByRole('button', { name: 'Open on Desktop 7' }))
  await waitFor(() => expect(api.launchT3Profile).toHaveBeenCalledWith(profile.id, expect.any(String), 'hyprland:7', null))
  expect(api.launchStandaloneProfile).not.toHaveBeenCalled()
})

 it.each(["t3", "cli"] as const)("retries %s desktop placement without losing the launch token", async target => {
  const user = userEvent.setup()
  api.getLaunchTargets.mockResolvedValue({ platform: "linux", vscodeInstalled: false, codexCliAvailable: true, standaloneInstalled: false, standaloneVerified: false, t3Installed: true })
  const launch = target === "t3" ? api.launchT3Profile : api.launchCliProfile
  launch.mockReset().mockResolvedValueOnce({ completed: false, error: "Move failed", retryToken: "placed-app" }).mockResolvedValue({ completed: true, error: null, retryToken: null })
  render(<App />)
  await user.click((await screen.findAllByRole("button", { name: target === "t3" ? "T3" : "CLI" }))[0])
  if (target === "cli") await user.click(await screen.findByRole("button", { name: "Choose this folder" }))
  await user.click(await screen.findByRole("button", { name: "Open on Desktop 7" }))
  await waitFor(() => expect(launch).toHaveBeenCalledTimes(1))
  expect(await screen.findByRole("alert")).toHaveTextContent("Move failed")
  await user.click(screen.getByRole("button", { name: "Open on Desktop 12" }))
  await waitFor(() => expect(launch).toHaveBeenLastCalledWith(profile.id, expect.any(String), "hyprland:12", "placed-app"))
 })
