/**
 * A machine's tab in the browser's Pane (ADR 0132): drawn in the slot
 * from the frames of its watch, and taken back, forward or to an address
 * on its machine. Nothing of it is Electron's: any client draws it, a
 * phone as the desktop window does.
 */
import { useCallback, useEffect, useRef, useState } from "react"
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import type { ProjectFile, useMachineOf } from "@banda/core/react"
import { MachineMark } from "@banda/ui/components/machine-icon"
import type { Body, TabsProps } from "./BrowserPane"
import { said, Watched } from "./MachineView"
import { MachineSheet } from "./MachineTabs"
import type { Tab } from "./tabs"
import { answerSite, handBackThere, useTurnOf } from "./threads"
import { NotAWebAddress, webAddress } from "./Unopened"
import { useWatch } from "./use-watch"
import { YourFiles } from "./YourFiles"
import { drives, leftFor, waits } from "./watching"

/** A machine as the directory shows it: its name, and whether it is
 * there. */
type At = NonNullable<ReturnType<typeof useMachineOf>>["shown"]

/** The shown tab as the Pane's body while it is a machine's; none while
 * it is the Person's. */
export function useMachineTab({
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
}: {
  /** The session of the Project's machine, which the tab is watched
   * through. */
  engine: Engine
  project: ProjectId
  tab: Tab
  tabs: TabsProps
  /** The machine that has the Pane's Project, as the directory says. */
  at: At | undefined
  /** The Project's tabs on that machine. */
  listed: readonly SeenTab[]
  phone: boolean
  focused: boolean
  /** Why a file of Files cannot go to a page of the Pane's machine, in
   * the Person's words; none when it can. */
  across: (file: ProjectFile) => string | undefined
  /** The tab says where its page is now. */
  onPage: (url: string, title: string) => void
  onThread: (agent: string) => void
  onThere: (() => void) | false
  close: () => void
}): Body | null {
  const { machine } = tab
  const watch = useWatch(engine, project, machine, tab.id)
  const { told, nowhere, place } = watch
  const named = at?.named.name ?? "its machine"
  // The field over the machine's picture that takes its keys.
  const field = useRef<HTMLTextAreaElement | null>(null)
  const keys = useCallback((element: HTMLTextAreaElement | null) => {
    field.current = element
  }, [])
  const [sheet, setSheet] = useState(false)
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
  // The tab keeps where its machine's page went, as a page's does.
  useEffect(() => {
    if (machine !== undefined && told.url) onPage(told.url, told.title)
    // eslint-disable-next-line react-hooks/exhaustive-deps -- as it is told
  }, [machine, told.url, told.title])
  const turn = useTurnOf(told.driver?.agent)
  // The words go once the tab goes elsewhere or another tab shows.
  if (refused && (refused.tab !== machine || refused.from !== told.url))
    setRefused(null)
  if (machine === undefined) return null

  /** An act on the tab, by its method. */
  const there = (method: "browser.stop" | "browser.let_drive") =>
    void said(engine.call(method, { tab: machine }, { project }))
  /** Takes the tab to an address, or back, forward or reload. */
  const navigate = (to: string) => {
    setRefused(null)
    return engine.call("browser.navigate", { tab: machine, to }, { project })
  }
  /** Takes the tab back, forward or reload: not where its history goes
   * nowhere, by a button, a key or a sheet. */
  const go = (to: string) => {
    if (!nowhere(to)) void said(navigate(to))
  }
  // An Agent drives it only while its turn runs, and not a tab it handed
  // over, was stopped in, or left for another (`leftFor`, #4268).
  const driving =
    (!told.handed &&
      told.driver?.agent !== told.stopped &&
      drives(told.driver, turn) &&
      !leftFor(listed, machine, told.driver?.agent) &&
      told.driver) ||
    false
  const live = told.phase === "live"
  const getting = told.phase === "getting"
  const stop = () => there("browser.stop")
  // A phone's keyboard comes up only where the page takes text. A dialog
  // or a chooser over the page keeps the focus it took.
  const typing = () => {
    if (!phone && !waits(told)) field.current?.focus({ preventScroll: true })
  }
  return {
    made: false,
    url: tab.url,
    whole: true,
    open: (to) => {
      const one = ++latest.current
      void said(
        navigate(to).catch((error: unknown) => {
          // Any other refusal is a toast, as every act on the tab's is.
          if (
            !(error instanceof Refused) ||
            error.refusal.code !== "invalid" ||
            webAddress(to)
          )
            throw error
          if (one === latest.current)
            setRefused({ url: to, tab: machine, from: told.url })
        })
      )
    },
    leave: typing,
    focus: () => {
      if (!tab.url) return false
      typing()
      return true
    },
    can: {
      back: live && !nowhere("back"),
      forward: live && !nowhere("forward"),
      reload: live,
    },
    step: go,
    loading: false,
    icon: { state: undefined, getting },
    // Where a tab of the Person's has its lend: the machine this one is
    // open on, said once.
    mark: at && (
      <MachineMark
        named={at.named}
        form="full"
        title={`This tab is open on ${at.named.name}`}
        className="px-1 text-ui"
      />
    ),
    tools: (
      <>
        {phone && (
          <button
            type="button"
            aria-label={`Tabs on ${named}: ${listed.length}`}
            onClick={() => setSheet(true)}
            className="flex h-5 min-w-5 shrink-0 items-center justify-center rounded-small border px-1 text-meta text-muted-foreground tabular-nums"
          >
            {listed.length}
          </button>
        )}
        {phone && (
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
        <YourFiles given={told.given} machine={named} />
      </>
    ),
    held: place,
    inSlot: (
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
        onStop={stop}
        onLet={() => there("browser.let_drive")}
        onSite={(question, answer) =>
          void said(answerSite(engine, project, question, answer))
        }
        // A phone shows one Pane: the Person goes back to the Task that
        // waited, and the tab stays open on its machine.
        onHandBack={() =>
          void said(
            handBackThere(engine, project, machine).then(() => {
              if (phone) close()
            })
          )
        }
      />
    ),
    watched: {
      getting,
      driven: driving !== false,
      onStop: stop,
    },
    // It closes on its machine, as by its button, and not under an
    // Agent's hands.
    close: () => {
      if (!driving) tabs.onClose(tabs.args.shown)
    },
    key: (key) => {
      if (key !== "devtools") go(key === "reload-hard" ? "reload" : key)
    },
  }
}
