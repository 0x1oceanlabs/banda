// A driver for the engine's tests: it speaks the driver's lines
// (apps/browser/driver/src/lines.ts) and keeps its tabs in a Map, with no
// Chromium. Each line it hears, and how it was started, it writes to
// heard.jsonl beside itself, for the test to read: a request the engine
// cancels, as `{"cancelled": {method, params}}`. It says that its tabs
// changed as the driver does, in a line of its own.
import { appendFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { createInterface } from "node:readline"
import { fileURLToPath } from "node:url"

const heard = join(dirname(fileURLToPath(import.meta.url)), "heard.jsonl")
const note = (line) => appendFileSync(heard, `${JSON.stringify(line)}\n`)

const started = process.argv.slice(2)
let next = Number(started[started.indexOf("--first-tab") + 1])
note({ started, electron: process.env.ELECTRON_RUN_AS_NODE ?? null })

/** Each tab by its id: where it is, and its profile. */
const tabs = new Map()

const shown = (id, more = {}) => ({
  tab: id,
  url: tabs.get(id).url,
  title: "Page",
  loading: false,
  moved: false,
  opened: [],
  dialog: null,
  download: null,
  touched: false,
  ...more,
})

const say = (line) => process.stdout.write(`${JSON.stringify(line)}\n`)

/** Where a page at `url` ends: one with `?to=` sends its tab on to that
 * address, as a site's redirect does. */
const redirected = (url, by = "to") => {
  if (!URL.canParse(url)) return url
  return new URL(url).searchParams.get(by) ?? url
}

/** Each watch that is open, by its id: the tab it watches. */
const watches = new Map()
/** Tells every watch of the tab `id` what happened there. */
const tell = (id, event) => {
  for (const [watch, tab] of watches) if (tab === id) say({ watch, event })
}
/** Tells the engine that something of the tabs changed. */
const changed = () => say({ changed: "tabs" })
/** Keeps the tab `id`: the engine hears it opened, in its Project. */
const opens = (id, tab) => {
  tabs.set(id, tab)
  say({ opened: id, project: tab.project })
  changed()
}
/** The tab each Agent's call came to last, by the Agent. */
const here = new Map()
/** The tab `id` closed, by its own page where `itself`: the engine and its
 * watches hear so. */
const closes = (id, itself = false) => {
  const opener = itself ? tabs.get(id)?.opener : undefined
  if (!tabs.delete(id)) return
  for (const [agent, of] of here) if (of === id) here.delete(agent)
  say({ closed: id, opener })
  tell(id, { kind: "ended", why: "closed" })
  changed()
}
const placed = (id) => ({ kind: "page", url: tabs.get(id).url, title: "Page" })
/** An Agent's call takes the tab `id` for `step`: it is in it now. */
const drive = (id, params, step) => {
  if (!params.agent) return
  here.set(params.by, id)
  tabs.get(id).driver = { agent: params.by, step }
  tell(id, { kind: "state", driver: tabs.get(id).driver })
  changed()
}

const asked = new Map()

createInterface({ input: process.stdin }).on("line", (line) => {
  const { id, method, params, cancel } = JSON.parse(line)
  if (cancel !== undefined) return note({ cancelled: asked.get(cancel) })
  asked.set(id, { method, params })
  note({ method, params })
  const ok = (ok) => say({ id, ok })
  const refuses = (code, message) => say({ id, refused: { code, message } })
  const none = () =>
    refuses(
      "not_found",
      `There is no tab ${params.tab}: browser_tabs lists them.`
    )
  if (method === "open") {
    const tab = next++
    opens(tab, {
      url: redirected(params.url) ?? "about:blank",
      profile: params.profile,
      project: params.project,
      driver: null,
    })
    drive(tab, params, "Opening a new tab")
    return ok(shown(tab))
  }
  // A Visual's page laid out: half as tall as each width.
  if (method === "lay_out") return ok({ height: params.width / 2 })
  if (method === "heights")
    return ok(params.widths.map((width) => ({ width, height: width / 2 })))
  if (method === "tabs")
    return ok(
      [...tabs]
        .filter(([, tab]) => tab.profile === params.profile)
        .map(([id, tab]) => ({
          id,
          url: tab.url,
          title: "Page",
          driver: tab.driver ?? null,
          here: !!tab.driver && here.get(tab.driver.agent) === id,
          // A page at an address of "iconed" has its icon, which a list
          // that asks for icons says.
          ...(params.icons &&
            tab.url.includes("iconed") && {
              icon: "data:image/png;base64,aWNvbg==",
            }),
        }))
    )
  // A watch that ended has nothing to ack or to stop.
  if (method === "watched") {
    if (watches.has(params.watch) && params.frame < 2)
      say({
        watch: params.watch,
        event: { kind: "frame", frame: 2, data: "/9j/2", width: 2, height: 1 },
      })
    return ok(null)
  }
  if (method === "unwatch") {
    watches.delete(params.watch)
    return ok(null)
  }
  const tab = tabs.get(params.tab)
  if (!tab) return none()
  switch (method) {
    case "watch": {
      watches.set(params.watch, params.tab)
      ok(null)
      const tell = (event) => say({ watch: params.watch, event })
      tell(placed(params.tab))
      tell({ kind: "state", driver: tab.driver })
      return tell({
        kind: "frame",
        frame: 1,
        data: "/9j/",
        width: params.width,
        height: params.height,
      })
    }
    case "input": {
      if (watches.get(params.watch) !== params.tab)
        return say({
          id,
          refused: {
            code: "conflict",
            message: `The watch ${params.watch} is none of tab ${params.tab}'s.`,
          },
        })
      // A chooser "answered" was answered already, before it held a
      // file; one "gone" lost its field, which may hold them.
      const [first] = params.inputs
      // One of a page too busy to answer.
      if (first.chooser === "hang") return
      const refused =
        first.kind === "files" &&
        {
          answered: { code: "conflict", message: "Answered already." },
          gone: { code: "may_have_run", message: "The field is gone." },
        }[first.chooser]
      if (refused) return say({ id, refused })
      // Text goes in a field, and a copy takes what was typed there.
      for (const input of params.inputs) {
        // The pointer over this fake's link, at 5, 5, takes its shape,
        // for every watcher.
        if (input.kind === "pointer" && input.x === 5 && input.y === 5)
          tell(params.tab, { kind: "typing", on: true, pointer: "pointer" })
        if (input.kind === "text") {
          tab.typed = input.text
          tell(params.tab, { kind: "typing", on: true })
        }
        // An answer to the page's dialog: the page shows it, as this
        // fake says it, with who drives.
        if (input.kind === "dialog")
          tell(params.tab, {
            kind: "state",
            driver: null,
            dialog: {
              id: input.dialog,
              kind: "alert",
              message: "Hi",
              url: tab.url,
              default_prompt: "",
            },
          })
        if (input.kind === "key" && input.key === "c" && input.mods)
          say({
            watch: params.watch,
            event: { kind: "copied", text: tab.typed ?? "" },
          })
      }
      return ok(null)
    }
    case "close":
      closes(params.tab)
      return ok(null)
    case "where":
      return ok({ url: tab.url, profile: tab.profile })
    case "navigate":
      // An address that never answers: nor does the driver.
      if (params.to.includes("hang")) return
      tab.url = redirected(params.to)
      drive(params.tab, params, "Going there")
      tell(params.tab, placed(params.tab))
      changed()
      return ok(shown(params.tab))
    case "snapshot":
      // A page that takes the driver down with it.
      if (tab.url.includes("/die")) process.exit(1)
      // One that goes on by itself as it is read, to where `?then=` says.
      tab.url = redirected(tab.url, "then")
      return ok({
        url: tab.url,
        title: "Page",
        tree: '- button "Go" [ref=e2]',
        errors: [],
        dialog: null,
      })
    case "screenshot":
      return ok({
        tab: params.tab,
        url: tab.url,
        title: "Page",
        width: 2,
        height: 1,
        pictures: [{ mime: "image/jpeg", data: "/9j/" }],
      })
    case "act": {
      if (params.key === "Die") process.exit(1)
      // A key that ends the Chromium under the call: its tabs go with
      // it, and the driver runs on.
      if (params.key === "Crash") {
        for (const id of [...tabs.keys()]) closes(id)
        return none()
      }
      // A key whose page goes on, to where `?then=` says, before the call
      // comes, as the driver refuses it then.
      if (params.key === "Left") {
        tab.url = redirected(tab.url, "then")
        return refuses("conflict", "The page went to another address.")
      }
      // A key that closes its tab under the call.
      if (params.key === "Gone") {
        closes(params.tab)
        return none()
      }
      // A key whose page closes its tab a moment after: the call
      // answers, and the tab goes by itself.
      if (params.key === "Closes") {
        setTimeout(() => closes(params.tab), 50)
        return ok(shown(params.tab))
      }
      // A button that opens no file chooser, and one whose Agent is
      // told so late that the page may hold its files.
      if (params.ref === "none") {
        tab.url = redirected(tab.url, "then")
        return ok(shown(params.tab, { no_chooser: true }))
      }
      if (params.ref === "late")
        return refuses("may_have_run", "The page's file field is gone.")
      // A page that closes itself, as a picker's popup does.
      if (params.ref === "done") {
        const done = shown(params.tab)
        closes(params.tab, true)
        return ok(done)
      }
      // A link that opens a tab of its own.
      if (params.ref === "popup") {
        const opened = next++
        opens(opened, {
          opener: params.tab,
          url: "https://popup.test/",
          profile: tab.profile,
          project: tab.project,
          driver: null,
        })
        const seen = { id: opened, url: "https://popup.test/", title: "" }
        return ok(
          shown(params.tab, {
            opened: [{ ...seen, driven: false, lent: false, place: "machine" }],
          })
        )
      }
      // A link that takes its tab on, to where `?then=` says.
      if (params.ref === "then") tab.url = redirected(tab.url, "then")
      return ok(shown(params.tab))
    }
    case "wait_for":
      // A text that never comes, on a page that goes on meanwhile.
      if (params.text === "Never") {
        tab.url = redirected(tab.url, "then")
        return refuses("conflict", 'It did not show "Never".')
      }
      return ok(shown(params.tab))
    default:
      return say({
        id,
        refused: { code: "invalid", message: `No method "${method}".` },
      })
  }
})
