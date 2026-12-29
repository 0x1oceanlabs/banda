/**
 * Where an Arc stands among its Person's (ADR 0227, decision 6): by its
 * place, a text of hex digits its engine keeps, the lowest first.
 */
import type { Listed } from "../pane"

/** What every place ends with, after a part of its Arc's own ID: never
 * the lowest digit, so another always fits before it. */
const LAST = "8"
/** The digits of a moment, in milliseconds, that a place is first of. */
export const MOMENT = 12

const hexOf = (arc: Listed) => arc.id.replace(/[^0-9a-f]/g, "")
/** What no other Arc's place ends with, so two made at once, in two
 * windows or on two machines, differ. */
export const endOf = (arc: Listed) => hexOf(arc).slice(-12) + LAST

/** The place of `arc`, of an engine from before as a new one gives it:
 * the moment the Task was made, which its ID begins with. */
export const placeOf = (arc: Listed): string =>
  arc.arc?.place ?? hexOf(arc).slice(0, MOMENT) + endOf(arc)

const before = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0)

/** Which of two stands first, two in one place by their IDs. */
export const byPlace = (a: Listed, b: Listed): number =>
  before(placeOf(a), placeOf(b)) || before(a.id, b.id)
