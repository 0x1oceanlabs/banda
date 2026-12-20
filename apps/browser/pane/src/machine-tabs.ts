/**
 * The machine's tabs of a Project, as its machine lists them (ADR 0132,
 * decision 1), each with who drives it and what waits for the Person
 * there: which of a Task's tabs live there, and how many there are. Its
 * machine says the list as it changes, on the stream `browser.following`
 * (#2030): one stream a Project while anything here follows it, and none
 * otherwise. A machine with no such stream, as an older build, is asked
 * with `browser.tabs` as before: when something asks, and again when a
 * tab opened or a watch ended. One that refused that read too, as one
 * with no browser part, is not asked again for what follows it within
 * `REASK` (#4710).
 */
import type { Engine, ProjectId } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import { useEffect, useSyncExternalStore } from "react"

/** The stream a Project's list comes on. */
type Stream = {
  engine: Engine
  stop: () => void
  /** It said a list: the list is its own, and no read is needed. */
  said: boolean
  /** Its machine ended or refused it: the list is read as before. */
  over: boolean
  /** The page icons it said, by their keys: it says each once (#4349). */
  icons: Map<string, string>
  /** When its machine refused a read last, in ms since the epoch. */
  refused?: number
}

type Kept = {
  tabs: readonly SeenTab[]
  /** The tabs lent from the window that an Agent's Task asks a site
   * for, as the stream says them (#3027). */
  lent: readonly SeenTab[]
  listening: Set<() => void>
  reading: Promise<readonly SeenTab[]> | null
  /** How many follow the list now. */
  followers: number
  stream: Stream | null
}

const NONE: readonly SeenTab[] = []
/** How long, in ms, what follows a Project does not read the tabs of a
 * machine that refused its stream and its read: one with no browser part
 * refuses them each time, and one away may answer again (#4710). */
const REASK = 30_000
const kept = new Map<ProjectId, Kept>()

function of(project: ProjectId): Kept {
  let one = kept.get(project)
  if (!one) {
    one = {
      tabs: NONE,
      lent: NONE,
      listening: new Set(),
      reading: null,
      followers: 0,
      stream: null,
    }
    kept.set(project, one)
  }
  return one
}

const machines = (tabs: readonly SeenTab[]) =>
  tabs.filter((tab) => tab.place === "machine")

/** Keeps `tabs` as the list, and those `lent` that ask, and says so
 * where either differs. */
function put(
  one: Kept,
  tabs: readonly SeenTab[],
  lent: readonly SeenTab[] = one.lent
): void {
  const same = (a: readonly SeenTab[], b: readonly SeenTab[]) =>
    a === b || JSON.stringify(a) === JSON.stringify(b)
  const [sameTabs, sameLent] = [same(tabs, one.tabs), same(lent, one.lent)]
  if (sameTabs && sameLent) return
  if (!sameTabs) one.tabs = tabs
  if (!sameLent) one.lent = lent
  for (const heard of [...one.listening]) heard()
}

/** `tabs` as a stream that says each page icon once said them, each with
 * its icon: one said now is kept in `icons` by its key, and one said
 * before is given back from there (#4349). A key no tab names is
 * forgotten, as the engine forgets it and says its icon again. A machine
 * older than that names no key, and says each icon each time. */
export function iconed(
  tabs: readonly SeenTab[],
  icons: Map<string, string>
): SeenTab[] {
  const named = new Set(tabs.map((tab) => tab.icon_key))
  for (const key of icons.keys()) if (!named.has(key)) icons.delete(key)
  return tabs.map((tab) => {
    if (!tab.icon_key) return tab
    if (tab.icon) {
      icons.set(tab.icon_key, tab.icon)
      return tab
    }
    const icon = icons.get(tab.icon_key)
    return icon ? { ...tab, icon } : tab
  })
}

/** Whether the list comes on its stream now. */
const streams = (one: Kept) =>
  one.stream !== null && one.stream.said && !one.stream.over

/**
 * Follows the machine's tabs of `project` on `engine` until the return
 * is called: the first to follow opens the stream, and the last to go
 * ends it, unless another follows at once, as one Task shown in place
 * of another.
 */
export function followMachineTabs(
  engine: Engine,
  project: ProjectId
): () => void {
  const one = of(project)
  one.followers += 1
  if (one.stream?.engine !== engine) {
    one.stream?.stop()
    put(one, one.tabs, NONE)
    const stream: Stream = {
      engine,
      stop: () => {},
      said: false,
      over: false,
      icons: new Map(),
    }
    one.stream = stream
    stream.stop = engine.stream(
      project,
      "browser.following",
      { once: true },
      (said) => {
        if (one.stream !== stream) return
        stream.said = true
        stream.over = false
        const tabs = iconed(said, stream.icons)
        put(
          one,
          machines(tabs),
          tabs.filter((tab) => tab.place === "window" && tab.question)
        )
      },
      () => {
        if (one.stream !== stream) return
        // Its machine has no such stream, or ended it.
        stream.over = true
        put(one, one.tabs, NONE)
        void readMachineTabs(engine, project)
      }
    )
  } else if (one.stream.over && Date.now() >= (one.stream.refused ?? 0) + REASK)
    void readMachineTabs(engine, project)
  let gone = false
  return () => {
    if (gone) return
    gone = true
    one.followers -= 1
    queueMicrotask(() => {
      if (one.followers > 0 || !one.stream) return
      one.stream.stop()
      put(one, one.tabs, NONE)
      one.stream = null
    })
  }
}

/** Reads the machine's tabs of `project` again, one read at a time; a
 * machine that refuses, as one from before it had any, has none. While
 * the list comes on its stream nothing is read: it is the stream's. */
export function readMachineTabs(
  engine: Engine,
  project: ProjectId
): Promise<readonly SeenTab[]> {
  const one = of(project)
  if (streams(one)) return Promise.resolve(one.tabs)
  one.reading ??= engine
    .call("browser.tabs", {}, { project })
    .then(
      (tabs) => {
        if (one.stream) one.stream.refused = undefined
        return machines(tabs)
      },
      () => {
        if (one.stream) one.stream.refused = Date.now()
        return NONE
      }
    )
    .then((tabs) => {
      one.reading = null
      // A list the stream said meanwhile is the newer one.
      if (!streams(one)) put(one, tabs)
      return one.tabs
    })
  return one.reading
}

/** Hears each change of `project`'s lists, for `useSyncExternalStore`. */
const subscribe = (project: ProjectId) => (heard: () => void) => {
  const { listening } = of(project)
  listening.add(heard)
  return () => {
    listening.delete(heard)
  }
}

/** The machine's tabs of `project`, followed while this is drawn and
 * drawn again as they change. */
export function useMachineTabs(
  engine: Engine,
  project: ProjectId
): readonly SeenTab[] {
  useEffect(() => followMachineTabs(engine, project), [engine, project])
  return useSyncExternalStore(subscribe(project), () => of(project).tabs)
}

/**
 * The tab lent from this window whose page is `contents` (its web
 * contents' ID), as the machine of `project` says it while an Agent's
 * Task asks the Person for its site there (#3027): its Agent, the site
 * and the Question. None while nothing asks, or no list is followed.
 */
export function lentAsk(
  project: ProjectId,
  contents: number | null
): SeenTab | undefined {
  if (contents === null) return undefined
  return of(project).lent.find((tab) => tab.id === contents)
}

/** `lentAsk`, drawn again as it changes. */
export function useLentAsk(
  project: ProjectId,
  contents: number | null
): SeenTab | undefined {
  return useSyncExternalStore(subscribe(project), () =>
    lentAsk(project, contents)
  )
}
