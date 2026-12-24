/**
 * The browser's Pane (ADR 0013): its tabs, kept in its args, and the two
 * halves that can show one, in the shell (`Shell.tsx`). A tab of the
 * Person's has its page in the window's layer, which follows the slot
 * (`PersonPage.tsx`). A machine's tab has no page here:
 * the slot draws it from the frames of its watch, on any client, and what
 * the Person does over that picture goes to the page on its machine (ADR
 * 0132, decision 6; `MachineTab.tsx`).
 */
import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import { type Engine, newId, type ProjectId } from "@banda/contract"
import { BROWSER_FILE, type Browser as Settings } from "@banda/contract/browser"
import { type ProjectFile, useMachineOf } from "@banda/core/react"
import { usePhone } from "@banda/ui/hooks/use-phone"
import { useFile } from "@banda/ui/lib/look"
import { definePane, type PaneProps } from "@banda/ui/pane"
import { GlobeIcon } from "lucide-react"
import type { SiteAnswer } from "./desktop"
import { Downloads } from "./Downloads"
import { WEB_STORE } from "./Extensions"
import { browserHost, usePageKeys } from "./host"
import { useCovered } from "./keyboard"
import { LEND } from "./keys"
import { readMachineTabs, useMachineTabs } from "./machine-tabs"
import { useMachineTab } from "./MachineTab"
import { said } from "./MachineView"
import { allowSite, handBack } from "./page-threads"
import {
  drop,
  type Holder,
  hold,
  holdersChanged,
  pageAt,
  pageOf,
  pagesVersion,
  tabBack,
  toFront,
  watchPages,
} from "./pages"
import { stopIn, usePersonPage } from "./PersonPage"
import { PROTECTION_LINK } from "./protection"
import { ProtectionLine, useProtectionLine } from "./ProtectionLine"
import { Shell, type TabsProps } from "./Shell"
import {
  afterTabKey,
  blankTab,
  type BrowserArgs,
  type KeptArgs,
  keepClosed,
  machineTab,
  NEW_BROWSER,
  overThere,
  readArgs,
  runningThere,
  showing,
  type Tab,
  type TabKey,
  titleOf,
  watchingAt,
  withChanged,
  withoutTab,
  withTab,
} from "./tabs"
import { knownPlace } from "./TabsInView"
import { isOpen, threadOf } from "./threads"
import { openedTab } from "./watching"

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
  dimmed = false,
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

  // A tab keeps where its page goes, so it comes back there, as it goes:
  // the Pane may go to another window while the page loads (#4802). A
  // title that keeps changing, as an unread count, is kept once a load
  // settles.
  const loading = useRef(new Map<string, boolean>())
  useEffect(() => {
    let next = args
    for (const tab of args.tabs) {
      const state = pageAt(tab.id)?.state
      if (!state) continue
      const ended = loading.current.get(tab.id) && !state.loading
      loading.current.set(tab.id, state.loading)
      if (state.loading) {
        next = withChanged(next, { ...tab, url: state.url || tab.url })
        continue
      }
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
    stateOf: (id) => pageAt(id)?.state,
    onStop: (id) => {
      const page = pageAt(id)
      stopIn(page?.contents, page?.state.driver != null)
    },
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
      dimmed={dimmed}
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
      onProtection={
        run &&
        (() => run("settings.open", { link: PROTECTION_LINK, here: true }))
      }
      close={close}
    />
  )
}

/** The shown tab's body, from the half that has it, in the shell, with
 * what the shell shows of this device's: the one place that knows both
 * halves. */
function Browser({
  engine,
  project,
  device,
  across,
  tab,
  tabs,
  settings,
  focused,
  dimmed,
  title,
  onOpen,
  onPage,
  onStore,
  onTabKey,
  onThread,
  onHandBack,
  onSite,
  onProtection,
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
  dimmed: boolean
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
  /** Opens Settings at the protection this window's pages miss. */
  onProtection?: () => void
  close: () => void
}) {
  // The machine that has the Pane's Project, as the directory says.
  const at = useMachineOf(project, undefined)?.shown
  const phone = usePhone()
  const listed = useMachineTabs(engine, project)
  // A phone's keyboard covers the window's foot: the Pane keeps above it.
  // Asked here and not in the shell, as a machine's tab measures its slot
  // each time this is drawn (`useWatch`), and no Configure says of it.
  const covered = useCovered()
  // A phone has one Pane and no tabs of its own: no row of them.
  const tabsAt = phone ? undefined : knownPlace(settings.tabs)
  // A machine's tab runs in the Agents' Chromium, which has its own.
  const line = useProtectionLine()
  const missing = device && tab.machine === undefined ? line : undefined
  // Whether the Pane holds tabs of this device: in Banda's desktop window,
  // for a Project of this machine. Where it holds none, as for a Project
  // of another machine, a new tab is the machine's; where it holds them,
  // one on the machine is offered beside its own (#2739).
  const own = device && browserHost() !== undefined && !phone
  const onThere = at !== undefined && tabs.onThere
  const person = usePersonPage({
    engine,
    project,
    device,
    tab,
    tabs: tabs.args.tabs,
    settings,
    focused,
    dimmed,
    tabsAt,
    lined: missing?.state,
    onOpen,
    onStore,
    onThread,
    onHandBack,
    onSite,
  })
  const there = useMachineTab({
    engine,
    project,
    tab,
    tabs,
    at,
    listed,
    phone,
    focused,
    across,
    onPage,
    onThread,
    onThere,
    close,
  })
  const body = there ?? person.body
  return (
    <Shell
      title={title}
      tab={tab}
      tabs={{
        ...tabs,
        machine: at?.named,
        there: listed,
        onNew: own && tabs.onNew,
        onThere,
        watched: body.watched,
      }}
      body={body}
      pages={person.pages}
      tabsAt={tabsAt}
      onMove={(to) => void browserHost()?.tabs(to)}
      line={missing && <ProtectionLine step={missing} onShow={onProtection} />}
      tools={<Downloads />}
      search={settings.search}
      phone={phone}
      covered={covered}
      focused={focused}
      onTabKey={onTabKey}
      lendKey={person.lendKey}
      close={close}
    />
  )
}
