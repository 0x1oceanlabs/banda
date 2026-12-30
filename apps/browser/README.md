# Browser

The browser App: Chromium in a Pane, for the Person and every Agent
(ADR 0013, ADR 0029): the Person's tabs in the window, and a Project's
in a Chromium of its machine (ADR 0132). `pane/` is the Pane, its tabs
and its row; `desktop/` the Person's pages and their profile in Electron's main
process; `driver/` the driver of the Chromium an Agent's pages run in
on its Project's machine, and what Banda's hands do in a page, which
`desktop/` takes from it for a tab the Person lent (ADR 0132);
`engine/` the tools for Agents, which start the driver and ask it, and
ask the window of a lent tab.
[The architecture](../../docs/architecture.md#window) is the map this
page is one part of. A change to this App changes this page in the same
PR.

## What it does

- **The browser's pages** (ADR 0013) are Electron `<webview>`s in the
  window's layer over its workspaces (`PANE_LAYER`), which never moves:
  Electron destroys a `<webview>` that moves in the DOM. The browser Pane
  draws an empty slot, and its page follows the slot on every frame, cut
  to what the workspace shows of it (`apps/browser/pane/src/pages.ts`).
  - The desktop attaches a page only in the browser's profile, the
    Person's, `persist:browser`: the window loads no page for an Agent,
    whose tabs are its machine's (ADR 0132, slice 4). Every page is
    sandboxed, context-isolated and without Node. A fixed sandboxed
    preload supplies synchronous `prompt` (ADR 0060); a site asks
    before it uses the camera, the location or another program, over the
    window its page is in, and downloads go to the Person's Downloads
    (`apps/browser/desktop/src/profile.ts`). The desktop keeps the list
    of this run's downloads, and every window that shows a browser lists
    them all (#4902). A local file Chromium does
    not show, typed in the Person's own tab, is not saved: the tab's
    Pane shows it with `show.file@1` where that runs, or else downloads
    it again from the tab, which saves it; a tab lent to a Thread or a
    site's download is saved as before (#2763). A tab given an address
    that answers a download shows again what it showed, or is a new tab
    again, or goes where a page opened it, so it keeps the address no
    more (#3366). The extensions live in
    that profile (`Extensions`, ADR 0020). What a Banda before slice 4
    kept of an Agent's tab in a Pane's args, a tab that names its
    Project as `agents` or an address alone, is left out as the args
    are read (`readArgs`), and its profile, `persist:agents-<project>`,
    attaches no page: the window removes its folder as it starts
    (`forgetAgents`, #2068).
  - Page dialogs are owned by `Dialogs` in main and drawn at the center of
    their page. Native callbacks, the prompt shim, the Person's bridge and
    Agent actions share a dialog ID; the first answer wins (ADR 0060).
  - Banda's Alt keys and the browser's Ctrl keys are taken from the page in
    `before-input-event` and pressed again in the window, so the actions
    and the Pane hear them as their own. A key a page hears while
    Banda's hands act in it (`Tabs.hands`) stays the page's, and the
    window hears none. An Agent's press of one of Banda's keys in force
    there is refused before the hands touch the page: they send its key
    once, held back from the page, and main reads it in
    `before-input-event`, which Electron tells of a key sent with
    `sendInputEvent` before that returns, as Electron makes it
    (`apps/browser/desktop/src/keys.ts`; ADR 0083, decision 3). A key
    of theirs the page leaves unhandled goes on to the window as the
    Person's does, where only the app menu's keys act: Linux and Windows
    have no menu, and a Mac's hears a key only with its native event,
    which a key sent with `sendInputEvent` has not. A key added to the
    menu is checked against this rule.
  - Misspelled words are underlined, in the pages and in what the Person
    writes in Banda, as `spelling` in `browser.toml` says. Chromium's own
    switch stops the underlines and not the dictionary, which it fetches
    from Google on Linux: so no session has a language to check until the
    file reads, and none while it says no
    (`apps/browser/desktop/src/spelling.ts`, #5226).
  - A sideways swipe over a page is the page's while it can still scroll
    that way, its own view or anything in it, and the window's Strip's
    otherwise, as over any Pane (ADR 0025). The page's preload reads the
    wheel as the window does (`Swipe`, `@banda/ui/lib/swipe`) and says
    once, as a swipe picks its way, whose it is (`passSwipes`); of a
    swipe the page has no use for it tells main each wheel event, main
    tells the window (`swipes.ts`), and the window sends it on the
    page's slot, in the window's pixels, where the Strip hears it. A
    page with room keeps the swipe that takes it to its end. An event
    the page took for itself stays its own, and one the page made up
    counts for nothing, nor one Banda's hands made, nor one in a frame
    inside it.
  - A page takes the keys as an iframe does, with no focus event of its
    own; its tile takes the focus once the window blurs.
  - A page is of the window that draws its Pane, and there is one for a
    tab (#4802): as a Pane goes to a window of its own, Banda's window
    lets its pages go, and that window loads the tab at its address; as
    it comes back, the tab loads where it stood there. Electron moves no
    `<webview>` between windows, so what was typed in the page or its
    scroll does not come along, and a lend of the tab ends, as of one
    closed. An App's site (`SitePane`) opens at its start again: its
    Pane keeps no address of a page in it.
  - A Pane keeps its tabs in its args, and holds their pages while it
    has them: only the shown tab's page follows the slot, and a tab is
    made a page the first time it shows. A page's new tabs and its
    icon come from the desktop as `browser.listen`, by the page's web
    contents ID; what is told of a tab goes to the window that holds
    its page, Banda's or a Pane's own (#4887). Banda's page shows no remote image, so the desktop
    fetches the icon in the page's profile, of 64 KB at most, read as a
    machine's tab's is (`readIcon` in `driver/src/icons.ts`, #4348).
  - A page opens in the Person's external browser from its right-click
    menu. At Google's sign-in, which Google may refuse in a browser inside
    another app, main keeps where the Person was going before it
    (`apps/browser/desktop/src/outside.ts`, #5356): that address opens,
    never the sign-in's own, and a line over Google's refusal offers it. A
    site's own sign-in on the way there, known by its OAuth or SAML
    request, is no such address. A sign-in the tab was opened at offers
    nothing. Not followed: a sign-in in a window of its own, and an App's
    site shows no line (#5630).
  - Agents drive tabs with Banda's tools (ADR 0029). Of the window's
    tabs, an Agent reaches only those the Person lent its Thread (ADR
    0083, decision 4): for one of them the engine part asks main, and
    each request names the call's Project and its Agent. Main answers
    only about the tabs in that call's reach
    (`apps/browser/desktop/src/asked.ts`, `Tabs.seen`). A tab outside
    its reach is refused as one there is not, and so is a tab a lent
    tab's page opened. The workspaces' `panes` tool shows an Agent, of
    a browser's args, which machine's tabs it shows and no more, and
    `open_pane` opens it no browser.
  - The Person lends one of their tabs to a Thread of the Pane's Project
    by a gesture in the tab: the mark at the address's end, or the
    action `browser.lend` (Alt+Shift+L), pressed in the Pane or in the
    page it shows; the page tells main on the bridge's channel of the
    same name. An Agent's press of it is refused, as of each of Banda's
    keys (above). `Tabs` keeps each lend, which ends as the Person takes it
    back, the tab closes, or the Thread's session ends: its Project lists
    it no more (the bridge's `ended`), or the engine starts again, as the
    boot its `welcome` says changes. As one ends, `Drive` ends the
    Thread's hold on the tab at once, a call that runs there too, and a
    call whose tab left its reach meanwhile answers as for a tab there is
    not. On a lent tab an Agent goes, reads and acts only at an http or
    https address, and never at a site the Person denied every Agent.
    The engine alone checks the site (`machine/gate.rs`, `in_window`;
    #2573, B2). Before each of an Agent's calls there it asks main
    `where` the tab is, refused where the Agent waits for the Person on
    it. A move is refused to a site the Person denied, and an address on
    a site with no rule loads nothing before their yes, as in a machine's
    tab (below, #5601): the engine then takes the tab there itself, if it
    is still where it was as the Agent asked. That load is in no turn of
    the Agent's, whose end would end its drive, so the drive ends as the
    tab loaded (`drive.ts`). A read or an
    action is checked as in a machine's tab (below), and a read again
    where it ended; no call of these tells of a denied site it ended on.
    A site with no rule asks in the Agent's Task, of the Person's own
    tab, signed in as them, apart from the machine's tabs, and a lend
    that ends takes that Question back. The engine names main the host
    it checked (`checked`), and main begins the call only while the tab
    is still there, or goes there, or answers `conflict`: the Agent
    hears so, the engine checks the site where the tab went, and nothing
    is sent twice. Main does no call that names none, as an engine from
    before might send.
    Each lend and each end goes to the engine as `browser.lent`, whose
    fact the agents module posts in the Thread as a notice its Agent
    reads before its next message, the page's title quoted
    (`apps/browser/desktop/src/lends.ts`).
  - Main's hands are Playwright, over each tab's own CDP socket
    (`apps/browser/desktop/src/cdp.ts`): an Effect HTTP server on
    127.0.0.1 whose sockets each see one tab, at an address with a
    secret of its own that opens once, within seconds, and is never
    written down. No endpoint drives the whole browser. A tab's `webContents.debugger` is
    attached while a client uses it, and each client's session on it is a
    Chromium session of its own; a client is a scope, so one that leaves
    detaches. A client hears all it is sent, in order, or loses its
    socket: one with more than `HELD` (128 MiB) sent and not read,
    besides its biggest message, is cut, as if it left (#357). A tab
    with a client's session is told `driven`: it shows the Agent's mark
    and keeps drawing while hidden; a click on the mark sends
    `browser.stop`, which ends every session on it. A tab an extension
    asks for goes to the browser the Person was in last, or opens a new
    one, through the browser module's `start` (`openFromExtension`); it
    is asked of the window of the page the Person looks at, and in a
    Pane's own goes to the browser there (#4889);
    tabs asked for while that new Pane is not drawn yet wait for it and
    go into it, each with the ID the extension was told (#4554).
    A tab waits so for a Pane `placeBeside` opened in its window, by
    where it goes: beside the Thread a workspace shows, else the browser
    the Person was in last. Where the Pane is not drawn in 10 s, a tab
    that waited is placed again once, and after a second wait, no more:
    its card still has Watch. The module's stop ends its window's waits
    (#4584).
  - `browser_open` opens a machine's tab (ADR 0132, slices 1 and 4),
    whichever window is open, so the tab lives on when the window
    closes; the Person's own `browser.open` does too. The window opens
    none for either. The engine part starts the
    driver on the engine's Node (`apps/browser/engine/src/driver.rs`),
    one for every Project, so no page may end it: Playwright is patched
    for a message longer than a string can be (`driver/patches/`), and
    what it leaves unhandled is said and no more (#5375). It drives the
    Chromium the engine fetched
    (`chromium.rs`), in the Project's own profile, `browser/profile`
    under the Project's data. Its ids count from 100001, so none is a
    window's, and on across the engine's runs (`browser-tabs` in the
    machine's data), so a Pane that kept an old tab's id never
    meets a new tab by it. Each tab it opens blocks ads and trackers
    while the machine's `blocker` is on (decision 4); `agents.blocker`,
    which an Agent may set too, only turns that off, for the Agents'
    tabs alone (#2068); Settings has its row, for the machine shown
    (#5338). Both are the machine's, for every Project; a
    Project's Chromium switches as its next tab opens. The driver stops
    the requests the window's lists name, or answers them with the
    lists' stand-in (`driver/src/blocker.ts`); it hides no element and
    stops no WebSocket. It fetches the lists from GitHub with nothing of
    the Person's, and keeps them a day in `blocker.bin` beside the
    Chromium. A machine with no network opens its tabs all the same.
    Chromium reads a request's body into memory to pause it, unless it
    is a file of the disk: one of some hundreds of MB that a page made
    itself can end the Project's Chromium while its tabs block, and the
    next tab starts it again.
    The engine keeps which tabs are the machine's and each
    one's Project (`machine.rs`): a tab stays where it opened, a call
    on it asks the driver, and another Project's Agent hears of a tab
    there is not. `browser_tabs` lists the tabs the Person lent in the
    window, and the machine's. For a machine's tab the engine checks what main checks
    for its own, in the same words (`machine/gate.rs`): the two
    switches of `browser.toml`, and the Person's say on the page's site
    (`site.rs`, whose host of a page is the driver's and main's `hostAt`:
    both run the cases of `apps/browser/cases/sites.json`). An action
    names the host checked, and the driver does it only while the page
    is there: looked at as its turn comes, where one refused is checked
    again where the page is by now, and until its hands are done, as
    they stop where the page leaves (#5737). A site with no rule
    asks the Person in the Agent's Task (`asks.rs`; ADR 0132, decision
    5): a read or an action is refused at once, the fact `browser.asked` docks an ordinary Question on the
    Task's composer, Once, Always or Deny, and the engine part hears
    its `question.answered`. Once holds for that Agent until the engine
    restarts; Always and Deny are written to the machine's
    `browser.toml`. Then `browser.heard` says so, and the Task's Agent
    gets the Person's message, in the words a window's tab says it.
    After a restart a failed lookup of the Question retries before the
    answer is taken. The Listener commits its cursor with any immediate
    `browser.heard` (#4012). Applying the site rule, browser setup and
    loading tabs stay outside that write.
    Each fact the browser writes (`browser.asked`, `browser.heard`,
    `browser.unasked`, `browser.lent`) is declared once, with what it
    says, in `fact.rs`'s `facts!`, which the contract carries. A
    pass that names no Thread is refused with the setting that allows
    the site. An address the Agent names on such a site, by
    `browser_open` or `browser_navigate`, loads nothing before the
    Person's yes (ADR 0029, decision 7, B, as amended on 2026-12-09):
    the tab opens blank, or stays where it was, the call answers so
    (`Shown.asked`) rather than failing, its Question keeps the
    address, and on Once or Always the engine takes the tab there itself
    before `browser.heard`, which says where it is then. A page that
    went to such a site by itself, by a redirect, a click or
    `window.open`, asks at the first read or action, as before. Where a
    call ended is looked at again in either kind of tab (`landed`): a
    read is gated there, and one that ended on a site the Person denied
    tells nothing of the page. `browser_tabs`, and the tabs a call
    opened, name such a page by its site alone, and a snapshot of a page
    that was at two hosts while it was read is refused (#5601). A
    Question is kept with the tabs it was asked on: once the last of them
    closes, by `browser_close`, the Person, a Task that left the
    machine or its own page, or goes with a driver or a Chromium that
    ended (`machine/life.rs`, #2781), `browser.unasked` takes it back, and the
    Task asks no more (#1949). So does the engine as it starts, of each
    Question the run before still asked: what it was asked on ended with
    that run, and the Agent's next call asks again, once. An answer the
    run before took and never told, as it stopped while its setup ran or
    its tabs loaded, the engine tells as it starts, within a day: Banda
    stopped before it was done (#1956). A machine's tab
    ends with the Task that opened it: once that Task is deleted or
    archived (`thread.deleted`,
    `thread.archived`, heard as `task-ends`), the engine closes the
    tabs its Agent opened there (`machine/life.rs`, #2764), but a tab
    handed to the Person, which is theirs then; a turn's end closes
    none. One idle closes too: with no Agent's call for the machine's
    `agents.idle-minutes` (30 by default), and nothing that holds it, a
    Pane here whose browser keeps it (`pane.shown`, `pane.left`, heard
    as `panes`) or a watch from any device. A sweep each minute closes
    them, and lets go of a driver left with no tab, its Chromium with
    it (#1953). Where the system
    keeps Chromium's sandbox from the fetched Chromium (Ubuntu), the
    Person allows it once: the engine runs its setup in steps
    (`setup.rs`, `browser.setup` and its three; ADR 0140's sheet), Allow
    in the system's own password dialog, then Download. An Agent's call
    there asks in its Task, "Set up" or "Not now", and Settings →
    Browser has its row; on a machine with no screen session the step
    stops with `banda browser setup` for a terminal. The row needs a
    Project of that machine's: one with none shows no row, and the same
    command sets it up there (#5145). A
    Banda that carries no driver refuses `browser_open` in words.
  - Where the window was started without Chromium's sandbox, which its
    own pages then miss, it says so. Main reads it from how it was started
    (`sandbox.ts` in `desktop/`) and tells it with the browser's news: a
    quiet line over the Person's page, until they dismiss it on that
    device, and a row in Settings → Browser (`ProtectionLine.tsx`, its
    words in `protection.ts`). The pages open as ever. The step that
    brings the sandbox back on Ubuntu is the engine crate's (`window.rs`):
    `banda browser setup --window <AppImage>`, which main asks with
    `--check` how it stands. It holds for the versions an update puts
    beside that file; one moved or renamed is asked for again. Where
    the system refuses no sandbox, whoever started the window turned it
    off, and there is no step. While an engine older than the window runs,
    whose terminals may not know the step, the row says to open Banda again.
  - A Person's Pane watches a machine's tab through `browser.watch`
    (ADR 0132, slice 2): a stream of the page's address and title, and
    whether its history goes back and forward from there, by which the
    Pane dims Back and Forward (#3479; not told by an older driver, and
    then they stay lit), the Agent that drives it with its step and its
    cursor, the site its Task asks for, the page's dialog, which the
    Pane draws over the picture and the Person answers with a
    `browser.input` of its own (#3502), why the page did not open when
    its load failed, with the address asked for (`failed`, by
    Chromium's name of the error; `apps/browser/driver/src/loads.ts`),
    which the Pane says in words in place of the picture, as it does for
    the window's own tabs (`Unopened.tsx`, #2023), and JPEG frames from
    Chromium's screencast
    (`apps/browser/engine/src/watching.rs`,
    `apps/browser/driver/src/watch.ts`). The Pane acks each frame with
    `browser.watched`, and gets the latest once it did: a slow link
    misses frames, and none queues. One screencast feeds every watcher
    of a tab, 30 frames a second at most, and stops with the last. The
    page is laid out for the Pane that began to watch last of those
    that still watch, a phone's as a phone's, and stays as it is when
    the last one goes. A still page is pictured
    once more, sharp, for a finer screen. Only the Person watches, and
    no setting for Agents stops them; dropping the stream ends the
    watch, and the tab lives on. `browser.tabs` says each tab's
    `place`, `window` or `machine`.
  - The Person acts in a machine's tab (ADR 0132, slice 3):
    `browser.input` takes what their Pane heard of their pointer,
    wheel, keys, text and fingers, in the page's CSS pixels, under the
    Pane's own watch
    (`apps/browser/engine/src/acting.rs`), and the driver does each by
    CDP's `Input` domain, in an order of its own that waits for no
    Agent's call (`apps/browser/driver/src/input.ts`). The page is laid
    out for the watcher who acted last. A watch also says `typing`,
    whether the page's focus is where one types, and in it, as it
    changes, `pointer`, the shape the page asks for where the Person's
    pointer is, read after it moves or the wheel turns, at most every
    100 ms, a word of CSS's kept to a list (`PointerShape`, #2023): in
    `typing`, not an event of its own, as a Banda of the last Stable
    reads no new one; and `copied`, the text
    the Person copied or cut, to the watch that did, and what the page
    copied itself (`navigator.clipboard`, `execCommand("copy")`, its own
    answer to the copy or cut event, text only, up to 1 MiB) within a second of that watch's act; on an
    Agent's act, or from another site's frame, it goes to no one (#3544). Each Agent that
    called on the tab hears once, in its next answer, that the Person
    acted. `browser.stop` stops the Agent whose call came to the tab
    last, until `browser.let_drive`; `browser_handoff` hands the tab to
    the Person, until `browser.hand_back`, which answers whose step it
    was. Both waits are the engine's, with the tab (`machine.rs`): an
    Agent's call that meets one is refused in the window's words, one
    that runs still as it begins too. Each request the engine gives up
    on, refused so, dropped or late, it cancels by its id
    (`{"cancel": id}`), and an Agent's `navigate`, `snapshot`,
    `screenshot`, `act` or `wait_for` ends there in the tab's turn: the
    Person's own calls wait for none, a load stops, and an act not done
    yet clicks or types nothing (#2023). A Person's call runs on, as in
    their own browser, but for a file or an answer to a dialog or a file
    chooser in their `browser.input`: given up on, it goes to the page no
    more (#5454). A watch's `state` says `stopped` and
    `handed`, and the `question` to answer for a site. One who only looks, a viewer, watches an
    Agent's tab live and never one handed to a Person: `tabs` and
    `following` leave it out for them, their watch of it ends as it is
    handed, and their watch lays no page out, answers no chooser and
    keeps no tab open (#3418). `browser.close`, the tool `browser_close`,
    closes a machine's tab for everyone. A file chooser a page opens
    there waits in the driver, as its dialog does, and a watch's
    `state` says it (`chooser`): the Pane asks over the picture for
    rows of Files of the tab's Project on its machine, or files of the
    Person's own device, dropped or from its picker (#3678; a phone has
    the picker alone), and `Input::Files` gives the page those, the rows
    read as Files reads them for the Person, or none, which cancels it
    (#3559). While a Person answers one they opened no other opens, and
    a field that takes a folder refuses files (#5425). Rows of those
    Files dropped on the picture are `Input::Drop`, read the same way:
    the driver drops them on the page at that place, by CDP's
    `Input.dispatchDragEvent`, as a drag from its own system (#3610).
    A file of the Person's own device, chosen, dropped or pasted, is
    given the tab first (#3618): the window reads it a piece at a time
    into `browser.put_file`, a command of the Person's alone, and the
    engine keeps it in a folder of the tab's own, out of every Project,
    `<data>/browser-given/<tab>/<job>/<name>` (`given.rs`, its one
    owner), by the rule of every file that comes in pieces
    (`banda_system::host::pieces`). Once its last piece came, each watch
    of the tab says the file (`given` in its state), on any device and
    after a reload, and an input may give it (#3678). Where one of
    the files given at once is refused or stopped, the window takes
    back those it gave before with `browser.take_files`, and a piece of
    one that comes late is refused (#3678). Where the engine refuses a
    page's chooser answered with given files, as the batch's one input,
    or the driver does before the field held them (`Invalid`,
    `NotFound`, `Conflict`), the engine takes them back so (#4214). A file another
    input offered a page, or one it may read after a paste or a drop
    it refused or a field gone (`MayHaveRun`), no one takes back: it
    stays, in the list, until the tab closes. The
    engine makes its name safe on any system, holds 50 MB a file and
    200 MB a tab, and removes the folder as the tab goes, with its
    driver, and at its own start. That of a popup whose own page
    closed it goes with the tab that opened it, as a picker may hand its
    opener a file and close (#5432); such popups hold 200 MB more a tab,
    the oldest go first. `Input::Files`, `Drop` and `Paste`
    name the file by its job (`given`), of that tab alone. A paste
    goes where the page's focus is, as a page script's event no CDP
    call makes trusted; a page that neither reads it nor calls it off
    is said to take none. The bar names the folder on its machine.
  - An Agent gives a page files by `browser_act`'s `upload` (#4998): the
    driver presses the element and gives them to the file chooser that
    opens (`give` in `dialogs.ts`), which no watcher sees; one a Person
    opens meanwhile stays theirs. It presses 5 s after the last act in
    the page, as an act before may open one of its own as long
    (Chromium's user activation), and is refused where a Person acts on
    or answers a chooser they opened. Where none opens within 5 s, or a
    dialog of the page comes first, none is given, and the answer says
    so (`no_chooser`). The engine reads each path as Files does for that
    Agent, inside the folder it works in, and gives the page a copy of
    its own, in the tab's folder of `browser-given`: Chromium runs
    outside the Agent's fence and reads a file as the page sends it, so
    a link put in the file's place after the check would lead it out. A
    copy goes where no page can hold it, else with the tab; the bounds
    are those above, and the bar lists none of them. A tab of the window
    refuses it: files there are the Person's to give.
  - The driver lays a Visual's page out too (ADR 0132, decision 7;
    `apps/browser/driver/src/laying.ts`): `heights` and `lay_out`, in a Chromium with no profile that
    starts on the first and quits a minute after the last. Each page
    has a context of its own, which keeps nothing, grants nothing, and
    leaves for no other page. The agents' engine part asks through
    `Browser::laying`. A check starts the browser as a tab does, and
    where the system wants the Person's leave first, asks the same
    setup Question once per Thread. With no Thread it gives the setup
    command. A preview waits up to five seconds for a download and
    continues when ready. A longer download keeps running and the Agent
    hears its progress. A show's heights never ask or wait for setup.
  - A Person's Pane follows its Project's machine tabs through
    `browser.following` (ADR 0132; #2030): a stream of their whole
    list, first at once and then each time it differs
    (`apps/browser/engine/src/following.rs`). To the Person, each tab
    in it, and in `browser.tabs`, says `driving`, the Agent whose call
    came to it last and its step, `here`, whether that Agent is in it
    now as its own call came there last of the machine's tabs (#4257),
    said of each machine's tab `driving` names (#4268),
    `icon`, its page's icon as a `data:` image of 16 KB at most
    (`driver/src/icons.ts`, #4343: read as the page loads, fetched with
    no cookie, only over http(s), its size capped as it is read; none,
    and the globe, where it fails or is larger; a stream asked `once`,
    as the Pane asks it, names each by `icon_key` and says it once, and
    again after no tab showed it, and the Pane keeps it by that key,
    #4349), `asks` and `question`,
    `stopped` and `handed`; an Agent's list says none of them. It says
    too each tab the Person lent from their window whose site an Agent's
    Task asks for, as `place: window` with that Question, which the
    tab's pill shows and answers as a machine tab's does (#3027). It
    starts no driver, takes no picture and lays no page out. The engine
    reads the list
    again when what it keeps of the tabs changed, when a site's
    Question began or ended, and when the driver says
    `{"changed": "tabs"}`, a line of its own that it writes at most
    once in 100 ms (`apps/browser/driver/src/browsers.ts`). It writes
    one too a second after a page set its title once its document was
    read, at most once a second for a tab, and the tab's watches read
    the title then: a script before the page's own tells the driver, as
    a page's own copy does (#4238). Which tabs there are, the driver's
    lines alone write: `{"opened": id,
    "project"}` as a tab opens, a popup as one `open` opened, and
    `{"closed": id}` as it closes, by a call, its own page or its
    Chromium, each at once and before any answer names the tab; a list
    only reads (#2023). The lines of a driver that ran before are let
    go. A site's Question on a tab that closed is taken back then, and
    at each minute's sweep (`unask_gone`). Only the Person follows.
  - The Pane draws it (`apps/browser/pane/src/watching.ts`,
    `use-watch.ts`): a tab of a browser Pane that names a machine's tab
    (`Tab.machine`) has no page here, and its slot shows the frames,
    fitted whole. It watches only while it shows, opens a new watch
    250 ms after its size rested, and acks a frame once it is drawn. Its
    tab has the machine's icon, its address the machine's name. The Pane
    opens for another machine's Project while all its tabs are that
    machine's.
    The Pane is one shell, `Shell.tsx`, around the shown tab's body: a
    page of the Person's (`PersonPage.tsx`) or a machine's tab
    (`MachineTab.tsx`). `BrowserPane.tsx` keeps the tabs and is the one
    place that knows both halves: it hands the shell the body and what
    it shows of the Person's pages. Which Pane holds a tab, and which the
    Person was in last, is `holders.ts`'s, which the pages and
    `placing.ts` ask. `Shell.tsx`, `MachineTab.tsx` and `DockedTabs.tsx`,
    and what they load, take no value of `./pages`, `./host`,
    `./desktop` or `electron`: `pane/src/architecture.test.ts` walks
    their imports, and its list (`browser-machine-reach`) is empty. Both
    bodies read the window's
    lists of Tasks (`threads.ts`); what those mean to the Person's
    pages, as a turn's end that ends a drive, is `page-threads.ts`'s.
  - Each of a Task's machine tabs is docked on its
    composer (#2030, part b): the browser's part of Threads' Slot
    `thread.docked` (`DockedTabs.tsx`, `docked-tabs.ts`). A tab is a Task's
    while its Agent's call came to it last, was stopped in it or handed
    it over. Docked, it says the page, the machine, the site and how the
    tab stands, and is the one door to it from the Task: Stop and Watch
    while the Agent drives there, in the tab it is in now (`here`, which
    the driver says with who drives each tab, #4257),
    which comes first, Watch alone otherwise, "Your turn" with Open
    tab and Done — hand back, "Stopped" with Let drive again, and the
    site's Question with Deny, Always and Once, which the Task then
    draws no drawer for. Two show, and more fold into one line. A
    tab that appears while the Task is shown and its turn runs opens
    beside it by itself, once (not on a phone); the device keeps which
    for a day, so a reload of the window opens none again (#4316). Tabs
    that appear together go into one Pane, the browser beside the Task
    or one new one, which shows the tab the Agent is in (`watchBeside`,
    #4292); a tab that comes while that new Pane is not drawn yet waits
    for it and goes into it, or is placed again once where it is not
    drawn in 10 s (`placeBeside`, #4294, #4584). A docked tab says Watching only while a browser Pane beside the Task, left
    or right of its Pane, shows the tab, as the Person sees it there; a
    Pane elsewhere that shows it leaves Watch, which opens it beside the
    Task (`browserBeside`, which both ask, #4363). The list
    comes on
    `browser.following`, one stream a Project while anything follows it
    (`machine-tabs.ts`); a machine with no such stream is read with
    `browser.tabs` as before.
  - The Person acts in it from the Pane (slice 3, part b). The pointer,
    the wheel and fingers over the picture go to `browser.input` by
    where they are in the page (`acting.ts`): one call flies at a time,
    and what happens meanwhile goes as the next, the moves between two
    other acts as one and the wheel's turns summed. A click gives the
    picture the focus, in a field nobody sees: a key goes as it is
    pressed, but one the window takes, which its router hears first; a
    paste goes as the clipboard's text, what was copied in the page
    comes to the device's clipboard, and what a phone's keyboard writes
    in the field goes as text (`keyboard.ts`). An input method's draft
    goes as `draft`, which the driver composes in the page
    (`Input.imeSetComposition`), so the page draws it where its caret
    is, until what it composed goes as text in its place; a draft flies
    in a call of its own, which a machine older than drafts refuses
    alone (#2023).
    On an Apple device ⌘ with A, C, X, V or Z goes as Ctrl; on a macOS
    machine the driver sends A, C, X or Z with its editing command
    (`editing`, `input.ts`), as such a chord over CDP edits nothing
    there, and a page that takes the key for its own runs none (#2023).
    A chord's letter is the one the key types, or its place's on a
    layout with no Latin letters, by one rule for the device and the
    driver (`letterOf`, `@banda/contract/browser`; #5734).
    Back, Forward, Reload and the address go through
    `browser.navigate`. Over
    the picture are the window's own pills: the Agent's with Stop,
    "Stopped … Let drive again", the site's question with its answers,
    which answer the Question in the Task, and the handoff's card,
    whose Done hands the tab back and tells the Agent. The Agent's pill,
    its cursor and its Stop leave a tab it went on from, where the list
    of the machine's tabs says it is not in it now (`here: false`, #4268;
    the Pane's `leftFor`), as its docked tab on the Task does by `here` too
    (`dockedTabOf`); a tab it comes back to has them again. The tab's close
    button closes it on its machine; closing the Pane only stops
    watching. A new tab opens on the machine where the Pane holds none
    of the device's, and from the chevron beside "+" where it holds
    both. A phone's keyboard comes up while the page's focus is where
    one types, the Pane keeps above it, and the count in its row opens
    a sheet with back, forward, reload, the machine's tabs and a new
    one. On a phone one Pane watches a Project's machine tabs: a card's
    Watch shows the tab in it. Its way back closes the Pane and never
    the tab, which closes only in the sheet; Done — hand back there
    goes back to the Task by itself.
- **An App's site** (ADR 0148, decision 4) is a Pane of its own kind,
  `browser.site`, with args `{app, name, url, at}`: the App's name and its
  site's host in the frame's header, Reload and Open in the browser
  beside them, and no address line and no tabs
  (`apps/browser/pane/src/SitePane.tsx`). It is one Pane for an App in a
  Project (`identity`): opened again from the menu it takes the name and
  the address the App has now, and a kept one reads them as it is drawn
  (`apps.installed`). Its page is a browser's page, in the Person's
  profile, kept by the Project, the App and its address, so it is found
  as it was left; the page at an address the Pane left is let go. Its
  args keep where the page stands (`at`), as a tab's do, so the window it
  goes to, and Banda as it starts, goes on there (#4890). It is
  held by no browser Pane: what it opens in a new page goes to one
  (`browser.open`), and a site that does not load says "does not
  answer", with Try again. As a browser's page it takes the focus with
  its tile, gives Banda's keys to the window (`usePageKeys`), asks its
  Person what the page asks (`PageDialog`), and has the browser's keys
  that act on a page: reload, back, forward, the tools and the zoom. The
  source `browser.sites` puts each App that has a site in the Banda menu
  by its name, read from the engine of the Project the menu looks in. An
  Agent opens none, and of one it sees the App and its site, not `at`
  (`AGENT_PANES`; ADR 0083, decision 4). It
  shows in Banda's desktop window only. A link followed inside the page,
  to another site, stays in it: no scope is held yet.
