import type { ProjectId, Status } from "@banda/contract"
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, test, vi } from "vitest"
import { inWindow } from "../directory"
import { FORGETTING, KeptHosts, reachWords, type Shown } from "../hosts"
import { away, desktop, live, ownEngine, project, Socket } from "../testing"
import {
  unreached,
  HostsContext,
  type Reach,
  useEngineOf,
  useMachineOf,
  usePlaced,
  useReach,
} from "./hosts"
import { HERE } from "../pane"
import { useWaitingFor, useWaitsOn } from "./waiting"

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

test("a Pane reaches the engine of the host listing its Project, else of the one its old args name; this machine's wins a clash, and one no machine has reaches none", async () => {
  vi.useFakeTimers()
  vi.stubGlobal("WebSocket", Socket)
  Socket.opened = []
  const { device, tell } = desktop()
  const here = ownEngine().engine
  const hosts = new KeptHosts(device, FORGETTING, here)
  hosts.follow()
  /** What a Pane of `project`, its args naming host `named`, reaches. */
  const reach = (project: string, named?: string) => {
    let got: Reach | undefined
    const Pane = () => {
      got = useReach(project as ProjectId, named)
      return null
    }
    renderToStaticMarkup(
      <HostsContext value={hosts}>
        <Pane />
      </HostsContext>
    )
    return got!
  }

  // Before the desktop tells its hosts, as after a restart: it waits.
  expect(reach("r1", "arc")).toEqual({
    host: "arc",
    shown: undefined,
    engine: undefined,
  })
  expect(reachWords("arc", undefined, hosts.seen)).toBe("Waiting for arc")

  tell([live])
  hosts.ours([project("mine")])
  hosts.projects("arc", [project("mine"), project("r1")])
  const arc = hosts.engine("arc")
  const named = reach("r1", "arc")
  expect(named.host).toBe("arc")
  expect(named.engine).toBe(arc)
  expect(reachWords("arc", named.shown, hosts.seen)).toBeUndefined()
  // Its host unsaid, the one that lists the Project.
  expect(reach("r1").engine).toBe(arc)
  // A clash: this machine's Project, on its own engine, whatever the args.
  expect(reach("mine", "arc")).toEqual({ engine: here })
  expect(hosts.hostOf("mine" as ProjectId, "arc")).toBeUndefined()
  // A Project no machine the Window knows has: none, never this
  // machine's engine in its place (ADR 0106, decision 1).
  expect(reach("x")).toEqual({ host: null })

  let engineOf: ReturnType<typeof useEngineOf> | undefined
  const Shell = () => {
    engineOf = useEngineOf()
    return null
  }
  renderToStaticMarkup(
    <HostsContext value={hosts}>
      <Shell />
    </HostsContext>
  )
  expect(engineOf!("r1" as ProjectId)).toBe(arc)
  expect(engineOf!("mine" as ProjectId)).toBe(here)
  // An act goes by the host its args name, never this machine's engine
  // in its place, but for a clash.
  const on = (host: string) => ({ kind: "agents.task", args: { host } })
  expect(engineOf!("gone" as ProjectId, on("arc"))).toBe(arc)
  expect(engineOf!("mine" as ProjectId, on("arc"))).toBe(here)

  // Away, the Pane keeps its engine, which catches up as the host
  // returns; an act there is refused at once, in the pill's words.
  tell([away])
  const gone = reach("r1", "arc")
  expect(gone.engine).toBe(arc)
  expect(reachWords("arc", gone.shown, hosts.seen)).toBe("arc is away")
  expect(() => engineOf!("r1" as ProjectId, on("arc"))).toThrow("arc is away")
  // The listing wins over what old args name.
  expect(reach("r1", "devbox").host).toBe("arc")
  // A host the Window does not know: none to draw from, nor to act on.
  expect(reach("x", "devbox")).toEqual({
    host: "devbox",
    shown: undefined,
    engine: undefined,
  })
  expect(() => engineOf!("x" as ProjectId, on("devbox"))).toThrow(
    "This window does not reach devbox"
  )
  expect(() => engineOf!("x" as ProjectId)).toThrow(
    "This window does not reach that machine"
  )
  arc.close()
})

test("a Pane restored while its machine is away reaches that machine by the directory the device kept, and says it is away, not this machine's refusal", () => {
  vi.stubGlobal("WebSocket", Socket)
  Socket.opened = []
  const kept = inWindow()
  const here = ownEngine().engine
  // The window before: arc listed "r1".
  const before = desktop()
  const first = new KeptHosts(before.device, FORGETTING, here, {
    directory: kept,
  })
  first.follow()
  before.tell([live])
  first.ours([project("mine")])
  first.projects("arc", [project("r1")])

  // Started again with arc away from its first moment: its Pane, whose
  // args name no host, is arc's.
  const after = desktop()
  const hosts = new KeptHosts(after.device, FORGETTING, here, {
    directory: kept,
  })
  hosts.follow()
  after.tell([away])
  let got: Reach | undefined
  const placed: Record<string, ReturnType<typeof usePlaced>> = {}
  const Pane = () => {
    got = useReach("r1" as ProjectId, undefined)
    placed.arc = usePlaced("r1" as ProjectId, undefined)
    placed.mine = usePlaced("mine" as ProjectId, undefined)
    placed.none = usePlaced("x" as ProjectId, undefined)
    return null
  }
  hosts.ours([project("mine")])
  renderToStaticMarkup(
    <HostsContext value={hosts}>
      <Pane />
    </HostsContext>
  )
  expect(got!.host).toBe("arc")
  expect(got!.engine).toBe(hosts.engine("arc"))
  expect(reachWords("arc", got!.shown, hosts.seen)).toBe("arc is away")
  // What an App reads of it, the same machine and no engine; nothing for
  // this machine's or for one no machine has.
  expect(placed.arc!.host).toBe("arc")
  expect(placed.arc!.shown).toBe(got!.shown)
  expect(placed.arc).not.toHaveProperty("engine")
  expect(placed.mine).toEqual({})
  expect(placed.none).toEqual({})
  hosts.engine("arc").close()
})

test("a Pane reads its machine by one rule, this one too: while its own engine answers nothing, it says so in this machine's words, and what it sends waits", () => {
  const { device, tell } = desktop()
  const own = ownEngine()
  const hosts = new KeptHosts(device, FORGETTING, own.engine)
  hosts.follow()
  tell([away])
  hosts.ours([project("mine")])
  /** What a Pane of `project` reads of its machine, and of what waits. */
  const read = (
    project: string,
    named?: string,
    status: Status["state"] = "lost"
  ) => {
    let got:
      | {
          at: ReturnType<typeof useMachineOf>
          waits: string | undefined
          waiting: number
        }
      | undefined
    const Pane = () => {
      const at = useMachineOf(project as ProjectId, named)
      const pane = { args: { host: named ?? "" } }
      const waits = useWaitsOn(project as ProjectId, pane, status)
      const waiting = useWaitingFor(named).length
      got = { at, waits, waiting }
      return null
    }
    renderToStaticMarkup(
      <HostsContext value={hosts}>
        <Pane />
      </HostsContext>
    )
    return got!
  }
  // Another machine's, by its key; one no machine has, none.
  expect(read("r1", "arc").at).toMatchObject({
    key: "arc",
    shown: { state: { state: "away" } },
  })
  expect(read("r1", "arc").waits).toBe("arc")
  expect(read("nowhere").at).toBeUndefined()

  // This machine's, live: nothing to say, and Send goes now; while its
  // engine connects, it waits for it (#5363).
  const mine = read("mine", undefined, "open")
  expect(mine.at).toMatchObject({ key: HERE, shown: { name: HERE } })
  expect(reachWords(HERE, mine.at!.shown, hosts.seen)).toBeUndefined()
  expect(mine.waits).toBeUndefined()
  expect(read("mine").waits).toBe("Banda on this machine")

  // Its engine answers nothing: its words, and Send waits for it.
  own.answers(false, 4)
  const gone = read("mine")
  expect(reachWords(HERE, gone.at!.shown, hosts.seen)).toBe(
    "Banda is restarting on this machine"
  )
  expect(gone.waits).toBe("Banda on this machine")
  expect(gone.waiting).toBe(0)
  const thread = { kind: "agents.task", args: { thread: "t1" } }
  hosts.waiting.add({
    call: { method: "agents.send", params: {}, command: "c1" } as never,
    project: "mine" as ProjectId,
    item: "t1",
    text: "later",
    pane: thread,
    at: Date.now(),
  })
  expect(read("mine").waiting).toBe(1)
  expect(read("r1", "arc").waiting).toBe(0)
})

test("a Pane's place is away while another host is not live, or no host is known; this machine's never is", () => {
  const engine = ownEngine().engine
  const shown = (state: Shown["state"]) => ({ state }) as Shown
  expect(unreached({ engine })).toBe(false)
  expect(unreached({ host: "arc", shown: shown(live), engine })).toBe(false)
  expect(unreached({ host: "arc", shown: shown(away), engine })).toBe(true)
  expect(unreached({ host: "arc", shown: undefined, engine: undefined })).toBe(
    true
  )
  expect(unreached({ host: null })).toBe(true)
})
