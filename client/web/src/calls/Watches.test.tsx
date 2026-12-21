// @vitest-environment happy-dom
import type { Engine, ProjectId } from "@banda/contract"
import { project } from "@banda/core/testing"
import type { Listed, Report, WatchProps } from "@banda/ui/pane"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { beforeEach, expect, test, vi } from "vitest"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

/** What each Watch drawn last says with, by its App and its Project. */
const says = new Map<string, WatchProps["report"]>()
const heard: (string | undefined)[] = []

vi.mock("../registry", () => {
  const app = (id: string) => ({
    module: { id, engine: true },
    watch: {
      Watch: ({ host, project, report }: WatchProps) => {
        heard.push(host)
        says.set(`${id} ${project}`, report)
        return null
      },
    },
  })
  return {
    runs: () => true,
    moduleOf: (kind: string) => kind.split(".")[0],
    watches: [app("agents"), app("terminal")],
  }
})

const { Watches } = await import("./Watches")
const { markAway, newStores, StoresContext } = await import("./stores")

const p = "p" as ProjectId
const q = "q" as ProjectId
const task = (id: string): Listed => ({
  id,
  title: id,
  mark: "idle",
  changed: 0,
  pane: { kind: "agents.task", args: { thread: id } },
})

beforeEach(() => {
  says.clear()
  heard.length = 0
})

/** arc's Watches of `p` and `q`, drawn anew as it is live again. */
async function arcLive(stores = newStores()) {
  const root = createRoot(
    document.body.appendChild(document.createElement("div"))
  )
  const draw = (modules: readonly string[], projects: readonly ProjectId[]) =>
    act(() =>
      root.render(
        <StoresContext value={stores}>
          <Watches
            engine={{} as Engine}
            modules={modules}
            projects={projects.map((id) => project(id))}
            host="arc"
          />
        </StoresContext>
      )
    )
  await draw(["agents", "terminal"], [p, q])
  return {
    stores,
    draw,
    say: (
      app: string,
      project: ProjectId,
      listed: Report["listed"],
      arcs?: number
    ) =>
      act(() =>
        says.get(`${app} ${project}`)!({
          listed,
          ...(arcs !== undefined && { arcs }),
        })
      ),
    /** Its link broke: its Watches go, and its rows stand as last heard. */
    breaks: async () => {
      await act(() => root.unmount())
      markAway(stores, ["arc"])
    },
    /** The rows, a `~` before one that stands as last heard. */
    rows: () =>
      Object.values(stores.items.get())
        .flat()
        .map((one) => `${one.away ? "~" : ""}${one.id}`)
        .sort(),
  }
}

// What another host lists reads without waiting for this machine's marks
// to move only while its name reaches each Watch (#1061).
test("another host's Watches tell each Watch the host's name", async () => {
  await arcLive()
  expect(new Set(heard)).toEqual(new Set(["arc"]))
})

test("a machine that is back keeps each App's rows as last heard until that App's own Watch said them again, so a link that breaks before it did loses none", async () => {
  const first = await arcLive()
  const main = { ...task("a"), arc: {} }
  await first.say("agents", p, [main], 5)
  await first.say("agents", q, [task("b")], 0)
  expect(first.rows()).toEqual(["a", "b"])
  const arcs = () => first.stores.arcs.get()
  expect(arcs()).toEqual({ unread: 5, partial: false })
  await first.breaks()
  expect(first.rows()).toEqual(["~a", "~b"])

  // Back: its terminals speak first, then one Project's Tasks.
  const again = await arcLive(first.stores)
  await again.say("terminal", p, [])
  await again.say("terminal", q, [])
  expect(again.rows()).toEqual(["~a", "~b"])
  // Its Arcs' sum stands with them, and may be more by now.
  expect(arcs()).toEqual({ unread: 5, partial: true })
  await again.say("agents", p, [main, task("c")], 6)
  expect(again.rows()).toEqual(["a", "c", "~b"])
  expect(arcs()).toEqual({ unread: 6, partial: false })
  await again.breaks()
  expect(again.rows()).toEqual(["~a", "~b", "~c"])

  // What went meanwhile goes as the Watch says so.
  const last = await arcLive(first.stores)
  await last.say("agents", q, [])
  await last.say("agents", p, [task("c")])
  expect(last.rows()).toEqual(["c"])
  await last.breaks()
})

test("rows no Watch is to say again go: of an App the machine runs no more, and of a Project it has no more", async () => {
  const first = await arcLive()
  await first.say("agents", p, [task("a")])
  await first.say("agents", q, [task("b")])
  await first.breaks()

  const again = await arcLive(first.stores)
  await again.say("terminal", p, [])
  expect(again.rows()).toEqual(["~a", "~b"])
  await again.draw(["agents", "terminal"], [p])
  expect(again.rows()).toEqual(["~a"])
  await again.draw(["terminal"], [p])
  expect(again.rows()).toEqual([])
  await again.breaks()
})
