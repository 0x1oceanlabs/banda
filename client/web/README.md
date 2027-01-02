# The page

`client/web`: the page every client draws. `window/` is the Window (the
Bar, the Sidebar, the Top layer), `tiling/` the Tiling (the workspaces,
the overview); beside them the actions and the Pane registry. Its rules
are [the window's six](../../docs/window.md).
[The architecture](../../docs/architecture.md#window) is the map this
page is one part of. A change to the page changes this page in the same
PR.

## What it does

- **A Pane** is a `PaneKind`: a kind, the module it needs, a title, an
  icon, optional start args, what its module lets go of when it leaves
  every workspace (`closed`), and a component. The component gets the
  engine, its Project, its args, whether it has the focus, `open`,
  `update`, and `close` for its own tile. `open` opens a Pane of the same
  Project unless it names another. A Pane's args are all its state; the
  workspaces keep them, each Pane with its Project.
- **The Banda menu** (`menu/`, ADR 0017, ADR 0233) is taken through `menu/index.ts`
  alone, and `menu/border.test.ts` lists what it takes of the page. A
  module gives it rows by a `Source`; one that says all its rows
  (`sift`) is drawn only while the menu is open, and the menu finds among
  them. A row runs, leads into another source (`inside`), or does its
  thing while the menu stays (`here`, `takes` for a key); one a Project is
  (`Source.project`) has every source look in it. The Tasks' and the
  Projects' are in `window/sources.tsx`, the machines' in
  `machines/source.tsx`, the theme's in `theme/source.tsx`, the sidebar's
  layouts in `sidebar/list/ViewMenu.tsx`. The actions and the key sheet,
  where Alt+K opens the menu, are in `actions/source.tsx`; the settings'
  sections and a few places of their pages in `settings/source.tsx`, by the
  names `settings/names.ts` gives both, so the menu loads no settings page.
  `window/menu.ts` remembers where the focus was: a Pane's own action is a
  row only from there and runs there, once the menu has shut
  (`focusedNow`); one marked `Action.sheetOnly` is in the key sheet alone,
  and one with `Action.outside` is offered from anywhere. `menu/rank.ts`
  alone ranks. `BandaMenu.tsx` has the field, the keys and the way back,
  `rows.tsx` a row's look, `ActList.tsx` what Tab lists, `Foot.tsx` the
  line that says what Enter does and what was just done.
- **Add Project from a backup** (`menu/restore.ts`, ADR 0184, #4500).
  One place takes the file through opening, a copy if needed, the folder
  and trust. A preview is for its own step only. A restore already sent
  still reports its result after the menu closes.
- **A moved Task takes its Group** (`window/moved.ts`, ADR 0150). The
  App's `PaneKind.moved` can ask which other Items went to the same
  Project. A tab of a hidden Thread follows only when it too left.
- **A Project removed takes its Panes with it** (`window/removed.ts`,
  #3970), whoever removed it: a machine's engine said it and then no more
  (`KeptHosts.removed`). A Pane that alone holds words its Person typed
  stays: a file not saved, or one whose kind says so (`PaneKind.unsent`).
- **A Pane reads a view, then follows.** `useLive` reads the view once,
  applies each event after its `at`, and reads again when the engine says
  so, or reads one part again (`readPart`, as a list's one row) while the
  events that come wait for it. Events that arrive within one frame
  render once.
- **Before the page draws**, `index.html` centres the logo in the window
  (`#splash` in Banda UI). Its size stays put as the first look sets the
  type size. The first content in `#root` hides it.
- **The Window** (`client/web/src/window/`, its root `Shell.tsx`) puts the
  areas together: the Bar on top, the Sidebar docked on the left, the Top
  layer over them (the Banda menu, the Drawer, Quick Look, dialogs and
  toasts), and the middle, which it gives to the Tiling
  (`client/web/src/tiling/`): the workspaces, or the overview over them
  (ADR 0005, decisions 7–9; ADR 0087). The Tiling draws ahead of the
  engine by the engine's own model of the workspaces, built for it as
  WebAssembly (`tiling/engine.ts`;
  `tilingModel` in `vite.config.ts` runs `cargo build` for
  `platform/tiling/wasm`), so the page's tests and its build need Rust with the target `wasm32-unknown-unknown`, which `rust-toolchain.toml`
  names. What a change does to the view (the focus, the screen, where the
  focus goes back to after a close) is the model's rule too, `view::look`
  (ADR 0135, decision 9). A popped-out Pane's window is the
  Window's too (`window/Popped.tsx`): what its Pane runs, by its frame
  or `useRun`, goes to the Window as a click in that Pane (#4122).
  `window/popped-out.ts` says which window shows and returns each Pane.
  A Task takes its tabs with it and closes their separate windows
  (#4497). In a browser
  that is no phone, a Pane's own window is a tab the page opens
  (`boot/tabs.ts`, #4610): the window's tabs talk over a channel of the
  door's origin, and a Task's tab is opened on the Person's click, before
  its Pane stands, as a browser opens one only then.
  The Window routes the keys
  (`window/keys.ts`). What lies over what in the Top layer, which part
  an Esc takes away and where the keys go back as it goes is one stack,
  `window/top/` (ADR 0110, step 3). Through `KeysHeldContext` it tells a
  Pane when to leave the keys alone and `useKeyReturn` where the title
  field, Later and the small inbox can return them if the opener went
  away (#5043). Through it a popover or a menu of Banda UI says that it is
  open: opened just after a start, it keeps the keys from the Pane drawn
  under it (#5228). A whole-window Quick Look leaves the
  focus in the Pane below, but takes Esc before that Pane can act on it.
  The Window reaches the desktop only
  through the device's desktop adapter, `boot/desktop.ts`, by
  `boot/index.ts`: the page's start (`main.tsx`) too, which hands the
  look, the frame and the rest their parts of `device`. The adapter is
  the Window's only reader of `window.banda`; a module's Pane part
  reaches its part of the bridge through `hostOf` in `@banda/ui/desktop`,
  the only other (ADR 0089, decisions 2 and 11). The port itself is
  written once, `Device` in `client/core/src/device.ts`, and the
  adapter's `device` is the one object that satisfies it, a browser's
  parts in it. Where the page runs in the phone's app, `boot/index.ts`
  takes the phone's in its place (`boot/phone.ts`, #4354): the browser's
  parts, but for what the app holds. The app puts its bridge in the main
  document, `bandaPhone`, which only that adapter names: the page asks it where its engine is and to sign
  its `hello`, as the app holds the device's key, and opens its sockets
  through the app's link, all by `@banda/contract/phone`'s lines. The
  app's own box writes the one Thread's messages (#4422): what the
  Person wrote there (`written`) the page sends by the Thread's send, as
  its composer would, and says `sent` or `unsent` with why; what the
  Thread would put in its composer goes to the box (`writes`). One
  written under another route than the page shows goes nowhere. While
  the old Thread is still there or the new one awaits its first Account,
  a message waits up to ten seconds for its own Thread (#5019). The
  phone can select a tab over the Task (#5039). `one/One.tsx` keeps the
  Task mounted and inert behind the tab, so its live Question can take
  a draft. Only the front Pane handles messages. The frame checks the
  route on every title, navigation, Question and draft change. A new
  Task is the route's `new` (`NEW` of `@banda/contract/one`), only
  where the place writes: its first send makes it, and the page says it
  `opens` the made Task's Pane, whose route the app moves to (#4452).
  What of the page lies under the app's own controls (`under`) the page
  takes as `--under-top` and `--under-bottom`, which a Thread pads by, so
  its messages scroll under the bar and its foot clears the box (#4512);
  and it tells whether a Question stands open (`asking`), so the app
  gives the Question its box's room (#4513). The
  page pairs never there, and a file's bytes have no address yet. A
  browser tab and the phone have no look of their own:
  at the door they follow that of the machine that served the page
  (`machineLook` in `client/core/src/look.ts`: `look.read`, and again on each
  `rev` of the stream `look.changed`), with the keys, the Sidebar's
  arrangement and each part's file in it. They draw its solid colours,
  never the glass, in their own system's light or dark, and pick no
  theme (ADR 0146, decision 4). A page its machine's update left behind
  loads itself again once nothing is being written on it, and says so
  until then (`door/stale.ts`, `door/writing.ts`; #3928). Where another
  machine's key is proved at its address, a page that starts shows a card
  in the window's place, and one in use a toast; the pairing is forgotten
  by the Person's press alone (`door/AnotherKey.tsx`; #2057). A pairing
  code whose connection ended while the page was out of sight, as a phone
  ends it, is asked anew as the page comes back (`door/Pairing.tsx`;
  #2241). A page that waits 15 s in sight for its window's code, or for
  its machine's answer, says which, with Try again
  (`door/NotCome.tsx`; #2241). Try again loads the page again only where
  the machine answers, so a page is never left on the browser's error
  (#4118). Before it loads the page again, Try again
  asks anew for each file that did not arrive, as WebKit gives a reload the
  failure it kept until the page fetched that file itself (#4134). What a reload
  would lose and no field shows, as a file on its way up, its part holds
  by `@banda/ui/hooks/use-hold`. What every client shares is `client/core` (`@banda/core`,
  and `@banda/core/react` for what reads it from React): Here and the
  store the Window keeps it in, the store read by selector, what an
  action runs with, the words the page and the desktop say to each
  other with the device port's interface, and the machines the Window reaches (`KeptHosts`, with the
  machines a new Thread starts on), which take the names this device
  remembers from the Window. This machine is one of them, with the
  same rule while its engine is out of reach (ADR 0124). Where no
  desktop says a host is back, the page shown again (`HostsDevice.shown`:
  a tab after sleep, the phone's app from behind) has this machine's
  engine and each live host's try at once (#4457). It has no DOM, reads no device and names
  no App (decision 1); an App or a platform part takes it only as
  `@banda/core/react`.
  The Window may import the Tiling; what the Tiling still imports of the
  Window, the architecture test lists, and the list only falls.
- **The Window** (`client/web/src/next/`, ADR 0188) draws one card beside
  the sidebar. Its root holds `workspaces.cards` so that a file an Agent
  opens appears beside its Task (#4835). A saved layout still works, even
  with a device preference for the retired Strip (#5010). Its Bar leaves
  the old Pager and Flow entries in saved lists alone. The Bar is
  `next/bar/Bar.tsx`. A right-click or dragging a widget starts Edit bar
  (#3920, ADR 0064, decision 1). The tray holds widgets left off the Bar
  or named in `[bar]` `off`. The clock starts there (#2742, row 57).
  Update, problems and connection stay in any part that lists them,
  including the default `right`. When no part lists them, they go on
  the right unless `off` names them. If the engine cannot change `[bar]`,
  as in a tab at a door, Edit bar gives the same reason as Settings
  (`next/bar/edit.ts`, #4642).
  Clicking a widget while editing opens its card (`next/bar/WidgetCard.tsx`,
  #3926). The card shows the widget's position and the controls for its
  `Widget.settings` keys, drawn as in Settings. A widget with settings
  links to these controls from its own card (`WidgetFoot` in `@banda/ui`).
  `next/bar/zones.ts` locates a dragged widget. The widget and side panel
  tabs share the drag logic in `@banda/ui/lib/lifted`. The sidebar draws the
  list in sections (`Sections`, `sidebar/README.md`), under "+ New" and
  Search and over the view and the gear, each an action there is.
  Hidden by the logo, it slides out over the card while the pointer rests on the logo, or is
  at the window's left edge or on it (row 24; `next/slide.ts`), and stays
  out while the keys are in it or a menu or a question of its own is
  open; the card keeps its width. Its folds and its scroll are one view's
  (`SidebarView`), which `Side` keeps as the list comes and goes. A
  window too narrow for it and the card side by side shows one at a time (row 95): the list
  across over the card while `docked.ts` says it shows over the rest, or
  while nothing is focused, and a pick lets it go (`Dismiss`); the Pane
  in front then has the phone's way back at its header's start
  (`phone/back.tsx`, shown where `useSingle` holds). The Bar's bell
  (`bar/bell/Bell.tsx`, #4436) shows Quiet above recent notices from
  the notifications App's `bar.bell` Slot. With another machine, the
  machines' dot sits at the bottom left (`MachinesPopover`, #4299).
  On a phone the card that asks for pushes stands over the list, and a row's
  acts have a place of their own at its end. Its card
  (`next/Card.tsx`) draws the Group the focus is in, as the engine
  arranged it and `tiling/card.ts` reads it: the Group's Thread, its
  Agent's column, at the left, and every other Pane of the Group as a tab
  at the right, one in front; a Pane in no Group alone. It keeps nothing
  and places nothing: a tab's click is the frame's focus, and the tiles
  are the Tiling's own (`PaneFrame`), told whether they show by
  `drawnCard` (`tiling/tiles.ts`). One wrapper per Pane controls
  visibility. `PaneFrame` uses the header form that
  `PaneHeader` draws, including a Pane's own header. The Agent's head has
  no close button. A middle click closes a tab and consumes the click
  so that Linux keeps the selection out of the box that takes focus.
  While the mouse closes tabs the rest keep their widths, and take the
  room as it leaves the row (`card/keep-widths.ts`, #5851).
  Under the card's tabs (`card/Tabs.tsx`: icon, name, × at the right,
  all of one width) the Pane in front shows its caption and its own
  buttons (#2742, rows 36, 37, 42 and 84). A Pane alone keeps a tile's
  header. The side panel's buttons end the tabs' row (`next/Panel.tsx`, row 38): +
  (`card/Opens.tsx`, which a Task's own window draws after its tabs too,
  #4425) opens one of the Panes New offers under its message box (`choicesOf`),
  into the Group; ⤢ gives the panel the whole card, ◨ hides it. A side
  whole is what this device looks at, as its focus is (`View.whole`,
  the column's `whole` in the page's model; #3254): another window on
  the same machine keeps its own. `cardOf` reads it for the side the
  focus is in, and Mod+F does what the buttons do,
  one change of the view (`sideWhole`, which `column.maximize` runs
  there in place of the engine's call, so `banda act` does the same).
  A Thread in focus as a tab belongs to its host's panel for this
  action, even across workspaces. Its own Group stays as it was (#4919).
  The view's two sides are the Group's first column and the rest, so a
  Thread the old window left behind another Pane is put first by that act
  (`threadFirst`, #3879), never by a look.
  A side is whole only while the focus stays in it, and that rule is
  the model's (`look`,
  `platform/tiling/src/view.rs`), so the card watches nothing: a Pane
  the Person goes to shows, one closed that sends the focus back shows
  the two sides, and a Pane an Agent opens behind a hidden panel moves
  no focus and is a dot on ◨, which then stands in the Agent's head.
  A Pane's header in the card ends with its two doors (`Doors` of `next/Panel.tsx`, rows 97 and 98):
  over the whole window and back (`pane.zoom`, Alt+Shift+F, the
  window's `useZoom`: the Pane alone in the card's room, the sidebar
  gone, the Bar kept), and in a window of its own (`pane.pop-out`), whose
  place in the card says so and offers "Back here". Alt+O
  (`overview.toggle`) puts the overview over the card
  (`next/Overview.tsx`, row 99), drawn from the Window's root after the
  pages' layer, as every cover is (`window/Shell.tsx`, #4418): every open Task a small card, its mark,
  Project and Panes, the Panes of no Task below, as `groupsOf` of
  `tiling/card.ts` reads them; a field finds by name, the arrows pick,
  ↵ goes there by `pane.pick`, the sidebar row's action. A Thread and a Pane stacked
  in one column have no ⤢ and no ◨: one column cannot say which side
  has the card. One of the panel's tabs is Details (row 44;
  #5717): the Agent's Thread owns that card, and the card of the window
  only gives it a place, the kit's `Aside`, as a header gives a Pane's
  buttons one (`InHeader`). The Thread keeps whether its details show,
  one state wherever they stand: beside its messages while it has room
  and no panel shows, else in the place, where their tab is a tab as any
  other (`card/details.ts`). It has its ×, which runs the Thread's own
  switch (`useAsideSwitch`); it is carried along its row, and stands
  before the Pane it was put before, which the Thread keeps for the card
  with its own args (`AsideSwitch`'s `kept`), so a restart finds it
  there; and the key that brings a Pane back
  (`pane.reopen`) brings it back first while no Pane was closed after it.
  The Thread's ☰ and Ctrl+Shift+B show them and hide them, and bring the
  tab to the front from behind another. Which tab is in front is the
  card's to say, and derived (`detailsFront`): the details while they
  are asked for and the focus is in the Agent, else the Pane in front.
  The focus gone to a Pane or to another Task puts them back, so coming
  back shows the Pane. A Task opens on its Pane, and ☰ with the panel
  hidden and no room beside the messages shows the panel first. With no
  Pane beside the Agent and no room beside its messages, ☰ or the key
  opens the panel with the details as its one tab, whose × closes it
  again; it never opens so by itself. With
  room for one side only, where the Thread is the first tab, the details
  are the tab after it. A Thread with no card to
  draw takes no place. The panel is one tile or two (row 39): the Group's
  first column beside the Thread's is the upper and every column after it
  the lower, each with its own tabs and + (row 40). What a tab opens stands
  in its own tile (`openingHere`), and so does what a key or the Banda
  menu opens while a Task is in the card (#3956). The file Files' Follow
  goes to stands in the tile the tree is not in, and splits a whole panel
  (`apart` of `tiling/opening.ts`, #4635). A tab is carried
  (`card/carry.ts`, rows 41 and 51) along its row, to the other, or below to split the panel, and
  dropped it is a `workspaces.move_pane`, which `tabMoved` of
  `tiling/card.ts` words. Tabs get narrower together, down to a few
  letters of their names; then the row scrolls (#3883), under a tab
  carried near its end too (the kit's `edge-scroll`, which the Tiling's
  drags ask as well), and keeps the one in front in sight. The border
  between the two sides is dragged (`next/Border.tsx`, row 52): the Agent's column is as
  wide as the Thread's column says, the engine's `width` as a share of
  the card (`workspaces.size`), drawn between the two sides' leasts, and
  half of the card until its Person sizes it; a double-click gives the
  half back. It goes as far as the hand and no further (ADR 0229): no
  set width holds it and nothing is drawn over it, on the sidebar's edge
  and the line between two tiles too. Alt+R and Alt+Shift+R step it
  round `tiling.toml`'s `presets` the card has room for (row 53),
  Ctrl+Alt+Right and Left wider and narrower to the ends (#4222;
  `agentStep` of `tiling/card.ts`). The three borders use the kit's
  `useBorderDrag` for capture and cancellation (#5054). Each previews
  its own size and saves on release. Losing capture, Esc and removal
  of the handle all restore the previous size.
  The line between the split panel's two
  tiles is the same border down the card (#4201): the upper tile's column
  keeps its share of the panel (`workspaces.tile_height`; halves with
  none), and Ctrl+Alt+Up and Down step the tile in focus through
  `tiling.toml`'s `heights` (`tileStep`). Every Pane of every workspace stays
  mounted, so coming back to a Task reuses it. Only the Panes in
  sight draw. The card sizes its grid tracks directly. The `tile-focused`,
  `tile-selected` and `tabs-focused` variants in Banda UI target only the
  controls that change, so a key need not restyle the whole Thread (#5092).
  With no room for two sides every Pane is a tab, the
  Thread first. Shift+Enter on a Task opens it in its own window on the
  desktop or in a browser tab (`pane.pop-out`, #4263). On a phone
  "Open beside" (`pane.beside`) adds its Thread to the current card
  (row 96): a pair of this device's view (`View.beside`), whose rule is
  `look`'s, one place a Thread and gone with either Pane. The focus on
  it keeps the host's card, it in front (`besideIn` of `tiling/card.ts`);
  its tab's × takes it out (`pane.unbeside`) and closes nothing.
  The drawer and overview make the card inert. `sightNow` reads
  `inCard` of `tiling/tiles.ts` to tell which Panes are visible.
  The Tiling declares the card's actions and their default keys. The menu
  and key router use `CARD_ACTIONS` (`window/keys.ts`). Arrangement
  commands with `formerKeys` still run by ID, outside the menu.
  The same three `keysTo` entries the look reads tell `window/keys.ts`
  how to take keys from a still running older engine. Undo keeps its
  shortcut while the toast offers it. A second Arrange updates the same
  toast while visible. After Undo, a fresh ID keeps the old toast's
  delayed dismissal from taking the next Undo with it.
  A retired ⌘ key stays free even
  where it would also run a Ctrl shortcut on a Mac. Settings identifies
  a binding by its scope and key, even within an inline table (#5050).
  The arrows go between Agent and panel and
  along the tabs, stopping at their ends (`cardStep` in `tiling/card.ts`).
  The view menu switches between Inbox and Projects. A close by
  hand asks once before it ends a
  program that runs (row 56): a Pane says what its close ends in its
  label (`Label.ends`, the program a terminal's shell runs in front),
  and the tab's ×, a head's ×, the key and the sidebar's row all close
  through `window/closing.ts`, one question for each Window, which
  closes at once where nothing ends and else brings the Pane in front
  and has the card ask under its tab (`window/Asks.tsx`: Keep, Esc; Close,
  Enter). A window of its own asks the same, in its own page, where the
  Pane is drawn and says what it ends (#4277). A Task has no ×: the key
  leaves its Agent in focus, as its tab
  has none, but a Thread beside another's, which leaves the card (#4248).
  An archive or a delete puts the Task away with its Group
  (`pane.put-away` with `group`, `puttingAway` of `window/closing.ts`,
  #4249): its other Panes close with its Agent's, and one that ends a
  program is asked about the same way, the questions one after another;
  Later and a move put away its Agent's Pane alone. What the window draws runs an action as its key does there
  (`byHand`). It is a courtesy to the hand and no right: a Pane that
  closes itself (`PaneProps.close`), an Agent's close and the CLI's are
  not asked, and the engine checks nothing. What a close took comes
  back: the engine keeps the Pane a Task's Group closed last
  (`Workspace.closed`), and one action of the Tiling's, `pane.reopen`
  (Ctrl Shift T, ⌘ on a Mac), asks it back by `workspaces.reopen`. Its
  key and "Reopen ‹its name›" under + are available only
  while there is one to bring back (`closedIn` of `tiling/card.ts`):
  none once a Pane that is the same one by its kind's `own` args or
  `identity` stands in its Group or in none, which the engine does not
  ask. Only
  the root takes
  `next/`. It shares `card/` with a Task in its own window
  (`architecture.test.ts`).
- **The workspaces** keep the arrangement. The card reads the current
  Group from it and draws no workspace controls. Columns, Panes and
  their positions still belong to the engine (ADR 0188, decision 5).
  The card and Overview use `tiling/shows.ts` to read whether a Pane
  shows an Item and how it calls. The sidebar asks `groupTasks` in
  `window/shows.ts` which Task lists each Group's Panes.
  - Opening a Pane already shown goes to its workspace and focuses it.
    `tiling/opening.ts` supplies the opener and requested placement.
  - A Pane leaves when it closes or its place shows another Pane, or the
    same with other args; moving it to another column or workspace draws
    it again without that.
  - The workspaces live in the engine (ADR 0005, decision 3; ADR 0025):
    the `workspaces` module of this machine (`platform/workspaces/engine`)
    keeps the arrangement and its rules, and says each change in one
    event that holds it whole. The window keeps only the view, in its
    storage (`$BANDA_STATE/window` when that is set), and draws the two
    together (`tiling/arrange.ts`). An empty workspace the Person
    left goes by `workspaces.tidy`, which a window sends by itself only
    while it is in front, so a window behind never takes away the one
    the Person looks at on another device. A key works out its change with
    `model.ts` and sends it as one command; the window draws the event
    that comes back. Changes go one after another through one queue
    (`tiling/useTiling.ts`), each worked out from what the last one drew,
    so keys pressed quickly act as they would slowly. A Pane's new args
    are drawn at once and kept over the arrangement until their event is,
    since a Pane works out its next args from the ones it drew. What a
    window kept before moves over once (`tiling/store.ts`). A Pane an
    Agent opened is marked until the Person has it in focus; the window
    keeps which of them they have looked at (`banda.looked`).
    What an Agent on another machine opens is placed here too, by this
    machine's engine: the window follows that machine's `pane.asked`
    while it shows one of its Threads (`tiling/asked.ts`; ADR 0120,
    decision 6).
- **One list of actions** (`client/web/src/window/actions.ts`) holds what the
  window does, each with a name, its key sheet section and a default key,
  by its physical place. Each is declared by its owner: an App's in its
  `defineModule`, the Tiling's in `client/web/src/tiling/actions.ts`,
  which take only what the Tiling's interface names (`Tiling`), and the
  Window's own beside the list. What opens, closes, picks and puts away a
  Pane is the Tiling's too (`client/web/src/tiling/opening.ts`): it says
  what is wanted and the engine places it. `window.json` copies each owner's for the
  engine, the Tiling's to `platform/workspaces/window.json`, and
  `banda keys` names the owner of each (ADR 0087, decision 13).
  With Alt as the mod, arrows focus, R and Shift+R cycle widths,
  Ctrl+Left and Right step the width and Ctrl+Up and Down the height.
  F expands the focused side and Shift+F zooms the Pane. Return starts
  a Task, Shift+Return a browser, N a new Pane, W closes, O opens the
  overview and A shows or hides the sidebar. The window
  takes these keys before any Pane hears them; a terminal gets every other
  key, Ctrl+W among them. `keys.toml` binds and frees keys over them (ADR
  0005, decision 11); Ctrl+Alt+Shift+K (`keys.reset`) is no file's, and
  brings the window's own keys back until the file changes; the Banda menu
  never chooses it by itself (`Action.byHand`). The settings Pane's
  Keys section shows the file's lines, and opens the key sheet in the
  window for the rest. `runAction` runs each by its id, from a key, a
  menu, a widget, a Pane, and from outside the window: `banda act` and an
  Agent's `act` tool, through the engine (`window/asked.ts`; ADR 0127,
  decision 2), to the device its Person touched last: on the desktop main
  holds the engine's road and hands it on; a browser at a door holds it
  itself, saying it can act and when it is touched (`browserAct` in
  `boot/browser.ts`; P1-7, #4185).
- **A new tile** (`pane.new`, Alt+N, the sidebar's +) opens as the first
  Pane the Window offers that has a start, a new Task while Tasks run
  (ADR 0143, decision 2). While that Pane shows nothing yet, the Window
  hands it `PaneProps.instead` (`launcher.tsx`): a button
  for each other Pane a tile can become, which takes its place. The
  start screen draws it as it is; the Window names no App in it.
- **With nothing open**, `next/Card.tsx` offers New (`pane.new`) or
  choosing a Task in the sidebar. On first run it shows the first
  Arc's draft once the machine has said where its No Project is.
- **The sidebar** lists Tasks in Inbox or Projects with one or two
  lines per card. The view menu sets the layout, lines, order of
  Your turn and whether to show an Arc's Tasks. View and Settings send
  each choice in order, even a return to what still shows while a write
  is in flight (#5129). `next/Side.tsx` holds Search and + New, each a
  button for an existing action.
  One pure function, `sidebarOf` in `client/web/src/sidebar/model/drawn.ts`,
  says what the sidebar draws, from what it is given: the rows of
  `rows.ts`, laid out by `inbox.ts`, as the flat list of `flat.ts`, with
  each tab's count, the bar's counts and the one order Alt+U walks; its
  input and output are the contract the engine fills in SE7. In Projects
  it also gives the bar the Task to reveal and each shared heading its
  folders and their machines. The window keeps of its own only the order
  under the pointer (`still.ts`).
  `banda look` resolves `sidebar.toml` (`platform/look/engine/src/sidebar.rs`).
  It reports retired settings such as `preset`, `card = "auto"` and
  `group = "machine"` and applies the remaining keys. The View menu writes
  one key at a time and keeps the Person's other keys and comments.
  The open Panes that are no Task's close the Inbox, in a
  section "Panes" (ADR 0143, decision 3). Its parts and its border are in
  [`src/sidebar/README.md`](src/sidebar/README.md). The sidebar
  knows nothing of Threads: each module's Watch reports a `Listed` per
  row (its title, mark, times, what calls the Person, what it was last
  asked, and the Pane a click opens). A new Thread opens as a Thread
  Pane with no Thread yet; its first message starts one (ADR 0006).
  - Each Thread shows its Agent's Mark (ADR 0005, decision 8). The engine
    lists each Thread with its latest turn that began (when, and why it
    ended as it did), its Questions that wait (with their titles) and the
    start of its latest message; the list follows them from
    `message.posted`, `turn.started`, `turn.ended` and the `question.*`
    facts. The pane's rules (`marks.ts`) say what that
    means: a Question asks, a failed or interrupted turn failed, a turn
    that finished is done, a running one works, and anything else rests.
  - A turn that finished or failed settles once the Person has seen it: a
    Thread Pane with the focus marks its latest ended turn seen, in the
    window's storage (`seen.ts`). The engine never hears of it.
- **The bar's Mark** shows the loudest of what every Project calls the Person
  for, with how many things wait for them when more than one does, and of
  this machine's Projects that wait in Your turn, as the sidebar says
  them (`useProjectsMark`; ADR 0161, decision 6), in its look alone. A
  module offers a `Watch` for this: a component the window draws for
  each Project while the engine runs the module, which shows nothing and
  reports a Mark state, a count and the Project's rows for the sidebar
  (`Report` in `client/ui/src/pane.ts`). The bar and the sidebar read the same
  report, so they never disagree, and the bar knows even while the sidebar
  is hidden. The window combines them (`client/web/src/bar`) and knows
  nothing of Threads. Another machine's Watches start anew each time it is
  back, and say their lists one by one: until the Watch of each Task there
  has said its own, that Project's Tasks stand as last heard (`takeLists`
  in `calls/stores.ts`).
- **Calls** (ADR 0011, ADR 0056). A row whose Mark is done, asking or
  failed calls the Person (`callsOf` in `client/ui/src/pane.ts`). The window
  knows what calls, for the Marks, the rings and `Alt+U`; and where the
  Person looks (`client/web/src/calls`). What calls has one order, the
  sidebar's as the Person arranged it (`sidebarOf` in
  `client/web/src/sidebar/model/drawn.ts`): the sidebar list draws it,
  `Alt+U` walks it, and the bar's counts, the small inbox they open and
  the number beside a phone's way back (`useYourTurn`) read it too
  (ADR 0079, ADR 0087, ADR 0098).
  The window knows nothing of Threads: a Pane kind's `shows` names the
  thing it shows, so the window knows when the Person looks at it (its
  Pane has the focus and the window is in front), sees it on screen, or
  is elsewhere.
  - An Arc's line shows its own `ThreadMark` as an arch (#5230). It takes
    its look and activity from `lookOf` and follows the pointer like a Task
    card.
  - An Arc's unread messages are its engine's count (ADR 0187, decision
    8), which its card carries (`Listed.arc`). The window counts no
    message.
  - A Pane that calls and is no Task, as a terminal whose command ended
    (ADR 0161, decision 1), is listed with `task: false`. The stores keep
    it apart from the Tasks (`panes`, beside `items`), so no list of
    Tasks and no count takes it: it calls, shows on the bar's Mark, and
    `Alt+U` reaches it after what the sidebar lists. One on a machine
    out of reach calls no one, as no look reaches it.
  - The `notifications` module tells of it (`platform/notifications/pane`),
    from its `start`, asking the window only what it knows (`WindowApi`:
    `items`, `calls`, `telling`, `here`, `sight`, `look`, `projects`,
    `run`). What of a machine's Tasks is news, and whether this device
    tells of it, the machine says (`telling`, `devices/telling.ts`; ADR
    0196); of the rest the window finds out, by what called before and
    what had a list at all (`itself.ts`). What stops calling is taken
    back, even before it was told. A toast's
    button goes to its Thread by the Window's `pane.pick`, the one way to
    go to an Agent, which a sidebar row, the small inbox and `Alt+U` run
    too (ADR 0087, decision 7).
  - It gathers the news for a tenth of a second and tells of each where
    the Person looks (`tell.ts`): nothing while they look at it; the sound
    when it is on screen; the sound and a toast when it is elsewhere in
    the window (Sonner's, `toast.tsx`, gone by itself after 5 to 12 s); the sound
    and a system notification when the window is behind (`system.ts`).
  - Another part tells the Person in plain data, by running
    `notifications.tell` with a `Told` (`told.ts`): a key, a kind, the
    words and buttons that are actions by id, and the Project and thing it
    is of, which name the Project and tell nothing while the thing is on
    screen. The Problems do (ADR 0039), and git when a run ends with no
    card of its Project in sight.
    A call's toast is one too (`toldOfCall`), so every notice told is
    data: the last five are kept in the window's storage (`recent.ts`),
    and the bell on the bar shows them again, across a restart.
  - A system notification is the desktop's, through the module's desktop
    part (`platform/notifications/desktop/src/notices.ts`):
    the module asks for it through `window.banda.notifications`, its bridge (by `hostOf`), with the mark
    still in its state as its icon (`stillMark`, drawn to a PNG), and the
    desktop shows it silent, takes it back once the Person sees the
    Thread, and says when they click it; the window comes to the front and
    goes there. More than two at once make one. While Omarchy's Do Not
    Disturb is on (`omarchy-shell notifications isDnd`), only the Marks
    change. On Windows, whose Do Not Disturb Banda cannot read, the
    notification carries Windows' own sound instead of Banda's, unless
    `[sound]` or what told it gives it none, so Do Not Disturb silences
    and holds it (ADR 0090, decision 7). The end-to-end tests run with a recorded desktop
    (`BANDA_DESKTOP=recorded`), so nothing reaches the screen.
  - Every step of this is the Person's to choose: `[notify]` in
    `look.toml` (`platform/look/engine/src/notify.rs`) turns the system notifications to
    always or off and the toasts to always or off, drops the words, keeps
    no quiet but its own, or leaves done, asking or failed to the Marks.
    The window holds Banda's defaults till the look comes
    (`calls/settings.ts`).
  - Banda's Quiet is the Person's, the same on every machine of their
    network (ADR 0098, decision 21; ADR 0181): `calls/quiet.ts` follows
    `network.quieted` and sets `network.quiet`, and while it holds nothing
    is told here and no machine pushes (`platform/notifications/engine`). The
    desktop's Do Not Disturb stays apart, the device's own: it hides what
    this device shows, and the call still counts as told.
  - A Thread Pane marks its turn seen only with the focus in the window in
    front, so a Thread that finishes behind another window calls.
- **Sounds** (ADR 0009). Of the news, the window plays the loudest, and
  for 1.5 s after plays only a louder one.
  - The sounds are made in code with Web Audio, in `client/ui/src/sound`: a
    few instruments (a bell, a marimba bar, a bubble, a string), five
    families that play the three calls on them, and the level of each
    sound, measured so done is the softest and asking the clearest in
    every family. Their noise is seeded, so a sound is the same every
    time.
  - What the Person chose is `[sound]` in `look.toml` (`platform/look/engine/src/sound.rs`):
    the family, the volume, the room, and each call on, off or borrowed
    from another family. The page takes it with the look
    (`useLookSound`); until the first look comes, the defaults play.
    Electron lets the page play sound before the first click.
- **Settings** (`client/web/src/settings/`; ADR 0016, ADR 0149) is a Pane
  of the window's own over the settings files, which keeps no setting of
  its own: every value is the look's.
  - `sections.ts` lists the sections, the Window's own and each App's
    (`Module.settings`), and groups each section's rows from its files'
    schemas: a key marked a Person's (`x-person`) is a row, the rest is
    found by the search and counted in the foot (`More.tsx`).
  - `Settings.tsx` draws the list, the search and a section's page.
    The search shows its slash with the kit's plain `Kbd` (#5062).
    `SettingRow` draws a row and finds its own problems, a section's
    `Body` draws what the schema cannot (Appearance's theme cards, the
    Settings files' list), and `FileLine.tsx` says whose copy a file is.
  - The Project and machine pickers accept the next icon while the engine
    saves the first. `usePicks` keeps each row's writes in order through
    `projects.update` for a Project and `keys.settings_set` for a machine.
  - A section with a part of the machine's shows the machine picked
    (`use-shown-machine.ts`). One writer per section,
    `writerOf` in `machine-settings.ts`, writes a machine's key through
    its engine as the Person and the rest to this device's files, for its
    rows and its Body alike. A section declaring `across` also gets the
    other machines, each with its engine, writer and a link to its own
    details. Agents combines their Account lists (ADR 0203).
  - A Sheet that declares `elsewhere` and `across` gets the same machine
    switch with **All machines** first. With that choice it receives
    each machine's session. Usage combines the readings (ADR 0213).
  - What of it the Person may change, the engine that writes it says
    (`useMay`, `settings.may`, #4198): a row it would refuse says the
    engine's words and how it stands, with no control; an engine from
    before answers it not, and the row offers the change. A browser tab
    writes as the desktop does. `device.settings.own` says only whether
    this device is its machine's own window, which picks its look (ADR
    0146, decision 4).
  - In Machines, `AddMachine` owns Connect, Install and Add. The existing
    machine's Test and Add share `MachineConnection`. `adding.ts` previews
    name and icon changes on Connect and settles them on the new machine's
    first welcome. It reads the current names from `KeptHosts` then, even
    if Settings has closed, leaving out the new machine itself (#5063).
    All open rows share one `network.unmet` stream from this
    machine. Each Network line reads its host key from the list. Closing
    the last row stops the stream and drops the list.
  - The words of a row, its title, its about and its options, are the
    Rust doc comments the schema carries, never typed here again.
- In Settings → Machines → Devices, `devices/InviteDialog.tsx` shows the relay QR
  for a phone when the engine offers the relay first and has answered.
  With a tailnet door too, Browser switches the code and link together
  on the same invitation. Member invitations keep their browser code.

- **The page is one build for Banda, Banda Dev and a checkout** (ADR
  0141, decision 5). What a browser or a phone sees of which Banda it is
  comes from files, not from the page's code: `index.html`'s title and
  theme colour, `public/manifest.webmanifest` and the icons are Banda's,
  and `public/channels/<folder>/` holds Banda Dev's and a checkout's,
  drawn by `client/desktop/icons/draw.mjs` from the channel's name and
  colour. The build writes each of those folders its own `index.html`
  (`vite.config.ts`), and the engine of that Banda serves its folder's
  files first (`engine/src/page.rs`). The desktop's window loads the
  page's own, whichever Banda it is.

### A draft's own folder

A new Task in No Project stands in its machine's own ID, where the engine
has no Project, until it makes a folder of its own (ADR 0046, decision
2). Its kind says how (`PaneKind.folder`). A Pane that works in a folder
(`inCopy`, or `inFolder` as Files' two) waits for it: `window/draft-folder.ts`
has the draft make it, writes in its args what it keeps, and then opens
the Pane in that Project, in the draft's Group. The Window's three doors
ask it first: a tile's (`window/frame.ts`), a key's or an action's
(`window/opening.ts`) and the drawer's. One refused opens nothing and a
notice says why; one whose draft is closed or moved by then opens nothing. A browser works in no folder, and makes none.

### A Pane in a Copy

A Pane may work in a Copy of its Project's folder (ADR 0145, decision
10), named by a string `copy` in its args, or as its kind says
(`PaneKind.copy`: a Task's Pane names the Copy it started in). A kind
that acts in a folder says `inCopy`: the Diff and a terminal. Files and
a file do not: they name whole paths, and a file's says its Copy. Files'
key gives its Pane the Copy `Here.pane` says the Pane in focus works in,
and that Pane reads only its top folder there.

- **At the mount** (`tiling/mount.tsx`), such a Pane with a Copy gets its
  engine as that Copy's (`Engine.in`), so what it asks of its Project
  is the Copy's with no word of it from the Pane.
- **As it opens** (`window/opening.ts`), one that names no Copy takes
  the Copy of the Pane in focus, when that is in the same Project
  (`besideCopy`): the Diff's key and a new terminal beside a Task in a
  Copy are in its Copy. The Pane it comes from, as a click in a tile or
  an Agent's Thread names it, says the Copy before the one in focus
  does. What a Pane opens itself, in its own Project, takes that Pane's
  Copy at the mount, wherever it is drawn: a tile, the drawer, a peek or
  a window of its own; what an action it runs opens, in a tile or the
  drawer, by the `from` it names. The Copy is kept in the Pane's args, so it stays
  as the Pane moves. One sent to the drawer by a key takes none; and
  one whose Copy is gone says so, by the engine's refusal.

## Checks

- **Architecture tests.** In the window
  (`client/web/src/architecture.test.ts`), only `modules.ts` and the
  bridge's table name a module's package, and nothing more animates a size
  or a place (ADR 0088). Its tests find the Apps' and platform parts'
  folders by their `app.toml` through `parts`
  (`@banda/ui/testing/architecture`), which fails when it finds none. The
  look check (`client/web/src/look.test.ts`) reads the same files that draw,
  stylesheets too, with `look` (`@banda/ui/testing/look`): a colour, corner,
  type size, shadow, layer or length off Banda UI is refused, and a gap,
  height, sign's size, weight or time off the set (ADR 0228, decision 3),
  but for the cases its lists hold by group, each with its reason, here
  and in `@banda/ui/testing/look-measures`, lists that only fall (ADR
  0113). The `:has` check
  (`client/web/src/has.test.ts`) reads them too: a rule with `:has` styles
  the element that has and no other, as a rule that styles another by it
  (`group-has-*`, `has-[…]:[&>…]`) makes the page work every element's
  style out again at each element added anywhere, 40 ms a row of a Thread
  (#2448); its page says what to write instead. Of ADR 0087's checks, three ratchets that only
  fall hold what the Tiling imports of the Window, the App strings in the
  Window, the Tiling and the sidebar list, and a line ceiling on the
  Window's root (decisions 1 and 5); only the main Window and a Task's own
  window (`window/PoppedTask.tsx`) take the card's parts in `card/`, its
  tabs, their + and what carries them, which take neither window (#4263); what the sidebar list's components
  still take as code is listed, none of it a Project's or a Thread's verb,
  and the list pins no Project and writes no `agents.toml` or `tiling.toml`,
  as it runs the actions by id with the `run` only the Window gives
  (decision 11); a mark's rank is read only to pick the loudest, on the
  lines listed (decision 8); and the calls part reads no page and, of the
  Tiling, imports only its model (decision 9). The parts the Window draws on
  every move, each Tile and its Pane and the widgets, stay
  memoized (ADR 0088, decision 7). The page reads `window.banda` in two
  places, `boot/desktop.ts` for the Window and `hostOf` in
  `@banda/ui/desktop` for a module's Pane part, and only the adapter
  takes the bridge's type (ADR 0089, decisions 2 and 11); only the
  adapter's `device` satisfies the port. The core imports only itself, the contract and, in its bindings,
  React, reads no device, names no App and keeps no state at a module's top
  level but the constants listed; only the Window makes and gives the hosts
  and gives the machines; the desktop imports nothing of the page, which
  takes the bridge's table only as a type (decisions 1, 4 and 11). The page
  folds a fact into a view itself, an `apply` of a live Source that does
  more than read again, only in the files listed, each with its parity
  test or the issue that asks for one; and no source file of the client,
  a Pane or the SDK over 1,000 lines grows past its ceiling, which falls
  with it (the deep refactor plan's §7, checks 8 and 9);
  only the files listed read an Item (`useItem`, `web-item-readers`), as it
  lets an App read every one, or the Tasks the Agent of a Thread it names
  started (`useStarted`, `web-started-readers`), which gives those alone,
  for the tab of the Tasks an Arc leads (#3886), or the title of
  another machine's Task by its ID (`useTitleElsewhere`,
  `web-title-readers`), for an Arc's wake line (#4729).
