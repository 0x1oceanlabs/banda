/**
 * What a Person wrote to a Thread and has not sent yet, kept in this
 * window's storage, so it waits for them when they come back, as in T3
 * Code (ADR 0010, decision 7): its text, the images it carries, and the
 * comments on files' lines an App put in it (ADR 0034, decision 9). Every
 * Pane on the same Thread holds the same draft, in every window on the
 * device. Its text is written once typing stops, and before the window
 * closes (ADR 0015, decisions 4 and 5). It is kept whatever its machine
 * does: one of another machine's Thread stays while that machine is away
 * or not heard yet, and a new Thread's stays too, under a key its Pane's
 * args keep (#838).
 */
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import { newId, type ProjectId, Refused } from "@banda/contract"
import type { Image } from "@banda/contract/agents"
import { type Kept, kept as keptIn } from "@banda/ui/lib/kept"
import { placeIn } from "@banda/ui/lib/keys"
import type { ThreadArgs } from "../thread/session"
import type { Brought } from "./carry"
import type { Comment } from "./comments"
import { MOST_IMAGES } from "./images"
import type { MovesTo } from "./NewThread"

const PREFIX = "banda.agents.draft."
const heard = new Set<() => void>()
/** The drafts read so far, and all of them for a window whose storage
 * fails: kept until it closes. */
const here = new Map<string, string>()

function read(thread: string): string {
  if (!here.has(thread))
    try {
      here.set(thread, localStorage.getItem(PREFIX + thread) ?? "")
    } catch {
      here.set(thread, "")
    }
  return here.get(thread) ?? ""
}

/** The Threads whose drafts are typed but not yet written to storage,
 * each written once typing stops for {@link WAIT} ms, and all as the
 * window goes. */
const unwritten = new Map<string, number>()
const WAIT = 300

/** The Threads whose drafts the storage would not take: `here` alone has
 * them. */
const untaken = new Set<string>()

/** Has `thread`'s draft read as it is kept now: another window may have
 * changed it since this one read it. What only this one has stays. */
function readAgain(thread: string) {
  if (!unwritten.has(thread) && !untaken.has(thread)) here.delete(thread)
}

/** The new Threads' drafts whose keys their Panes' args do not keep yet,
 * each with how to keep it there, once something is written in it. */
const unkept = new Map<string, () => void>()

function written(key: string) {
  const keepKey = unkept.get(key)
  if (!keepKey) return
  unkept.delete(key)
  keepKey()
}

/** The key a Thread's draft is kept under: its own ID once it started; a
 * new Thread's `new-<id>`, by the `id` its Pane's args keep. */
export const draftKey = (thread: string | null, id: string) =>
  thread ?? `new-${id}`

/** The new Tasks' keys whose Tasks started, each with its Task's own, by
 * which their drafts are kept now ({@link starts}). */
const started = new Map<string, string>()

/** The key the draft of `thread` is kept under now. */
const at = (thread: string) => started.get(thread) ?? thread

function useAt(thread: string | null): string | null {
  const now = () => (thread === null ? null : at(thread))
  return useSyncExternalStore(listen, now, now)
}

/** The new Task whose draft is under `key` started as `task`: what the
 * draft holds yet, typed while its first message went, is the Task's own.
 * So is all still written under `key`, as an image that was on its way,
 * until a Pane takes that key for a new Task again (#4066). */
export function starts(key: string, task: string) {
  moves(key, task, carriedBy(key))
  started.set(key, task)
}

/** What the draft under `key` has of its Project's own, to be carried to
 * another's ({@link moves}). */
export const carriedBy = (key: string) => ({
  text: read(key),
  images: images.read()[key] ?? NONE,
})

/** The draft under `key` goes on under `to`, with `now` in place of what
 * its Project's was ({@link carriedBy}). */
export function moves(
  key: string,
  to: string,
  now: { text: string; images: readonly Image[] }
) {
  putBack(to, now.text, now.images)
  const said = comments.read()[key]
  if (said) changeList(comments, to, (all) => [...all, ...said])
  images.drop(key)
  comments.drop(key)
  keep(key, "")
}

/** A new Task's draft on its way to another Project (`carries.ts`): still
 * going; stayed, and why; or all it had is there, in the Project it goes
 * `to`, and what its Pane's args keep of the folder made for it. */
export type Going =
  | { is: "going" }
  /** Its Person adds a Project for it in the Banda menu; then, added. */
  | { is: "adding" }
  | { is: "added"; project: ProjectId; host?: string }
  | { is: "stayed"; why: string }
  | {
      is: "there"
      to: MovesTo
      brought: Brought
      keeps?: Partial<ThreadArgs>
    }
const ways = new Map<string, Going>()

/** Says how the draft under `key` goes; with none, that it goes nowhere. */
export function goes(key: string, how?: Going): void {
  if (how) ways.set(key, how)
  else if (!ways.delete(key)) return
  heard.forEach((hear) => hear())
}

/** The device's pages say to each other how a draft went. */
const pages =
  typeof BroadcastChannel === "undefined"
    ? undefined
    : new BroadcastChannel("banda.agents.draft-goes")
// A test's process ends though it listens, as Node's own channels let it.
;(pages as { unref?: () => void } | undefined)?.unref?.()
pages?.addEventListener(
  "message",
  ({ data }: MessageEvent<{ key: string; how: Going }>) =>
    answered(data.key, data.how)
)

/** Only the page whose Pane asked takes the answer. */
function answered(key: string, how: Going): boolean {
  const asked = how.is === "added" ? "adding" : "going"
  if (ways.get(key)?.is !== asked) return false
  goes(key, how)
  return true
}

/** Answers the Pane that said the draft under `key` is going how it went,
 * in whichever of the device's pages it is. */
export function answers(key: string, how: Going): void {
  if (!answered(key, how)) pages?.postMessage({ key, how })
}

/** How the draft under `key` goes, if it does, drawn again as it
 * changes. */
export const useGoing = (key: string): Going | undefined =>
  useSyncExternalStore(listen, () => ways.get(key))

/** Calls `keep` once something is first written in the draft under
 * `key`, as a new Thread's Pane then keeps its key in its args; returns
 * how to stop waiting for it. */
export function onFirstWrite(key: string, keep: () => void): () => void {
  unkept.set(key, keep)
  return () => {
    if (unkept.get(key) === keep) unkept.delete(key)
  }
}

/**
 * The key the draft of a Pane on `thread` is kept under: a started
 * Thread's own; a new Thread's by the id its args keep (`kept`), or one
 * made here, which `keep` hands its args as something is first written in
 * it, so the draft is there after a restart (#838). Its Send stays off
 * while its machine is away (ADR 0105, Q1): its words wait here.
 */
export function useDraftKey(
  thread: string | null,
  kept: string | undefined,
  keep: (id: string) => void
): string {
  const [made] = useState(newId)
  const id = kept ?? made
  const key = draftKey(thread, id)
  const keepNow = useRef(keep)
  useLayoutEffect(() => {
    keepNow.current = keep
  })
  useEffect(() => {
    if (thread !== null || kept !== undefined) return
    return onFirstWrite(key, () => keepNow.current(id))
  }, [thread, kept, key, id])
  useEffect(() => {
    if (thread === null && started.delete(key)) heard.forEach((hear) => hear())
  }, [thread, key])
  return key
}

function keep(thread: string, text: string) {
  if (text) written(thread)
  here.set(thread, text)
  clearTimeout(unwritten.get(thread))
  unwritten.set(
    thread,
    window.setTimeout(() => write(thread), WAIT)
  )
  heard.forEach((hear) => hear())
}

function write(thread: string) {
  clearTimeout(unwritten.get(thread))
  unwritten.delete(thread)
  const text = here.get(thread) ?? ""
  try {
    if (text) localStorage.setItem(PREFIX + thread, text)
    else localStorage.removeItem(PREFIX + thread)
    untaken.delete(thread)
  } catch {
    untaken.add(thread)
  }
}

if (typeof window !== "undefined")
  window.addEventListener("pagehide", () => {
    for (const thread of [...unwritten.keys()]) write(thread)
  })

function listen(hear: () => void): () => void {
  if (heard.size === 0) [...here.keys()].forEach(readAgain)
  heard.add(hear)
  // Another window on the same storage changed a draft.
  const elsewhere = (event: StorageEvent) => {
    if (!event.key?.startsWith(PREFIX)) return
    const thread = event.key.slice(PREFIX.length)
    // What is typed here, not yet written, is newer.
    if (unwritten.has(thread)) return
    untaken.delete(thread)
    here.delete(thread)
    hear()
  }
  window.addEventListener("storage", elsewhere)
  return () => {
    heard.delete(hear)
    window.removeEventListener("storage", elsewhere)
  }
}

/** The composer's text for `thread`, kept as its draft (`useDraftKey`);
 * with none, only while its Pane is open. */
export function useDraft(
  thread: string | null
): [string, React.Dispatch<React.SetStateAction<string>>] {
  const [unstarted, setUnstarted] = useState("")
  const kept = useSyncExternalStore(
    listen,
    () => (thread === null ? "" : read(at(thread))),
    () => ""
  )
  if (thread === null) return [unstarted, setUnstarted]
  return [
    kept,
    (next) => {
      const key = at(thread)
      keep(key, typeof next === "function" ? next(read(key)) : next)
    },
  ]
}

/** A list a draft carries besides its text, kept in this window's
 * storage under `key`. */
function draftList<T>(key: string) {
  return keptIn(key, (value): value is T[] => Array.isArray(value))
}

const NONE: never[] = []
const images = draftList<Image>("banda.agents.draft-images")
const comments = draftList<Comment>("banda.agents.draft-comments")

/** Changes what `store` keeps for `thread`'s draft. */
function changeList<T>(
  store: Kept<T[]>,
  thread: string,
  to: (all: T[]) => T[]
) {
  const key = at(thread)
  const next = to(store.read()[key] ?? NONE)
  if (next.length > 0) {
    written(key)
    store.put(key, next)
  } else store.drop(key)
}

/** What `store` keeps for `thread`'s draft, in the order it was added,
 * and how to change it; with none, only while its Pane is open. */
function useDraftList<T>(
  store: Kept<T[]>,
  thread: string | null
): [T[], (to: (all: T[]) => T[]) => void] {
  const [unstarted, setUnstarted] = useState<T[]>(NONE)
  const all = store.use()
  const now = useAt(thread)
  const change = useCallback(
    (to: (all: T[]) => T[]) => {
      if (thread === null) setUnstarted(to)
      else changeList(store, thread, to)
    },
    [store, thread]
  )
  return [now === null ? unstarted : (all[now] ?? NONE), change]
}

/** Whether an image a draft carries is gone for good, as its engine says
 * it has none: it leaves the draft. One whose machine does not answer, as
 * one away or not heard yet since a restart, stays (#838). */
export const imageGone = (error: unknown) =>
  error instanceof Refused && error.refusal.code === "not_found"

/** The images the engine keeps for `thread`'s draft, and how to change
 * them. Each waits in the engine as long as an image no message took
 * (ADR 0015, decision 5). */
export function useDraftImages(thread: string | null) {
  return useDraftList(images, thread)
}

/** The comments on files' lines `thread`'s draft carries, and how to
 * change them (ADR 0034, decision 9). */
export function useDraftComments(thread: string | null) {
  return useDraftList(comments, thread)
}

/** Whether the draft under `key` holds an image or a comment. */
const holdsMore = (key: string): boolean =>
  (images.read()[key]?.length ?? 0) > 0 ||
  (comments.read()[key]?.length ?? 0) > 0

/** Whether `thread`'s draft holds a message to send: text, an image, or
 * a comment. */
export function drafted(thread: string): boolean {
  return read(thread).trim() !== "" || holdsMore(thread)
}

/** The text of `thread`'s draft where it is a number alone, 1 to 9, with
 * no image or comment: it may mark a Question's answer (#5759). Empty for
 * any other. */
export function numberIn(thread: string): string {
  const key = at(thread)
  const text = read(key)
  return placeIn(text) >= 0 && !holdsMore(key) ? text : ""
}

/** {@link numberIn}, drawn again as it changes, not with each letter. */
export function useNumberIn(thread: string | null): string {
  images.use()
  comments.use()
  const now = () => (thread === null ? "" : numberIn(thread))
  return useSyncExternalStore(listen, now, () => "")
}

/** Takes the number out of `thread`'s draft: it was an answer's. */
export function takeNumber(thread: string): void {
  if (numberIn(thread)) keep(at(thread), "")
}

/** What goes as the Tasks `threads` do, in words: how many, and how many
 * hold a message on this device that was not sent, as "3 Tasks, one with
 * an unsent message" (#3970). */
export function goingWith(threads: readonly string[]): string {
  const tasks = `${threads.length} ${threads.length === 1 ? "Task" : "Tasks"}`
  threads.forEach(readAgain)
  images.readAgain()
  comments.readAgain()
  const unsent = threads.filter(drafted).length
  if (unsent === 0) return tasks
  if (threads.length === 1) return `${tasks} with an unsent message`
  return unsent === 1
    ? `${tasks}, one with an unsent message`
    : `${tasks}, ${unsent} with unsent messages`
}

/** Whether `thread`'s draft holds `text` already, as words an App asked
 * for once: asked again, they are not written twice. */
export function holds(thread: string, text: string): boolean {
  return read(thread).includes(text)
}

/** Puts a message that was not sent back into `thread`'s draft: its
 * `text` above anything new there, after a blank line, and its `carried`
 * images after those there, as many as fit; so nothing is lost and
 * nothing goes by itself (ADR 0105, Q5). */
export function putBack(
  thread: string,
  text: string,
  carried: readonly Image[] = []
): void {
  if (text !== "") {
    const key = at(thread)
    readAgain(key)
    const now = read(key)
    keep(key, now.trim() === "" ? text : `${text}\n\n${now}`)
  }
  if (carried.length === 0) return
  changeList(images, thread, (all) =>
    [
      ...all,
      ...carried.filter((one) => !all.some((k) => k.id === one.id)),
    ].slice(0, MOST_IMAGES)
  )
}
