import { cleanup, fireEvent, render, screen } from "@testing-library/react"
import { afterEach, describe, expect, it, vi } from "vitest"
import type { StorageUsage } from "../lib/types"
import { StorageDialog } from "./storage-dialog"

function renderStorage(usage: StorageUsage) {
  const enable = vi.fn(async () => {})
  render(<StorageDialog usage={usage} loading={false} error={null} importingDesktopHistory={null}
    profiles={[]} onClose={vi.fn()} onRefresh={vi.fn()} onClear={vi.fn()} onDelete={vi.fn()}
    onBackup={vi.fn()} onMigrate={vi.fn()} onManageSharing={vi.fn()} onClearSharedChats={vi.fn()}
    onClearChats={vi.fn()} onEnableNativeHistory={enable} />)
  fireEvent.click(screen.getByText("Shared local Codex history"))
  return enable
}

afterEach(cleanup)

describe("native history setup", () => {
  it("requires an explicit choice to share all saved accounts' local chats", () => {
    const enable = renderStorage({ bytes: 0, reclaimableBytes: 0, otherBytes: 0, profiles: [] })
    fireEvent.click(screen.getByRole("button", { name: "Set up shared local history" }))
    expect(enable).not.toHaveBeenCalled()
    expect(screen.getByText(/Close all managed clients before continuing/)).toBeVisible()
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }))
    expect(enable).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole("button", { name: "Set up shared local history" }))
    fireEvent.click(screen.getByRole("button", { name: "Share local chats" }))
    expect(enable).toHaveBeenCalledOnce()
  })

  it("offers a retry after an interrupted setup and blocks it until clients close", () => {
    const enable = renderStorage({
      bytes: 0, reclaimableBytes: 0, otherBytes: 0, nativeHistory: "preparing",
      profiles: [{ id: "using-history", name: "Running account", bytes: 0, reclaimableBytes: 0, running: true }],
    })
    fireEvent.click(screen.getByRole("button", { name: "Retry shared history setup" }))
    expect(screen.getByRole("button", { name: "Share local chats" })).toBeDisabled()
    expect(enable).not.toHaveBeenCalled()
  })
})
