/**
 * Banda's ad blocker, in the browser's profile: Ghostery's engine with
 * EasyList, EasyPrivacy and uBlock Origin's lists. It drops the requests
 * the lists name and hides the elements they name. `blocker` in
 * browser.toml turns it on and off.
 *
 * The lists are fetched once a day and kept in the window's folder, as
 * the driver keeps its own, so a start without the network still blocks
 * with the lists it had.
 */
import { readFile } from "node:fs/promises"
import { join } from "node:path"
import { keptLists } from "@banda/browser-driver"
import { PARTITION } from "@banda/browser-pane/desktop"
import { ElectronBlocker } from "@ghostery/adblocker-electron"
import { app, BrowserWindow, session } from "electron"

export class Blocker {
  #on = false
  /** What the profile blocks by now. */
  #blocks: ElectronBlocker | null = null
  readonly #lists

  constructor() {
    // A file of filters to use instead of the lists, for the tests.
    const list = process.env.BANDA_BLOCK_LIST
    this.#lists = keptLists<ElectronBlocker>({
      kept: list ? undefined : join(app.getPath("userData"), "blocker.bin"),
      read: (bytes) => ElectronBlocker.deserialize(bytes),
      build: async (got) =>
        list
          ? ElectronBlocker.parse(await readFile(list, "utf8"))
          : ElectronBlocker.fromPrebuiltAdsAndTracking(got),
      log: (line) => console.error(`banda: ${line}`),
      came: () => this.#follow(),
    })
  }

  /** Blocks, or stops, as browser.toml says. The first time it is on, the
   * lists load; pages open meanwhile. */
  set(on: boolean): void {
    this.#on = on
    this.#follow()
    this.refresh()
  }

  /** Loads the lists, and fetches them again once a day old. Building them
   * holds main for some tenths of a second, so where there are lists it
   * waits until no window of Banda's has the focus. */
  refresh(): void {
    if (!this.#on || (this.#lists.now() && BrowserWindow.getFocusedWindow()))
      return
    void this.#lists.ready()
  }

  /** Blocks by the newest lists while on. Electron takes one engine at a
   * time in a profile, so the older goes off first. */
  #follow(): void {
    const next = this.#on ? this.#lists.now() : null
    if (next === this.#blocks) return
    const profile = session.fromPartition(PARTITION)
    this.#blocks?.disableBlockingInSession(profile)
    next?.enableBlockingInSession(profile)
    this.#blocks = next
  }
}
