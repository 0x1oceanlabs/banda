/**
 * A file the Person edits in Files (ADR 0073, decision 8), kept while the
 * window runs, one for each file however many Panes show it: what the
 * disk holds, the Person's text not saved yet, and its saves.
 *
 * A save goes 500 ms after typing stops, at once when asked, and as the
 * last Pane of the file lets go of it; one at a time and in order, each
 * over the hash its text was made from. When the disk moves under text
 * not saved, nothing is written over it: the draft says so and keeps the
 * Person's text, until they take the disk's or keep theirs. A change on
 * disk under no unsaved text is taken as it is. Pure of React and the
 * engine, so plain tests cover it.
 */
import type { Participant } from "@banda/contract"
import type { Written } from "@banda/contract/files"
import { Unreachable } from "@banda/contract"
import { problem } from "@banda/ui/lib/words"

/** How long typing rests before it is saved, in ms. */
export const WAIT = 500

/** A file's text on disk, and its hash; null when it is gone. */
export type Disk = { text: string; hash: string } | null

/** The disk moved under the Person's text. */
export type Moved = {
  /** Its hash now; none when it is gone. */
  hash: string | null
  /** When it was found, in ms since the epoch. */
  at: number
  /** Who wrote it, when the engine knows. */
  by?: Participant
}

export type DraftState = {
  /** What the disk holds, as read last; undefined before the first read. */
  disk: Disk | undefined
  /** The text known to be on disk at `base`: read, or saved. */
  held: string
  /** The hash of `held`, which the next save is made over; null for a
   * file that is not there. */
  base: string | null
  /** How many times the disk's text was taken for the Person's: an
   * editor drawn starts again from it. */
  taken: number
  /** The Person's text, while it is not saved. */
  mine: string | null
  /** A save is under way. */
  saving: boolean
  /** When a save last landed, in ms since the epoch. */
  saved: number | null
  moved: Moved | null
  /** Why the last save failed, when the disk did not move. */
  failed: string | null
  /** How many times the disk is to be read again: once after each save,
   * as a read that came meanwhile may be from before it. */
  reads: number
}

/** Writes `text` over `base`, as `files.write` does. */
export type Write = (text: string, base: string | null) => Promise<Written>

/** The Person's text now, saved or not. */
export function textOf(state: DraftState): string {
  return state.mine ?? state.held
}

/** Why a save failed, in the words the bar puts after "Not saved:". A
 * machine that is away is named as its pill names it: the text stays,
 * and goes with the next keystroke or Save once it is back (ADR 0106,
 * decision 5). */
function failedWords(error: unknown): string {
  return error instanceof Unreachable && !error.may_have_run
    ? error.message
    : problem(error, "the save")
}

export class Draft {
  #state: DraftState = {
    disk: undefined,
    held: "",
    base: null,
    taken: 0,
    mine: null,
    saving: false,
    saved: null,
    moved: null,
    failed: null,
    reads: 0,
  }
  #timer: ReturnType<typeof setTimeout> | undefined
  /** A save is owed as soon as the one under way lands. */
  #due = false
  #write: Write
  readonly #changed: () => void
  readonly #now: () => number

  constructor(options: {
    write: Write
    /** Hears each change of its state. */
    changed: () => void
    now?: () => number
  }) {
    this.#write = options.write
    this.#changed = options.changed
    this.#now = options.now ?? Date.now
  }

  get state(): DraftState {
    return this.#state
  }

  #set(next: Partial<DraftState>): void {
    this.#state = { ...this.#state, ...next }
    this.#changed()
  }

  /** The disk, as just read. */
  read(disk: Disk): void {
    const was = this.#state
    if (was.disk === undefined) {
      this.#set({ disk, held: disk?.text ?? "", base: disk?.hash ?? null })
      return
    }
    // A read that comes while a save is under way may be from before it:
    // the disk is read again once the save lands.
    if (was.saving) return
    const hash = disk?.hash ?? null
    if (hash === was.base) {
      // Back where the Person's text was made: it may be saved again.
      this.#set({ disk, moved: null })
      if (was.moved && was.mine !== null) this.#later()
    } else if (was.mine === null) {
      this.#take(disk)
    } else {
      const same = was.moved?.hash === hash ? was.moved : null
      this.#set({ disk, moved: same ?? { hash, at: this.#now() } })
    }
  }

  /** The Person's text, as they just typed it: saved once typing rests. */
  type(text: string): void {
    const was = this.#state
    // Text that is on disk needs no save, unless one under way would
    // put another there.
    const mine = text === was.held && !was.saving ? null : text
    if (mine === was.mine) return
    this.#set({ mine })
    if (mine === null) clearTimeout(this.#timer)
    else this.#later()
  }

  /** Saves now what waits to be: after the save under way, if one is. */
  flush(): void {
    clearTimeout(this.#timer)
    this.#save()
  }

  /** Saves by `write` from now, as its file is at another path: a save
   * that failed at the old one, or found nothing there, goes again. */
  writeBy(write: Write): void {
    this.#write = write
    if (this.#state.moved?.hash === null) this.#set({ moved: null })
    this.#later()
  }

  /** Takes the text not saved of `other`, the draft its file had where it
   * was before, when it has none of its own; says whether it did. */
  adopt(other: Draft): boolean {
    const { mine, held, base, disk } = other.#state
    const was = this.#state
    if (mine === null || was.mine !== null) return false
    clearTimeout(other.#timer)
    other.#due = false
    other.#set({ mine: null })
    // Not read yet, it goes by what the other read: the next read tells.
    const seen = was.disk === undefined ? disk : was.disk
    const taken = was.taken + 1
    this.#set({ disk, held, base, mine, taken, moved: null, failed: null })
    if (seen !== undefined) this.read(seen)
    this.#later()
    return true
  }

  /** Drops the Person's text for what the disk holds. */
  takeTheirs(): void {
    const disk = this.#state.disk
    if (disk === undefined) return
    clearTimeout(this.#timer)
    this.#due = false
    this.#take(disk)
  }

  /** The disk's text, `disk`, in place of the Person's. */
  #take(disk: Disk): void {
    this.#set({
      disk,
      held: disk?.text ?? "",
      base: disk?.hash ?? null,
      taken: this.#state.taken + 1,
      mine: null,
      moved: null,
      failed: null,
    })
  }

  /** Writes the Person's text over what the disk holds now. */
  keepMine(): void {
    const moved = this.#state.moved
    if (!moved) return
    this.#set({ base: moved.hash, moved: null })
    this.flush()
  }

  #later(): void {
    clearTimeout(this.#timer)
    this.#timer = setTimeout(() => this.#save(), WAIT)
  }

  #save(): void {
    const was = this.#state
    if (was.saving) {
      this.#due = true
      return
    }
    const text = was.mine
    if (text === null || was.moved) return
    this.#set({ saving: true, failed: null })
    const write = this.#write
    write(text, was.base).then(
      (written) => {
        const now = this.#state
        if (written.kind === "written")
          this.#set({
            saving: false,
            held: text,
            base: written.hash,
            mine: now.mine === text ? null : now.mine,
            saved: this.#now(),
            reads: now.reads + 1,
          })
        else if (written.hash === null && write !== this.#write)
          // Sent to where the file was as it moved: `writeBy` sends it again.
          this.#set({ saving: false })
        else
          this.#set({
            saving: false,
            moved: {
              hash: written.hash,
              at: this.#now(),
              ...(written.by && { by: written.by }),
            },
            reads: now.reads + 1,
          })
        if (this.#due) {
          this.#due = false
          this.#save()
        }
      },
      (error: unknown) => {
        this.#due = false
        this.#set({ saving: false, failed: failedWords(error) })
        if (write !== this.#write) this.#later()
      }
    )
  }
}

/** A draft, what it is kept by, and how many Panes hold it. */
type Kept = { draft: Draft; key: string; holders: number }

/** The drafts kept, by Project and file. */
const drafts = new Map<string, Kept>()
/** Where each draft carried is kept now, by what it was kept by. */
const went = new Map<string, string>()
/** What hears any draft change, or one come or go. */
const hearing = new Set<() => void>()

function tell(): void {
  for (const hear of hearing) hear()
}

/** What a draft is kept by: its Project and its file, whole. */
export function draftKey(project: string, path: string): string {
  return `${project}\0${path}`
}

/** The files of `project` a draft is kept of that are named as the one at
 * `path` is, in another folder. */
export function draftsNamedAs(project: string, path: string): string[] {
  const name = (path: string) => path.split(/[\\/]/).at(-1)
  const all = draftKey(project, "")
  return [...drafts.keys()]
    .filter((key) => key.startsWith(all))
    .map((key) => key.slice(all.length))
    .filter((kept) => kept !== path && name(kept) === name(path))
}

/** Keeps the draft of `from` by `to`, where its file is now, with its text
 * not saved, which `write` saves there. A Pane that has not heard yet
 * finds it by `from` still. One kept of `to` already takes that text,
 * unless it has its own. */
export function carryDraft(from: string, to: string, write: Write): void {
  const kept = drafts.get(from)
  if (!kept) return
  const there = drafts.get(to)
  if (there && !there.draft.adopt(kept.draft)) return
  drafts.delete(from)
  for (const [first, then] of went) if (then === from) went.set(first, to)
  went.set(from, to)
  kept.key = to
  if (there) return
  drafts.set(to, kept)
  kept.draft.writeBy(write)
}

/** Forgets a draft once no Pane holds it and nothing of it is left to
 * save. One the disk moved under, or whose save failed, stays while the
 * window runs, so a Pane of its file opened again has it. */
function forgetIfDone({ draft, key, holders }: Kept): void {
  if (holders > 0 || drafts.get(key)?.draft !== draft) return
  const { saving, mine } = draft.state
  if (saving || mine !== null) return
  drafts.delete(key)
  for (const [from, to] of went) if (to === key) went.delete(from)
}

/**
 * Holds the draft of `key`, made with `write` when none is kept; returns
 * it, and how to let go of it. The last to let go saves at once what
 * waits to be.
 */
export function holdDraft(key: string, write: Write): [Draft, () => void] {
  const kept = drafts.get(key)
  const held: Kept = kept ?? {
    draft: new Draft({
      write,
      changed: () => {
        forgetIfDone(held)
        tell()
      },
    }),
    key,
    holders: 0,
  }
  if (!kept) {
    drafts.set(key, held)
    tell()
  }
  held.holders++
  let holding = true
  return [
    held.draft,
    () => {
      if (!holding) return
      holding = false
      held.holders--
      if (held.holders > 0) return
      held.draft.flush()
      forgetIfDone(held)
      tell()
    },
  ]
}

/** The draft kept of `key`, if one is. */
export function draftOf(key: string): Draft | undefined {
  return (drafts.get(key) ?? drafts.get(went.get(key) ?? key))?.draft
}

/** Hears every draft's changes; returns how to stop. */
export function hearDrafts(hear: () => void): () => void {
  hearing.add(hear)
  return () => hearing.delete(hear)
}
