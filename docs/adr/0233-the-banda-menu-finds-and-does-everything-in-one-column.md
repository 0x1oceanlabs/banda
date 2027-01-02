---
status: accepted
date: 2026-12-31
---

# The Banda menu finds and does everything, in one column

_Accepted by Roma on 2027-01-01, who saw it built beside the mock (#5884):
«Вливай» (merge it)._

_It serves [what we build](../what-we-build.md), principle 3 (everything is
an App: a module gives the menu its rows, and the menu knows none by name).
It is step 6 of the plan #5863. It amends
[ADR 0017](0017-alt-space-opens-the-banda-menu.md), decisions 2 and 4 to 7,
finishes [ADR 0022](0022-the-module-manifest-is-its-window-code-and-a-short-toml.md),
decision 4, adds one level to
[ADR 0228](0228-banda-ui-has-two-sizes-of-words-and-one-set-of-measures.md),
decision 1, and adds an exception to [the window's rules](../window.md),
rule 1._

On 2026-12-31 Roma asked for the Banda menu to become one deep module, and
for a look at the level of Raycast: «плюс ещё один таск: свести это в один
глубокий модуль» (one more task: bring this together into one deep module).
Roma was shown a live mock and asked two things:

- **"Which look do we take for Alt+Space?"** One column, or a list with a
  preview at its right. The answer: «А. Один столбец» (A. One column).
- **"What do we call it?"** The answer: «Оставить Banda menu» (keep Banda
  menu). No word, route, id or folder is renamed.

The card said that in the menu one answers an Agent, starts a Task, changes
the theme and turns on "keep awake" without leaving it.

## What was there

- The menu drew its rows by about twenty kinds it knew one by one, in up
  to five places each. Steps 1 to 3 of #5863 made them rows of sources.
- For words it showed a group for each kind: a weak match among the Tasks
  stood over an exact one among the actions.
- Everything it did, it did by closing.

## Decision

1. **One column, of one size.** 696 wide and 528 high, less in a low or
   narrow window, whatever it lists: nothing jumps as one types.

   | Part | Measures |
   |---|---|
   | The menu | the tile's corner (20), solid, over glass too |
   | The field | 64 high, its words `text-search`, 18/24 |
   | A row | 44 high, the control's corner (11), its sign 20, 12 to its words |
   | A heading | `text-meta`, 500 |
   | The foot | 48 high |
   | Tab's list | 304 wide, the card's corner (14), its rows a menu's: 32 high, signs 16 |

   A row says on one line what it is, then dimmer where it is or what it is
   on; at its end, how it stands or its keys.

2. **For words, one list: "Results".** The best match stands first,
   whatever it is, and each row's end says its kind: Task, Project,
   Action. A Task says how it stands there instead. Then **"Use these
   words"**: a new Task with them, the Arc asked them, a search of the web.
   - "Ask Banda ARC" sends them to the Arc last spoken to on this device,
     by its name, else to the first in the Person's order; `Tab` has the
     others. The menu shuts, and a toast says they went; refused, they wait
     in that Arc's message box. With no Arc that can be reached there is no
     such row.
   - Among equal matches, what is chosen often and lately comes first, then
     the sources' order, as before; the actions say theirs with the
     usual actions first, then the shortest title.
   - What a source looks up elsewhere, as the engine finds files, stands
     after what the menu found itself. It comes later, and must move no row
     that Enter is about to take.
   - A row picked stays picked wherever the list puts it.

3. **Some things are done in the menu, and it stays:** a switch or a choice
   of Settings, the theme, a key, and a Question's ready answers. The foot
   then says what was done. Nothing that deletes is done so, and no words of
   the Person's are sent but by Enter on a row that says it sends them.
   - It is one more place on the screen for these and no second owner: the
     row runs the same action, or the same writer, as the screen that has
     it. The window's rule 1 stays, one door for a function, and names this
     as its one exception.
   - Enter on a Task that asks looks into its Question. No ready answer is
     chosen there till the Person moves to it or presses its number, and a number only
     chooses, the same answer as on the Question's card: an Enter too many, or one held down, sends
     nothing more. Words of the Person's own answer it where it takes them,
     and a number they start with is theirs.
   - Its answers and what it is about stand whole, and are never cut: where that is
     more than four lines of plain words, or holds a picture, a table, a
     diagram, code or a link, the Question is answered in its Task, and the
     menu only leads there. So is what needs more than a pick, as a plan or
     several questions, and a choice that would be kept for next time.

4. **One looks inside a row** that leads somewhere: a Project, the theme, a
   Task, a machine. `→` at the end of the words goes in, and so does Enter
   where that is what the row does; where Enter does something else, as it
   opens a Task, Tab's list has it too. `←` and `⌫` in an empty field, and a
   press on the name at the left of the field, come back.
   Where one of several is in force, as the theme, it is the one chosen till
   words are typed or another is picked: an Enter too many changes nothing.
   Inside New Task the words typed are what it is asked. They go in with one
   and come back out, so none are lost, and `Esc` there goes back at once.
   Its Project, its Agent and its machine are lists to pick from, as on the
   New Task page; Enter on the words starts it.

5. **`Esc` undoes one thing at a time:** it shuts Tab's list, then clears
   the words, then goes back, then shuts the menu. It goes back no further
   than where the menu was opened: quick open (Alt+P) shuts at once.

6. **The foot says what the keys do now.** At the left stands Banda's sign,
   or for a moment what was just done. At the right, what Enter does in the
   row's own word (Open, Run, Start) and `Tab` for the rest; both can be
   pressed. Where no row is chosen, it says to choose one. What was refused
   or waits stands under the field, whole, until the next act.

7. **`Tab`'s list has a field** that finds among the acts by their titles.

8. **Empty, it shows what needs the Person, what works now, and what they
   use most.** "Needs you" has four Tasks at most and "Working" three, in
   the sidebar's own order, so the first of "Suggested" is seen under them;
   the sidebar has them all. A Project that waits for the Person stands
   first among the four, as in Your turn. Where more call, one that is done
   is left out before one that asks or failed. One at work says what its
   Agent does. With nothing that calls or works, "Recent Tasks" has the
   three that changed last, to go back to. "Suggested" starts with a usual
   action, New Task until another is used more; Add Project leads it only
   while there is no Project on any machine.

9. **A module gives rows, and the menu knows none by name.** The contract is
   `Source`, `MenuRow` and `MenuAct` in `@banda/ui/module`:

   | A source says | |
   |---|---|
   | `Find` | its rows, for the words and the Project looked in |
   | `label`, `kind` | its heading, and what one of its rows is |
   | `sift` | it says all its rows, and the menu finds among them |
   | `words` | what its field starts with; the menu keeps what is typed there, on the way in and back |
   | `numbered`, `on` | a number chooses the row that has it; the Project it looks in |
   | `used`, `usualLabel`, `placeholder`, `project`, `route` | what it offers with no words; its field; the Project it is; the route it answers |

   | A row, and an act of it, does one of | |
   |---|---|
   | `run` | something, once the menu has closed |
   | `inside` | leads into another source |
   | `here` | something while the menu stays, which then says what it did or why it was refused |

   A source gone into may say, beside its rows, what stands over them and
   the field's words (`Over`), and what is done `here` may step back once
   done (`back`). An App says where one of its Items leads as it stands
   (`Module.leads`): the Agents' App, that a Task which asks leads into its
   Question, and any other, beside opening it (`beside`), into its Plan,
   Stop, Try again, putting it off, and words written to it. The Window hands
   that source the Item as it lists it now (`of`): an App reads no list.

   What Enter does in a row is said by the row (`verb`), or is Open.
   A row that is one of several says whether it is in force (`chosen`), and
   one that is turned on and off how it stands (`on`): it is drawn as a
   switch, and Enter turns it.

   The menu keeps the field, the keys, the ranking, the history and the way
   back. A field joins the contract with the first row that needs it.

10. **`text-search`, 18/24, is a level for this one field.** It is a token
    of the theme and grows with its font size, as every level does.

11. **What holds it.** `client/web/src/menu/border.test.ts`: who takes the
    menu past its door, and what it takes of the page, are lists that only
    fall. `inside.test.tsx` runs a module the menu was not written for. The
    look check knows `text-search`.

## Changes

- ADR 0017: decision 2, its size and place, and Esc (5 here); 4, an empty
  menu (8); 5, the groups and their order (2); 6, the keys (4 to 7) and the
  foot; 7, the path is the last name, pressed to go back.
- ADR 0022, decision 4: a row leads inside, as it said and nothing did.
- ADR 0228, decision 1: a sixth level, for the menu's field.
- `docs/window.md`, rule 1: the exception of decision 3.

## Not built yet

Built: decisions 1, 2, 4 to 8, 10, and of 3 what the menu did already
(a key), a Question's ready answers, the theme and this machine kept awake.
Next, by #5863: a terminal opened from inside a machine, which has no road to
it yet; Settings among the rows, with its other
switches, step 4; Add Project's own steps leave the menu's code, step 5.

## Not decided here

- Search in the words of messages (ADR 0017, decision 5).
