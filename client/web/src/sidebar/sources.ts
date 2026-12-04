/**
 * What the sidebar's rows are made of (ADR 0143, decision 4): the one
 * place in `sidebar/` that reads the Window's stores for them, so the
 * list, the counts and the small inbox are given the same. The sidebar
 * decides nothing of what it reads here:
 *
 *   lists      what every module lists of each Project, as its App says
 *              (`Lists`): a Task's row is its App's
 *   now        the Later clock, by which a row's standing is read
 *   elsewhere  the other machines whose Projects the order places
 *   putOff     this machine's Projects whose trust the Person put off on
 *              this device
 *
 * A new kind of row, as an open Pane's, comes in here (`border.test.ts`).
 */
import { useLaterClock, useLists } from "../calls/stores"
import { useNotNow } from "../trust/not-now"
import { useElsewhere } from "./model/order"

export function useSources() {
  return {
    lists: useLists(),
    now: useLaterClock(),
    elsewhere: useElsewhere(),
    putOff: useNotNow(),
  }
}
