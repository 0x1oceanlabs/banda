/**
 * A Thread: its transcript, what docks on its message box, and the box
 * (ADR 0058, ADR 0091 decision 5). The Pane only holds it.
 */
import { usePaneLinks } from "@banda/ui/components/pane-links"
import { MarkdownFiles } from "@banda/ui/components/markdown-file"
import { cn } from "@banda/ui/lib/utils"
import {
  ContextMenu,
  ContextMenuTrigger,
} from "@banda/ui/components/context-menu"
import { useEffect, useMemo, useRef, useState } from "react"
import { Spinner } from "@banda/ui/components/spinner"
import { ZoomBadge } from "@banda/ui/components/zoom-badge"
import { zoomHandlers } from "@banda/ui/hooks/use-zoom"
import { useScope } from "@banda/ui/hooks/use-scope"
import { COMPOSER, THREAD } from "../scopes"
import { toast } from "@banda/ui/components/sonner"
import { problem as wordsOfProblem } from "@banda/ui/lib/words"
import { carries, droppedFiles } from "@banda/ui/lib/file-drag"
import { copyAsMarkdown } from "@banda/ui/lib/markdown-copy"
import { paneOf, type PaneProps } from "@banda/ui/pane"
import { useOffered } from "../composer/slash"
import { ArcFacts } from "./ArcFacts"
import { Composer, type ComposerHandle } from "../composer/Composer"
import { whileWaiting } from "../composer/placeholder"
import { QuoteSelection, selectedReply } from "./Quote"
import { type MenuAt, menuAt, ThreadMenu } from "./ThreadMenu"
import { useThreadFiles } from "./ThreadFiles"
import { useAttachments, useWorkFolder } from "./folder"
import { pressOf } from "../asking/Questions"
import { AsksInChat } from "../asking/InChat"
import { useThreadAsks } from "../asking/useThreadAsks"
import { byLabel } from "./subagents"
import { useTakeAskedAbout } from "./ask-about"
import { editWith } from "./rewind"
import { useWrittenThere } from "./placed"
import { NO_SCREENS, opensOf, type Screens, subagentOpening } from "./screens"
import { byApp, byOther } from "./asks"
import { opensBeside } from "./SubagentPane"
import { SubagentScreens } from "./SubagentScreen"
import {
  CrewScreen,
  crewOpening,
  OPEN_CREW,
  openedCrews,
  opensCrew,
  rememberOpened,
} from "./CrewPane"
import { keyOf, toOpen } from "./crew-pane"
import { drafted } from "../composer/drafts"
import { FOOTER_GIVES } from "../composer/footer"
import type { Started } from "@banda/ui/hooks/use-item"
import { useDesk } from "./Desk"
import { ThreadDetails, useDetailsSwitch, useWide } from "./Details"
import { useGoing, useThreadZoom } from "./place"
import { DockedSlot, useClaims } from "./Docked"
import { PlanReady } from "../entries/parts/ProposedPlan"
import { planTitle } from "../entries/parts/messageText"
import { useThreadFind } from "./Find"
import { visualOpener } from "../visual/VisualPane"
import { AllModels, HowPicker } from "../composer/HowPicker"
import { Handoff, WhoPicker } from "../composer/WhoPicker"
import { useChoice } from "../composer/choice"
import { holdsOf } from "./holds"
import { FIRST_ARC } from "./new-arc"
import { Start } from "./Start"
import { stepped } from "./moves"
import { ModeMenu, modeAsks, TrustLine } from "../settings/ThreadSettings"
import { SignIn, Warning } from "./signs-in"
import { LaterLine, useSeeWoke } from "./Later"
import { MovingLine, useMoving } from "./Moving"
import { useReplying } from "./Reply"
import { SupervisedLine, useHeardSupervised } from "./Supervised"
import { FENCE_LINK } from "../settings/fence"
import {
  holdsWhole,
  seenNamed,
  useFence,
  useMachine,
  useSeenNamed,
  useStatus,
} from "@banda/ui/hooks/use-status"
import { unreachedWords, useMachineOf, waitedName } from "@banda/core/react"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { movedArgs } from "../composer/NewThread"
import { WorksIn } from "../composer/WorksIn"
import { type ThreadArgs, useThreadSession, zoomKey } from "./session"
import { Outcome } from "./Outcome"
import { askInSide, useSide } from "./side"
import { threadPane } from "../ThreadPane"
import { taskDoors } from "./doors"
import { Transcript } from "./Transcript"
import { CHAT } from "./chat-layout"
import { Centered } from "./Centered"
import { stepToOwn, UNSEEN } from "./ScrollPlace"
import { WaitsAlone, WaitsFor } from "./WhenBack"
import { calledOf, useWriters } from "./writers"
import { MessageDock } from "./MessageDock"
import { ThreadAroundProvider, type ThreadActs } from "./context"

const COMPOSER_SCOPE = `[data-scope="${COMPOSER}"]`

export function Thread(props: PaneProps<ThreadArgs>) {
  const {
    engine,
    project,
    args,
    focused,
    open,
    update,
    run,
    runs,
    device,
    file,
    alone = false,
    composer: says,
    writes: place,
  } = props
  const machine = useMachine(engine)
  const unplaced = project === machine
  const fence = useFence(engine)
  // Another host's (ADR 0081): what would reach this machine's files, or
  // ask its Person there, stays off.
  const { thread, host } = args
  const here = host === undefined
  // That machine, by the name it says it has. While the window cannot
  // reach it, Send waits, and says why as its pill does (ADR 0095,
  // decision 7).
  const on = useSeenNamed(host)?.name
  const at = useMachineOf(project, host)
  const { state: status } = useStatus(engine)
  // What its waiting messages say they wait for.
  const waited = at && waitedName(at.key, on ?? at.key)
  const session = useThreadSession(props)
  const {
    live,
    works,
    state,
    turn,
    harness,
    name,
    short,
    reader,
    sending,
    acting,
    problem,
    settings,
    offer,
    configure,
    pickAgain,
    startOn,
    startsOn,
    plan,
    setPlan,
    modeShown,
    draft,
    history,
    takesOver,
    images,
    findFiles,
    keep,
    waits,
    asking,
    planned,
    send,
    implement,
    answer,
    openDiff,
    stop,
    retry,
    retryOn,
    moveTo,
    fork,
    rewind,
    rewinding,
    queue,
    editLast,
    looking,
    acted,
    unsent,
    whenBack,
    ownHeld,
    waitsHere,
    whenBackActions,
    newArc,
  } = session
  const writers = useWriters(engine, project, thread, live)
  const { ofArc, called } = calledOf(state ?? writers.own, short)
  const closed = writers.closed !== undefined
  const { held, holds } = holdsOf(at, status, {
    noProject: newArc !== undefined && !newArc.hears && !args.first,
    closed,
    waits: whenBack !== undefined,
  })
  // Who it writes to and how (ADR 0114), in one place.
  const choice = useChoice({
    engine,
    thread,
    state,
    harness,
    name,
    settings,
    offer,
    startsOn,
    configure,
    pickAgain,
    moveTo,
  })
  const { moves, who, how, howActs, handoff } = choice
  const side = useSide(props, state, alone && focused)
  const { commands, known: said } = useOffered(offer, !!side.onSide)
  // Learn more, wherever the fence is spoken of: Settings → General, at
  // the Fence row (ADR 0083).
  const learn = () => run?.("settings.open", { link: FENCE_LINK })
  useHeardSupervised(thread, machine, state?.supervised, run)
  const [dropping, setDropping] = useState(false)
  const area = useRef<HTMLDivElement>(null)
  const onGo = useGoing(area, state, live.readEarlier)
  // What a right click found, for the Thread's menu (ADR 0063, decision 3).
  const [menu, setMenu] = useState<MenuAt | null>(null)
  // Where the paths in its replies lead (ADR 0063, decision 2): in its
  // Copy, where it works in one (ADR 0145, decision 10).
  const files = useThreadFiles(props, state?.copy, state?.items)
  const { links } = usePaneLinks({ run, runs, engine }, project)
  const root = useRef<HTMLDivElement>(null)
  const composer = useRef<ComposerHandle>(null)
  // The Banda menu's words that did not go wait in the composer.
  useEffect(() => {
    if (unsent) composer.current?.putBack(unsent.text, [])
  }, [unsent])
  // Its sub-agents' labels, each a chip in a message that names it; and
  // "Ask Claude about it" from one's Pane, which starts the message with
  // its chip (ADR 0103, decision 25).
  const subagents = state?.subagents
  const labels = useMemo(
    () => new Set(byLabel(subagents ?? []).keys()),
    [subagents]
  )
  const takesDraft = !closed && !!state && place?.tabs !== "behind"
  useTakeAskedAbout(project, thread, takesDraft, composer)
  const dock = useRef<HTMLDivElement>(null)
  // The Questions that wait, in the chat; Esc and Enter answer
  // one from anywhere in the Pane that leaves them free.
  const { claimed, claim } = useClaims()
  // An Arc's desk: what waits for its Person, the Tasks at work for it,
  // its goals and what it keeps an eye on (#5598). Its goals are read
  // again as a turn of its starts or ends.
  const desk = useDesk(
    engine,
    project,
    writers.own,
    turn && `${turn.id}:${turn.state}`
  )
  const openLed = (task: Started) =>
    run?.("pane.beside", { project: task.project, pane: task.listed.pane })
  const asks = useThreadAsks({
    desk: desk && { list: desk.forYou, open: openLed },
    engine,
    project,
    thread,
    state,
    claimed,
    onSide: side.onSide,
    listed: writers.own?.asking,
    readEarlier: live.readEarlier,
    name,
    short: called,
    running: turn?.state === "running",
    answering: acting,
    onAnswer: answer,
    onGo: (id) => {
      if (screens.length) show(NO_SCREENS)
      if (crewScreen) setCrewOver(undefined)
      onGo(id)
    },
  })
  // Whether the composer held a message as a key went down: by the time
  // the key reaches the Pane, Enter may have sent it.
  const written = useRef(false)
  // A Thread that woke by itself is seen as its Person looks at it.
  useSeeWoke(engine, project, thread, writers.own?.later, looking)
  const moving = useMoving(engine, project, thread)
  const find = useThreadFind(area, state, (from) => {
    if (!root.current?.contains(from)) return
    // The editor restores its selection before the next key. DOM focus
    // alone can leave the caret at the start of the draft.
    if (from.closest(COMPOSER_SCOPE)) composer.current?.focus()
    else from.focus({ preventScroll: true })
  })
  const replies = useReplying(thread, state, send, composer)
  const fromBox = side.writing(replies.send)
  const occupied = asks.open || closed
  useWrittenThere(composer, place, fromBox, holds, session, occupied)
  // The details card: kept open on a wide Thread until hidden, popped
  // open for a moment on a narrow one; in its frame's place where it
  // gives one, which then says whether it shows (`useDetailsSwitch`).
  const wide = useWide(root)
  // Ctrl or ⌘ with + − 0 sizes its words, kept till the window starts
  // again (ADR 0063, decision 5).
  const zoom = useThreadZoom(zoomKey(thread), area)
  const folder = useWorkFolder(engine, project, state?.copy)
  const take = useAttachments(
    composer,
    folder,
    place || closed ? undefined : says,
    project
  )
  const details = useDetailsSwitch(
    wide,
    args.details !== false,
    (shown) => update({ ...args, details: shown ? undefined : false }),
    // A side chat's rows are its Task's, beside it.
    unplaced || state?.sideOf !== undefined ? null : (state?.plan ?? []),
    desk
  )
  const { shown: detailsShown, show: setDetailsShown } = details
  // What the key last asked for: a wide Thread's card is in its args, which
  // come back from the engine a moment later, and a second press before
  // then would read the old value and hide the card again.
  const detailsWanted = useRef(detailsShown)
  useEffect(() => {
    detailsWanted.current = detailsShown
  }, [detailsShown])
  // The part of its rows an App asked the card to open, as git's Switch
  // branch its picker, till that part is drawn and opened; hidden, the
  // card forgets it.
  const [opening, setOpening] = useState<string | null>(null)
  const [wasShown, setWasShown] = useState(detailsShown)
  if (wasShown !== detailsShown) {
    setWasShown(detailsShown)
    if (!detailsShown) setOpening(null)
  }
  // Its sub-agents open beside it where the router says their Pane does;
  // where nothing can be drawn beside it, over it, as screens on top (ADR
  // 0103, decision 21), which are this Thread's view, as its scroll is.
  const beside = useMemo(
    () => thread !== null && opensBeside(runs, thread),
    [runs, thread]
  )
  const opens = opensOf(alone, beside, "tab")
  const [over, setOver] = useState<{ thread: string | null; screens: Screens }>(
    { thread, screens: NO_SCREENS }
  )
  const screens = over.thread === thread ? over.screens : NO_SCREENS
  const show = (screens: Screens) => setOver({ thread, screens })
  // Its Crews the same way: beside it in their Pane, or alone, over it, a
  // screen of its own (ADR 0103, decision 22).
  const crewsBeside = useMemo(
    () => thread !== null && opensCrew(runs, thread),
    [runs, thread]
  )
  const crewOpens = opensOf(alone, crewsBeside)
  const [crewOver, setCrewOver] = useState<{
    thread: string | null
    crew: string
    pick?: string
  }>()
  const crewScreen = crewOver?.thread === thread ? crewOver : undefined
  // A screen on top covers the Thread, which keeps its scroll and its draft
  // under it; its keys and its composer's wait.
  const covered = screens.length > 0 || crewScreen !== undefined

  const toOwn = (by: -1 | 1, pressed?: KeyboardEvent) =>
    !covered && stepToOwn(root.current, by, pressed)

  // Its keys (ADR 0071, decision 1): its zoom, which sizes its words, its
  // details, and Ctrl+F (⌘F) to find in it, as in T3 Code; and where its
  // unseen begins, which has no key.
  const scope = useScope(
    THREAD,
    {
      ...zoomHandlers("agents.task", zoom.by),
      "agents.task.details": (args) => {
        const part = typeof args?.part === "string" ? args.part : null
        if (part === null) detailsWanted.current = !detailsWanted.current
        // A part to open shows the card, where this Thread draws one.
        else if (unplaced) return false
        else {
          detailsWanted.current = true
          setOpening(part)
        }
        setDetailsShown(detailsWanted.current)
        return true
      },
      // Ctrl+Shift+↑ and ↓: the previous or next account of its Harness
      // that is not out (ADR 0078, decision 11).
      "agents.task.account-previous": () => {
        const to = moves && stepped(moves.same, -1)
        if (to) moveTo(to.harness.id)
        return !!to
      },
      "agents.task.account-next": () => {
        const to = moves && stepped(moves.same, 1)
        if (to) moveTo(to.harness.id)
        return !!to
      },
      "agents.task.find": () => {
        // Under a screen, nothing of it shows to find.
        if (covered) return false
        find.open()
        return true
      },
      [askInSide.id]: () => {
        if (covered || closed || !side.onSide) return false
        const part = selectedReply(area.current)
        if (part) side.onQuote?.(part.quote())
        else side.onSide("")
        return true
      },
      // Ctrl+↑ and ↓ (⌘↑ and ↓): the message of its Person's before, and
      // the one after or, past the last, its end.
      "agents.task.message-previous": (_, pressed) => toOwn(-1, pressed),
      "agents.task.message-next": (_, pressed) => toOwn(1, pressed),
      // Where its unseen begins, as the sidebar's Enter on its card asks.
      "agents.task.unseen": () =>
        root.current
          ?.querySelector("[data-slot=message-scroller-viewport]")
          ?.dispatchEvent(new Event(UNSEEN)) ?? false,
    },
    { tile: true }
  )
  useEffect(() => scope(root.current), [scope])

  // What the Thread's parts ask, and the Pane does (ADR 0091, decision 4).
  // The Agent whose Thread this is, whose Group its Panes open in.
  const writer = writers.self ?? writers.own?.agent
  // Its Crew Pane opens by itself, once a Crew, where it opens beside it,
  // and leaves the focus be; closed, it stays closed for that Crew
  // (decision 22). Over a Thread alone it does not: a screen would cover
  // what the Person writes.
  const crews = state?.crews
  useEffect(() => {
    if (!run || thread === null || crewOpens !== "beside" || !crews) return
    const opening = toOpen(crews, openedCrews())
    if (opening.length === 0) return
    rememberOpened(opening.map((crew) => crew.id))
    const quiet = { agent: writer, quiet: true }
    for (const crew of opening)
      run(OPEN_CREW, crewOpening(project, thread, crew.id, quiet))
  }, [crews, run, thread, crewOpens, project, writer])

  const acts: ThreadActs = {
    openFile: (path) => files?.openPath(path),
    openDiff,
    openVisual: visualOpener(open, run, project),
    ...taskDoors(project, run, open),
    fork,
    rewind: (...args) =>
      void editWith(closed ? null : thread, composer, rewind, ...args),
    ...rewinding,
    retry,
    retryOn,
    readEarlier: live.readEarlier,
    readWhole: live.readWhole,
    putOff:
      run && !closed
        ? (until, resume) =>
            run("task.later", { project, item: thread, until, resume })
        : undefined,
    accounts: run && (() => run("settings.open", { link: "agents" })),
    signIn: (turn) => (
      <SignIn
        engine={engine}
        project={project}
        harness={harness}
        turn={turn.id}
        open={open}
        elsewhere={on === undefined ? undefined : { on, name: short }}
        onSignedIn={() => retry(turn)}
      />
    ),
    // Through the router, to this device's browser (ADR 0106, law 2).
    openLink: (url) => run?.("link.open", { url }),
    // Beside it, in its Group: the one Pane it has for its sub-agents
    // (ADR 0103, decision 21), where that Pane opens from it; alone, over
    // it, a screen.
    openSubagent:
      run && thread !== null && opens
        ? (sub) => {
            const where = { project, thread, agent: writer }
            const to = subagentOpening(opens, screens, sub, where)
            if ("screens" in to) show(to.screens)
            else run(to.action, to.args)
          }
        : undefined,
    // Beside it, in its Group, the Crew Pane; alone, over it, a screen
    // (ADR 0103, decision 22).
    openCrew:
      run && thread !== null && crewOpens
        ? (crew, agent) => {
            const pick = agent && keyOf(agent)
            if (crewOpens === "over")
              setCrewOver({ thread, crew, ...(pick && { pick }) })
            else
              run(
                OPEN_CREW,
                crewOpening(project, thread, crew, { pick, agent: writer })
              )
          }
        : undefined,
    // A ready message, for the Person to send or change (ADR 0103,
    // decision 26).
    draft: closed ? undefined : (text) => composer.current?.putBack(text, []),
    reply: closed ? undefined : replies.reply,
  }
  // The Thread's files for the Markdown inside: its replies', and its
  // Question's, which docks apart from them.
  const ownFiles = (children: React.ReactNode) => (
    <MarkdownFiles key={thread} host={files}>
      {children}
    </MarkdownFiles>
  )

  return (
    // Files dropped anywhere on the Pane join the message.
    <div
      ref={root}
      className="@container/thread relative flex h-full min-h-0 flex-col has-[[data-esc-stops]:focus]:[--stop-hint:block]"
      style={
        {
          "--thread-zoom": zoom.zoom,
          ...(!covered &&
            details.where === "beside" &&
            detailsShown &&
            details.drawn &&
            CHAT.beside),
        } as React.CSSProperties
      }
      onPointerDownCapture={(event) => acted(event.nativeEvent)}
      onKeyDownCapture={(event) => {
        acted(event.nativeEvent)
        written.current = thread !== null && drafted(thread)
      }}
      onKeyDown={(event) => {
        if (thread === null || covered) return
        if (
          asks.press(
            pressOf(event, root.current, dock.current, written.current)
          )
        ) {
          // Its own: not the workspace drawer's Esc, nor the composer's.
          event.preventDefault()
          event.stopPropagation()
        }
      }}
      onDragOver={(event) => {
        // Under a screen, or with no composer, nothing is taken.
        if (covered || place || closed) return
        const data = event.dataTransfer
        if (!data.types.includes("Files") && !carries(data)) return
        event.preventDefault()
        setDropping(true)
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null))
          setDropping(false)
      }}
      // Files' rows are named, before the composer's text takes them as
      // text; files from another app are kept, as below. Another host's
      // Thread takes no path of this machine's.
      onDropCapture={(event) => {
        const dropped = droppedFiles(event.dataTransfer)
        if (!dropped || closed) return
        event.preventDefault()
        event.stopPropagation()
        setDropping(false)
        const why = dropped
          .map((file) => props.device?.across(file, project))
          .find((words) => words !== undefined)
        if (why) toast.warning(why, { id: `across ${why}` })
        else take(dropped.map(({ path }) => ({ path })))
      }}
      onDrop={(event) => {
        if (!event.dataTransfer.types.includes("Files")) return
        event.preventDefault()
        setDropping(false)
        composer.current?.take([...event.dataTransfer.files])
      }}
    >
      {!covered && side.heading}
      <ContextMenu
        onOpenChangeComplete={(open) => {
          if (!open) setMenu(null)
        }}
      >
        <ContextMenuTrigger
          onContextMenu={(event) => {
            const at = menuAt(event.target as Element, event.currentTarget, {
              x: event.clientX,
              y: event.clientY,
            })
            if (at && !event.defaultPrevented) setMenu(at)
            else event.preventBaseUIHandler()
          }}
          render={
            <div
              ref={area}
              inert={covered}
              className={cn(
                "relative min-h-0 flex-1",
                // The start screen centres its own contents.
                thread === null && "pr-(--details-space,0px)",
                // The first hit cannot scroll out from under the Find bar.
                find.bar && "pt-12",
                covered && "invisible"
              )}
            />
          }
          // A reply copies as Markdown and HTML (ADR 0063, decision 4).
          onCopy={copyAsMarkdown}
        >
          <ZoomBadge zoom={zoom.shown} />
          {!closed && (
            <QuoteSelection
              area={area}
              onQuote={(quote) => composer.current?.quote(quote)}
              onSide={side.onQuote}
            />
          )}
          {!unplaced && (
            <ThreadDetails
              // In its Copy, its card reads the Copy (ADR 0145).
              engine={engine.in(state?.copy)}
              project={project}
              thread={thread}
              harness={harness ? { id: harness, name: short } : null}
              state={state}
              run={run}
              onGo={onGo}
              open={open}
              opening={detailsShown ? opening : null}
              opened={() => setOpening(null)}
              at={details}
              desk={
                desk && {
                  on: desk,
                  go: asks.go,
                  open: openLed,
                  openGoal: (path) =>
                    run?.("show.file@1", { file: path, project, line: null }),
                }
              }
              scope={scope}
            />
          )}
          {find.bar}
          {thread === null ? (
            <Start
              instead={props.instead}
              arc={newArc}
              first={args.first === true}
              onTry={(words) => composer.current?.example(words)}
              now={choice.start.now}
              groups={choice.start.groups}
              engine={engine}
              host={host}
              // Another machine's Project opens it there, on its engine
              // (ADR 0095, decision 7).
              onProject={(other, same) =>
                open(
                  paneOf(threadPane, movedArgs(args, same)),
                  "instead",
                  other
                )
              }
              // On its Project's machine: the menu asks no more (ADR
              // 0120, decision 1).
              onAddProject={
                run ? () => run("project.add", { project }) : undefined
              }
              works={
                works && (
                  <WorksIn
                    engine={engine}
                    project={project}
                    copy={works.copy}
                    disabled={sending}
                    onChange={works.choose}
                    run={run}
                    harness={harness}
                  />
                )
              }
              why={choice.start.why}
              // Full access never asks, nor where the fence holds whole the
              // mode the engine gives a No Space draft unshown (ADR 0083).
              asks={
                settings && (modeShown || !holdsWhole(fence))
                  ? modeAsks(settings, offer.modes, offer.own)
                  : undefined
              }
              project={project}
              disabled={sending}
              onWho={(account) => startOn(account)}
              onOpen={(pane) => open(pane, "instead")}
            />
          ) : live.state !== "ready" && waitsHere.length > 0 && waited ? (
            // What waits for its machine shows before the Thread can (ADR
            // 0105).
            <WaitsAlone
              why={live.state === "refused" ? live.refusal.message : undefined}
            >
              <WaitsFor
                waits={waitsHere}
                machine={waited}
                reader={reader}
                {...whenBackActions}
              />
            </WaitsAlone>
          ) : live.state === "loading" ? (
            <Centered>
              <Spinner />
            </Centered>
          ) : live.state === "refused" ? (
            <Centered>
              <p className="text-ui text-muted-foreground">
                {live.refusal.message}
              </p>
            </Centered>
          ) : (
            // A Thread's own: another's tools worked elsewhere.
            ownFiles(
              <ThreadAroundProvider
                engine={engine}
                project={project}
                thread={thread}
                host={host}
                reader={reader}
                agent={called}
                acts={acts}
                opens={opens}
                arc={ofArc}
              >
                <AsksInChat value={asks.inChat}>
                  <Transcript
                    discussion={side.note}
                    // Each Thread scrolls on its own, from where it was left.
                    key={thread}
                    // The line over the composer says a Question waits.
                    forYou={Boolean((asking && !asks.line) || planned)}
                    finding={find.query}
                    state={live.view}
                    waits={waits}
                    name={name}
                    short={short}
                    answering={acting}
                    escStops={asks.escStops && held === undefined}
                    writers={writers}
                    queue={queue}
                    moves={moves}
                    folder={folder}
                    said={said}
                    whenBack={
                      waitsHere.length > 0 &&
                      waited && (
                        <WaitsFor
                          waits={waitsHere}
                          machine={waited}
                          reader={reader}
                          {...whenBackActions}
                        />
                      )
                    }
                  />
                </AsksInChat>
              </ThreadAroundProvider>
            )
          )}
        </ContextMenuTrigger>
        <ThreadMenu
          at={menu}
          acts={{
            closed,
            quote: (text) => composer.current?.quote(text),
            quoteAside: side.onQuote,
            find: find.open,
            search:
              here && run
                ? (words) => run("browser.open", { words, project })
                : undefined,
            open: links.open,
            inBanda: links.inBanda,
            opensHere: links.opensHere,
            copyImage: run && ((x, y) => run("edit.copy-image", { x, y })),
            file: files ?? undefined,
            attach: (path) => run?.("file.attach", { file: path }),
          }}
        />
      </ContextMenu>
      <MessageDock
        ref={dock}
        engine={engine}
        project={project}
        closed={writers.closed}
        onStop={
          turn?.state === "running" && turn.can.stop
            ? () => stop(turn)
            : undefined
        }
        covered={covered}
      >
        {thread && state?.sideOf && (
          <Outcome
            afterDraft={covered ? undefined : side.afterDraft}
            key={thread}
            engine={engine}
            project={project}
            thread={thread}
            state={state}
          />
        )}
        {offer.outdated && (
          <div className="px-1">
            <Warning>{offer.outdated}</Warning>
          </div>
        )}
        {thread && run && (
          <LaterLine
            engine={engine}
            project={project}
            thread={thread}
            later={writers.own?.later}
            turns={state?.turns ?? []}
            onWake={() => run("task.wake", { project, item: thread })}
          />
        )}
        {thread && moving && (
          <MovingLine
            moving={moving}
            working={turn !== undefined}
            busy={acting}
            onMoveNow={() => turn && stop(turn)}
            onCancel={() =>
              void engine
                .command("agents.cancel_move", { thread }, project)
                .catch((error: unknown) =>
                  toast.error(wordsOfProblem(error, "Cancel"))
                )
            }
          />
        )}
        {thread && state && (
          <SupervisedLine
            thread={thread}
            mode={settings?.mode}
            turns={state.turns}
            onLearn={learn}
          />
        )}
        {problem && (
          <p role="alert" className="px-1 text-meta text-destructive">
            {problem}
          </p>
        )}
        {planned && (
          <PlanReady
            title={planTitle(planned.body.text)}
            busy={sending}
            onImplement={implement}
          />
        )}
        {thread !== null && (
          <DockedSlot
            engine={engine}
            project={project}
            thread={thread}
            claim={claim}
          />
        )}
        {/* An Arc's line says what its desk does, where the desk is not
            in sight. */}
        {(desk && details.shown && details.where !== "popover"
          ? null
          : asks.line) || <TrustLine project={project} fence={fence} />}
        {handoff && (
          <Handoff
            move={handoff.move}
            onStay={handoff.stay}
            onHandOff={handoff.handOff}
          />
        )}
        {replies.line}
        {!place && (
          <Composer
            ref={composer}
            name={name}
            machine={on}
            {...side.forComposer(holds, live.state === "loading")}
            whenBack={whenBack}
            ownHeld={ownHeld}
            thread={draft}
            history={history}
            placeholder={whileWaiting(ofArc ? called : name, {
              discussing: !!side.note,
              unreached:
                whenBack &&
                at &&
                unreachedWords(at.key, at.shown, status, seenNamed),
              // One that did not let this window in is away, and stays so.
              comesBack:
                at?.shown?.state.state === "away" &&
                at.shown.state.notLetIn === undefined,
              lined: ofArc,
              held: holds,
              asking:
                asking &&
                (byOther(asking.body) || byApp(asking.body) ? "other" : "own"),
              planned: planned !== undefined,
              // The first Arc's says whom it writes to, as one made does.
              arc: newArc !== undefined && !args.first,
            })}
            arc={ofArc ? called : args.first ? FIRST_ARC : undefined}
            about={labels}
            facts={
              <ArcFacts
                arc={writers.own}
                project={project}
                usage={state?.usage}
                folder={folder}
              />
            }
            plan={plan}
            focused={focused && !covered}
            busy={sending}
            working={turn}
            steering={session.steering}
            takesOver={takesOver}
            usage={state?.usage}
            commands={commands}
            skills={offer.skills}
            images={images}
            dropping={dropping}
            onPlanMode={setPlan}
            onEditLast={editLast}
            findFiles={findFiles}
            keep={keep}
            onSend={replies.send}
            onStop={stop}
            escStops={asks.escStops}
            // Where the router runs it: a tab at a door pastes by its keys
            // alone (ADR 0063, decision 3), as the terminal's menu says;
            // edit.paste stands for both.
            paste={
              run && runs?.("edit.paste").runs !== false
                ? (plain) => run(plain ? "edit.paste-plain" : "edit.paste")
                : undefined
            }
          >
            {settings && (
              <>
                {modeShown && (
                  <ModeMenu
                    settings={settings}
                    offer={{ ...offer, options: choice.picked.rest }}
                    disabled={acting}
                    onChange={configure}
                    fence={{ fence, onLearn: learn, project }}
                  />
                )}
                {thread !== null && who && (
                  <WhoPicker
                    who={who}
                    engine={engine}
                    on={on ?? at?.key ?? THIS_COMPUTER}
                    there={on}
                    disabled={acting}
                    onPick={choice.pickWho}
                  />
                )}
                {how && howActs && (
                  <HowPicker
                    how={how}
                    disabled={acting}
                    emblem={thread === null ? choice.start.now : undefined}
                    className={FOOTER_GIVES}
                    {...howActs}
                  />
                )}
              </>
            )}
          </Composer>
        )}
      </MessageDock>
      {/* After the dock: as they go, the row they went from takes the
          focus after its composer did. */}
      {thread !== null && (
        <SubagentScreens
          engine={engine}
          project={project}
          thread={thread}
          run={run}
          runs={runs}
          device={device}
          file={file}
          open={open}
          screens={screens}
          focused={focused}
          under={area}
          onScreens={show}
        />
      )}
      {thread !== null && crewScreen && (
        <CrewScreen
          engine={engine}
          project={project}
          thread={thread}
          crew={crewScreen.crew}
          pick={crewScreen.pick}
          focused={focused}
          onPick={(pick) => setCrewOver({ ...crewScreen, pick })}
          onBack={() => setCrewOver(undefined)}
        />
      )}
      {choice.allModels && how && howActs && (
        <AllModels
          how={how}
          title={choice.title}
          onModel={howActs.onModel}
          onStar={howActs.onStar}
          onClose={choice.closeAllModels}
        />
      )}
    </div>
  )
}
