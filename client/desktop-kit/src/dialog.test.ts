import { EventEmitter } from "node:events"
import { it } from "@effect/vitest"
import { Effect, Fiber } from "effect"
import type { BrowserWindow, MessageBoxOptions } from "electron"
import { expect, vi } from "vitest"

/** The question shown last, answered by its button, or by its signal as
 * the second, as Electron does. */
const shown = vi.hoisted((): { answer: (button: number) => void } => ({
  answer: () => {},
}))
vi.mock("electron", () => ({
  app: {},
  dialog: {
    showMessageBox: (...args: unknown[]) =>
      new Promise((done) => {
        const { signal, cancelId } = args.at(-1) as MessageBoxOptions
        shown.answer = (response) => done({ response })
        signal?.addEventListener("abort", () => done({ response: cancelId }))
      }),
  },
}))
import { confirm } from "./dialog"

const ASK = { message: "Sure?", detail: "", yes: "Yes", no: "No" }

it.effect("a question goes with the window it stands over, as a no", () =>
  Effect.gen(function* () {
    const window = new EventEmitter()
    const ask = Effect.forkChild(
      confirm(window as unknown as BrowserWindow, ASK),
      {
        startImmediately: true,
      }
    )
    const closed = yield* ask
    window.emit("closed")
    expect(yield* Fiber.join(closed)).toBe(false)

    const answered = yield* ask
    shown.answer(0)
    expect(yield* Fiber.join(answered)).toBe(true)
    expect(window.listenerCount("closed")).toBe(0)
  })
)
