import { EventEmitter } from "node:events"
import { afterEach, beforeEach, describe, expect, it, vi } from "@effect/vitest"
import type { BrowserWindow } from "electron"
import {
  AGAIN_MOST,
  AGAIN_WITHIN,
  ANSWER_WITHIN,
  againAt,
  revive,
} from "./revive"

describe("a page of Banda's that died loads again", () => {
  it("at most three times a minute", () => {
    const times: number[] = []
    for (let at = 0; at < AGAIN_MOST; at++)
      expect(againAt(times, at * 1000)).toBe(true)
    expect(againAt(times, 10_000)).toBe(false)
    // One refused is not counted: the first still falls out a minute on.
    expect(againAt(times, AGAIN_WITHIN - 1)).toBe(false)
    expect(againAt(times, AGAIN_WITHIN)).toBe(true)
  })

  it("again and again, when its deaths are a minute apart", () => {
    const times: number[] = []
    for (let minute = 0; minute < 10; minute++)
      expect(againAt(times, minute * AGAIN_WITHIN)).toBe(true)
  })
})

describe("a page of Banda's that stopped loads again (#4050)", () => {
  /** A window and its page, which answers a script unless it `stopped`. */
  const made = () => {
    const contents = Object.assign(new EventEmitter(), {
      stopped: false,
      loading: false,
      asked: 0,
      ended: 0,
      executeJavaScript() {
        this.asked++
        return this.stopped ? new Promise(() => {}) : Promise.resolve(0)
      },
      isDestroyed: () => false,
      isCrashed: () => false,
      isDevToolsOpened: () => false,
      isLoadingMainFrame() {
        return this.loading
      },
      forcefullyCrashRenderer() {
        this.ended++
      },
    })
    const window = Object.assign(new EventEmitter(), { webContents: contents })
    revive(window as unknown as BrowserWindow)
    return { window, contents }
  }

  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())

  it("as its window comes in front and it answers nothing in time", async () => {
    const { window, contents } = made()
    window.emit("show")
    await vi.advanceTimersByTimeAsync(ANSWER_WITHIN)
    expect([contents.asked, contents.ended]).toEqual([1, 0])

    contents.stopped = true
    window.emit("restore")
    // Asked once, however often the window comes in front meanwhile.
    window.emit("focus")
    await vi.advanceTimersByTimeAsync(ANSWER_WITHIN - 1)
    expect([contents.asked, contents.ended]).toEqual([2, 0])
    await vi.advanceTimersByTimeAsync(1)
    expect([contents.asked, contents.ended]).toEqual([2, 1])
  })

  it("not while it loads, nor for a question a load or its end dropped", async () => {
    const { window, contents } = made()
    contents.stopped = true
    contents.loading = true
    window.emit("focus")
    expect(contents.asked).toBe(0)

    contents.loading = false
    window.emit("focus")
    contents.emit("did-start-navigation", {
      isMainFrame: true,
      isSameDocument: false,
    })
    window.emit("focus")
    contents.emit("render-process-gone", {}, { reason: "clean-exit" })
    await vi.advanceTimersByTimeAsync(ANSWER_WITHIN)
    expect([contents.asked, contents.ended]).toEqual([2, 0])
  })
})
