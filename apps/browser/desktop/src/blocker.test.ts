/** The window's blocker: which lists the Person's profile blocks by. */
import { expect, test, vi } from "vitest"

const seen = vi.hoisted(() => ({
  focused: null as object | null,
  said: [] as string[],
  asked: 0,
  /** The lists there are, and what is told as they come. */
  now: null as unknown,
  told: () => {},
}))
vi.mock("electron", () => ({
  app: { getPath: () => "/nowhere" },
  BrowserWindow: { getFocusedWindow: () => seen.focused },
  session: { fromPartition: () => "the profile" },
}))
vi.mock("@ghostery/adblocker-electron", () => ({ ElectronBlocker: {} }))
vi.mock("@banda/browser-driver", () => ({
  keptLists: (options: { came(): void }) => {
    seen.told = options.came
    return { now: () => seen.now, ready: async () => void seen.asked++ }
  },
}))
import { Blocker } from "./blocker"

/** An engine that says when it goes on and off. */
const engine = (name: string) => ({
  enableBlockingInSession: () => seen.said.push(`${name} on`),
  disableBlockingInSession: () => seen.said.push(`${name} off`),
})
const comes = (name: string) => {
  seen.now = engine(name)
  seen.told()
}
const started = () => {
  Object.assign(seen, { focused: null, said: [], asked: 0, now: null })
  return new Blocker()
}

test("newer lists take the place of the older, which go off first", () => {
  const blocker = started()
  blocker.set(true)
  comes("old")
  comes("new")
  blocker.set(false)
  blocker.set(true)
  expect(seen.said).toEqual([
    "old on",
    "old off",
    "new on",
    "new off",
    "new on",
  ])
})

test("lists that come once it is off block nothing until it is on", () => {
  const blocker = started()
  blocker.set(true)
  blocker.set(false)
  comes("late")
  expect(seen.said).toEqual([])
  blocker.set(true)
  expect(seen.said).toEqual(["late on"])
})

test("lists there are wait until no window has the focus; with none, not", () => {
  const blocker = started()
  blocker.refresh()
  expect(seen.asked).toBe(0)
  blocker.set(true)
  seen.focused = {}
  blocker.refresh()
  expect(seen.asked).toBe(2)
  comes("kept")
  blocker.refresh()
  expect(seen.asked).toBe(2)
  seen.focused = null
  blocker.refresh()
  expect(seen.asked).toBe(3)
})
