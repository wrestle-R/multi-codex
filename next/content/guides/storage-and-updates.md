# Storage cleanup and in-app updates

These controls are available in **v1.5.0 and later**. If you use v1.4.1 or an older package, use the [install page](/install) or the new installer once. Later signed updates can be installed from the Update button. The [changelog](/releases) identifies each published version and its exact capabilities.

## Understand profile storage

Each saved account has separate managed directories:

| Category | Contents |
|---|---|
| Installed extensions | VS Code extensions installed for this account |
| VS Code data | Settings, workspace state, local storage, caches and logs |
| Codex data | Local conversations, history databases, skills, plugins, configuration and temporary files |
| Codex Desktop data | The Desktop client's separate app state and browser-engine data |

Chat transcript size is part of Codex data. Cache size is part of total storage. Do not add either subset to the total a second time.

Multi Codex does not enforce a maximum storage size. Data grows as you use accounts and install extensions or plugins. Choosing manual cleanup does not install an automatic retention policy.

On Linux, the default account store is `~/.local/share/multi-codex`. On Mac it is `~/Library/Application Support/multi-codex`. Each account uses `profiles/<profile-id>/codex-home`; saved chats are in its `sessions` and `archived_sessions` folders. Other database records support the chat history list.

An online AI response does not mean a local conversation can be restored from cloud storage after deletion. These cleanup controls operate on local account history.

## Continue local chats across accounts

In **Profile storage → Shared local Codex history**, choose **Set up shared local history**. Close your managed Codex app, CLI, VS Code, and T3 Code sessions before confirming. The setup keeps original session folders and makes active and archived managed chats available under the same native thread IDs.

Open the destination account from Multi Codex, then choose the existing conversation. In a managed Codex terminal you can also run `codex resume <thread-id>`. Close the previous writer before continuing the same chat in another client. You can keep different threads open concurrently.

The regular Codex app has its own local history. **Copy regular Codex chats to all saved accounts** imports its current chats and local projects into the managed catalog. Open the copied thread in the managed app for later account switches.

Shared history is local to this computer. Each saved account keeps its own credentials and Codex configuration. Codex can filter a thread by workspace or model provider and can require the thread’s original provider to be configured. Account-bound remote attachments still depend on the selected account’s access.

If two histories have different transcripts for the same thread ID, setup keeps both originals and reports the conflict. Settle that conflict before retrying. If setup is interrupted after it starts attaching profiles, close the managed clients again and select **Retry shared history setup**.

The older VS Code shared-storage layout has its own conversation library. Return its profiles to the original layout before enabling shared native history. Library-only revisions remain in that library. The launcher provides no toggle back to private mode and disables per-account chat deletion and private backup restore while shared native history is enabled.

## Clear disposable cache

Open the storage total in the app's header. A profile's cache button removes its recognised disposable VS Code caches, crash reports and logs, plus Codex's `cache`, `.tmp`, `tmp` and `log` directories.

Credentials, conversations, settings, skills, plugins and installed extensions are preserved. Desktop caches are not currently included in this allowlist. “Clean” means no recognised removable cache; it does not mean the profile uses no space.

To bring regular Codex Desktop history into a managed account, close that profile’s sessions. Open **Profile storage**, expand the account’s **Details**, and select **Copy regular Codex history**. This adds local chats and projects to the selected profile. Regular Codex keeps its own copy, and each profile keeps its own login. Import again to copy new chats. Changes made to an existing chat stay in the copy where you made them.

“In use” means its sessions must be closed before cleanup. Close that account's VS Code windows, Codex Desktop windows and Codex CLI sessions first.

## Clear saved local chats

Open **Profile storage → Data and chats** for the account you want to clean. Inspect the category breakdown, then select either:

- **Clear all chats:** select saved local chats, including archived and subagent chats.
- **Clear chats older than 30 days:** select chats last active more than 30 days ago. A recently continued old chat is kept. Older parents are also kept when deleting them would remove newer subagent chats.

The confirmation shows the selected chat count and transcript size. Nothing is deleted until you click **Delete selected chats**. Deletion is permanent and those local chats cannot be resumed.

Codex's native deletion operation maintains conversation metadata. Multi Codex also removes the selected conversations' entries from local CLI prompt history and the title index. Your account, configuration, skills, plugins and installed extensions are kept; cloud conversations and project source files are not deleted.

If the history changes after the preview, cleanup stops and asks for a new preview. An unsupported Codex version, unavailable engine, busy profile, unsafe linked path or uncertain chat state blocks cleanup with an explanation. Use a compatible current Codex engine that supports local thread deletion.

Native deletion can complete some selected chats before a later operation fails. The error reports that partial progress; check history and preview again rather than assuming the operation was rolled back.

## Update from the app

Starting with v1.5.1, Multi Codex checks quietly on startup, account and all-account refresh, returning to the app, and reconnecting. It also checks every 15 minutes while visible. The **Update** button appears in the header only when a newer compatible stable release is available. Background connection failures stay quiet and retry on the next check.

In builds with release-channel settings, **Settings → Release channel** offers **Stable updates** (the default) or **All updates, including previews**. Stability is classified explicitly; a major, minor or patch number does not make a release stable. The website’s release filters use the same classification. Changing channels does not downgrade an installed app, and the channel cannot change during an installation.

Click **Update** to download the matching package, verify its signature, install it and restart. Progress and the restart state are shown in the app. An explicit installation failure offers a retry.

Saved accounts and profile data are preserved. Updating the launcher does not intentionally close separately launched Codex sessions.

Supported in-app update packages are Linux x64 AppImage, Apple Silicon macOS application bundles, and Windows x64 installers. Linux `.deb` and `.rpm` installations continue to use their package manager. A development binary is not an installed AppImage.

Starting with v1.5.0, stable release assets include signed updater packages and a matching `latest.json`. The v1.5.0 button reports that you are up to date when no newer stable version is available; v1.5.1 hides the button instead. Existing v1.4.1 packages do not contain the button or signed updater assets. Update-signature verification is separate from Apple Developer ID signing and notarization; signing an updater payload does not remove macOS first-open requirements.

## Release publishing requirements

The release workflow builds and signs updater packages, signs the final repacked Linux AppImage, and creates a manifest referencing the exact platform files and signatures. Publishing checks the manifest alongside normal checksums and functional release gates.

GitHub Actions needs the matching `TAURI_SIGNING_PRIVATE_KEY` secret and, if applicable, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The public verification key belongs in the Tauri configuration. Private signing material must never be committed, placed in public release notes or printed in logs.

Full release details are published on this website at `/releases/v<VERSION>`. GitHub release descriptions contain a short link to that page and host the download artifacts. See the [release guidelines](/docs/release-guidelines).
