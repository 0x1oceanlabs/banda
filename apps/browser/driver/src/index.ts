/**
 * What Banda's hands do in a page, for whoever holds one: the driver
 * here, and the browser's part in the window's main process. How both
 * keep their blocker's lists is here too. It loads no Playwright and no
 * Electron: its holder gives the page, its dialogs, its keyboard and how
 * its picture is bounded.
 */
export {
  BYTES,
  captured,
  dialogOpen,
  EDGE,
  type Image,
  picture,
  sameAddress,
} from "./capture"
export { type Dialogs, unanswerable, waitsFor } from "./dialogs"
export {
  act,
  comboOf,
  type Keyboard,
  type Modifier,
  type Pointing,
  timedOut,
  waitFor,
} from "./hands"
export { readIcon } from "./icons"
export { keptLists } from "./lists"
export { ERROR_PAGE } from "./loads"
export {
  ANSWERING,
  during,
  go,
  HISTORY,
  type History,
  hostAt,
  LOADING,
  read,
  SETTLING,
  shown,
} from "./page"
export { noTab, Refusal, wentElsewhere } from "./refusal"
export { goingTo, opening, POINTING, READING, stepOf } from "./steps"
