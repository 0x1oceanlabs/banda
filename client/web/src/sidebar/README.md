# The sidebar

A program in the page with a border of its own
([ADR 0143](../../../../docs/adr/0143-the-sidebar-is-one-list-of-tasks-and-panes-and-holds-search-and-plus.md),
decision 4): it draws the rows its sources give it, and on a gesture it
runs an action by its id. It names no App and decides nothing: a Task's
row is its App's, and where a Task stands is its machine's to say. What
it lists and how the Person arranges it is ADR 0098's, as ADR 0143 amends
it; `client/web/README.md` says what it shows.

## Its parts

| Folder       | What it holds                                                                                                                                                     |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `index.ts`   | The one door: what the rest of the page takes of it                                                                                                               |
| `sources.ts` | What its rows are made of, read from the Window's stores in this one place                                                                                        |
| `model/`     | Pure: the rows (`rows.ts`), their places (`inbox.ts`), what is drawn (`sidebarOf` in `drawn.ts`), the one order of what calls (`order.ts`), its keys and settings |
| `list/`      | The list at the Window's left: the head, the tabs, the sections, a row's pick, keys and menu, the foot                                                            |
| `cards/`     | One row model (`model.ts`) and its card, for the list and the small inbox                                                                                         |
| `bar/`       | The counts on the Bar and the small inbox they open                                                                                                               |

## How a row gets drawn

1. `sources.ts` reads what every module lists (`Lists`), the Later clock,
   the other machines and the trust put off.
2. `sidebarOf` (`model/drawn.ts`), pure, says what is drawn of them as the
   Person's settings and view have it: each tab's rows and counts, and the
   one order Alt+U walks.
3. `list/` draws that, and keeps of its own only the order under the
   pointer (`model/still.ts`).
4. A click, a key or a menu's row runs an action by its id (`pane.pick`,
   `menu.open`, an Item's verb through `itemActionOf`): the sidebar does
   nothing itself.

A new kind of row, as an open Pane's (ADR 0143, decision 3), comes in as
a source in `sources.ts` and a row of `cards/model.ts`, through the same
pick, keys, menu and still order.

## Checks

| What holds                                                                                                                                  | Where                     |
| ------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------- |
| What the sidebar takes of the rest of the page, by file; its rows come in by `sources.ts` alone; it names no App                            | `border.test.ts`          |
| Outside it, its code is taken only through `index.ts`; what its components take as code; no Project's or Thread's verb; its frame's ceiling | `../architecture.test.ts` |

Both lists of `border.test.ts` only fall: a new road out of the sidebar
takes another first, as an action by its id, a source, or `@banda/ui`.
