import { newId } from "@banda/contract"
import { useEngineOf, useRun } from "@banda/core/react"
import type { ItemAction } from "@banda/ui/module"
import { type Act } from "../model/acts"
import type { Row } from "../model/rows"
import { itemActionOf } from "../../window/items"
import { pickLater } from "./LaterPicker"
import { archivedOf, toldArchived } from "../model/undo"
import { useInFront, useItemNow } from "../sources"

/** What an act on a card is told besides: the card's element, where the
 * Later picker opens; by a key, what to do as it takes the card out of
 * the tab, before the list draws it so; and, for Later, that it is put
 * off until its turn ends, with no picker. */
export type ActOn = { card: Element; gone?: () => void; done?: true }

/** Runs the item action of a card's Thread that does `what`, its App's,
 * with `more` args: none where its App has none. */
export function useDoing(): (
  row: Row,
  what: NonNullable<ItemAction["does"]>,
  more?: object
) => void {
  const run = useRun()
  return ({ project, listed }, what, more) => {
    const action = itemActionOf(listed, what)
    if (action)
      run(action.id, { project: project.id, item: listed.id, ...more })
  }
}

/**
 * The Person's acts on a card (ADR 0098, decision 10), by its buttons or
 * by a key on the pick (decision 13), Unread by its key alone: the
 * Thread's App's, by its item actions (ADR 0087, decision 12). Later
 * opens the picker at the card, and tells `gone` once a time is picked,
 * or puts it off until its turn ends at once, as the card's menu asks;
 * Archive acts at once, and is told in the toast, whose Undo takes it
 * back. The Window that does not reach a card's host has its App refuse
 * at once, in its toast: the pick stays.
 */
export function useActs(): (
  row: Row,
  act: Act | "unread" | "close",
  on: ActOn
) => void {
  const run = useRun()
  const doing = useDoing()
  const away = useAway()
  const front = useFront()
  const itemNow = useItemNow()
  return (row, act, { card, gone, done: untilDone }) => {
    const { listed } = row
    const project = row.project.id
    const archiving = act === "archive" || act === "close"
    const wasFront = archiving && front(row)
    // The card goes, unless its App refuses.
    const done = () => {
      const reached = away(row) === undefined
      if (reached) gone?.()
      return reached
    }
    if (act === "later" && untilDone) {
      done()
      doing(row, "later", { done: true })
      return
    }
    if (act === "later") {
      pickLater({
        thread: { project, listed },
        anchor: card,
        onPicked: done,
      })
      return
    }
    const reached = done()
    const closeId = act === "close" ? newId() : undefined
    if (act === "wake" || act === "unread") doing(row, act)
    else
      doing(row, "archive", {
        archived: archiving,
        ...(closeId && { scope: "everyone", closeId }),
      })
    // Its Undo puts back the Thread as it stood before.
    if (archiving && reached)
      toldArchived(
        run,
        [archivedOf(project, listed, Date.now(), wasFront, closeId)],
        itemNow
      )
  }
}

/** Whether `row`'s card is the one in front in the new window, as its
 * archive is about to close it: its Undo opens it again (#4281). */
function useFront(): (row: Row) => boolean {
  const inFront = useInFront()
  return (row) => inFront(row.project.id, row.listed.id)
}

/** Why the Window does not reach `row`'s machine now, in the words its
 * Panes' pill says, as "mac is away"; none while it does. */
function useAway(): (row: Row) => string | undefined {
  const engineOf = useEngineOf()
  return (row) => {
    try {
      engineOf(row.project.id, row.listed.pane)
      return undefined
    } catch (error) {
      return error instanceof Error ? error.message : String(error)
    }
  }
}
