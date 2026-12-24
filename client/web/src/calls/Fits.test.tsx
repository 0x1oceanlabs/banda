// @vitest-environment happy-dom
/**
 * Another machine's engine that says what this window cannot read takes
 * its own rows out, never the window (#2026).
 */
import type { ProjectId } from "@banda/contract"
import type { HostState } from "@banda/core"
import { FORGETTING, type HostsDevice, KeptHosts } from "@banda/core"
import type { Listed } from "@banda/ui/pane"
import { act, useEffect } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"

const toasts: { title: string; why: string }[] = []
vi.mock("@banda/ui/components/sonner", () => ({
  toast: {
    error: (title: string, { description }: { description: string }) =>
      toasts.push({ title, why: description }),
  },
}))
const SAID = { title: "Update this Banda", why: "arc does not fit" }
vi.mock("../registry", () => ({ runs: () => true, watches: [], inboxed: [] }))

const { Fits, unfitWords } = await import("./Watches")
const { toldBy } = await import("@banda/ui/lib/told-by")
const { newStores, takeLists } = await import("./stores")

/** This window's Banda, and arc's beside it. */
const OWN = { build: "bbbbbbbbbbbb", version: "0.1791.0" }
const OLDER = { build: "aaaaaaaaaaaa", version: "0.1784.0", own: OWN }

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => {
  document.body.replaceChildren()
  toasts.length = 0
})

const p = "p" as ProjectId
const row = (id: string): Listed => ({
  id,
  title: id,
  mark: "idle",
  changed: 0,
  pane: { kind: "agents.task", args: { thread: id } },
})

/** A Watch of a machine whose engine answered `threads` where this
 * window reads `tasks`. */
function Older(): null {
  const list = { threads: [] } as unknown as { tasks: unknown[] }
  list.tasks.map(String)
  return null
}

test("a machine whose Watches break keeps its rows as last heard, says why once, and leaves the others drawn", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => undefined)
  const stores = newStores()
  takeLists(stores, { [p]: [row("a")] }, "arc")
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  await act(() =>
    root.render(
      <>
        <Fits
          stores={stores}
          name="arc"
          build="1784"
          said={() => SAID}
          bandas={() => OLDER}
        >
          <Older />
        </Fits>
        <Fits
          stores={stores}
          name="devbox"
          build="1784"
          said={() => ({ title: "never", why: "" })}
          bandas={() => OLDER}
        >
          <p>devbox reads</p>
        </Fits>
      </>
    )
  )
  expect(document.body.textContent).toBe("devbox reads")
  expect(toasts).toEqual([SAID])
  expect(stores.away.has("arc")).toBe(true)
  expect(stores.items.get()[p]).toEqual([
    expect.objectContaining({ id: "a", host: "arc", away: true, unfit: true }),
  ])
  await act(() => root.unmount())
  quiet.mockRestore()
})

test("a machine that broke is read again once its build changes, and one that reads is not drawn anew", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => undefined)
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  const drawn = vi.fn()
  function Reads() {
    useEffect(() => drawn(), [])
    return <p>reads</p>
  }
  const shown = (build: string, reads: boolean) =>
    act(() =>
      root.render(
        <Fits
          stores={newStores()}
          name="arc"
          build={build}
          said={() => SAID}
          bandas={() => OLDER}
        >
          {reads ? <Reads /> : <Older />}
        </Fits>
      )
    )
  await shown("1784", false)
  await shown("1784", true)
  expect(drawn).not.toHaveBeenCalled()
  await shown("1791", true)
  expect(drawn).toHaveBeenCalledTimes(1)
  await shown("1795", true)
  expect(drawn).toHaveBeenCalledTimes(1)
  // One that breaks as its build changes is said once.
  toasts.length = 0
  await shown("1800", false)
  expect(toasts).toEqual([SAID])
  await act(() => root.unmount())
  quiet.mockRestore()
})

test("a break over another Banda is the toast's alone, and one over the same Banda a Problem too (#3525)", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => undefined)
  for (const bandas of [OLDER, { ...OLDER, ...OWN }]) {
    toasts.length = 0
    const told: (string | undefined)[] = []
    const root = createRoot(
      document.body.appendChild(document.createElement("div")),
      {
        onCaughtError: (_, { errorBoundary }) =>
          told.push(toldBy(errorBoundary)),
      }
    )
    await act(() =>
      root.render(
        <Fits
          stores={newStores()}
          name="arc"
          build="1784"
          said={() => SAID}
          bandas={() => bandas}
        >
          <Older />
        </Fits>
      )
    )
    expect(toasts).toEqual([SAID])
    expect(told).toEqual([
      bandas === OLDER ? "arc's Banda (1784 vs 1791) was not read" : undefined,
    ])
    await act(() => root.unmount())
  }
  // Any other boundary's catch is a Problem.
  expect(toldBy(undefined)).toBeUndefined()
  expect(toldBy({})).toBeUndefined()
  quiet.mockRestore()
})

test("the words name the machine, the two Bandas and which to update", () => {
  const live = (more: object): HostState =>
    ({
      name: "arc",
      ssh: "arc",
      state: "live",
      route: "ssh",
      own: OWN,
      ...more,
    }) as HostState
  const hostsOf = (state: HostState) => {
    let tell: (states: HostState[]) => void = () => undefined
    const device: HostsDevice = {
      follow: (listener) => {
        tell = listener
        return undefined
      },
      engine: () => Promise.reject(new Error("none")),
      start: () => undefined,
    }
    const hosts = new KeptHosts(device, FORGETTING)
    hosts.follow()
    tell([state])
    return hosts
  }
  expect(
    unfitWords(
      hostsOf(live({ build: "aaaaaaaaaaaa", version: "0.1784.0" })),
      "arc"
    )
  ).toEqual({
    title: "Update Banda on arc",
    why: "arc runs Banda 1784, older than this window's.",
  })
  expect(unfitWords(hostsOf(live(OWN)), "arc")).toEqual({
    title: "arc's Banda said something this window cannot read",
    why: "What broke is in Settings → Problems.",
  })
})
