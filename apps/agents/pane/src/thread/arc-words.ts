/**
 * What an Arc's head and chat say of it in the new window (#3889, #5597;
 * #2742, row 67): how it stands, and since when it is away. Pure, so plain
 * tests cover it.
 */
import type { ProjectId } from "@banda/contract"
import type { Hears } from "@banda/contract/agents"
import { clock } from "@banda/core/react"
import { subagentsSaid, worksWords } from "@banda/ui/lib/stand-words"
import type { Listed } from "@banda/ui/pane"
import { type Does, lookOf, STAND_WORDS, standOf } from "@banda/ui/status"

/** How an Arc stands at `now`, the one line under its name: at work what
 * its Agent `does`, as its card's words are; that it waits for its Person;
 * away, `since` when, where the window knows; else that it is here. */
export function headWords(
  listed: Listed,
  now: number,
  { does, since }: { does?: Does; since?: number } = {}
): string {
  if (listed.away)
    return since === undefined ? "Away" : `Away since ${hour(since, now)}`
  if (does)
    return subagentsSaid(does, listed.subagents?.said) ?? worksWords(does, now)
  // Put off with its Question open, it calls no one, as its Mark sleeps.
  const stand = standOf(listed, now)
  if (stand === "later" || stand === "archived") return STAND_WORDS[stand]
  if (listed.mark === "asking") return "Waits for your answer"
  const { look } = lookOf(listed, now)
  // A step of its Plan is its Person's, with no Question asked.
  if (look === "asking") return "Waits for you"
  return look === "failed" ? "Failed" : "Here"
}

/** A moment by an Arc's one clock, of 24 hours (#5698): the day too
 * where that is not today's. */
export const arcClock = (at: number, now?: number): string =>
  clock(at, now, { hours: 24 })
const hour = arcClock

/** "devbox arc away since 14:02 · 3 waiting": since when it was last
 * heard, the day too where that is not today's, and how many messages
 * wait for it on this device. */
export function awayWords(
  name: string,
  since: number | undefined,
  waiting: number,
  now: number
): string {
  const away =
    since === undefined
      ? `${name} is away`
      : `${name} away since ${hour(since, now)}`
  return waiting > 0 ? `${away} · ${waiting} waiting` : away
}

/** Over an Arc's details while its machine is away: they are what was last
 * heard of it, `since` when, where the window knows (#5769). */
export const asItWas = (since: number | undefined, now: number): string =>
  since === undefined ? "As last heard" : `As it was at ${hour(since, now)}`

/** The Projects an Arc set to hear `hears` does hear: `null` for every
 * one, and `[]` while its own Project is not `trusted`, as it sleeps. None
 * where the window does not know that. */
export function heardBy(
  hears: Hears,
  trusted: boolean | undefined
): readonly ProjectId[] | null | undefined {
  if (trusted === undefined) return undefined
  if (!trusted) return []
  return hears === "every" ? null : hears.projects
}

/** What an Arc that hears `heard` (`heardBy`) hears once `project` is
 * pressed in its menu: it too, or it no more. None for the last one,
 * which stays: an engine takes none named for every Project, so to untick
 * it would let the Arc read them all. */
export function hearsNext(
  heard: readonly ProjectId[] | null,
  project: ProjectId
): ProjectId[] | undefined {
  if (!heard?.includes(project)) return [...(heard ?? []), project]
  return heard.length > 1 ? heard.filter((one) => one !== project) : undefined
}
