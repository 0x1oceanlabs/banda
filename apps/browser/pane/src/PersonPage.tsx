/**
 * A tab of the Person's in the browser's Pane (ADR 0013): its page,
 * Electron's, kept in the window's layer and following the slot, what
 * shows over it, and its lend to a Thread (ADR 0083, decision 4).
 */
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Browser as Settings } from "@banda/contract/browser"
import { DrawnIn } from "@banda/ui/components/top-layer"
import type { Listed } from "@banda/ui/pane"
import type { Body } from "./BrowserPane"
import type { SiteAnswer, Wait } from "./desktop"
import { Extensions } from "./Extensions"
import { AskSite, Driving, HandedOver, Stopped, Words } from "./Glass"
import { browserHost } from "./host"
import { LendButton, LentChip } from "./Lend"
import { said } from "./MachineView"
import { useLentAsk } from "./machine-tabs"
import { PageDialog } from "./PageDialog"
import {
  BLANK,
  ON_PAGE,
  type Page,
  type PageState,
  pageAt,
  pageOf,
} from "./pages"
import type { Tab } from "./tabs"
import { answerSite } from "./threads"
import { Reloads, THIS_DEVICE, Unopened } from "./Unopened"

/** The tabs a Pane holds as the Person's pages: the shown one as the
 * Pane's body, the lend's key, and every page, whose keys are the Pane's
 * too. */
export function usePersonPage({
  engine,
  project,
  device,
  tab,
  tabs,
  settings,
  focused,
  dimmed,
  tabsAt,
  lined,
  onOpen,
  onStore,
  onThread,
  onHandBack,
  onSite,
}: {
  engine: Engine
  /** The Pane's Project, whose Threads a tab is lent to. */
  project: ProjectId
  /** Whether the Pane holds tabs of this device. */
  device: boolean
  tab: Tab
  tabs: readonly Tab[]
  settings: Settings
  focused: boolean
  dimmed: boolean
  /** Where the tabs are, which sizes the slot. */
  tabsAt: string | undefined
  /** What the line over the slot says, as its words size the slot too;
   * none where there is no line. */
  lined: string | undefined
  onOpen: (url: string) => void
  onStore: () => void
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
}): {
  body: Body
  /** Lends the shown tab, or takes it back; false for a key pressed in
   * a page out of sight. */
  lendKey: (pressed?: Event) => boolean
  pages: readonly Page[]
} {
  // The page is made once its tab shows with an address to open. A
  // machine's tab has none: its machine has the page.
  const page =
    tab.url && tab.machine === undefined ? pageOf(tab.id, tab.url) : null
  const slot = useRef<HTMLDivElement | null>(null)
  const held = useCallback((element: HTMLDivElement | null) => {
    slot.current = element
  }, [])
  // The Pane draws again on any page's change (`watchPages`).
  const state = page?.state ?? BLANK

  useEffect(() => {
    const element = slot.current
    if (!page || !element) return
    page.show(element, dimmed)
    return () => page.release(element)
  }, [page, dimmed])

  // The page the Person looks at is the extensions' active tab.
  const contents = page?.contents ?? null
  const shown = shownOf(state.waits, state.driver !== null)
  // A lent tab's site its Agent's Task asks for: the engine's Question,
  // answered here or in the Task (#3027).
  const lent = useLentAsk(project, contents)
  useEffect(() => {
    if (focused && contents !== null) browserHost()?.shown(contents)
  }, [focused, contents])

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

  // The tabs moving and the line over it size the slot inside the Tile,
  // which no Configure says: the page follows before the frame shows.
  useLayoutEffect(() => {
    page?.relaid()
  }, [tabsAt, lined, page])

  const pages = tabs.flatMap((each) => pageAt(each.id) ?? [])
  return {
    pages,
    // Its key lends the shown tab, or takes it back: pressed in the Pane,
    // or in the page it shows. One from a page out of sight is no gesture
    // on the tab that shows.
    lendKey: (pressed) => {
      const from = pressed?.target
      if (pages.some((each) => each !== page && each.element === from))
        return false
      if (state.lent) lend(null)
      else if (lendable) setLending("pick", true)
      return true
    },
    body: {
      made: page !== null,
      url: state.url || tab.url,
      whole: false,
      open: (to) => (page ? page.load(to) : onOpen(to)),
      leave: () => page?.focus(),
      focus: () => {
        if (!page) return false
        if (!page.state.dialog) page.focus()
        return true
      },
      can: { back: state.back, forward: state.forward, reload: page !== null },
      step: (to) => page?.[to](),
      loading: state.loading,
      icon: { state: page?.state },
      mark: state.lent ? (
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
      ),
      tools: browserHost() && (
        <Extensions tab={contents} pinned={settings.pinned} onStore={onStore} />
      ),
      held,
      holds: tab.id,
      inSlot: <Notice state={state} page={page} url={tab.url} />,
      over: page && (
        <>
          <PageDialogOver page={page} focused={focused} />
          {state.driver && (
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
          {!shown && !state.driver && lent?.question && lent.asks && (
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
          {shown && contents != null && (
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
        </>
      ),
      key: (key) => page && ON_PAGE[key](page),
      zoom: (step) => page?.zoom(step),
    },
  }
}

/** The one wait a page shows of `waits`, while `driven` or not: a tab
 * handed to the Person is theirs; a site's question, then a stopped
 * Thread, show once no other drives the tab. */
function shownOf(waits: readonly Wait[], driven: boolean): Wait | undefined {
  const of = (reason: Wait["reason"]) =>
    waits.find((wait) => wait.reason === reason)
  return of("handoff") ?? (driven ? undefined : (of("site") ?? of("stopped")))
}

/** Stops what drives the page of `contents`: a Thread there alone, else
 * every session on it (ADR 0029, decision 4). */
export function stopIn(contents: number | null | undefined, thread: boolean) {
  if (contents == null) return
  if (thread) browserHost()?.release(contents)
  else browserHost()?.stop(contents)
}

/** What `page` asks now, drawn over it, and answered through main; its
 * page takes the focus back once it asks no more. Nothing while it asks
 * nothing. */
export function PageDialogOver({
  page,
  focused,
}: {
  page: Page
  focused: boolean
}) {
  const { dialog } = page.state
  const { contents } = page
  if (!dialog || contents === null) return null
  return (
    <DrawnIn element={page.over}>
      <PageDialog
        key={dialog.id}
        dialog={dialog}
        focused={focused}
        initialText={page.dialogDraft ?? dialog.default_prompt}
        onText={(text) => page.draftDialog(text)}
        onAnswer={(accept, text) =>
          browserHost()!.dialog(contents, dialog.id, accept, text)
        }
        onDone={() => {
          if (!page.state.dialog) page.focus()
        }}
      />
    </DrawnIn>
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
