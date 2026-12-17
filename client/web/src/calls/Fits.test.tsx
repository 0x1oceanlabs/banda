// @vitest-environment happy-dom
/**
 * Another machine's engine that says what this window cannot read takes
 * its own rows out, never the window (#2026).
 */
import type { ProjectId } from "@banda/contract"
import type { HostState } from "@banda/core"
import { FORGETTING, type HostsDevice, KeptHosts } from "@banda/core"
import type { Listed } from "@banda/ui/pane"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, test, vi } from "vitest"

const toasts: string[] = []
vi.mock("@banda/ui/components/sonner", () => ({
  toast: { error: (said: string) => toasts.push(said) },
}))
vi.mock("../registry", () => ({ runs: () => true, watches: [] }))

const { Fits, otherBanda, unfitWords } = await import("./Watches")
const { toldBy } = await import("../problems/keep")
const { newStores, takeLists } = await import("./stores")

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
          said={() => "arc does not fit"}
          builds={() => "1784 vs 1791"}
        >
          <Older />
        </Fits>
        <Fits
          stores={stores}
          name="devbox"
          said={() => "never"}
          builds={() => "1784 vs 1791"}
        >
          <p>devbox reads</p>
        </Fits>
      </>
    )
  )
  expect(document.body.textContent).toBe("devbox reads")
  expect(toasts).toEqual(["arc does not fit"])
  expect(stores.away.has("arc")).toBe(true)
  expect(stores.items.get()[p]).toEqual([
    expect.objectContaining({ id: "a", host: "arc", away: true, unfit: true }),
  ])
  await act(() => root.unmount())
  quiet.mockRestore()
})

test("a break over another Banda is the toast's alone, and one over the same Banda a Problem too (#3525)", async () => {
  const quiet = vi.spyOn(console, "error").mockImplementation(() => undefined)
  for (const builds of ["1784 vs 1791", undefined]) {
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
          said={() => "arc does not fit"}
          builds={() => builds}
        >
          <Older />
        </Fits>
      )
    )
    expect(toasts).toEqual(["arc does not fit"])
    expect(told).toEqual([builds && "arc's Banda (1784 vs 1791) was not read"])
    await act(() => root.unmount())
  }
  // Any other boundary's catch is a Problem.
  expect(toldBy(undefined)).toBeUndefined()
  expect(toldBy({})).toBeUndefined()
  quiet.mockRestore()
})

test("the words name the machine, the two Bandas and which to update", () => {
  const own = { build: "bbbbbbbbbbbb", version: "0.1791.0" }
  const live = (more: object): HostState =>
    ({
      name: "arc",
      ssh: "arc",
      state: "live",
      route: "ssh",
      own,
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
  ).toBe(
    "arc runs Banda 1784, older than this window's 1791: update Banda on arc. Its Tasks stand as last heard."
  )
  expect(
    otherBanda(
      hostsOf(live({ build: "aaaaaaaaaaaa", version: "0.1784.0" })),
      "arc"
    )
  ).toBe("1784 vs 1791")
  expect(otherBanda(hostsOf(live(own)), "arc")).toBeUndefined()
  // Nor is the same release on another system (#2033).
  const mac = live({ build: "cccccccccccc", version: own.version })
  expect(otherBanda(hostsOf(mac), "arc")).toBeUndefined()
  // A browser knows no build of its own, so it cannot blame another's.
  const browser = live({ own: { build: null, version: null }, ...own })
  expect(otherBanda(hostsOf(browser), "arc")).toBeUndefined()
  expect(unfitWords(hostsOf(live(own)), "arc")).toBe(
    "arc's Banda said something this window cannot read: what broke is in Settings → Problems. Its Tasks stand as last heard."
  )
})
