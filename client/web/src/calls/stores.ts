/**
 * What the Window keeps outside React for its parts to read by selector
 * (ADR 0087, decision 5; ADR 0088, decision 7): the items, what the Apps
 * list now, and the calls, what calls the Person. The Watches feed them,
 * until `item@1` and `call@1` do (E8b), so a list that changes draws again
 * only what reads the part of it that changed, never the whole Window. One
 * pair for each Window. Each host's Watches say what it lists apart, this
 * machine's and each other's in `hosts.toml` (ADR 0081, decision 4): the
 * stores keep what each said last, and hold all of it merged, so a reader
 * hears each change once. Pure but for React's context, so plain tests
 * cover it.
 */
import { createContext, useCallback, useContext } from "react"
import type { ProjectId } from "@banda/contract"
import { loudest, works } from "@banda/ui/components/banda-mark"
import { type Readable, sameData, Store, useStore } from "@banda/core/react"
import {
  type Attention,
  type Call,
  type Left,
  type Listed,
  type Lists,
  type PaneState,
  QUIET,
} from "@banda/ui/pane"
import { atRest, attentionOf, callsOf } from "@banda/ui/status"
import { nextWake, wakeAfter } from "./later"

/** What calls the Person now. */
export type Calls = {
  /** The loudest mark of what is not put away, and how many are the
   * Person's turn: the bar's Mark (`attentionOf`). */
  attention: Attention
  /** The clock Laters are read by (ADR 0074): it moves only as the next
   * one wakes by its time. */
  now: number
  /** Every App's Calls, the Inbox, in no order: the sidebar's
   * `sidebarOf` orders them. One put off calls no one while it sleeps. */
  list: readonly Call[]
}

export type Stores = {
  /** The Tasks the Apps list. */
  items: Store<Lists>
  /** What the Apps list that is no Task (`Listed.task`): the open Panes
   * that call, as a terminal (ADR 0161). Only the calls read it, so
   * nothing that lists Tasks takes one. */
  panes: Store<Lists>
  calls: Store<Calls>
  /** The Arcs' unread messages of every list the items hold, added as
   * the lists are joined (ADR 0187, decision 8). */
  arcs: Store<ArcsSum>
  /** The Tasks each host's Watches listed last, by its name, this
   * machine's as `HERE`: `items` merges them. */
  hosts: Map<string, Lists>
  /** What each host's lists said of their Arcs' unread messages last,
   * by Project (`Report.arcs`): `arcs` adds them. */
  sums: Map<string, Sums>
  /** What each host's Watches listed last that is no Task, so no reader
   * of a host's Tasks counts it: `panes` merges them. None of a host out
   * of reach, whose Panes no look reaches. */
  beside: Map<string, Lists>
  /** The other hosts whose rows stand marked as last heard (`markAway`),
   * all or some, until their Watches have listed each again. */
  away: Set<string>
  /** What left a Project for another, as its Watch said, until the
   * Window put the Panes that showed it again there (`window/moved.ts`). */
  moved: Store<readonly Moved[]>
}

/** The Arcs' unread messages together, as the engines counted them: the
 * Window adds its lists' sums and counts no message. `partial` where a
 * sum is not known, so the whole is at least `unread`: a list of an
 * engine from before says none, and a host out of reach whose list holds
 * an Arc may have more by now. */
export type ArcsSum = { unread: number; partial: boolean }

/** Each Project's Arcs' sum as one host's lists said it; none for a
 * Project whose list said none. */
export type Sums = Readonly<Partial<Record<ProjectId, number>>>

const NO_ARCS: ArcsSum = { unread: 0, partial: false }

/** A thing an App listed in `from` that moved to the Project `to`, and
 * when the Window heard of it, in ms. */
export type Moved = Left & { from: ProjectId; heard: number }

/** Whether `it`, of the Task and the Project `was` left for, is another
 * leave after it: one that came back and left again. An engine from
 * before says no time, so its are the same one. */
export function leftAgain(was: Left, it: Left): boolean {
  return was.at !== undefined && it.at !== undefined && it.at > was.at
}

/** Keeps what `left` the Project `from`, for the Window to follow. */
export function takeLeft(
  stores: Stores,
  from: ProjectId,
  left: readonly Left[],
  heard = Date.now()
): void {
  // One it waits for already is not kept twice: a list read again says
  // each anew. One that left again since is waited for anew, in its place,
  // and never one from before it.
  const all = [...stores.moved.get()]
  let taken = false
  for (const it of left) {
    const i = all.findIndex(
      (one) => one.item === it.item && one.from === from && one.to === it.to
    )
    const was = all[i]
    if (was && !leftAgain(was, it)) continue
    const one = { ...it, from, heard }
    if (was) all[i] = one
    else all.push(one)
    taken = true
  }
  if (taken) stores.moved.set(all)
}

/** This machine, as the stores name the host of what it lists: a name
 * `hosts.toml` keeps for Banda's own. */
export const HERE = "this"

export function newStores(now = Date.now()): Stores {
  return {
    items: new Store<Lists>({}),
    panes: new Store<Lists>({}),
    calls: new Store<Calls>({ attention: QUIET, now, list: [] }),
    arcs: new Store<ArcsSum>(NO_ARCS),
    hosts: new Map(),
    sums: new Map(),
    beside: new Map(),
    away: new Set(),
    moved: new Store<readonly Moved[]>([]),
  }
}

/**
 * `now`, with what did not change since `was` kept as it was: each
 * Listed, by its id, and each Project's list. A Watch says its whole list
 * again for any change in it, so a reader that selects one Listed is
 * drawn again only when that one changes.
 */
export function keptLists(was: Lists, now: Lists): Lists {
  let same = Object.keys(was).length === Object.keys(now).length
  const kept: Record<ProjectId, readonly Listed[]> = {}
  for (const [key, listed] of Object.entries(now)) {
    const project = key as ProjectId
    const before = was[project]
    const byId = new Map(before?.map((one) => [one.id, one]))
    let unchanged = before?.length === listed.length
    const each = listed.map((one, i) => {
      const old = byId.get(one.id)
      const keep = old && sameData(old, one) ? old : one
      if (keep !== before?.[i]) unchanged = false
      return keep
    })
    kept[project] = before && unchanged ? before : each
    if (kept[project] !== before) same = false
  }
  return same ? was : kept
}

/** What each host listed, by its name, this machine's first. */
function inOrder(hosts: ReadonlyMap<string, Lists>): [string, Lists][] {
  const here = hosts.get(HERE)
  return [
    ...(here ? [[HERE, here] as [string, Lists]] : []),
    ...[...hosts].filter(([name]) => name !== HERE),
  ]
}

/** A Project's list as the first host that lists it has it. */
type First = [host: string, project: ProjectId, listed: readonly Listed[]]

/** Each Project's list as the first host that lists it has it, this
 * machine's before any other, with that host's name. */
function firstLists(hosts: ReadonlyMap<string, Lists>): First[] {
  const first = new Map<string, First>()
  for (const [host, lists] of inOrder(hosts))
    for (const [project, listed] of Object.entries(lists))
      if (!first.has(project))
        first.set(project, [host, project as ProjectId, listed])
  return [...first.values()]
}

/** Every host's lists as one (`firstLists`). */
function mergedLists(hosts: ReadonlyMap<string, Lists>): Lists {
  return Object.fromEntries(
    firstLists(hosts).map(([, project, listed]) => [project, listed])
  )
}

/**
 * The Arcs' sum of the lists the items hold (`mergedLists`): each
 * Project's as the host whose list is drawn said it, added. The engines
 * counted; this adds, and says where the whole is not known: a list of
 * Tasks that said no sum, as an engine's from before (one with no Task
 * yet, as before its Tasks are read, has no Arc to miss), and a host out
 * of reach whose list holds an Arc, which may have been written to since.
 */
function arcsIn({ hosts, sums }: Stores): ArcsSum {
  let unread = 0
  let partial = false
  for (const [host, project, listed] of firstLists(hosts)) {
    const said = sums.get(host)?.[project]
    unread += said ?? 0
    partial ||= listed.some((one) => one.away)
      ? listed.some((one) => one.arc !== undefined)
      : said === undefined && listed.some((one) => one.task !== false)
  }
  return { unread, partial }
}

/** Takes what host `host`'s Watches list now: the items hold it with
 * every other host's, another host's marked as that host's (`onHost`).
 * `sums` is what its lists said of their Arcs (`Report.arcs`). The
 * Watches say theirs one by one: a Project's Tasks that stand as last
 * heard (`markAway`) stand whole, with their sum, while the Watch of one
 * of them is `silent`, so a host that breaks off again before it spoke
 * loses none. */
export function takeLists(
  stores: Stores,
  lists: Lists,
  host = HERE,
  sums: Sums = {},
  silent: (project: ProjectId, row: Listed) => boolean = () => false
): void {
  const placed = host === HERE ? lists : onHost(lists, host)
  // The Tasks, and apart what is none (`Listed.task`): each Project in
  // both, so both are the same host's.
  const tasks: Record<ProjectId, readonly Listed[]> = {}
  const rest: Record<ProjectId, readonly Listed[]> = {}
  for (const [key, listed] of Object.entries(placed)) {
    tasks[key as ProjectId] = listed.filter((one) => one.task !== false)
    rest[key as ProjectId] = listed.filter((one) => one.task === false)
  }
  const arcs = { ...sums }
  let stands = false
  for (const [key, listed] of Object.entries(stores.hosts.get(host) ?? {})) {
    const project = key as ProjectId
    if (!listed.some((row) => row.away && silent(project, row))) continue
    stands = true
    tasks[project] = listed
    arcs[project] = stores.sums.get(host)?.[project]
  }
  stores.hosts.set(host, tasks)
  stores.sums.set(host, arcs)
  stores.beside.set(host, rest)
  if (!stands) stores.away.delete(host)
  merge(stores)
}

/** The items again, as every host listed last, and what is no Task
 * first, so what hears the items reads both new. */
function merge(stores: Stores): void {
  const { items, panes, hosts, beside } = stores
  // Before the items, so what hears them reads the sum new too.
  const arcs = arcsIn(stores)
  if (!sameData(stores.arcs.get(), arcs)) stores.arcs.set(arcs)
  // Only the Projects where one calls, so lists of Tasks alone change
  // nothing here, and the calls are told of once.
  const calling = Object.fromEntries(
    Object.entries(mergedLists(beside)).filter(([, listed]) => listed.length)
  )
  panes.set(keptLists(panes.get(), calling))
  items.set(keptLists(items.get(), mergedLists(hosts)))
}

/**
 * Marks what each host of `names` listed last as out of the Window's
 * reach (`Listed.away`, ADR 0098, decision 18): it stands as it was, where
 * it was, until that host's Watches list again, which takes the mark off
 * (`takeLists`). So what changed there meanwhile comes in one list, as
 * the host is heard again, never as news one by one. A host with no list
 * yet has nothing to mark. `mark.unfit`: its engine said what this window
 * cannot read (`Listed.unfit`, #2026), marked even where it was away.
 */
export function markAway(
  stores: Stores,
  names: readonly string[],
  mark: Pick<Listed, "unfit"> = {}
): void {
  let marked = false
  for (const name of names) {
    const said = stores.hosts.get(name)
    if (name === HERE || !said) continue
    stores.away.add(name)
    stores.hosts.set(name, withAll(said, { away: true, ...mark }))
    // A Pane that called there calls no one meanwhile: no look reaches
    // it, so nothing could take its call back.
    stores.beside.delete(name)
    marked = true
  }
  if (marked) merge(stores)
}

/**
 * Takes what this device kept of host `host`'s lists (`as-of.ts`), where
 * the Window has none of it yet, as it starts: they stand marked as last
 * heard, as an away host's do (`markAway`), until that host's Watches
 * list again. Where the host listed already, what it said stays.
 */
export function seedLists(stores: Stores, lists: Lists, host: string): void {
  if (host === HERE || stores.hosts.has(host)) return
  stores.hosts.set(host, onHost(lists, host))
  markAway(stores, [host])
}

/** What host `host` lists, each marked as that host's (`Listed.host`, ADR
 * 0081), so a notice and the Banda menu name the machine. Its Panes and
 * its toasts' answers name no host: a row, a call or the Banda menu opens
 * it there, and an answer's action sends it there, by its Project, as the
 * directory places it (ADR 0106, decision 1), never to this machine's
 * engine. */
const onHost = (lists: Lists, host: string) => withAll(lists, { host })

/** `lists`, each Listed with `more`. */
function withAll(lists: Lists, more: Partial<Listed>): Lists {
  const placed: Record<ProjectId, readonly Listed[]> = {}
  for (const [project, listed] of Object.entries(lists))
    placed[project as ProjectId] = listed.map((one) => ({ ...one, ...more }))
  return placed
}

/** Lets go of what host `host` listed, as the Window no longer shows its
 * rows. */
export function dropHost(stores: Stores, host: string): void {
  if (host === HERE || !stores.hosts.has(host)) return
  takeLists(stores, {}, host)
  stores.hosts.delete(host)
  stores.sums.delete(host)
  stores.beside.delete(host)
}

/** What this machine lists, without the other hosts': what Quit and a
 * restart stop. */
export function ownLists({ hosts }: Stores): Lists {
  return hosts.get(HERE) ?? NO_LISTS
}

const NO_LISTS: Lists = {}

/**
 * Keeps the calls following the items and the Later clock: worked out
 * again as the lists change and as the next Later wakes by its time, and
 * only then: a Task's engine says when it is stuck. The calls are
 * set anew after every change of the items, so what reads both may listen
 * to the calls alone, and hears once, with both new. A Pane that calls
 * and is no Task calls as one: the bar's Mark shows it among the loudest
 * (ADR 0161, decision 6), and its count stays the Tasks'. Returns how to
 * stop.
 */
export function followCalls({ items, panes, calls }: Stores): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined
  const work = (now: number) => {
    clearTimeout(timer)
    const lists = items.get()
    // The bar's Mark stays the same object while it says the same, so
    // the bar is not drawn again for each change of the lists.
    const was = calls.get().attention
    const tasks = attentionOf(lists, now)
    const beside = callsOf(panes.get(), now)
    const attention = {
      ...tasks,
      mark: loudest([tasks.mark, ...beside.map((call) => call.chime)]),
    }
    calls.set({
      now,
      list: [...callsOf(lists, now), ...beside],
      attention:
        was.mark === attention.mark && was.waiting === attention.waiting
          ? was
          : attention,
    })
    const next = nextWake(lists, now)
    if (next !== undefined)
      timer = setTimeout(() => work(Date.now()), wakeAfter(next))
  }
  work(calls.get().now)
  const again = () => work(calls.get().now)
  const stops = [items.subscribe(again), panes.subscribe(again)]
  return () => {
    for (const stop of stops) stop()
    clearTimeout(timer)
  }
}

/**
 * What every App lists, as code outside React reads it
 * (`WindowApi.items`): its listeners hear each change of the lists, and
 * a put-off Thread waking, which changes what calls (ADR 0074).
 */
export function itemsOf({ items, calls }: Stores): Readable<Lists> {
  return {
    get: items.get,
    subscribe: (listener) => {
      let now = calls.get().now
      const stopItems = items.subscribe(listener)
      const stopCalls = calls.subscribe(() => {
        if (calls.get().now === now) return
        now = calls.get().now
        listener()
      })
      return () => {
        stopItems()
        stopCalls()
      }
    },
  }
}

/** What calls the Person now, as code outside React reads it
 * (`WindowApi.calls`): heard after each change of the items, with what
 * calls and the items both new. */
export const callingOf = ({ calls }: Stores): Readable<readonly Call[]> => ({
  get: () => calls.get().list,
  subscribe: calls.subscribe,
})

/** What `project`'s Apps list as `thing` in `lists`, if they list it. */
export function itemIn(
  lists: Lists,
  project: ProjectId,
  thing: string
): Listed | undefined {
  return lists[project]?.find((listed) => listed.id === thing)
}

/** What a Pane shows, as its App lists it in `lists`. */
export function listedIn(
  lists: Lists,
  entry: { project: ProjectId; pane: PaneState },
  shows: (pane: PaneState) => string | null
): Listed | undefined {
  const thing = shows(entry.pane)
  return thing ? itemIn(lists, entry.project, thing) : undefined
}

/** How many of what the Apps list work now: the Agents at work, Later or
 * archived as well, as Quit stops them all (not where they stand). */
export function workingIn(lists: Lists): number {
  return Object.values(lists)
    .flat()
    .filter(
      // One that asks while its sub-agents or its Crew work on still works
      // (ADR 0103, decision 19).
      (listed) =>
        works(listed.mark) ||
        (listed.subagents?.working ?? 0) > 0 ||
        listed.crew !== undefined
    ).length
}

/** How many Agents work on this machine now: those Quit and a restart
 * stop, and no other host's. */
export function workingHere(stores: Stores): number {
  return workingIn(ownLists(stores))
}

/** The Projects whose lists came and hold no Thread but archived ones at
 * rest: their workspace, kept while they had Threads, goes (ADR 0102,
 * decision 2). A Project whose lists have not come yet is in none of
 * them. */
export function threadlessIn(lists: Lists): ProjectId[] {
  return Object.entries(lists)
    .filter(([, listed]) => listed.every((one) => one.archived && atRest(one)))
    .map(([project]) => project as ProjectId)
}

/** The Window's stores, for its parts drawn inside it; elsewhere, as in a
 * popped-out window, empty ones. */
export const StoresContext = createContext<Stores>(newStores())

/** `select` of what the Apps list now, drawn again only as it changes. */
export function useItems<S>(
  select: (lists: Lists) => S,
  equal?: (a: S, b: S) => boolean
): S {
  return useStore(useContext(StoresContext).items, select, equal)
}

/** `select` of what calls now, drawn again only as it changes. */
export function useCalls<S>(
  select: (calls: Calls) => S,
  equal?: (a: S, b: S) => boolean
): S {
  return useStore(useContext(StoresContext).calls, select, equal)
}

const every = (lists: Lists) => lists

/** What every App lists now, drawn again as any list changes. */
export function useLists(): Lists {
  return useItems(every)
}

const whole = (arcs: ArcsSum) => arcs

/** The Arcs' unread messages together, drawn again as the sum changes. */
export function useArcs(): ArcsSum {
  return useStore(useContext(StoresContext).arcs, whole)
}

/** How many Agents work on this machine now, drawn again as it changes. */
export function useWorkingHere(): number {
  const stores = useContext(StoresContext)
  const select = useCallback(() => workingHere(stores), [stores])
  return useStore(stores.items, select)
}

/** The bar's Mark: what calls the Person, and how many things wait. */
export const barAttention = (calls: Calls) => calls.attention

/** The Later clock. */
export const nowOf = (calls: Calls) => calls.now

/** The Later clock, as where a Thread stands is read by it: it moves
 * only as the next Later wakes by its time. */
export function useLaterClock(): number {
  return useCalls(nowOf)
}
