import type { Cap } from "@banda/core"
import { afterEach, expect, test, vi } from "vitest"
import { unableOf } from "./device-acts"

/** What the device has, as each case sets it. */
let caps: ReadonlySet<Cap> = new Set()

vi.mock("../boot", () => ({
  device: { has: (cap: Cap) => caps.has(cap) },
}))

afterEach(() => {
  caps = new Set()
})

test("a browser tab is refused what only the desktop does, in words, and the desktop runs it (#4447)", () => {
  caps = new Set(["clipboard", "notify", "sound", "save_file"])
  expect(unableOf("file.outside")?.()).toBe(
    "Only Banda's app opens a file outside Banda"
  )
  expect(unableOf("file.folder")?.()).toBe(
    "Only Banda's app opens a file outside Banda"
  )
  expect(unableOf("edit.paste")?.()).toBe("Paste with the keyboard here")
  expect(unableOf("edit.paste-plain")?.()).toBe("Paste with the keyboard here")
  // What a tab does runs: Copy image, Save a copy, the menu's route.
  for (const id of ["edit.copy-image", "file.save-copy", "menu.at"])
    expect(unableOf(id)).toBeUndefined()
  caps = new Set(["open_outside", "webview"])
  for (const id of [
    "file.outside",
    "file.folder",
    "edit.paste",
    "edit.paste-plain",
  ])
    expect(unableOf(id)?.()).toBeUndefined()
})
