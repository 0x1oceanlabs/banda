/**
 * The browser's Pane (ADR 0013): one row as Helium's compact layout, the
 * tabs on top in it or on the left beside the page, as `browser.toml`
 * says, and a slot that the shown tab's page, kept in the window's layer,
 * follows. A machine's tab has no page here: the slot draws it from the
 * frames of its watch, on any client, and what the Person does over that
 * picture goes to the page on its machine (ADR 0132, decision 6).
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
import { type Engine, newId, type ProjectId } from "@banda/contract"
import { BROWSER_FILE, type Browser as Settings } from "@banda/contract/browser"
import type { Question, SeenTab } from "@banda/contract/browser"
import { useMachineOf } from "@banda/core/react"
import { BandaMark } from "@banda/ui/components/banda-mark"
import { PageDialogOver } from "./PageDialog"
import { Button } from "@banda/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@banda/ui/components/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
} from "@banda/ui/components/empty"
import { MachineIcon, MachineMark } from "@banda/ui/components/machine-icon"
import { PaneHeader } from "@banda/ui/components/pane-header"
import { RingMeter } from "@banda/ui/components/ring-meter"
import { toast } from "@banda/ui/components/sonner"
import { Spinner } from "@banda/ui/components/spinner"
import { DrawnIn, TopLayer } from "@banda/ui/components/top-layer"
import { useFile } from "@banda/ui/lib/look"
import { isMac } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { problem } from "@banda/ui/lib/words"
import { definePane, HOLDS, type Listed, type PaneProps } from "@banda/ui/pane"
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  BotIcon,
  ChevronDownIcon,
  DownloadIcon,
  GlobeIcon,
  MousePointer2Icon,
  PanelLeftIcon,
  PanelTopIcon,
  PlusIcon,
  RotateCwIcon,
  SquareIcon,
  XIcon,
} from "lucide-react"
import {
  buttonOf,
  Clicks,
  inPage,
  keyOf,
  modsOf,
  pastes,
  pointsOf,
  textOf,
} from "./acting"
import { addressOf, siteOf } from "./address"
import { Extensions, WEB_STORE } from "./Extensions"
import type { Download, Driver, Point, SiteAnswer, Wait } from "./desktop"
import { browserHost, downloadsNow, usePageKeys, watchDownloads } from "./host"
import { HELD, typed, useCovered, writes } from "./keyboard"
import { readMachineTabs, useMachineTabs } from "./machine-tabs"
import {
  actionOf,
  BROWSER,
  BROWSER_KEYS,
  type Does,
  isTabKey,
  LEND,
} from "./keys"
import { LendButton, LentChip, LentMark } from "./Lend"
import {
  allowSite,
  answerSite,
  handBack,
  handBackThere,
  threadOf,
  useLentTo,
  useProjectName,
  useThreadOf,
  useTitleOf,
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
  readArgs,
  showing,
  type Tab,
  type TabKey,
  watchingAt,
  withChanged,
  withoutTab,
  withTab,
} from "./tabs"
import { useWatch, type Watch } from "./use-watch"
import { drives, gettingWords, openedTab, overWords, placed } from "./watching"
import { usePhone } from "@banda/ui/hooks/use-phone"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { useScope } from "@banda/ui/hooks/use-scope"
import { zoomHandlers } from "@banda/ui/hooks/use-zoom"

/** A machine's name and icon, as its mark takes them. */
type Named = React.ComponentProps<typeof MachineMark>["named"]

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
  Pane: BrowserPane,
})

/** `args` without the tab at `at`, which Ctrl+Shift+T opens again. */
function closing(args: BrowserArgs, at: number): BrowserArgs | null {
  const gone = args.tabs[at]
  if (gone) keepClosed(gone)
  return withoutTab(args, at)
}

/** A machine's listed tab's words: its title, else its site. */
const listedWords = (tab: SeenTab) =>
  tab.title || (tab.url ? siteOf(tab.url) : "New Tab")

/** A tab's words: its page's title, else its site. */
function titleOf(tab: Tab): string {
  return tab.title || (tab.url ? siteOf(tab.url) : "New Tab")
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
  runs,
}: PaneProps<KeptArgs>) {
  // Main gives the window a page's keys in force (ADR 0071, decision 4).
  usePageKeys()
  const settings = useFile(BROWSER_FILE)
  // Any page's change draws the tabs again: their titles, icons, loads.
  const version = useSyncExternalStore(watchPages, pagesVersion)
  const [first] = useState(newId)
  const args = readArgs(kept)
  const now = useRef({ args, kept, update, close, open })
  useEffect(() => {
    now.current = { args, kept, update, close, open }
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
    return {
      project,
      open: (url, { from, background = false } = {}) => {
        const tab = { ...blankTab(newId()), url }
        if (background) pageOf(tab.id, url)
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
  /** Takes the tab `id` out of the Pane, where it is by then. */
  const gone = (id: string) => {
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

/** Says in a toast why an act on a machine's tab was not done, in its
 * machine's words. */
export function said(act: Promise<unknown>): Promise<unknown> {
  return act.catch((error: unknown) => toast.warning(problem(error)))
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
type TabsProps = {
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
  const watch = useWatch(engine, project, machine)
  const { told } = watch
  // The machine that has the Pane's Project, as the directory says.
  const at = useMachineOf(project, undefined)?.shown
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
  /** Takes the machine's tab to an address, or back, forward or reload. */
  const go = (to: string) => {
    if (machine !== undefined)
      void said(
        engine.call("browser.navigate", { tab: machine, to }, { project })
      )
  }
  // The tab keeps where its machine's page went, as a page's does.
  useEffect(() => {
    if (machine !== undefined && told.url) onPage(told.url, told.title)
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as it is told
  }, [machine, told.url, told.title])
  const turn = useTurnOf(told.driver?.agent)
  // An Agent drives it only while its turn runs, and not a tab it handed
  // over or was stopped in.
  const driving =
    (machine !== undefined &&
      !told.handed &&
      told.driver?.agent !== told.stopped &&
      drives(told.driver, turn) &&
      told.driver) ||
    false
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
    else if (machine !== undefined && !phone)
      field.current?.focus({ preventScroll: true })
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as the tab or the focus changes
  }, [focused, page, tab.id, machine])

  const open = (typed: string) => {
    const to = addressOf(typed, settings.search)
    if (machine !== undefined) go(to)
    else if (page) page.load(to)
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
    if (key === "address") address.current?.focus()
    else if (isTabKey(key)) {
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
  const left = settings.tabs === "left" && !phone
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
  // The tabs going to the left or back on top size the slot inside the
  // Tile, which no Configure says: the page follows before the frame shows.
  useLayoutEffect(() => {
    page?.relaid()
  }, [left, page])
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
        {!left && !phone && <TabStrip {...marked} side="top" />}
        {phone ? (
          <TabIcon state={page?.state} getting={marked.watched?.getting} />
        ) : (
          <>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Back"
              title="Back (Ctrl+[)"
              disabled={machine === undefined ? !state.back : !live}
              onClick={() => (page ? page.back() : go("back"))}
            >
              <ArrowLeftIcon />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label="Forward"
              title="Forward (Ctrl+])"
              disabled={machine === undefined ? !state.forward : !live}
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
          // Beside the tabs it gives way to them; alone it fills the row.
          className={cn(
            "@container mx-1 flex h-7 items-center gap-1 rounded-control pr-1 hover:bg-muted has-[input:focus]:bg-muted",
            left || phone
              ? "min-w-32 flex-1"
              : // A machine's name at its end leaves the address its place.
                machine === undefined
                ? "w-56 min-w-24 shrink-[4]"
                : "w-56 min-w-44 shrink-[4]"
          )}
        >
          <Address
            ref={address}
            url={state.url || tab.url}
            whole={machine !== undefined}
            onOpen={open}
            onLeave={() =>
              page
                ? page.focus()
                : !phone && field.current?.focus({ preventScroll: true })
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
            aria-label={`Tabs on ${at?.named.name ?? "its machine"}: ${listed.length}`}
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
            engine={engine}
            project={project}
            machine={at?.named}
            shown={machine}
            live={live}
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
        <Downloads />
        {!phone && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={left ? "Tabs on top" : "Tabs on the left"}
            title={left ? "Tabs on top" : "Tabs on the left"}
            className="shrink-0"
            onClick={() => void browserHost()?.tabs(left ? "top" : "left")}
          >
            {left ? <PanelTopIcon /> : <PanelLeftIcon />}
          </Button>
        )}
      </PaneHeader>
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
              machine={at?.named.name ?? "its machine"}
              away={at !== undefined && at.state.state !== "live"}
              driving={driving}
              keys={keys}
              phone={phone}
              onThread={onThread}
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

/**
 * What Banda draws over a page a Thread drives (ADR 0029, decision 4), in
 * the page's own layer and not in it: a soft glow round it, and a glass
 * pill at its foot with the Thread, the step it takes, and Stop, which
 * stops that Thread there alone. A click on the title goes to the Thread.
 * Its cursor, labelled with the Thread, goes where its hands go before
 * they act.
 */
function Driving({
  driver,
  onThread,
  onStop,
}: {
  driver: Driver
  onThread: (agent: string) => void
  onStop: () => void
}) {
  const title = useTitleOf(driver.agent)
  return (
    <>
      <Glow />
      {driver.at && <Cursor at={driver.at} title={title} />}
      <DrivingPill driver={driver} onThread={onThread} onStop={onStop} />
    </>
  )
}

/** The pill of a page a Thread drives: the Thread, its step, and Stop. */
function DrivingPill({
  driver,
  onThread,
  onStop,
}: {
  driver: Driver
  onThread: (agent: string) => void
  onStop: () => void
}) {
  const title = useTitleOf(driver.agent)
  return (
    <Pill label={`${title} drives this tab`} className="pl-2 ring-border">
      <Drives driver={driver} onThread={onThread} />
      <Button
        variant="secondary"
        size="xs"
        className="shrink-0 rounded-full"
        aria-label={`Stop ${title} in this tab`}
        onClick={onStop}
      >
        Stop
      </Button>
    </Pill>
  )
}

/** The soft glow round a page an Agent drives. */
function Glow() {
  return (
    <div
      aria-hidden
      className="pointer-events-none absolute inset-0 shadow-[inset_0_0_30px_color-mix(in_srgb,var(--primary)_40%,transparent)]"
    />
  )
}

/** Who drives a page, in its pill: its Task's mark, its title, which
 * goes to the Task, and the step it takes. */
function Drives({
  driver,
  onThread,
}: {
  driver: Driver
  onThread: (agent: string) => void
}) {
  const thread = useThreadOf(driver.agent)
  return (
    <>
      <BandaMark
        state={thread?.mark ?? "working"}
        variant="agent"
        playful={0}
        className="size-4"
      />
      <ThreadLink
        title={thread?.title ?? "An Agent"}
        onClick={() => onThread(driver.agent)}
        className="min-w-0 truncate"
      />
      <span className="min-w-0 truncate opacity-70">· {driver.step}</span>
    </>
  )
}

/**
 * A machine's tab, drawn from the frames of its watch (ADR 0132, decision
 * 6): the picture fitted whole into the Pane, never stretched, and over
 * it what the window draws over a page an Agent drives or that waits for
 * the Person, the same glow, cursor, pills and card. Before the first
 * frame, and once the tab is gone, words in its place. While its machine
 * is away the last picture stays, dimmed, under the pill every Pane of
 * that machine has.
 *
 * What the Person does over the picture goes to the page (slice 3): the
 * pointer, the wheel and fingers by where they are in the page, and the
 * keys while the picture has the focus, which a click gives it. The
 * focus is in a field nobody sees, `field`: a real key goes as it is
 * pressed, a paste as the clipboard's text, and what an input method or
 * a phone's keyboard writes there as text. A key the window takes never
 * comes here: its router hears it first (`window/keys.ts`), so Banda's
 * keys and the browser's work over the picture as over a page.
 */
function Watched({
  watch: { told, fit, picture, did },
  machine,
  away,
  driving,
  keys,
  phone,
  onThread,
  onGone,
  onStop,
  onLet,
  onSite,
  onHandBack,
}: {
  watch: Watch
  /** The name of the machine the tab is open on. */
  machine: string
  away: boolean
  /** The Agent that drives the tab now, while its turn runs. */
  driving: Driver | false
  /** Hears the field that takes the page's keys, which the Pane gives
   * the focus. */
  keys: (element: HTMLTextAreaElement | null) => void
  phone: boolean
  onThread: (agent: string) => void
  /** Takes the tab, gone from its machine, out of the Pane. */
  onGone: () => void
  /** Stops the Agent that drives the tab there, and lets it again. */
  onStop: () => void
  onLet: () => void
  /** The Person's answer to the Question that asks for the page's site. */
  onSite: (question: Question, answer: SiteAnswer) => void
  /** The Person is done with what an Agent handed them in the tab. */
  onHandBack: () => void
}) {
  const title = useTitleOf(told.driver?.agent ?? "")
  const place = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement | null>(null)
  const [clicks] = useState(() => new Clicks())
  /** The keys the page heard go down, each by where it is, with its
   * name: it hears each lift, as the focus leaves too. */
  const down = useRef(new Map<string, string>())
  /** What the field held as it was read last. */
  const held = useRef(HELD)
  const acts = told.phase === "live" && !away && fit !== null
  // A phone's keyboard comes up while the page's focus is where one
  // types, and goes as it leaves (slice 3, pick 3).
  const keyboard = phone && told.typing && acts
  useEffect(() => {
    if (!phone) return
    if (keyboard) field.current?.focus({ preventScroll: true })
    else field.current?.blur()
  }, [phone, keyboard])

  const over = overWords(told, machine)
  if (over)
    return (
      <Words
        action={
          <Button variant="outline" size="sm" onClick={onGone}>
            Close tab
          </Button>
        }
      >
        {over}
      </Words>
    )

  /** Where a pointer or a finger is in the page; `kept`, the nearest
   * place in it. */
  const corner = () => {
    const box = place.current!.getBoundingClientRect()
    return { x: box.left, y: box.top }
  }
  const at = (event: { clientX: number; clientY: number }, kept: boolean) => {
    const from = corner()
    return inPage(
      { x: event.clientX - from.x, y: event.clientY - from.y },
      fit!,
      kept
    )
  }
  const pointer = (event: React.PointerEvent, what: "move" | "down" | "up") => {
    // A finger goes as a touch.
    if (!acts || event.pointerType === "touch") return
    const to = at(event, what === "up" || event.buttons !== 0)
    if (!to) return
    const button = what === "move" ? "none" : buttonOf(event.button)
    const count =
      what === "down"
        ? clicks.down(button, to, event.timeStamp)
        : what === "up"
          ? clicks.count
          : 0
    did({
      kind: "pointer",
      what,
      ...to,
      button,
      buttons: event.buttons,
      count,
      mods: modsOf(event),
    })
  }
  const touch = (
    event: React.TouchEvent,
    what: "start" | "move" | "end" | "cancel"
  ) => {
    if (!acts) return
    did({ kind: "touch", what, points: pointsOf(event.touches, corner(), fit) })
    // In the Person's own gesture, where a phone asks for one.
    if (what === "end" && keyboard)
      field.current?.focus({ preventScroll: true })
  }

  /** Empties the field of what was typed and sent. */
  const fresh = () => {
    const input = field.current
    if (!input) return
    input.value = held.current = HELD
    input.setSelectionRange(HELD.length, HELD.length)
  }
  /** Sends what the field took since it was read; `composing`, an input
   * method still writes there, and the field keeps it. */
  const wrote = (composing: boolean) => {
    const now = field.current?.value ?? HELD
    did(...typed(held.current, now))
    held.current = now
    if (!composing) fresh()
  }
  /** The page hears every key it heard go down lift. */
  const lifted = () => {
    for (const [code, key] of down.current)
      did({ kind: "key", what: "up", key, code, mods: 0, repeat: false })
    down.current.clear()
  }
  return (
    <div
      ref={place}
      data-watched={told.phase}
      className="absolute inset-0 bg-tile"
    >
      {told.phase !== "live" && (
        <Words>
          <span className="flex items-center gap-2">
            <Spinner className="size-4" />
            {gettingWords(machine)}
          </span>
        </Words>
      )}
      <div
        className={cn("absolute touch-none", !fit && "invisible")}
        style={
          fit
            ? {
                left: fit.left,
                top: fit.top,
                width: fit.width,
                height: fit.height,
              }
            : undefined
        }
        onPointerDown={(event) => {
          if (!acts) return
          if (event.pointerType !== "touch") {
            event.currentTarget.setPointerCapture(event.pointerId)
            field.current?.focus({ preventScroll: true })
          }
          pointer(event, "down")
        }}
        onPointerMove={(event) => pointer(event, "move")}
        onPointerUp={(event) => pointer(event, "up")}
        // The focus stays in the field, and the picture is not dragged.
        onMouseDown={(event) => event.preventDefault()}
        // The right button is the page's.
        onContextMenu={(event) => event.preventDefault()}
        onWheel={(event) => {
          const to = acts && at(event, false)
          if (!to) return
          // A wheel that turns by lines says so.
          const by = (event.deltaMode === 1 ? LINE : 1) / fit!.scale
          did({
            kind: "wheel",
            ...to,
            dx: event.deltaX * by,
            dy: event.deltaY * by,
            mods: modsOf(event),
          })
        }}
        onTouchStart={(event) => touch(event, "start")}
        onTouchMove={(event) => touch(event, "move")}
        onTouchEnd={(event) => touch(event, "end")}
        onTouchCancel={(event) => touch(event, "cancel")}
      >
        <img
          ref={picture}
          alt={told.title || "The page"}
          draggable={false}
          className={cn(
            "size-full select-none",
            away && "opacity-50 grayscale"
          )}
        />
        {driving && <Glow />}
        {driving && driving.at && fit && (
          <Cursor
            at={placed(driving.at, { ...fit, left: 0, top: 0 })}
            title={title}
          />
        )}
        <textarea
          ref={(element) => {
            field.current = element
            keys(element)
          }}
          aria-label="Keys to the page"
          defaultValue={HELD}
          tabIndex={-1}
          autoCapitalize="off"
          autoComplete="off"
          autoCorrect="off"
          spellCheck={false}
          className="pointer-events-none absolute top-0 left-0 size-px resize-none opacity-0"
          onFocus={fresh}
          onBlur={lifted}
          onKeyDown={(event) => {
            // A paste's key is not the page's: its text comes.
            if (!acts || writes(event.nativeEvent) || pastes(event)) return
            event.preventDefault()
            const key = keyOf(event, "down", isMac)
            // An Apple device says no lift of a key held with ⌘.
            if (isMac && event.metaKey && event.key !== "Meta")
              return did(key, { ...key, what: "up", repeat: false })
            down.current.set(event.code, event.key)
            did(key)
          }}
          onKeyUp={(event) => {
            if (down.current.delete(event.code)) did(keyOf(event, "up", isMac))
          }}
          onPaste={(event) => {
            event.preventDefault()
            if (acts) did(...textOf(event.clipboardData.getData("text/plain")))
          }}
          // An input method's draft stays in the field until it is
          // composed; a phone's keyboard composes every word, so there
          // the page has each letter as it is typed.
          onInput={(event) => {
            const { isComposing } = event.nativeEvent as InputEvent
            if (acts && (phone || !isComposing)) wrote(isComposing)
          }}
          onCompositionEnd={() => acts && wrote(false)}
        />
      </div>
      {told.handed ? (
        // Under a phone's keyboard it would cover what the Person types.
        !keyboard && (
          <HandedOver
            agent={told.handed.agent}
            why={told.handed.why}
            onThread={onThread}
            onDone={onHandBack}
          />
        )
      ) : told.asks && told.driver ? (
        told.question ? (
          <AskSite
            agent={told.driver.agent}
            site={told.asks}
            onThread={onThread}
            onAnswer={(answer) => onSite(told.question!, answer)}
          />
        ) : (
          // A machine of before slice 3 names no Question to answer.
          <Pill
            label={`${title} asks to use ${told.asks}`}
            className="pl-3 ring-attention/60"
          >
            <span className="size-1.5 shrink-0 rounded-full bg-attention" />
            <span className="min-w-0 truncate">
              Asks to use <b>{told.asks}</b>
            </span>
            <Button
              variant="outline"
              size="xs"
              className="shrink-0 rounded-full"
              onClick={() => onThread(told.driver!.agent)}
            >
              Answer in the Task
            </Button>
          </Pill>
        )
      ) : driving ? (
        <DrivingPill driver={driving} onThread={onThread} onStop={onStop} />
      ) : (
        told.stopped && (
          <Stopped agent={told.stopped} onThread={onThread} onLet={onLet} />
        )
      )}
    </div>
  )
}

/** How many of the page's pixels a wheel that turns by lines turns a
 * line. */
const LINE = 16

/** Where Banda's glass over a page goes: a pill at its foot, or a card
 * across its foot. */
const PLACES = {
  foot: "bottom-3 left-1/2 max-w-[calc(100%-24px)] -translate-x-1/2 gap-2 rounded-full py-1 pr-1 whitespace-nowrap",
  card: "inset-x-3 bottom-3 flex-wrap gap-2.5 rounded-control py-2 pr-2 pl-3",
}

/** Banda's glass over a page, which says what a Thread does there or
 * waits for. */
function Pill({
  label,
  at = "foot",
  className,
  children,
}: {
  label: string
  at?: keyof typeof PLACES
  className: string
  children: React.ReactNode
}) {
  return (
    <div
      role="status"
      aria-label={label}
      className={cn(
        "pointer-events-auto absolute flex items-center bg-popover text-meta text-popover-foreground shadow-float ring-1",
        PLACES[at],
        className
      )}
    >
      {children}
    </div>
  )
}

/** A Thread's title, which goes to the Thread. */
function ThreadLink({
  title,
  onClick,
  className,
}: {
  title: string
  onClick: () => void
  className?: string
}) {
  return (
    <button
      type="button"
      title="Go to the Task"
      onClick={onClick}
      className={cn("font-semibold hover:underline", className)}
    >
      {title}
    </button>
  )
}

/**
 * What Banda draws over a page where the Person stopped a Thread (ADR
 * 0029, decision 6): a pill with the Thread, ringed as what waits for the
 * Person, and the answer that lets it drive there again.
 */
function Stopped({
  agent,
  onThread,
  onLet,
}: {
  agent: string
  onThread: (agent: string) => void
  onLet: () => void
}) {
  const title = useTitleOf(agent)
  return (
    <Pill
      label={`${title} is stopped in this tab`}
      className="pl-3 ring-attention/60"
    >
      <span className="min-w-0 truncate">
        Stopped <ThreadLink title={title} onClick={() => onThread(agent)} />
      </span>
      <Button
        variant="outline"
        size="xs"
        className="shrink-0 rounded-full"
        onClick={onLet}
      >
        Let drive again
      </Button>
    </Pill>
  )
}

/** A site's answers, as its pill says them. */
const ANSWERS: [SiteAnswer, string][] = [
  ["once", "Once"],
  ["always", "Always"],
  ["deny", "Deny"],
]

/**
 * What Banda draws over a page whose site a Thread may not use yet (ADR
 * 0029, decision 7, B): a pill that asks the Person whether it may, ringed
 * as what waits for them.
 */
function AskSite({
  agent,
  site,
  onThread,
  onAnswer,
}: {
  agent: string
  site: string
  onThread: (agent: string) => void
  onAnswer: (answer: SiteAnswer) => void
}) {
  const title = useTitleOf(agent)
  return (
    <Pill
      label={`${title} asks to use ${site}`}
      className="pl-3 ring-attention/60"
    >
      <span className="size-1.5 shrink-0 rounded-full bg-attention" />
      <span className="min-w-0 truncate">
        Let <ThreadLink title={title} onClick={() => onThread(agent)} /> use{" "}
        <b>{site}</b>?
      </span>
      {ANSWERS.map(([answer, words]) => (
        <Button
          key={answer}
          variant={answer === "once" ? "default" : "outline"}
          size="xs"
          className={cn(
            "shrink-0 rounded-full",
            answer === "once" &&
              "bg-attention text-popover hover:bg-attention/90"
          )}
          onClick={() => onAnswer(answer)}
        >
          {words}
        </Button>
      ))}
    </Pill>
  )
}

/**
 * What Banda draws over a page a Thread handed to the Person (ADR 0029,
 * decisions 6 and 7, E; ADR 0049): a card at its foot, ringed as what
 * waits for the Person, that says what is theirs to do there, and hands
 * the tab back once they are done.
 */
function HandedOver({
  agent,
  why,
  onThread,
  onDone,
}: {
  agent: string
  why: string
  onThread: (agent: string) => void
  onDone: () => void
}) {
  const title = useTitleOf(agent)
  return (
    <Pill
      label={`${title} handed this tab to you`}
      at="card"
      className="ring-attention/60"
    >
      <p className="min-w-0 flex-1 leading-snug">
        <b className="text-attention">Your turn.</b> {why}.{" "}
        <span className="opacity-70">
          <ThreadLink title={title} onClick={() => onThread(agent)} /> waits
          until you hand back the tab.
        </span>
      </p>
      <Button
        size="xs"
        className="shrink-0 bg-attention text-popover hover:bg-attention/90"
        onClick={onDone}
      >
        Done — hand back
      </Button>
    </Pill>
  )
}

/** The cursor of a Thread's hands at `at`, labelled with the Thread: it
 * glides there, as the hands wait for it to. */
function Cursor({ at, title }: { at: Point; title: string }) {
  return (
    <div
      aria-hidden
      data-cursor={title}
      className="absolute top-0 left-0 flex items-start transition-transform duration-300 ease-out motion-reduce:transition-none"
      style={{ transform: `translate(${at.x}px, ${at.y}px)` }}
    >
      <MousePointer2Icon
        fill="var(--primary)"
        stroke="white"
        strokeWidth={1.6}
        className="-mt-[3px] -ml-[3px] size-[18px] drop-shadow-[0_1px_2px_rgb(0_0_0_/_0.3)]"
      />
      <span className="mt-3 -ml-1 max-w-40 truncate rounded-control bg-primary px-1.5 py-px text-small font-semibold text-primary-foreground">
        {title}
      </span>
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
 * as Helium's, or a column of icons on the rail, or of titles over it.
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
  return (
    <div
      className={cn(
        "flex min-w-0 gap-0.5",
        top ? "flex-auto items-center" : "min-h-0 flex-1 flex-col"
      )}
    >
      <div
        role="tablist"
        aria-label="Tabs"
        aria-orientation={top ? undefined : "vertical"}
        className={cn(
          "flex min-w-0 gap-0.5",
          top ? "items-center overflow-hidden" : "flex-col overflow-y-auto p-1"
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
            className={top ? "h-7 w-44 min-w-9 shrink" : "h-8 w-full shrink-0"}
          />
        ))}
      </div>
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
  const words = state?.title || titleOf(tab)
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
      title={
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

function TabIcon({
  state,
  getting = false,
}: {
  state: PageState | undefined
  /** A machine's tab whose first frame is still to come. */
  getting?: boolean | undefined
}) {
  if (state?.loading || getting) return <Spinner className="size-4 shrink-0" />
  if (state?.icon) {
    return <img src={state.icon} alt="" className="size-4 shrink-0" />
  }
  return <GlobeIcon className="size-4 shrink-0" />
}

/**
 * The new-tab button. Where the Pane holds tabs of this device it opens
 * one, and where it holds none, one on the Project's machine. Where it
 * may open one on that machine, a chevron beside it offers both (slice 3,
 * pick 1), and lists the Project's tabs there: each shown by a click, and
 * closed on its machine by its button (#2739), as a phone's sheet does.
 */
function NewTab({
  onNew,
  onThere,
  onWatch,
  onCloseThere,
  machine,
  there = [],
}: Pick<
  TabsProps,
  "onNew" | "onThere" | "onWatch" | "onCloseThere" | "machine" | "there"
>) {
  const key = useKeyLabel()
  const name = machine?.name ?? "its machine"
  const newThere = `New tab on ${name}`
  if (!onNew && !onThere) return null
  const title = onNew ? key(actionOf("tab-new"), "New tab") : newThere
  return (
    <span className="flex shrink-0 items-center">
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={onNew ? "New tab" : newThere}
        title={title}
        onClick={onNew || onThere || undefined}
      >
        <PlusIcon />
      </Button>
      {onThere && (onNew || there.length > 0) && (
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                variant="ghost"
                size="icon-xs"
                aria-label="Where to open a tab"
                title="Where to open a tab"
                className="w-4"
              />
            }
          >
            <ChevronDownIcon />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="w-64">
            {onNew && (
              <DropdownMenuItem onClick={onNew}>
                <GlobeIcon />
                New tab
                <DropdownMenuShortcut>
                  {key(actionOf("tab-new"))}
                </DropdownMenuShortcut>
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onClick={onThere}>
              {machine ? <MachineIcon icon={machine.icon} size={14} /> : null}
              {newThere}
            </DropdownMenuItem>
            {there.length > 0 && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  <DropdownMenuLabel>Tabs on {name}</DropdownMenuLabel>
                  {there.map((each) => {
                    const words = listedWords(each)
                    return (
                      <div key={each.id} className="flex items-center">
                        <DropdownMenuItem
                          className="min-w-0 flex-1"
                          onClick={() => onWatch(each.id, each.url)}
                        >
                          <GlobeIcon />
                          <span className="truncate">{words}</span>
                        </DropdownMenuItem>
                        {!each.driven && (
                          <Button
                            variant="ghost"
                            size="icon-xs"
                            aria-label={`Close ${words} on ${name}`}
                            title={`Close tab on ${name}`}
                            onClick={() => onCloseThere(each.id)}
                          >
                            <XIcon />
                          </Button>
                        )}
                      </div>
                    )
                  })}
                </DropdownMenuGroup>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </span>
  )
}

/**
 * What a phone's count of the machine's tabs opens (slice 3): back,
 * forward and reload for the shown tab; the Project's tabs on the
 * machine, each shown by a tap and closed there by its button; and a new
 * tab there. A phone's row has no place for them.
 */
function MachineSheet({
  open,
  onOpen,
  engine,
  project,
  machine,
  shown,
  live,
  onGo,
  onWatch,
  onClose,
  onThere,
}: {
  open: boolean
  onOpen: (open: boolean) => void
  engine: Engine
  project: ProjectId
  machine: Named | undefined
  /** The machine's tab the Pane shows. */
  shown: number
  live: boolean
  onGo: (to: "back" | "forward" | "reload") => void
  onWatch: (machine: number, url?: string) => void
  onClose: (machine: number) => void
  onThere: (() => void) | false
}) {
  const there = useMachineTabs(engine, project)
  const name = machine?.name ?? "its machine"
  const projectName = useProjectName(project)
  const then = (run: () => void) => () => {
    onOpen(false)
    run()
  }
  return (
    <Dialog open={open} onOpenChange={onOpen}>
      <DialogContent
        showCloseButton={false}
        className="top-auto bottom-0 left-0 max-w-full translate-x-0 translate-y-0 gap-2 rounded-b-none p-2"
      >
        <DialogTitle className="sr-only">Tabs on {name}</DialogTitle>
        <div className="flex justify-around">
          {GOES.map(([to, words, Icon]) => (
            <Button
              key={to}
              variant="ghost"
              size="icon"
              aria-label={words}
              disabled={!live}
              onClick={then(() => onGo(to))}
            >
              <Icon />
            </Button>
          ))}
        </div>
        <DialogDescription className="px-2 text-meta">
          Tabs on {name}
          {projectName && ` · ${projectName}`}
        </DialogDescription>
        <ul className="flex max-h-60 flex-col gap-0.5 overflow-y-auto">
          {there.map((each) => {
            const words = listedWords(each)
            return (
              <li
                key={each.id}
                className={cn(
                  "flex items-center gap-1 rounded-control pr-1",
                  each.id === shown && "bg-muted"
                )}
              >
                <button
                  type="button"
                  onClick={then(() => onWatch(each.id, each.url))}
                  className="flex h-10 min-w-0 flex-1 items-center gap-2 px-2 text-left text-ui"
                >
                  <GlobeIcon className="size-4 shrink-0" />
                  <span className="min-w-0 flex-1 truncate">{words}</span>
                </button>
                {!each.driven && (
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={`Close ${words} on ${name}`}
                    onClick={() => onClose(each.id)}
                  >
                    <XIcon />
                  </Button>
                )}
              </li>
            )
          })}
        </ul>
        {onThere && (
          <div className="flex justify-end border-t pt-2">
            <Button variant="ghost" onClick={then(onThere)}>
              <PlusIcon />
              New tab on {name}
            </Button>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}

/** Where a phone's sheet takes the shown tab. */
const GOES = [
  ["back", "Back", ArrowLeftIcon],
  ["forward", "Forward", ArrowRightIcon],
  ["reload", "Reload", RotateCwIcon],
] as const

/** This run's downloads: a ring while any runs, and the list under it. */
function Downloads() {
  const downloads = useSyncExternalStore(watchDownloads, downloadsNow)
  if (!downloads.length) return null
  const running = downloads.filter((each) => each.state === "running")
  const received = running.reduce((sum, each) => sum + each.received, 0)
  const total = running.reduce((sum, each) => sum + each.total, 0)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={
              running.length ? `Downloading ${running.length}` : "Downloads"
            }
            title="Downloads"
            className="shrink-0"
          />
        }
      >
        {running.length && total ? (
          <RingMeter value={(received / total) * 100} aria-label="Downloaded" />
        ) : (
          <DownloadIcon />
        )}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-72">
        {[...downloads].reverse().map((each) => (
          <DropdownMenuItem
            key={each.id}
            disabled={each.state !== "done"}
            onClick={() => browserHost()?.reveal(each.path)}
          >
            <DownloadIcon />
            <span className="min-w-0 flex-1 truncate">{each.name}</span>
            <span className="text-meta text-muted-foreground">
              {downloadState(each)}
            </span>
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function downloadState(download: Download): string {
  if (download.state === "failed") return "Failed"
  if (download.state === "done") return "Show in folder"
  if (!download.total) return "…"
  return `${Math.floor((download.received / download.total) * 100)}%`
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
  ref: React.Ref<HTMLInputElement>
  url: string
  whole?: boolean
  onOpen: (typed: string) => void
  onLeave: () => void
}) {
  const [editing, setEditing] = useState<string | null>(null)
  const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
    const leaving = event.key === "Escape"
    if (!leaving && !(event.key === "Enter" && editing?.trim())) return
    event.preventDefault()
    if (!leaving) onOpen(editing!)
    setEditing(null)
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
        setEditing(url)
        const input = event.currentTarget
        // Selected once React wrote the whole address in; select() takes
        // the focus too, so only while the address still has it.
        requestAnimationFrame(() => {
          if (document.activeElement === input) input.select()
        })
      }}
      onBlur={() => setEditing(null)}
      onChange={(event) => setEditing(event.target.value)}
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
  if (!state.crashed && !state.failed) return null
  return (
    <Words
      action={
        <Button variant="outline" size="sm" onClick={() => page?.reload()}>
          Reload
        </Button>
      }
    >
      {state.crashed
        ? "This page crashed."
        : `Could not open ${siteOf(state.url)}: ${state.failed}`}
    </Words>
  )
}

/** Words in the empty slot, and what to do under them. */
function Words({
  children,
  action,
}: {
  children: React.ReactNode
  action?: React.ReactNode
}) {
  return (
    <Empty className="h-full bg-tile">
      <EmptyDescription>{children}</EmptyDescription>
      {action && <EmptyContent>{action}</EmptyContent>}
    </Empty>
  )
}
