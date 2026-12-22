/**
 * Undo of an archive from a card, the menu or Alt+S (ADR 0098, decision 10, as
 * amended): told in the one toast as "Archived · Undo",
 * and more while it shows add to it, "Archived 3", its time starting
 * again; its Undo takes all of them back. That button is the one Undo: no
 * key takes an act back.
 * What is put back is the Thread's mark, its Later and its pin; and in
 * the new window its card, where it was the one in front, as the archive
 * closed it with its Group (#4281): its Agent's Pane, and the Group's
 * others that closed at once, as `pane.pick` with `group` brings them
 * back (#4312). One brought back from the Archive later opens none.
 */
import type { ProjectId } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import type { RunHere } from "@banda/core/react"
import type { Args } from "@banda/ui/module"
import type { Listed } from "@banda/ui/pane"
import { asleep, may } from "@banda/ui/status"
import { itemActionOf } from "../../window/items"

/** One step that puts back what an archive changed: what it does, by
 * the Thread's item actions, and with what. */
type Step = { does: "archive" | "later" | "pin"; args: Args }

/** What takes back one archive: the Thread it was on, its steps, and
 * whether its card was the one in front, which opens again. */
export type Archived = {
  order: number
  project: ProjectId
  listed: Listed
  steps: readonly Step[]
  front?: true
  scope?: "mine" | "everyone"
  closeId?: string
}

// Number the gestures, even two in the same millisecond. Their hosts
// can answer in the other order.
let order = 0

/** How `listed` sleeps at `now`, as the Later that puts it back to sleep
 * takes it: till a time, its turn's end or Someday; none awake. */
function sleepOf(listed: Listed, now: number): Args | undefined {
  const later = listed.later
  if (!later || !asleep(listed, now)) return undefined
  if (later.someday) return { someday: true }
  if (later.until === undefined) return { done: true }
  return {
    until: later.until,
    ...(later.resume && { resumeTurn: later.resume }),
  }
}

/** What takes back the archive of `listed`, as it stood just before, at
 * `now`: it comes back, and goes back to sleep as it slept, till the same
 * time, its turn's end or Someday, as archiving ended its Later; and it
 * is pinned again, the last of Pinned, as archiving took its pin off. */
export function archivedOf(
  project: ProjectId,
  listed: Listed,
  now: number,
  front = false,
  closeId?: string
): Archived {
  const slept = sleepOf(listed, now)
  // Remember whose archive it was. The row can change before Undo.
  const scope = closeId ? "everyone" : may(listed, "close") ? "mine" : undefined
  // Only hosts with Close can check a plain archive (#5081). Name it
  // even when a different mark appears while the action is routed.
  const undo = scope ?? (listed.can?.close === undefined ? undefined : "plain")
  return {
    order: ++order,
    project,
    listed,
    ...(front && { front: true as const }),
    ...(scope && { scope }),
    ...(closeId && { closeId }),
    steps: [
      {
        does: "archive",
        args: {
          archived: false,
          ...(undo && { scope: undo }),
          ...(closeId && { closeId }),
        },
      },
      ...(slept
        ? [{ does: "later" as const, args: { ...slept, restore: true } }]
        : []),
      ...(listed.pinned === undefined
        ? []
        : [{ does: "pin" as const, args: { pinned: true } }]),
    ],
  }
}

/** How long the toast stays, in ms; Sonner holds it while the pointer is
 * on it. */
const LASTS = 6000

/** Archives share a toast only while it shows. After Undo, Sonner can
 * still dismiss its ID while the next group is already on screen. */
let shown: { id: string | number; all: readonly Archived[] } | undefined

/** One Undo can include several kinds. Say what it will undo. */
function summary(all: readonly Archived[]): string {
  const count = (scope: Archived["scope"], verb: string, whose = "") => {
    const n = all.filter((one) => one.scope === scope).length
    return n === 0 ? "" : `${verb}${n === 1 ? "" : ` ${n}`}${whose}`
  }
  return [
    count(undefined, "Archived"),
    count("mine", "Archived", " for you"),
    count("everyone", "Closed", " for everyone"),
  ]
    .filter(Boolean)
    .join(" · ")
}

type ItemNow = (project: ProjectId, item: string) => Listed | undefined

const keyOf = (project: ProjectId, item: string) => `${project}:${item}`

// Only while Archive or Close awaits a reply. A newer act on this Task
// cancels the offer, even after its own toast has gone (#5159).
const waiting = new Map<string, Archived>()

function cancelArchiveOffer(project: ProjectId, item: string): void {
  waiting.delete(keyOf(project, item))
  if (!shown) return
  const rest = shown.all.filter(
    (one) => one.project !== project || one.listed.id !== item
  )
  if (rest.length === shown.all.length) return
  if (rest.length) {
    // Keep this toast and its button, which reads the remaining cards
    // at the click. A manual Unarchive has already brought one back.
    shown.all = rest
    toast(summary(rest), { id: shown.id })
  } else {
    toast.dismiss(shown.id)
    shown = undefined
  }
}

/** Take the card as it stands before Archive or Close. Offer Undo
 * only if this command wrote the mark. Unarchive cancels the offer. */
export function archiveReply(
  run: RunHere,
  project: ProjectId,
  listed: Listed,
  front: boolean,
  itemNow: ItemNow,
  closeId?: string
) {
  // The earlier Undo of this Task must not apply to a new archive
  // while it waits for its own answer.
  cancelArchiveOffer(project, listed.id)
  if (listed.archived) return
  const one = archivedOf(project, listed, Date.now(), front, closeId)
  const key = keyOf(project, listed.id)
  waiting.set(key, one)
  return (accepted: boolean) => {
    if (waiting.get(key) !== one) return
    waiting.delete(key)
    if (accepted) toldArchived(run, [one], itemNow)
  }
}

/** Tells of archives in the toast, whose Undo then takes them back with
 * the others it tells of, by their Threads' Apps' item actions. */
export function toldArchived(
  run: RunHere,
  done: readonly Archived[],
  itemNow: ItemNow
): void {
  if (done.length === 0) return
  const told = [...(shown?.all ?? []), ...done].sort(
    (a, b) => a.order - b.order
  )
  const forget = () => {
    if (shown?.id === id) shown = undefined
  }
  const id = toast(summary(told), {
    id: shown?.id,
    duration: LASTS,
    action: {
      label: "Undo",
      onClick: () => {
        if (shown?.id !== id) return
        // The host checks the same Close in its transaction (#5081).
        // Here skip the card, Later and pin as well when we know it changed.
        const all: Archived[] = []
        let stale = false
        for (const one of shown.all) {
          const now = itemNow(one.project, one.listed.id)
          if (one.closeId && one.closeId !== now?.closeId) {
            stale = true
          } else if (now?.archived === "closed" && !one.closeId) {
            // My mark can still come off, with no change to the closed Task.
            if (one.scope === "mine")
              all.push({
                ...one,
                front: undefined,
                steps: one.steps.slice(0, 1),
              })
          } else all.push(one)
        }
        forget()
        if (stale) toast("This Task has changed since you closed it.")
        const cards = new Set<Archived>()
        let left = all.length
        const returned = (one: Archived, accepted: boolean) => {
          if (accepted && one.front) cards.add(one)
          if (--left > 0) return
          // The first archived opens last, in front, regardless of
          // the order in which the machines replied (#3425).
          for (const card of all.toReversed()) {
            if (cards.has(card))
              run("pane.pick", {
                project: card.project,
                pane: card.listed.pane,
                group: true,
              })
          }
        }
        for (const one of all) {
          const { project, listed, steps } = one
          const take = (
            { does, args }: Step,
            reply?: (accepted: boolean) => void
          ) => {
            const action = itemActionOf(listed, does)
            if (!action) return reply?.(false)
            const target = { project, item: listed.id, ...args }
            if (reply) run(action.id, target, reply)
            else run(action.id, target)
          }
          // A refused restore must leave the pin, Later and card alone,
          // including for a personal mark or an older host (#5081).
          take(steps[0]!, (accepted) => {
            if (accepted) for (const step of steps.slice(1)) take(step)
            returned(one, accepted)
          })
        }
      },
    },
    onDismiss: forget,
    onAutoClose: forget,
  })
  shown = { id, all: told }
}
