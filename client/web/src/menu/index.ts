/**
 * The Banda menu's one door: what the rest of the page takes of it.
 * Nothing outside this folder imports a file inside it, but what
 * `border.test.ts` lists, so what is not named here is the menu's own to
 * change.
 *
 *   draws   `BandaMenu`, which the Window mounts once
 *   opens   at its root or at a source (`openingAt`), or at the route
 *           `banda menu` names (`openingIn`, `settingsLinkOf`)
 *   says    what was chosen, which the Window runs (`Choice`)
 *   adds    a Project, as a row leads to it (`addProject`)
 *   shows   a key at a row's end, for a source that has one (`RowKey`)
 *   finds   a missing Project's folder: its route and its words
 *
 * Its rows come the other way: a module declares them (`Module.sources`),
 * and the menu knows none by name.
 */
export {
  addProject,
  type Branch,
  type Choice,
  LOCATE,
  locateRoute,
  type Opening,
  openingAt,
  type Own,
  settingsLinkOf,
} from "./menu"
export { BandaMenu, openingIn } from "./BandaMenu"
export { ARROWS, RowKey } from "./rows"
