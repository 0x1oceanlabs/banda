/**
 * The browser's Pane (ADR 0013): one row as Helium's compact layout, the
 * tabs in it, in a row of their own under it, or on the left beside the
 * page, as `browser.toml` says, and a slot that the shown tab's page,
 * kept in the window's layer, follows. A machine's tab has no page here:
 * the slot draws it from the frames of its watch, on any client, and what
 * the Person does over that picture goes to the page on its machine (ADR
 * 0132, decision 6).
 */
import {
  type KeyboardEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import { type Engine, newId, type ProjectId, Refused } from "@banda/contract"
import { BROWSER_FILE, type Browser as Settings } from "@banda/contract/browser"
import type { SeenTab } from "@banda/contract/browser"
import { type ProjectFile, useMachineOf } from "@banda/core/react"
import { PageDialogOver } from "./PageDialog"
import { Button } from "@banda/ui/components/button"
import { MachineMark } from "@banda/ui/components/machine-icon"
import { PaneHeader } from "@banda/ui/components/pane-header"
import { DrawnIn, TopLayer } from "@banda/ui/components/top-layer"
import { useFile } from "@banda/ui/lib/look"
import { cn } from "@banda/ui/lib/utils"
import { definePane, HOLDS, type Listed, type PaneProps } from "@banda/ui/pane"
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  BotIcon,
  GlobeIcon,
  RotateCwIcon,
  SquareIcon,
  XIcon,
} from "lucide-react"
import { addressOf, siteOf } from "./address"
import { Extensions, WEB_STORE } from "./Extensions"
import type { SiteAnswer, Wait } from "./desktop"
import { browserHost, usePageKeys } from "./host"
import { useCovered } from "./keyboard"
import { readMachineTabs, useLentAsk, useMachineTabs } from "./machine-tabs"
import {
  knownPlace,
  MoreTabs,
  TabIcon,
  TabsSwitch,
  TOP_ROW,
  TOP_TAB,
  wordsOf,
} from "./TabsInView"
import {
  actionOf,
  BROWSER,
  BROWSER_KEYS,
  type Does,
  isTabKey,
  LEND,
} from "./keys"
import { Downloads } from "./Downloads"
import { AskSite, Driving, HandedOver, Stopped, Words } from "./Glass"
import { LendButton, LentChip, LentMark } from "./Lend"
import { said, Watched } from "./MachineView"
import { MachineSheet, NewTab } from "./MachineTabs"
import {
  allowSite,
  answerSite,
  handBack,
  handBackThere,
  isOpen,
  threadOf,
  useLentTo,
  useTurnOf,
} from "./threads"
import {
  ON_PAGE,
  BLANK,
  drop,
  type Holder,
  hold,
  holdersChanged,
  type Page,
  type PageState,
  pageAt,
  pageOf,
  pagesVersion,
  tabBack,
  toFront,
  watchPages,
} from "./pages"
import {
  afterTabKey,
  type BrowserArgs,
  blankTab,
  type KeptArgs,
  keepClosed,
  machineTab,
  NEW_BROWSER,
  overThere,
  readArgs,
  runningThere,
  showing,
  type Tab,
  titleOf,
  type TabKey,
  watchingAt,
  withChanged,
  withoutTab,
  withTab,
} from "./tabs"
import {
  NotAWebAddress,
  Reloads,
  THIS_DEVICE,
  Unopened,
  webAddress,
} from "./Unopened"
import { useWatch } from "./use-watch"
import { YourFiles } from "./YourFiles"
import { drives, leftFor, openedTab, waits } from "./watching"
import { usePhone } from "@banda/ui/hooks/use-phone"
import { useScope } from "@banda/ui/hooks/use-scope"
import { zoomHandlers } from "@banda/ui/hooks/use-zoom"

/** A machine's name and icon, as its mark takes them. */
export type Named = React.ComponentProps<typeof MachineMark>["named"]

export const browserPane = definePane<KeptArgs>({
  kind: "browser.browser",
  name: "Browser",
  title: (kept) => {
    const args = readArgs(kept)
    const tab = args.tabs[args.shown]
    return tab ? titleOf(tab) : "Browser"
  },
  icon: GlobeIcon,
  start: NEW_BROWSER,
  // A machine's tab is its machine's, watched through the API: a Pane
  // that holds only such tabs opens for a Project of another machine
  // too. One with a tab of this device's does not: its pages would load
  // here for that machine's Agents (ADR 0132, decision 1).
  elsewhere: (kept) => {
    const { tabs } = readArgs(kept)
    return tabs.length > 0 && tabs.every((tab) => tab.machine !== undefined)
  },
  header: false,
  closed: ({ args }) => {
    for (const tab of readArgs(args).tabs) drop(tab.id)
  },
  running: (args) => runningThere(readArgs(args)),
  Pane: BrowserPane,
})

/** `args` without the tab at `at`, which Ctrl+Shift+T opens again. */
function closing(args: BrowserArgs, at: number): BrowserArgs | null {
  const gone = args.tabs[at]
  if (gone) keepClosed(gone)
  return withoutTab(args, at)
}

function BrowserPane({
  engine,
  project,
  args: kept,
  focused,
  selected = focused,
  open,
  update,
  close,
  run,
  runs,
  device: here,
}: PaneProps<KeptArgs>) {
  // Main gives the window a page's keys in force (ADR 0071, decision 4).
  usePageKeys()
  const settings = useFile(BROWSER_FILE)
  // Any page's change draws the tabs again: their titles, icons, loads.
  const version = useSyncExternalStore(watchPages, pagesVersion)
  const [first] = useState(newId)
  const args = readArgs(kept)
  const now = useRef({ args, kept, update, close, open, run, runs })
  useEffect(() => {
    now.current = { args, kept, update, close, open, run, runs }
  })

  useEffect(() => {
    if (!args.tabs.length) update(withTab(args, blankTab(first)))
    else if (args !== kept) update(args)
  })

  // The Pane holds its tabs' pages; a page opened from one is a tab
  // beside it, loading out of sight when it opened in the
  // background. An extension opens, shows and closes tabs of the Pane in
  // front.
  const [holder] = useState<Holder>(() => {
    const at = (id: string) =>
      now.current.args.tabs.findIndex((each) => each.id === id)
    // What it is asked next, before it is drawn again, goes on from
    // these args: two tabs opened at once are both kept.
    const change = (next: BrowserArgs | null) => {
      if (!next) return now.current.close()
      now.current = { ...now.current, args: next }
      now.current.update(next)
    }
    const back = (id: string) => change(tabBack(now.current.args, id))
    return {
      project,
      open: (url, { from, background = false, id = newId() } = {}) => {
        const tab = { ...blankTab(id), url }
        pageOf(tab.id, url, from)
        const after = from === undefined ? undefined : at(from) + 1 || undefined
        change(withTab(now.current.args, tab, after, background))
        return tab.id
      },
      watch: (machine, url) => {
        const { args } = now.current
        const i = watchingAt(args, machine)
        change(
          i >= 0
            ? showing(args, i)
            : withTab(args, machineTab(newId(), machine, url))
        )
      },
      show: (id) => {
        const i = at(id)
        if (i >= 0) change(showing(now.current.args, i))
      },
      close: (id) => {
        const i = at(id)
        if (i >= 0) change(closing(now.current.args, i))
      },
      // A local file Chromium does not show is shown where Banda shows one
      // (#2763), in this machine's Project (`elsewhere`) while it is open.
      file: (file, id) => {
        const { run, runs } = now.current
        const args = { file, project }
        if (!run || !isOpen(project)) return false
        if (runs?.("show.file@1", args).runs === false) return false
        run("show.file@1", args)
        back(id)
        return true
      },
      back,
      args: () => now.current.args,
      // A Pane already shown only gets the focus: this one, by the args
      // the window keeps for it.
      front: () =>
        now.current.open({ kind: browserPane.kind, args: now.current.kept }),
    }
  })
  const ids = args.tabs.map((tab) => tab.id)
  useEffect(
    () => hold(ids, holder),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the same tabs
    [ids.join(" ")]
  )
  useEffect(() => {
    if (focused) toFront(holder)
  }, [focused, holder])
  // What reads which machine's tab a Pane shows hears it show another.
  const watched = args.tabs[args.shown]?.machine
  useEffect(() => {
    holdersChanged()
    return holdersChanged
  }, [watched])

  // A tab keeps where its page went, so it comes back there; a title that
  // keeps changing, as an unread count, is kept once a load settles.
  const loading = useRef(new Map<string, boolean>())
  useEffect(() => {
    let next = args
    for (const tab of args.tabs) {
      const state = pageAt(tab.id)?.state
      if (!state) continue
      const ended = loading.current.get(tab.id) && !state.loading
      loading.current.set(tab.id, state.loading)
      if (state.loading) continue
      if (ended || state.url !== tab.url || (!tab.title && state.title)) {
        next = withChanged(next, {
          ...tab,
          url: state.url || tab.url,
          title: state.title,
        })
      }
    }
    if (next !== args) update(next)
    // eslint-disable-next-line react-hooks/exhaustive-deps -- on a page's change
  }, [version])

  const tab = args.tabs[args.shown]
  if (!tab) return null
  const change = (next: BrowserArgs | null) => (next ? update(next) : close())
  /** Takes the tab `id`, closed there, out of the Pane, where it is. */
  const gone = (id: string) => {
    overThere(id)
    const { args } = now.current
    const at = args.tabs.findIndex((each) => each.id === id)
    if (at >= 0) change(withoutTab(args, at))
  }
  const tabs: TabsProps = {
    args,
    onShow: (at) => change(showing(args, at)),
    // A machine's tab closes on its machine, for everyone who watches it
    // (ADR 0132, question 10), and then here; one its machine has no
    // more only here.
    onClose: (at) => {
      const closed = args.tabs[at]
      if (closed?.machine === undefined) return change(closing(args, at))
      tabs.onCloseThere(closed.machine)
    },
    onCloseThere: (id) =>
      void said(
        engine
          .call("browser.close", { tab: id }, { project })
          .catch((error: unknown) => {
            if ((error as { code?: string }).code !== "not_found") throw error
          })
          .then(() => {
            const here = now.current.args.tabs.find(
              (each) => each.machine === id
            )
            if (here) gone(here.id)
            void readMachineTabs(engine, project)
          })
      ),
    onGone: (at) => change(withoutTab(args, at)),
    onNew: () => change(afterTabKey(args, "tab-new", newId())),
    // A blank tab on the Project's machine, in the Project's profile
    // there, which this Pane then watches: the Person types its address.
    onThere: () =>
      void said(
        engine.call("browser.open", {}, { project }).then((answer) => {
          const opened = openedTab(answer)
          if (opened !== undefined) holder.watch(opened)
          void readMachineTabs(engine, project)
        })
      ),
    onWatch: (machine, url) => holder.watch(machine, url),
  }
  return (
    <Browser
      engine={engine}
      project={project}
      // A Pane of another machine's Project holds no tab of this device:
      // none is opened in it, and none lent from it.
      device={runs?.(LEND).runs ?? true}
      across={(file) => here?.across(file, project)}
      tab={tab}
      tabs={tabs}
      settings={settings}
      focused={focused}
      selected={selected}
      title={browserPane.title(args)}
      onOpen={(url) => update(withChanged(args, { ...tab, url }))}
      onPage={(url, title) =>
        update(withChanged(now.current.args, { ...tab, url, title }))
      }
      onStore={() => holder.open(WEB_STORE)}
      onTabKey={(key) => change(afterTabKey(args, key, newId()))}
      onThread={(agent) => {
        const thread = threadOf(agent)
        if (thread) open(thread.listed.pane, undefined, thread.project)
      }}
      onHandBack={(contents, agent, why) =>
        void handBack(engine, contents, agent, why)
      }
      onSite={(contents, agent, site, answer) =>
        void allowSite(engine, contents, agent, site, answer)
      }
      close={close}
    />
  )
}

/** The one wait a page shows of `waits`, while `driven` or not: a tab
 * handed to the Person is theirs; a site's question, then a stopped
 * Thread, show once no other drives the tab. */
function shownOf(waits: readonly Wait[], driven: boolean): Wait | undefined {
  const of = (reason: Wait["reason"]) =>
    waits.find((wait) => wait.reason === reason)
  return of("handoff") ?? (driven ? undefined : (of("site") ?? of("stopped")))
}

/** What the tabs show, and what they do. */
export type TabsProps = {
  args: BrowserArgs
  onShow: (at: number) => void
  /** Closes the tab: a machine's on its machine, for everyone. */
  onClose: (at: number) => void
  /** Closes the machine's tab `machine` on its machine, and here. */
  onCloseThere: (machine: number) => void
  /** Takes a tab its machine has no more out of the Pane. */
  onGone: (at: number) => void
  /** Opens a tab of this device; none where the Pane holds none. */
  onNew: (() => void) | false
  /** Opens a tab on the Project's machine, which the Pane then watches;
   * none where that is not offered. */
  onThere: (() => void) | false
  /** Shows the machine's tab `machine`, last seen at `url`. */
  onWatch: (machine: number, url?: string) => void
  /** The machine the Pane's Project is on, which marks its tabs there. */
  machine?: Named | undefined
  /** The Project's tabs on that machine, which the new-tab menu lists. */
  there?: readonly SeenTab[]
  /** The shown tab, while it is a machine's: whether its first frame is
   * still to come, and whether an Agent drives it, with what stops that
   * Agent there. */
  watched?:
    { getting: boolean; driven: boolean; onStop: () => void } | undefined
}

function Browser({
  engine,
  project,
  device,
  across,
  tab,
  tabs,
  settings,
  focused,
  selected,
  title,
  onOpen,
  onPage,
  onStore,
  onTabKey,
  onThread,
  onHandBack,
  onSite,
  close,
}: {
  /** The session of the Project's machine, which a machine's tab is
   * watched through. */
  engine: Engine
  /** The Pane's Project, whose Threads a tab of the Person's is lent to. */
  project: ProjectId
  /** Whether the Pane holds tabs of this device: one of this machine's
   * Project does. */
  device: boolean
  /** Why a file of Files cannot go to a page of the Pane's machine, in
   * the Person's words; none when it can. */
  across: (file: ProjectFile) => string | undefined
  tab: Tab
  tabs: TabsProps
  settings: Settings
  focused: boolean
  selected: boolean
  title: string
  onOpen: (url: string) => void
  /** A machine's tab says where its page is now. */
  onPage: (url: string, title: string) => void
  onStore: () => void
  onTabKey: (key: TabKey) => void
  /** Goes to the Thread of the Agent that drives the page. */
  onThread: (agent: string) => void
  /** The Person is done with what the Thread handed them in the page. */
  onHandBack: (contents: number, agent: string, why: string) => void
  /** The Person's answer to whether the Thread may use the page's site. */
  onSite: (
    contents: number,
    agent: string,
    site: string,
    answer: SiteAnswer
  ) => void
  close: () => void
}) {
  const root = useRef<HTMLDivElement>(null)
  const slot = useRef<HTMLDivElement>(null)
  const address = useRef<HTMLInputElement>(null)
  // The page is made once its tab shows with an address to open. A
  // machine's tab has none: its machine has the page.
  const { machine } = tab
  const page = tab.url && machine === undefined ? pageOf(tab.id, tab.url) : null
  const watch = useWatch(engine, project, machine, tab.id)
  const { told, nowhere } = watch
  // The machine that has the Pane's Project, as the directory says.
  const at = useMachineOf(project, undefined)?.shown
  const named = at?.named.name ?? "its machine"
  const phone = usePhone()
  const listed = useMachineTabs(engine, project)
  // The field over a machine's picture that takes its keys.
  const field = useRef<HTMLTextAreaElement | null>(null)
  const keys = useCallback((element: HTMLTextAreaElement | null) => {
    field.current = element
  }, [])
  // A phone's keyboard covers the window's foot: the Pane keeps above it.
  const covered = useCovered()
  const [sheet, setSheet] = useState(false)
  /** An act on the machine's tab, by its method. */
  const there = (
    method: "browser.stop" | "browser.let_drive",
    args: { tab: number }
  ) => void said(engine.call(method, args, { project }))
  /** An address the Person gave that the tab's machine will not open, as
   * no web page's: said in the page's place, not in a toast (#4718). */
  const [refused, setRefused] = useState<{
    url: string
    tab: number
    from: string
  } | null>(null)
  /** The Person's last address, so a late refusal of an earlier one
   * says nothing. */
  const latest = useRef(0)
  /** Takes the machine's tab to an address, or back, forward or reload. */
  const navigate = (tab: number, to: string) => {
    setRefused(null)
    return engine.call("browser.navigate", { tab, to }, { project })
  }
  /** Takes the machine's tab back, forward or reload: not where its
   * history goes nowhere, by a button, a key or a sheet. */
  const go = (to: string) => {
    if (machine !== undefined && !nowhere(to)) void said(navigate(machine, to))
  }
  // The tab keeps where its machine's page went, as a page's does.
  useEffect(() => {
    if (machine !== undefined && told.url) onPage(told.url, told.title)
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as it is told
  }, [machine, told.url, told.title])
  const turn = useTurnOf(told.driver?.agent)
  // An Agent drives it only while its turn runs, and not a tab it handed
  // over, was stopped in, or left for another (`leftFor`, #4268).
  const driving =
    (machine !== undefined &&
      !told.handed &&
      told.driver?.agent !== told.stopped &&
      drives(told.driver, turn) &&
      !leftFor(listed, machine, told.driver?.agent) &&
      told.driver) ||
    false
  // The words go once the tab goes elsewhere or another tab shows.
  if (refused && (refused.tab !== machine || refused.from !== told.url))
    setRefused(null)
  const live = machine !== undefined && told.phase === "live"
  const place = watch.place
  const held = useCallback(
    (element: HTMLDivElement | null) => {
      slot.current = element
      place(element)
    },
    [place]
  )
  // The Pane draws again on any page's change (`watchPages`).
  const state = page?.state ?? BLANK

  useEffect(() => {
    const element = slot.current
    if (!page || !element) return
    page.show(element, selected)
    return () => page.release(element)
  }, [page, selected])

  // The page the Person looks at is the extensions' active tab.
  const contents = page?.contents ?? null
  const shown = shownOf(state.waits, state.driver !== null)
  // A lent tab's site its Agent's Task asks for: the engine's Question,
  // answered here or in the Task (#3027).
  const lent = useLentAsk(project, contents)
  useEffect(() => {
    if (focused && contents !== null) browserHost()?.shown(contents)
  }, [focused, contents])

  // A tile that takes the focus gives it to its page, or to the address;
  // so does a tab that comes to show. The first address typed in a tab
  // made its page: it takes the keys.
  const before = useRef({ tab: tab.id, page: page !== null })
  useEffect(() => {
    const was = before.current
    before.current = { tab: tab.id, page: page !== null }
    const switched = was.tab !== tab.id
    if (page && !switched && !was.page) return page.focus()
    if (!focused) return
    if (!switched && root.current?.contains(document.activeElement)) return
    if (page && !page.state.dialog) page.focus()
    else if (!page && (machine === undefined || !tab.url))
      address.current?.focus()
    // A phone's keyboard comes up only where the page takes text.
    // A dialog or a chooser over a machine's page keeps the focus it took.
    else if (machine !== undefined && !phone && !waits(told))
      field.current?.focus({ preventScroll: true })
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as the tab or the focus changes
  }, [focused, page, tab.id, machine])

  const open = (typed: string) => {
    const to = addressOf(typed, settings.search)
    if (machine !== undefined) {
      const tab = machine
      const one = ++latest.current
      void said(
        navigate(tab, to).catch((error: unknown) => {
          // Any other refusal is a toast, as every act on the tab's is.
          if (
            !(error instanceof Refused) ||
            error.refusal.code !== "invalid" ||
            webAddress(to)
          )
            throw error
          if (one === latest.current)
            setRefused({ url: to, tab, from: told.url })
        })
      )
    } else if (page) page.load(to)
    else onOpen(to)
  }

  // Whether the Pane holds tabs of this device: in Banda's desktop window,
  // for a Project of this machine. Where it holds none, as for a Project
  // of another machine, a new tab is the machine's; where it holds them,
  // one on the machine is offered beside its own (#2739).
  const own = device && browserHost() !== undefined && !phone
  const onThere = at !== undefined && tabs.onThere

  // A tab of the Person's is lent to a Thread of the Pane's Project by
  // their gesture, and taken back the same way (ADR 0083, decision 4):
  // the picker or the chip's card shows meanwhile. Each is the shown
  // tab's: another tab shown closes it. The picker its key opens has its
  // first Thread ready for Enter.
  const [popup, setPopup] = useState<{
    tab: string
    is: "pick" | "card"
    byKey?: boolean
  }>()
  const lending = popup?.tab === tab.id ? popup.is : null
  const setLending = (is: "pick" | "card" | null, byKey = false) =>
    setPopup(is ? { tab: tab.id, is, byKey } : undefined)
  const lendable = device && contents !== null
  const lend = (thread: Listed | null) => {
    setLending(null)
    if (contents === null) return
    const to = thread?.agent
      ? { agent: thread.agent, thread: thread.id, project }
      : null
    // A lend main refuses is left unhandled, as a Problem (ADR 0039).
    void browserHost()?.lend(contents, to)
  }
  // Its key lends the shown tab, or takes it back: pressed in the Pane,
  // or in the page it shows. One from a page out of sight is no gesture
  // on the tab that shows.
  const lendKey = (_?: unknown, pressed?: Event) => {
    const from = pressed?.target
    if (pages.some((each) => each !== page && each.element === from))
      return false
    if (state.lent) lend(null)
    else if (lendable) setLending("pick", true)
    return true
  }

  // The browser's keys (ADR 0071, decision 1): its scope is its tile,
  // and each of its tabs' pages, as a key may come from one out of sight.
  const does = (key: Does) => {
    // The address takes the focus with its whole text selected, and
    // selects it again where it has the focus already (#3623).
    if (key === "address") {
      address.current?.focus()
      address.current?.select()
    } else if (isTabKey(key)) {
      // A machine's tab closes on its machine, as by its button, and not
      // under an Agent's hands.
      if (key === "tab-close" && machine !== undefined) {
        if (!driving) tabs.onClose(tabs.args.shown)
      }
      // No key opens a tab of this device where the Pane holds none: a
      // new tab is the machine's there.
      else if (own || (key !== "tab-new" && key !== "tab-reopen")) onTabKey(key)
      else if (key === "tab-new" && onThere) onThere()
    } else if (page) ON_PAGE[key](page)
    else if (key !== "devtools") go(key === "reload-hard" ? "reload" : key)
    return true
  }
  const scope = useScope(
    BROWSER,
    {
      ...Object.fromEntries(
        BROWSER_KEYS.map((key) => [actionOf(key.does), () => does(key.does)])
      ),
      ...zoomHandlers(BROWSER, (step) => page?.zoom(step)),
      [LEND]: lendKey,
    },
    { tile: true }
  )
  const pages = tabs.args.tabs.flatMap((each) => pageAt(each.id) ?? [])
  const heldIds = pages.map((each) => each.id).join(" ")
  useEffect(() => {
    const elements = [root.current, ...pages.map((each) => each.element)]
    const stops = elements.map((element) => scope(element))
    return () => stops.forEach((stop) => stop?.())
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the same pages
  }, [heldIds, scope])

  // A phone has one Pane and no tabs of its own: no row of them.
  const tabsAt = phone ? undefined : knownPlace(settings.tabs)
  const left = tabsAt === "left"
  const under = tabsAt === "row"
  const marked = {
    ...tabs,
    machine: at?.named,
    there: listed,
    onNew: own && tabs.onNew,
    onThere,
  }
  if (machine !== undefined)
    marked.watched = {
      getting: told.phase === "getting",
      driven: driving !== false,
      onStop: () => there("browser.stop", { tab: machine }),
    }
  // The tabs moving size the slot inside the Tile, which no Configure
  // says: the page follows before the frame shows.
  useLayoutEffect(() => {
    page?.relaid()
  }, [tabsAt, page])
  return (
    <div
      ref={root}
      className="flex h-full flex-col"
      // Above a phone's keyboard: the page is laid out for what is left.
      style={
        phone && covered > 0
          ? { height: `calc(100% - ${covered}px)` }
          : undefined
      }
    >
      <PaneHeader
        title={title}
        onClose={close}
        className="gap-1 bg-tile px-1.5"
      >
        {tabsAt === "top" && <TabStrip {...marked} side="top" />}
        {phone ? (
          <TabIcon state={page?.state} getting={marked.watched?.getting} />
        ) : (
          <>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Back"
              title="Back (Ctrl+[)"
              disabled={
                machine === undefined ? !state.back : !live || nowhere("back")
              }
              onClick={() => (page ? page.back() : go("back"))}
            >
              <ArrowLeftIcon />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Forward"
              title="Forward (Ctrl+])"
              disabled={
                machine === undefined
                  ? !state.forward
                  : !live || nowhere("forward")
              }
              onClick={() => (page ? page.forward() : go("forward"))}
            >
              <ArrowRightIcon />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Reload"
              title="Reload (Ctrl+R)"
              disabled={machine === undefined ? !page : !live}
              onClick={() => (page ? page.reload() : go("reload"))}
            >
              <RotateCwIcon
                className={state.loading ? "animate-spin" : undefined}
              />
            </Button>
          </>
        )}
        <div
          // Beside the tabs it gives way first, to about 7 characters, and
          // they keep theirs, but takes its room back while it is typed in
          // (#291); alone it fills the row.
          className={cn(
            "@container mx-1 flex h-7 items-center gap-1 rounded-control pr-1 hover:bg-muted has-[input:focus]:bg-muted",
            tabsAt !== "top"
              ? "min-w-32 flex-1"
              : // A machine's name at its end leaves the address its place.
                cn(
                  "w-56 min-w-44 shrink-64",
                  machine === undefined && "min-w-24 has-[input:focus]:min-w-44"
                )
          )}
        >
          <Address
            key={tab.id}
            ref={address}
            url={state.url || tab.url}
            whole={machine !== undefined}
            onOpen={open}
            onLeave={() =>
              page
                ? page.focus()
                : !phone &&
                  !waits(told) &&
                  field.current?.focus({ preventScroll: true })
            }
          />
          {machine !== undefined ? (
            // Where a tab of the Person's has its lend: the machine this
            // one is open on, said once.
            at && (
              <MachineMark
                named={at.named}
                form="full"
                title={`This tab is open on ${at.named.name}`}
                className="px-1 text-ui"
              />
            )
          ) : state.lent ? (
            <LentChip
              agent={state.lent.agent}
              open={lending === "card"}
              onOpen={(open) => setLending(open ? "card" : null)}
              onBack={() => lend(null)}
              onThread={() => {
                setLending(null)
                onThread(state.lent!.agent)
              }}
            />
          ) : (
            lendable && (
              <LendButton
                project={project}
                open={lending === "pick"}
                byKey={popup?.byKey === true}
                onOpen={(open) => setLending(open ? "pick" : null)}
                onLend={lend}
              />
            )
          )}
        </div>
        {phone && machine !== undefined && (
          <button
            type="button"
            aria-label={`Tabs on ${named}: ${listed.length}`}
            onClick={() => setSheet(true)}
            className="flex h-5 min-w-5 shrink-0 items-center justify-center rounded-small border px-1 text-meta text-muted-foreground tabular-nums"
          >
            {listed.length}
          </button>
        )}
        {phone && machine !== undefined && (
          <MachineSheet
            open={sheet}
            onOpen={setSheet}
            there={listed}
            project={project}
            machine={at?.named}
            shown={machine}
            live={live}
            nowhere={nowhere}
            onGo={go}
            onWatch={tabs.onWatch}
            onClose={tabs.onCloseThere}
            onThere={onThere}
          />
        )}
        {browserHost() && machine === undefined && (
          <Extensions
            tab={contents}
            pinned={settings.pinned}
            onStore={onStore}
          />
        )}
        {machine !== undefined && (
          <YourFiles given={told.given} machine={named} />
        )}
        <Downloads />
        {tabsAt && <TabsSwitch now={tabsAt} />}
      </PaneHeader>
      {under && (
        <div className="flex h-9 shrink-0 items-center border-b bg-tile px-1.5">
          <TabStrip {...marked} side="top" />
        </div>
      )}
      <div className="flex min-h-0 flex-1">
        {left && <LeftTabs {...marked} />}
        <div
          ref={held}
          // A machine's tab holds nothing in the window's layer.
          {...(machine === undefined && { [HOLDS]: tab.id })}
          className="relative min-w-0 flex-1 overflow-hidden"
        >
          {machine === undefined ? (
            <Notice state={state} page={page} url={tab.url} />
          ) : (
            <Watched
              watch={watch}
              across={across}
              machine={named}
              inPlace={
                refused && (
                  <NotAWebAddress
                    url={refused.url}
                    on={named}
                    onBack={() => setRefused(null)}
                  />
                )
              }
              focused={focused}
              away={at !== undefined && at.state.state !== "live"}
              driving={driving}
              keys={keys}
              phone={phone}
              onThread={onThread}
              onReload={() => go("reload")}
              onGone={() => tabs.onGone(tabs.args.shown)}
              onStop={() => there("browser.stop", { tab: machine })}
              onLet={() => there("browser.let_drive", { tab: machine })}
              onSite={(question, answer) =>
                void said(answerSite(engine, project, question, answer))
              }
              // A phone shows one Pane: the Person goes back to the Task
              // that waited, and the tab stays open on its machine.
              onHandBack={() =>
                void said(
                  handBackThere(engine, project, machine).then(() => {
                    if (phone) close()
                  })
                )
              }
            />
          )}
        </div>
        {page && <PageDialogOver page={page} focused={focused} />}
        {page && state.driver && (
          <DrawnIn element={page.over}>
            <Driving
              driver={state.driver}
              onThread={onThread}
              onStop={() => stopIn(contents, true)}
            />
          </DrawnIn>
        )}
        {/* One thing over the page: a wait of the tab's own, as a stop,
            comes first, and the Question stays in the Task meanwhile. */}
        {page && !shown && !state.driver && lent?.question && lent.asks && (
          <DrawnIn element={page.over}>
            <AskSite
              agent={lent.driving?.agent ?? ""}
              site={lent.asks}
              onThread={onThread}
              onAnswer={(answer) =>
                void said(answerSite(engine, project, lent.question!, answer))
              }
            />
          </DrawnIn>
        )}
        {page && shown && contents != null && (
          <DrawnIn element={page.over}>
            {shown.reason === "handoff" ? (
              <HandedOver
                agent={shown.agent}
                why={shown.why}
                onThread={onThread}
                onDone={() => onHandBack(contents, shown.agent, shown.why)}
              />
            ) : shown.reason === "site" ? (
              <AskSite
                agent={shown.agent}
                site={shown.site}
                onThread={onThread}
                onAnswer={(answer) =>
                  onSite(contents, shown.agent, shown.site, answer)
                }
              />
            ) : (
              <Stopped
                agent={shown.agent}
                onThread={onThread}
                onLet={() =>
                  void browserHost()?.answered(contents, shown.agent)
                }
              />
            )}
          </DrawnIn>
        )}
      </div>
    </div>
  )
}

/** How long the pointer rests on the rail before it opens to titles. */
const OPENING = 250

/**
 * The tabs as a narrow rail of icons beside the page, opening to titles
 * while the pointer rests on it. The titles lie over the page, which is
 * drawn over the workspace, so they open in the window's top layer; the
 * pointer in them is still on the rail, as React sees it.
 */
function LeftTabs(tabs: TabsProps) {
  const rail = useRef<HTMLDivElement>(null)
  const [over, setOver] = useState<DOMRect | null>(null)
  const timer = useRef(0)
  useEffect(() => () => clearTimeout(timer.current), [])
  return (
    <div
      ref={rail}
      onPointerEnter={() => {
        clearTimeout(timer.current)
        timer.current = window.setTimeout(() => {
          const box = rail.current?.getBoundingClientRect()
          if (box) setOver(box)
        }, OPENING)
      }}
      onPointerLeave={() => {
        clearTimeout(timer.current)
        setOver(null)
      }}
      className="flex w-10 shrink-0 flex-col border-r bg-tile"
    >
      <TabStrip {...tabs} side="left" />
      {over && (
        <TopLayer>
          <div
            data-browser-titles=""
            style={{ top: over.top, left: over.left, height: over.height }}
            className="fixed z-top flex w-60 flex-col border-r bg-popover shadow-float"
          >
            <TabStrip {...tabs} side="titles" />
          </div>
        </TopLayer>
      )}
    </div>
  )
}

/**
 * The tabs and the new-tab button: a row at the start of the Pane's row,
 * as Helium's, or under it, or a column of icons on the rail, or of
 * titles over it.
 */
function TabStrip({
  args,
  onShow,
  onClose,
  onNew,
  onThere,
  onWatch,
  onCloseThere,
  machine,
  there,
  watched,
  side,
}: TabsProps & { side: "top" | "left" | "titles" }) {
  const top = side === "top"
  const row = useRef<HTMLDivElement>(null)
  return (
    <div
      className={cn(
        "flex gap-0.5",
        // On top it keeps the room of +N and New tab, whatever the row.
        top
          ? "min-w-20 flex-auto items-center"
          : "min-h-0 min-w-0 flex-1 flex-col"
      )}
    >
      <div
        ref={row}
        role="tablist"
        aria-label="Tabs"
        aria-orientation={top ? undefined : "vertical"}
        className={cn(
          "flex min-w-0 gap-0.5",
          top ? TOP_ROW : "flex-col overflow-y-auto p-1"
        )}
      >
        {args.tabs.map((tab, at) => (
          <TabItem
            key={tab.id}
            tab={tab}
            shown={at === args.shown}
            machine={tab.machine === undefined ? undefined : machine}
            watched={at === args.shown ? watched : undefined}
            onShow={() => onShow(at)}
            onClose={() => onClose(at)}
            iconOnly={side === "left"}
            className={top ? TOP_TAB : "h-8 w-full shrink-0"}
          />
        ))}
      </div>
      {top && (
        <MoreTabs
          row={row}
          tabs={args.tabs}
          shown={args.shown}
          onShow={onShow}
        />
      )}
      <div
        className={cn(
          !top && "mt-auto p-1",
          side === "left" && "flex justify-center"
        )}
      >
        <NewTab
          onNew={onNew}
          onThere={onThere}
          onWatch={onWatch}
          onCloseThere={onCloseThere}
          machine={machine}
          there={there}
        />
      </div>
    </div>
  )
}

/** One tab: its site's icon, its title, and its close button on hover;
 * the Agent's mark while one drives it, or else the mark of the Thread it
 * is lent to. A machine's tab has its machine's icon after its title,
 * the name in its tooltip, and its close button closes it on its machine,
 * for everyone (ADR 0132, question 10): closing the Pane only stops
 * watching. */
function TabItem({
  tab,
  shown,
  machine,
  watched,
  onShow,
  onClose,
  iconOnly = false,
  className,
}: {
  tab: Tab
  shown: boolean
  /** Its machine, for a machine's tab. */
  machine?: Named | undefined
  watched?: TabsProps["watched"]
  onShow: () => void
  onClose: () => void
  iconOnly?: boolean
  className?: string
}) {
  const page = pageAt(tab.id)
  const state = page?.state
  const words = wordsOf(tab)
  const lent = state?.lent?.agent
  const lentTo = useLentTo(lent)
  const watches = tab.machine !== undefined
  // A tab driven shows its stop, lent or not (ADR 0029, decision 4); a
  // lent one the Thread's mark otherwise. A machine's tab an Agent drives
  // shows it in place of its close button: nobody closes it under the
  // Agent's hands by a slip.
  const driven = watches && watched?.driven === true
  const mark = watches ? (
    driven && <Driven words={words} onStop={watched!.onStop} />
  ) : state?.dialog ? (
    <span
      className="size-1.5 shrink-0 rounded-full bg-attention"
      aria-label="Page dialog"
    />
  ) : state?.driven || state?.driver ? (
    <Driven
      words={words}
      onStop={() => stopIn(page?.contents, state.driver !== null)}
    />
  ) : (
    lent !== undefined && <LentMark agent={lent} />
  )
  return (
    <div
      role="tab"
      aria-selected={shown}
      aria-label={words}
      data-tip={
        machine
          ? `${words} · on ${machine.name}`
          : lentTo === undefined
            ? words
            : `${words} · lent to ${lentTo}`
      }
      tabIndex={shown ? 0 : -1}
      onClick={onShow}
      // The middle button closes a tab, as in every browser.
      onAuxClick={(event) => {
        if (event.button === 1 && !driven) onClose()
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") onShow()
      }}
      className={cn(
        "group/tab flex min-w-0 cursor-default items-center gap-2 overflow-hidden rounded-control px-2 text-ui text-muted-foreground select-none hover:bg-muted",
        shown && "bg-muted text-foreground",
        iconOnly && "justify-center px-0",
        className
      )}
    >
      {(iconOnly && mark) || (
        <TabIcon state={state} getting={watched?.getting} />
      )}
      {!iconOnly && <span className="min-w-0 flex-1 truncate">{words}</span>}
      {!iconOnly && machine && <MachineMark named={machine} form="icon" />}
      {!iconOnly && mark}
      {!iconOnly && !driven && (
        <button
          type="button"
          aria-label={
            machine ? `Close ${words} on ${machine.name}` : `Close ${words}`
          }
          title={
            machine
              ? `Close tab on ${machine.name} (Ctrl+W)`
              : "Close tab (Ctrl+W)"
          }
          onClick={(event) => {
            event.stopPropagation()
            onClose()
          }}
          className={cn(
            "-mr-1 flex size-5 shrink-0 items-center justify-center rounded-small opacity-0 group-hover/tab:opacity-100 hover:bg-foreground/10 [&_svg]:size-3.5",
            shown && "opacity-100"
          )}
        >
          <XIcon />
        </button>
      )}
    </div>
  )
}

/** Stops what drives the page of `contents`: a Thread there alone, else
 * every session on it (ADR 0029, decision 4). */
function stopIn(contents: number | null | undefined, thread: boolean) {
  if (contents == null) return
  if (thread) browserHost()?.release(contents)
  else browserHost()?.stop(contents)
}

/** The mark of an Agent that drives the tab, a stop under the pointer.
 * A click stops it: in the window's tab a Thread there alone, else every
 * session on the tab ends (ADR 0029, decision 4); in a machine's, the
 * Agent that drives it. */
function Driven({ words, onStop }: { words: string; onStop: () => void }) {
  return (
    <button
      type="button"
      aria-label={`Stop the Agent in ${words}`}
      title="An Agent drives this tab: click to stop it"
      onClick={(event) => {
        event.stopPropagation()
        onStop()
      }}
      className="group/stop flex size-5 shrink-0 items-center justify-center rounded-small text-primary hover:bg-foreground/10 [&_svg]:size-3.5"
    >
      <BotIcon className="group-hover/stop:hidden" />
      <SquareIcon className="hidden fill-current group-hover/stop:block" />
    </button>
  )
}

/**
 * The address: the site while the Person reads, the whole address while
 * they edit it. Enter opens what they typed; Esc goes back to the page.
 * `whole`, as a machine's tab has it, it is shown whole while read too.
 */
function Address({
  ref,
  url,
  whole = false,
  onOpen,
  onLeave,
}: {
  ref: React.RefObject<HTMLInputElement | null>
  url: string
  whole?: boolean
  onOpen: (typed: string) => void
  onLeave: () => void
}) {
  const [editing, setEditing] = useState<string | null>(null)
  /** Whether what it holds is the Person's own text, not its page's: that
   * waits for them while they are in another window (#3623). */
  const typed = useRef(false)
  const read = () => {
    typed.current = false
    setEditing(null)
  }
  /** Whether a press gives the address the focus, and no key or change
   * came since: its lift then selects it whole again (#3623). */
  const fresh = useRef(false)
  // Of a focus that went into a tab's page, or moved while another window
  // had it, the window's events tell: the address gets no such blur.
  const edited = editing !== null
  useEffect(() => {
    if (!edited) return
    const look = () => {
      if (document.activeElement !== ref.current) read()
    }
    window.addEventListener("blur", look)
    window.addEventListener("focus", look)
    return () => {
      window.removeEventListener("blur", look)
      window.removeEventListener("focus", look)
    }
  }, [edited, ref])
  const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
    fresh.current = false
    const leaving = event.key === "Escape"
    if (!leaving && !(event.key === "Enter" && editing?.trim())) return
    event.preventDefault()
    if (!leaving) onOpen(editing!)
    read()
    onLeave()
  }
  return (
    <input
      ref={ref}
      aria-label="Address"
      placeholder="Search or type an address"
      spellCheck={false}
      title={whole ? url : undefined}
      value={
        editing ??
        (whole ? url.replace(/^https?:\/\//, "") : url && siteOf(url))
      }
      onFocus={(event) => {
        if (typed.current) return
        // The whole address is written in and selected at once, before a
        // key can come: React then finds it written and leaves it, and
        // the selection with it (#3602).
        const input = event.currentTarget
        input.value = url
        input.select()
        setEditing(url)
      }}
      onMouseDown={(event) => {
        const held = document.activeElement === event.currentTarget
        // The focus moved while they were away, and no blur told.
        if (!held) read()
        fresh.current = !held || (!typed.current && !document.hasFocus())
      }}
      onMouseUp={(event) => {
        // The click that gave the focus put its caret after it: the whole
        // address is selected again, unless the press was dragged over a
        // part of it.
        const input = event.currentTarget
        const caret = input.selectionStart === input.selectionEnd
        if (fresh.current && caret) input.select()
        fresh.current = false
      }}
      onBlur={(event) => {
        fresh.current = false
        // Still the document's active element, the window lost the focus.
        const kept = document.activeElement === event.currentTarget
        if (!typed.current || !kept) read()
      }}
      onChange={(event) => {
        fresh.current = false
        typed.current = true
        setEditing(event.target.value)
      }}
      onKeyDown={onKey}
      className="h-full min-w-0 flex-1 bg-transparent px-2 text-ui text-muted-foreground outline-none group-data-[selected=true]/tile:text-foreground placeholder:text-muted-foreground/70 focus:text-foreground"
    />
  )
}

/** What the slot says when no page shows in it. */
function Notice({
  state,
  page,
  url,
}: {
  state: PageState
  page: Page | null
  url: string
}) {
  if (!("banda" in window)) {
    return (
      <Words>The browser shows pages in Banda's desktop window only.</Words>
    )
  }
  if (!url) return <Words>Search or type an address above.</Words>
  const reload = () => page?.reload()
  if (state.crashed)
    return <Reloads onReload={reload}>This page crashed.</Reloads>
  if (!state.failed) return null
  return (
    <Unopened
      why={state.failed}
      url={state.url}
      on={THIS_DEVICE}
      onReload={reload}
    />
  )
}
