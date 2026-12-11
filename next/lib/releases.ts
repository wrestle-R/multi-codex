// Selected published releases, newest first. Dates are GitHub's published_at values.
// Full published notes are stored in content/releases and rendered on this website.
// Draft validation candidates are excluded from this public history.
export const releaseHistory = [
  { tag: "v1.10.2", stability: "stable" as const, publishedAt: "2026-12-11T05:15:06Z", title: "Continue local Codex chats across accounts", highlights: [
    "Import locally saved chats and projects from regular Codex and continue the original thread under another account.",
    "Import saved Multi Codex accounts into T3 Code.",
    "Find repair and restore under Legacy VS Code storage.",
  ] },

  { tag: "v1.9.2", stability: "stable" as const, publishedAt: "2026-11-27T06:42:57Z", title: "Orbit in the Mac menu bar", highlights: [
    "Open your saved accounts from one Orbit mascot in the macOS menu bar.",
    "Find account launch options, Orbit settings and usage refresh in the same dropdown.",
    "The mascot stays available after Command-Q. Choose Quit Multi Codex from the dropdown to close both.",
  ] },

  { tag: "v1.8.10", stability: "stable" as const, publishedAt: "2026-11-25T06:27:41Z", title: "Quieter Orbit and safer updates", highlights: [
    "Orbit skips redraws when accounts and sessions stay the same.",
    "Private launches clear inherited provider overrides, and the updater checks the exact signed release package for this platform.",
    "Download the installers, signatures and checksums together in the release ZIP.",
  ] },

  { tag: "v1.8.9", stability: "stable" as const, publishedAt: "2026-11-24T17:02:58Z", title: "Mac Quit and Codex history import", highlights: [
    "Dock Quit and Command-Q exit on Mac. Closing the launcher keeps the menu bar running.",
    "Copy local chats and projects from regular Codex into a managed profile while keeping its sign-in and existing chats.",
  ] },

  { tag: "v1.8.6", stability: "stable" as const, publishedAt: "2026-11-24T07:54:21Z", title: "Keep the menu bar after Dock Quit", highlights: [
    "Dock Quit and Command-Q hide the Mac launcher and keep the menu bar running.",
    "Reopen from the Dock or menu bar. Choose Quit Multi Codex in the menu bar to exit fully.",
  ] },

  { tag: "v1.8.5", stability: "stable" as const, publishedAt: "2026-11-23T20:25:46Z", title: "Keep the Mac menu bar running", highlights: [
    "Closing the launcher keeps Multi Codex running in the menu bar. Open the launcher again from the menu bar or Dock.",
    "Choose Quit to exit Multi Codex.",
  ] },

  { tag: "v1.8.4", stability: "stable" as const, publishedAt: "2026-11-08T11:43:10Z", title: "Linux launch destinations", highlights: [
    "Choose a desktop for T3 and CLI, with placement retries that reuse the opened window.",
    "Launch buttons fit their labels and wrap when space is limited.",
  ] },

  { tag: "v1.8.3", stability: "stable" as const, publishedAt: "2026-11-08T08:20:59Z", title: "Safer release signing", highlights: [
    "Restricted signing-key access and pinned release actions to immutable commits.",
    "The account launch button shows only T3; existing install links and account storage stay the same.",
  ] },

  { tag: "v1.8.2", stability: "stable" as const, publishedAt: "2026-11-08T06:56:47Z", title: "Security updates and repository cleanup", highlights: [
    "Patched website and native dependencies, with signed EXE updates on Windows and archive updates on Mac.",
    "One install link across supported computers, with working plans kept out of the source tree.",
  ] },

  { tag: "v1.8.1", stability: "stable" as const, publishedAt: "2026-11-07T17:34:03Z", title: "Normal updates on every platform", highlights: [
    "Older installations can find the latest complete release through the Update button again.",
    "Mac receives v1.8.1 with existing launcher features. T3 stays available on Linux and Windows.",
  ] },

  { tag: "v1.8.0", stability: "stable" as const, publishedAt: "2026-11-07T12:15:36Z", title: "T3 Code on Linux and Windows", highlights: [
    "Open T3 Code desktop with a separate T3 profile and Codex home for each saved account.",
    "macOS stays on v1.7.5. Existing Linux and Windows users use the installer once to reach v1.8.0.",
  ] },

  { tag: "v1.7.5", stability: "stable" as const, publishedAt: "2026-11-03T04:52:31Z", title: "Keep Codex available after updates", highlights: [
    "Open any installed Codex desktop version without waiting for a version-specific approval.",
    "Existing accounts, credentials and chats stay in their current folders.",
  ] },
  { tag: "v1.7.4", stability: "stable" as const, publishedAt: "2026-10-23T10:31:48Z", title: "Refresh settings, account alerts and automatic festival outfits", highlights: [
    "Choose how often usage and updates refresh in Settings, with a 10-minute default.",
    "Account alerts cover weekly resets, new banked resets, low usage and expired sign-ins, with optional desktop notifications.",
    "Six consistent avatar colours and characters dress automatically for festivals through 2029. All Orbit controls stay inside Orbit.",
  ] },
  { tag: "v1.7.3", stability: "stable" as const, publishedAt: "2026-10-22T19:22:46Z", title: "One launcher, a calmer header and better window manners", highlights: [
    "Opening Multi Codex again returns to the existing launcher, with one launcher and tray owner.",
    "A roomy Settings panel groups appearance, Orbit, launch preferences and storage; Orbit controls open in a centered dialog.",
    "Theme changes are immediate, with more app and website palettes and accessories for your existing Orbiters.",
    "The launcher opens maximized, then respects normal resizing, minimizing and focus changes.",
  ] },
  { tag: "v1.7.2", stability: "stable" as const, publishedAt: "2026-10-17T06:31:06Z", title: "Persistent recent chats and a quieter Orbit", highlights: [
    "Two recent Desktop chats per account stay available while idle and navigate to their exact conversation.",
    "Codex Desktop opens directly without selecting or opening a project folder.",
    "Idle avatars are still; a small working-status dot and static attention reminders replace continuous motion.",
  ] },
  { tag: "v1.7.1", stability: "stable" as const, publishedAt: "2026-10-16T03:51:46Z", title: "Orbit sessions and reliable updates", highlights: [
    "The desktop launcher owns Orbit for Desktop, CLI and VS Code. Open editor windows stay visible on New Chat and navigate to their owning window.",
    "Hyprland gets a fixed layer overlay; native GNOME, Plasma and Mac checks cover visibility, fullscreen and close-to-tray behavior.",
    "Mini avatars show multiple chats, inactive accounts stay dim, and Stable or All updates follow the same website classification.",
    "Wider Settings uses two columns on larger windows; What’s New groups every skipped update and remembers the upgrade range.",
  ] },
  { tag: "v1.7.0", stability: "preview" as const, publishedAt: "2026-10-15T04:18:38Z", title: "Orbit, Orbiters and reliable shared chats", highlights: [
    "Orbiters bring live Codex Desktop sessions, usage and quiet reminders into an optional desktop strip.",
    "Turn Orbit off in Settings; adjust its companions and reopen minimal update notes from the version label.",
    "Shared chats retain complete history and attachment paths with reliable settings, archive actions and account handoff.",
  ] },
  { tag: "v1.6.1", publishedAt: "2026-10-14T06:22:51Z", title: "Accurate disk usage and simpler storage settings", highlights: [
    "Storage counts unique allocated files, shows honest GiB units and excludes active accounts from clearable cache.",
    "Compact account rows keep detailed recovery and shared-chat controls under expandable sections.",
    "Verified account launches reuse pinned shared packages; failed publications clear temporary staging.",
  ] },
  { tag: "v1.5.3", publishedAt: "2026-10-13T06:25:57Z", title: "Self-contained AppImage helper libraries", highlights: [
    "Bundled WebKit helper programs inherit the AppImage library directories, so startup works without system WebKit installed.",
    "Release checks remove system WebKit before testing offline startup; Mac scripts retain /Applications/Multi Codex.app.",
  ] },
  { tag: "v1.5.2", publishedAt: "2026-10-13T05:44:01Z", title: "AppImage startup and system-wide Mac installation", highlights: [
    "Linux AppImages locate bundled WebKit helper executables correctly when launched from other folders.",
    "Mac install and update scripts use /Applications/Multi Codex.app while preserving account and conversation data.",
  ] },
  { tag: "v1.5.1", publishedAt: "2026-10-12T06:47:27Z", title: "Quiet automatic update discovery", highlights: [
    "Checks for updates quietly at startup, on account refresh, when returning to the app and when reconnecting.",
    "The Update button appears when a newer release is available, with signed installation, progress and automatic restart.",
  ] },
  { tag: "v1.5.0", publishedAt: "2026-10-12T05:35:40Z", title: "Local chat cleanup and one-click updates", highlights: [
    "Inspect account storage by category and preview deletion of all local chats or chats last active more than 30 days ago.",
    "The Update button downloads signed packages, shows progress and installs the latest launcher with a clear restart state.",
    "Detailed release notes now live on the website, with GitHub providing package downloads and a short link.",
  ] },
  { tag: "v1.4.1", publishedAt: "2026-10-09T13:54:23Z", title: "Windows credential and installer fixes", highlights: [
    "Full-sized Windows logins now save in Credential Manager while keeping existing accounts readable.",
    "PowerShell installation and updates correctly verify GitHub checksum downloads; the direct Windows installer remains available.",
  ] },
  { tag: "v1.4.0", publishedAt: "2026-10-09T10:08:39Z", title: "Windows support and reliable account switching", highlights: [
    "Native Windows x64 launcher and extension packages add private account storage, isolated launches and verified install/update scripts.",
    "Mac account menus, all-account usage refresh, connection recovery, long-chat support and persistent Hyprland maximization improve everyday use.",
  ] },
  { tag: "v1.3.8", publishedAt: "2026-10-07T06:27:55Z", title: "Launch settings and terminal picker improvements", highlights: [
    "A cleaner terminal picker shows Automatic and installed terminals, with keyboard navigation and a checkmark for your selection.",
    "Workspace and Launching have their own settings sections. Save and Cancel stay visible while advanced options scroll.",
  ] },
  { tag: "v1.3.7", publishedAt: "2026-10-07T05:26:40Z", title: "Terminal preferences and usage reset reminders", highlights: [
    "Choose your preferred CLI terminal in Launch settings, including Kitty, Ghostty and the platform’s native terminals.",
    "Grouped reminders show available resets expiring within 48 hours, at most twice a day and at least four hours apart.",
    "The Orange theme preview now matches dark mode.",
  ] },
  { tag: "v1.3.6", publishedAt: "2026-10-07T02:49:39Z", title: "CLI launches for saved accounts", highlights: [
    "Launch the Codex CLI from an account row, using that account’s isolated home and your chosen project folder.",
    "Usage refreshes at startup, accounts follow plan order, and six color palettes work in light and dark mode.",
  ] },
  { tag: "v1.3.5", publishedAt: "2026-10-06T06:28:44Z", title: "Desktop launch options and first-run setup", highlights: [
    "Launch an account in VS Code, the supported Codex desktop app, or both, with separate account credentials and desktop state.",
    "A first-run welcome detects installed apps, and Launch settings adds a preferred folder with a built-in Browse picker.",
  ] },
  { tag: "v1.2.3", publishedAt: "2026-09-28T06:09:04Z", title: "Workspace folder picker", highlights: [
    "A built-in workspace folder browser opens over the app and passes your selection to the existing desktop chooser.",
  ] },
  { tag: "v1.2.1", publishedAt: "2026-09-28T05:29:29Z", title: "Hyprland window sizing fix", highlights: [
    "The main app opens full-screen on Hyprland, while folder and desktop selection remain compact dialogs.",
  ] },
  { tag: "v1.2.0", publishedAt: "2026-09-28T05:06:27Z", title: "Hyprland desktop selection and storage controls", highlights: [
    "On Hyprland, choose the current desktop or desktops 1–10 for a newly launched VS Code window.",
    "Inspect storage by account and safely clear reclaimable caches while keeping credentials, conversations and settings.",
  ] },
  { tag: "v1.1.7", publishedAt: "2026-09-27T18:02:10Z", title: "Documentation and screenshot updates", highlights: [
    "Updated interface screenshots show account limits, alongside clearer instructions for updating the app.",
  ] },
  { tag: "v1.1.6", publishedAt: "2026-09-14T14:47:22Z", title: "Repeated launch reliability", highlights: [
    "Repeated launches preserve the account’s existing profile while opening another VS Code window.",
  ] },
  { tag: "v1.1.3", publishedAt: "2026-09-14T08:16:03Z", title: "Launch and usage refresh fixes", highlights: [
    "Simplified account launches and improved live limit refresh, including clearer handling of expired sessions.",
  ] },
  { tag: "v1.1.2", publishedAt: "2026-09-14T07:05:31Z", title: "Account session isolation fixes", highlights: [
    "Credentials, extensions, browser sign-in, workspaces and local history stay isolated so accounts cannot replace one another’s active login.",
  ] },
  { tag: "v1.1.1", publishedAt: "2026-09-05T13:58:17Z", title: "Live account usage limits", highlights: [
    "Live account limit windows replace manual usage entry, with remaining percentages and reset times reported by Codex.",
  ] },
  { tag: "v1.0.2", publishedAt: "2026-09-05T04:18:48Z", title: "Linux and macOS installer improvements", highlights: [
    "Added Arch Linux and macOS installers, a verified AppImage update script, and corrected desktop launcher icons.",
  ] },
  { tag: "v1.0.0", publishedAt: "2026-09-04T19:30:11Z", title: "Manual account usage tracking", highlights: [
    "Optional account usage tracking adds a way to record and view usage alongside saved accounts.",
  ] },
  { tag: "v0.2.0", publishedAt: "2026-09-04T15:56:00Z", title: "Linux desktop launcher integration", highlights: [
    "AppImage desktop integration adds a launcher entry and icon, with a more polished account interface.",
  ] },
  { tag: "v0.1.1", publishedAt: "2026-09-04T14:40:22Z", title: "Linux package checksum correction", highlights: [
    "Corrected the published Linux artifact checksums so downloads can be checked against the release’s actual packages.",
  ] },
  { tag: "v0.1.0", publishedAt: "2026-09-04T14:26:30Z", title: "Initial Linux release", highlights: [
    "The first Linux release launches multiple Codex accounts in isolated VS Code windows while preserving your current login.",
  ] },
] as const


// Group summaries describe the series as a whole; individual entries retain
// their published versions, dates, anchors and website detail pages.
const releaseSeries = [
  { series: "1.10", title: "Shared local Codex history", description: "Continue locally saved Codex chats after switching accounts and import saved accounts into T3 Code." },
  { series: "1.9", title: "Orbit in the Mac menu bar", description: "Switch accounts and access Orbit controls from one mascot, even after quitting the launcher." },
  { series: "1.8", title: "T3 Code desktop", description: "Launch separate T3 Code account instances on Linux and Windows, with normal updates and standard launcher features on Mac." },
  { series: "1.7", title: "Orbit and reliable shared chats", description: "Desktop Orbiters, account alerts, configurable refresh, automatic festival outfits and complete native conversation handoff." },
  { series: "1.6", title: "Shared storage and accurate disk usage", description: "Share Codex packages and conversations across saved accounts, measure disk space accurately and keep storage controls compact." },
  { series: "1.5", title: "Storage cleanup and signed updates", description: "Understand account storage, clear selected local conversations with a preview, and update the launcher through signed packages." },
  { series: "1.4", title: "Windows support and account switching", description: "Native Windows packages, Mac account menus, all-account usage refresh and connection recovery, with tested platform downloads." },
  { series: "1.3", title: "Desktop and CLI launch options", description: "Launch saved accounts in VS Code, Codex desktop or CLI, with folder preferences, terminal selection and usage reminders." },
  { series: "1.2", title: "Workspace and storage controls", description: "Choose a workspace folder, place VS Code windows on Hyprland desktops and manage account caches." },
  { series: "1.1", title: "Live usage and account isolation", description: "Read account limits from Codex and improve session separation, usage refresh and repeated launches." },
  { series: "1.0", title: "Usage tracking and installation", description: "Record account usage manually and install or update the app with platform-specific scripts." },
  { series: "0.2", title: "Linux desktop integration", description: "Open the AppImage from your application launcher with a desktop entry and icon." },
  { series: "0.1", title: "Initial Linux builds", description: "Launch saved accounts in separate VS Code windows and verify Linux package downloads." },
] as const

export const releaseGroups = releaseSeries.map(group => ({
  ...group,
  releases: releaseHistory.filter(release => release.tag.startsWith(`v${group.series}.`)),
}))
