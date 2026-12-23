// @vitest-environment happy-dom
/**
 * Every kind of Pane that opens on another machine (`PaneKind.elsewhere`)
 * passes the Pane kit (ADR 0106, laws 5 and 6;
 * `@banda/ui/testing/conformance`): mounted with a recording session to
 * arc, live, away before an act, away with an act in flight, back with a
 * new `boot`, and on an older build of arc that lacks its methods, nothing
 * it does hangs without words, and the one pill is the Frame's. The kinds
 * listed in `PENDING` wait for the steps of ADR 0106's plan named beside
 * them; none joins the list, and a kind leaves it once it passes. A kind
 * that comes to open elsewhere passes as it does.
 */
import type { JsonValue } from "@banda/contract"
import { type Conformance, conformance } from "@banda/ui/testing/conformance"
import { expect, test, vi } from "vitest"
import { modules } from "./modules"
import { windowModule } from "./registry"

/** The kinds that opened elsewhere before the kit came: only these may
 * wait for it. */
const BEFORE_THE_KIT = ["agents.task"]

/** The terminal's Ghostty, which needs a GPU canvas the kit's page has
 * not: what the Person types reaches the Pane as Ghostty hands it. */
const surfaces = vi.hoisted(() => {
  const made: { onData: (data: string) => void }[] = []
  class Surface {
    readonly cols = 80
    readonly rows = 24
    readonly options: { onData: (data: string) => void }
    constructor(options: { onData: (data: string) => void }) {
      this.options = options
    }
    static create(_: unknown, options: { onData: (data: string) => void }) {
      made.push(options)
      return Promise.resolve(new Surface(options))
    }
    setVisible() {}
    focus() {}
    fit() {}
    write() {}
    resetAndWrite() {}
    setSharedGrid() {}
    setFont() {}
    setTheme() {}
    setCursor() {}
    dispose() {}
    selectAll() {}
    getSelection() {
      return ""
    }
  }
  return { made, Surface }
})
vi.mock("../../ghostty/src/index.ts", () => ({ Surface: surfaces.Surface }))

// What Find paints a Task's words with, which the kit's page has not.
vi.stubGlobal("CSS", { supports: () => false, highlights: new Map() })

/** The kinds that open elsewhere and do not pass the kit yet, each with
 * the steps that bring it there. */
const PENDING: Record<string, string> = {}

/** arc's git for the Diff: one file changed, read at its first event. */
function diffAnswers(method: string): JsonValue | undefined {
  if (method === "git.diff")
    return {
      at: 0,
      files: [{ path: "a.txt", added: 1, removed: 1 }],
      patch:
        "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n-one\n+two\n",
      truncated: false,
      base: { name: "main" },
    }
  return method === "git.commits" ? { commits: [] } : undefined
}

/** What arc's engine answers Files on a folder with one file. */
function filesAnswers(method: string): JsonValue | undefined {
  if (method === "files.places")
    return {
      home: "/home/arc",
      desktop: "/home/arc/Desktop",
      downloads: "/home/arc/Downloads",
    }
  if (method === "files.stat")
    return [{ path: "/w/a.txt", kind: "file", size: 1, modified: 1 }, null]
  if (method === "files.list")
    return {
      dir: "/w",
      inside: true,
      entries: [{ name: "a.txt", kind: "file", size: 1, modified: 1 }],
    }
  if (method === "agents.tasks") return { at: 0, tasks: [] }
  if (
    method === "projects.list" ||
    method === "projects.copies" ||
    method === "harnesses.list"
  )
    return []
  return undefined
}

/** A Task arc has, as its Pane and its side chat's read it. */
const CHAT: (typeof GIVEN)[string] = {
  modules: ["agents"],
  args: { thread: "s", harness: "", title: "" },
  answers: (method): JsonValue | undefined =>
    method === "agents.task"
      ? { held: [] }
      : method === "agents.tasks"
        ? { at: 0, tasks: [] }
        : method === "harnesses.list"
          ? []
          : undefined,
  gestures: {},
}

/** What arc's engine answers Usage: no account, nothing counted. */
function usageAnswers(method: string): JsonValue | undefined {
  if (method === "harnesses.list") return []
  if (method === "harnesses.limits")
    return { at: 0, limits: [], warn: 80, look: "icon" }
  if (method === "harnesses.usage")
    return {
      at: 0,
      reading: false,
      counting: false,
      since: 0,
      until: 0,
      price_revision: "",
      total: {
        tokens: { input: 0, cache_read: 0, cache_write: 0, output: 0 },
        sessions: 0,
        prompts: 0,
        requests: 0,
        cost_usd: 0,
        unpriced: 0,
      },
      rows: [],
      reads: [],
    }
  return undefined
}

/**
 * What the kit is given of each kind, beside the kind: what its engine
 * part answers, its args, the gestures to play. By default a kind is
 * answered nothing and each button it draws is clicked; the step that
 * makes a kind open elsewhere gives it here what it needs, as the
 * terminal's keys in 1b.
 */
const GIVEN: Record<
  string,
  Omit<Conformance<{ [key: string]: JsonValue }>, "kind">
> = {
  // The Diff on arc, on a change of one file: each of its buttons, Stage
  // and Revert among them, but those that only read. Its Unstaged scope,
  // as the one it opens on has no Stage or Revert to play.
  "git.diff": {
    modules: ["git"],
    args: { scope: { kind: "unstaged" }, file: null },
    answers: diffAnswers,
    reads: ["Scope", "Base", "Refresh"],
  },
  // A draft pull request read through arc's gh, and marked ready for
  // review there, as the Person, with arc's sign-in.
  "pulls.pull": {
    args: { pull: "https://github.com/o/r/pull/7" },
    answers: (method) =>
      method === "pulls.page"
        ? {
            pull: { host: "github.com", repo: "o/r", number: 7 },
            url: "https://github.com/o/r/pull/7",
            author: "roma",
            body: "What it does.",
            created_at: 0,
            snapshot: {
              state: "open",
              draft: true,
              title: "A change",
              head: "feat/a",
              base: "main",
              checks: "passing",
              counted: { passed: 3, failed: 0, running: 0, total: 3 },
              asked_of_you: false,
              conflicts: false,
              auto_merge: false,
              additions: 4,
              deletions: 1,
              updated_at: 0,
              synced_at: 0,
            },
            comments: [{ author: "ci", body: "Green.", at: 0 }],
            checks: [
              { name: "ci/web", ran: "passed", started_at: 0, ended_at: 9 },
            ],
            next: {
              act: { kind: "ready" },
              why: "A draft is not asked to be merged.",
            },
            more: [{ kind: "close" }],
            ways: ["squash"],
            head_oid: "a1",
            base_oid: "b2",
            files: 1,
          }
        : undefined,
    gestures: {
      "it was marked ready": (pane) => pane.click("Ready for review"),
    },
  },
  // An issue read through arc's gh, and closed there, as the Person, with
  // arc's sign-in.
  "pulls.issue": {
    modules: ["pulls"],
    args: { issue: "https://github.com/o/r/issues/7" },
    answers: (method) =>
      method === "pulls.issue"
        ? {
            issue: { host: "github.com", repo: "o/r", number: 7 },
            url: "https://github.com/o/r/issues/7",
            title: "The bar is late",
            author: "roma",
            body: "It lags.",
            created_at: 0,
            open: true,
            comments: [{ author: "ann", body: "Seen too.", at: 0 }],
            steps: [{ kind: "close" }],
            work: "Take the issue.",
          }
        : undefined,
    gestures: {
      "it was closed": (pane) => pane.click("Close issue"),
    },
  },
  // arc's Usage: its tabs, periods and charts only read what arc counted.
  "harnesses.usage": {
    answers: usageAnswers,
    reads: ["Limits", "Cost", "Tokens", "24h", "7d", "30d", "90d"],
  },
  // A Visual arc keeps: its page's token asked of arc as its frame
  // comes near. There is nothing to do in it but look: what its page
  // does stays in its frame.
  "agents.visual": {
    modules: ["agents"],
    args: { visual: "v", title: "A mockup", height: 80, heights: [] },
    answers: (method) =>
      method === "agents.visual_link" ? { token: "t", until: 0 } : undefined,
    gestures: {},
  },
  // A message's image looked at whole (ADR 0193): it draws the picture's
  // previewer, and the Person zooms and pans it, no gesture of the kit's.
  "agents.image": {
    modules: ["agents"],
    args: { image: "i", name: "shot.png", mime: "image/png" },
    gestures: {},
  },
  // A reply's table looked at whole (ADR 0193, decision 2): it draws the
  // CSV previewer, Files' table, no gesture of the kit's.
  "agents.table": {
    modules: ["agents"],
    args: { thread: "t", entry: "e", nth: 0 },
    gestures: {},
  },
  // A diagram looked at whole by its source (#3636): it draws the image
  // previewer, Files' own, no gesture of the kit's.
  "agents.diagram": {
    modules: ["agents"],
    args: { source: "graph TD; A-->B" },
    gestures: {},
  },
  // The Tasks an Arc of arc's leads: it asks arc nothing, as its rows are
  // the window's own list, which the kit has none of. A click on one is
  // the Tiling's `pane.beside`.
  "agents.led": {
    modules: ["agents"],
    args: { thread: "t" },
    gestures: {},
  },
  // A Task of arc's, and its side chat, drawn as it is: read as they
  // stand, with nothing said in them yet. What a message to one waits for
  // is the Threads' own tests' (`thread/WhenBack.tsx`).
  "agents.task": CHAT,
  "agents.side": CHAT,
  // A tab arc's Agent opened on arc, watched: its page, who drives it,
  // and its close, which closes it on arc.
  "browser.browser": {
    args: {
      tabs: [{ id: "t", url: "https://a.test/", title: "A", machine: 100001 }],
      shown: 0,
    },
    answers: (method) => {
      const said: JsonValue[] = [
        { kind: "page", url: "https://a.test/", title: "A" },
        { kind: "state", driver: null, asks: null },
      ]
      if (method === "browser.watch") return { held: said }
      // The Project's machine tabs, said as they change: none but it.
      if (method === "browser.following") return { held: [[]] }
      return method === "browser.tabs" ? [] : undefined
    },
    gestures: {
      "the tab closed": (pane) => pane.click("Close A"),
    },
  },
  // Its shell, already there, and a key typed into it.
  "terminal.terminal": {
    args: { terminal: "t", title: "Terminal", shell: true, done: null },
    answers: (method) =>
      method === "terminal.watch"
        ? {
            held: [
              {
                kind: "snapshot",
                history: "",
                size: { cols: 80, rows: 24 },
              },
            ],
          }
        : undefined,
    gestures: {
      "a key typed": () => surfaces.made.at(-1)?.onData("ls"),
    },
  },
  // Files on arc: its buttons go to another folder, a read the pill says
  // waits, and its acts are on its rows, the same-path road's (3b): the
  // kit looks only, until it can tell a read from an act.
  "files.tree": {
    modules: ["files"],
    args: { dir: "/w" },
    answers: filesAnswers,
    gestures: {},
  },
  "files.file": {
    modules: ["files"],
    args: { path: "/w/a.txt" },
    answers: filesAnswers,
    gestures: {},
  },
  // The screen of an App arc runs: its Tree, with a button that sends
  // one of the App's commands at a click.
  "apps.view": {
    modules: ["apps"],
    args: { app: "clients", view: "home" },
    answers: (method) =>
      method === "clients.home"
        ? {
            at: 0,
            title: "Clients",
            about: null,
            children: [
              {
                node: "Button",
                label: "Add Anna",
                command: "add",
                params: { name: "Anna" },
              },
            ],
          }
        : undefined,
  },
}

const elsewhere = [...modules, windowModule]
  .flatMap((module) => module.panes ?? [])
  .filter((kind) => kind.elsewhere)

test("only kinds that open elsewhere wait for the kit, or are given to it, each for its steps", () => {
  const ids = elsewhere.map(({ kind }) => kind)
  expect(ids).toContain("agents.task")
  for (const [kind, steps] of Object.entries(PENDING)) {
    expect(ids, kind).toContain(kind)
    expect(
      BEFORE_THE_KIT,
      `${kind} came after the kit, so passes it`
    ).toContain(kind)
    expect(steps, kind).toMatch(/\S/)
  }
  for (const kind of Object.keys(GIVEN)) expect(ids, kind).toContain(kind)
})

test("each kind that opens elsewhere, but those waiting, passes the kit", async () => {
  const found: string[] = []
  for (const kind of elsewhere.filter((one) => !(one.kind in PENDING)))
    found.push(...(await conformance({ kind, ...GIVEN[kind.kind] })))
  expect(found).toEqual([])
}, 30_000)

test("a kind that waits for the kit does not pass it yet, else it leaves the list", async () => {
  for (const kind of elsewhere.filter((one) => one.kind in PENDING))
    expect(
      await conformance({ kind, ...GIVEN[kind.kind] }),
      `${kind.kind} passes the kit: take it off PENDING`
    ).not.toEqual([])
})
