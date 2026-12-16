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
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { Spinner } from "@banda/ui/components/spinner"
import { ZoomBadge } from "@banda/ui/components/zoom-badge"
import { useZoom, zoomHandlers } from "@banda/ui/hooks/use-zoom"
import { useScope } from "@banda/ui/hooks/use-scope"
import { COMPOSER, THREAD } from "../scopes"
import { toast } from "@banda/ui/components/sonner"
import { problem as wordsOfProblem } from "@banda/ui/lib/words"
import { carries, droppedFiles } from "@banda/ui/lib/file-drag"
import { copyAsMarkdown } from "@banda/ui/lib/markdown-copy"
import { fromFolder } from "@banda/ui/lib/paths"
import type { Chip } from "@banda/ui/module"
import { paneOf, type PaneProps } from "@banda/ui/pane"
import { threadPaneOf } from "../list/rows"
import { suggested } from "../composer/slash"
import { type Comment, isComment } from "../composer/comments"
import { Composer, type ComposerHandle } from "../composer/Composer"
import { QuoteSelection } from "./Quote"
import { type MenuAt, menuAt, ThreadMenu } from "./ThreadMenu"
import { useThreadFiles } from "./ThreadFiles"
import { useWorkFolder } from "./folder"
import { type AnswerKeys, pressOf, QuestionCard } from "../asking/Questions"
import { aboutOf, keyAnswer, waitsFor } from "../asking/asking"
import { AskBar } from "../asking/AskBar"
import { AsksInChat, StandsInChat, useKeyed } from "../asking/InChat"
import { askerOf, byLabel } from "./subagents"
import { tookAsk, useAskedAbout } from "./ask-about"
import { NO_SCREENS, opensOf, type Screens, subagentOpening } from "./screens"
import { crewAsker } from "./crew"
import { kept } from "./kept"
import { type Asked, byApp, byHarness, byOther, openAsks } from "./state"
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
import { DETAILS_CHAT_LEFT } from "@banda/ui/components/thread-details"
import { ThreadDetails, useDetailsSwitch, useWide } from "./Details"
import { useGoing } from "./place"
import { drawerOf, drawnByApp } from "./claims"
import { DockedSlot, useClaims } from "./Docked"
import { PlanReady } from "../entries/parts/ProposedPlan"
import { planTitle } from "../entries/parts/messageText"
import { FindBar } from "@banda/ui/components/find-bar"
import { useFound } from "./Find"
import { visualOpener } from "../visual/VisualPane"
import { AllModels, HowPicker } from "../composer/HowPicker"
import { Handoff, WhoPicker } from "../composer/WhoPicker"
import { useChoice } from "../composer/choice"
import { Start } from "./Start"
import { stepped } from "./moves"
import { ModeMenu, modeAsks } from "../settings/ThreadSettings"
import { SignIn, Warning } from "./SignIn"
import { LaterLine, useSeeWoke } from "./Later"
import { MovingLine, useMoving } from "./Moving"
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
import { heldWords, useHere, useMachineOf, waitedName } from "@banda/core/react"
import { THIS_COMPUTER } from "@banda/ui/lib/outside"
import { movedArgs, NewThreadBar } from "../composer/NewThread"
import { WorksIn } from "../composer/WorksIn"
import { type ThreadArgs, useThreadSession, zoomKey } from "./session"
import { threadPane } from "../ThreadPane"
import { Transcript } from "./Transcript"
import { OWN, UNSEEN } from "./ScrollPlace"
import { WaitsAlone, WaitsFor } from "./WhenBack"
import { useWriters } from "./writers"
import { ThreadAroundProvider, type ThreadActs } from "./context"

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
  // On this machine too, while its own engine is out of reach (ADR 0124).
  const held = at && heldWords(at.key, at.shown, status, seenNamed)
  // What its waiting messages say they wait for.
  const waited = at && waitedName(at.key, on ?? at.key)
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
    startOn,
    startsOn,
    plan,
    setPlan,
    draft,
    history,
    steering,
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
    rewindable,
    queue,
    editLast,
    looking,
    acted,
    unsent,
    whenBack,
    waitsHere,
    whenBackActions,
  } = useThreadSession(props)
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
    moveTo,
  })
  const { moves, who, how, howActs, handoff } = choice
  // Learn more, wherever the fence is spoken of: Settings → General, at
  // the Fence row (ADR 0083).
  const learn = () => run?.("settings.open", { link: FENCE_LINK })
  useHeardSupervised(thread, machine, state?.supervised, run)
  const [dropping, setDropping] = useState(false)
  // What the Person looks for in the Thread, while the find bar is open.
  const [find, setFind] = useState<{ query: string; at: number }>()
  const area = useRef<HTMLDivElement>(null)
  const onGo = useGoing(area, state, live.readEarlier)
  // What a right click found, for the Thread's menu (ADR 0063, decision 3).
  const [menu, setMenu] = useState<MenuAt | null>(null)
  // Where the paths in its replies lead (ADR 0063, decision 2): in its
  // Copy, where it works in one (ADR 0145, decision 10).
  const files = useThreadFiles(engine.in(state?.copy), project, state?.items, {
    run,
    device,
    file,
  })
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
  const askedAbout = useAskedAbout(project, thread)
  const ready = state !== undefined
  useEffect(() => {
    if (askedAbout === undefined || thread === null || !ready) return
    if ("about" in askedAbout) composer.current?.about(askedAbout.about)
    else composer.current?.putBack(askedAbout.draft, [])
    tookAsk(project, thread, askedAbout)
  }, [askedAbout, project, thread, ready])
  const findField = useRef<HTMLInputElement>(null)
  const dock = useRef<HTMLDivElement>(null)
  const writers = useWriters(engine, project, thread)
  // Esc and Enter answer the Question that waits, from anywhere in the
  // Pane that leaves them free (ADR 0058, decision 6).
  const answerKeys = useRef<AnswerKeys>(null)
  // An App's Question its own App draws, docked in the Slot, has no
  // drawer, and so no keys of one (ADR 0132, #2030).
  const { claimed, claim } = useClaims()
  // In the new window each stands in the chat where it was asked, and the
  // keys answer the one in sight (ADR 0199); in the other the first docks.
  const inChat = useHere((here) => here.next === true)
  const openOnes = useMemo(
    () =>
      inChat && state
        ? openAsks(state).filter((ask) => !drawnByApp(ask, claimed))
        : [],
    [inChat, state, claimed]
  )
  const { keyed, stands } = useKeyed(openOnes)
  // One asked before the entries it holds is read for, a page at a time,
  // so the line counts it: a Task in the list names all that wait.
  const { readEarlier } = live
  const before = state?.earlier
  const unread =
    inChat &&
    before !== undefined &&
    (writers.own?.asking ?? []).some(
      ({ item }) => !state?.items.some(({ id }) => id === item)
    )
  useEffect(() => {
    if (unread) void readEarlier()
  }, [unread, before, readEarlier])
  const docked = inChat ? undefined : drawerOf(asking, claimed)
  const drawer = inChat ? keyed : docked
  // One the Agent asked with `ask` holds no turn (ADR 0191): while a turn
  // runs beside it, Esc is that turn's Stop, and not the Question's no.
  const waitsBeside =
    drawer !== undefined && kept(drawer.body) && turn?.state === "running"
  // Whether the composer held a message as a key went down: by the time
  // the key reaches the Pane, Enter may have sent it.
  const written = useRef(false)
  // A Thread that woke by itself is seen as its Person looks at it.
  useSeeWoke(engine, project, thread, writers.own?.later, looking)
  const moving = useMoving(engine, project, thread)
  const found = useFound(area, find?.query ?? "", find?.at ?? 0, state)
  // The details card: kept open on a wide Thread until hidden, popped
  // open for a moment on a narrow one; in its frame's place where it
  // gives one, which then says whether it shows (`useDetailsSwitch`).
  const wide = useWide(root)
  // Ctrl or ⌘ with + − 0 sizes its words, kept till the window starts
  // again (ADR 0063, decision 5).
  const zoom = useZoom(zoomKey(thread))
  // Files an App attaches, and Files' rows dropped here, are named in the
  // message as `@` names one: from the folder it works in when inside it,
  // its Copy's or its Project's (ADR 0073, decision 14; ADR 0145).
  // A comment on lines waits above the text, its path named the same way
  // (ADR 0034, decision 9).
  const folder = useWorkFolder(engine, project, state?.copy)
  const take = useCallback(
    (chips: readonly Chip[]) => {
      const commented: Comment[] = []
      for (const chip of chips) {
        const path = fromFolder(chip.path, folder)
        if (!isComment(chip)) composer.current?.point(path)
        else commented.push({ ...chip, path, id: crypto.randomUUID() })
      }
      if (commented.length > 0) composer.current?.comment(commented)
    },
    [folder]
  )
  const point = useCallback(
    (paths: readonly string[]) => take(paths.map((path) => ({ path }))),
    [take]
  )
  useEffect(() => {
    says?.(take)
    return () => says?.(null)
  }, [says, take])
  const details = useDetailsSwitch(
    wide,
    args.details !== false,
    (shown) => update({ ...args, details: shown ? undefined : false }),
    unplaced ? null : { plan: state?.plan ?? [], told: state?.told }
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
  const opens = opensOf(alone, beside)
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

  // A step between its Person's messages; false when there was none to
  // take. Not under a screen. A key pressed in a field is the field's,
  // as in a draft, where it moves the caret: all but the empty composer's.
  const toOwn = (by: -1 | 1, pressed?: KeyboardEvent) => {
    const field =
      pressed?.target instanceof Element
        ? pressed.target.closest("input, textarea, [contenteditable]")
        : null
    const theirs =
      field !== null &&
      (!field.closest(`[data-scope="${COMPOSER}"]`) || !!field.textContent)
    if (covered || theirs) return false
    const view = root.current?.querySelector(
      "[data-slot=message-scroller-viewport]"
    )
    return (
      !!view &&
      !view.dispatchEvent(
        new CustomEvent(OWN, { detail: by, cancelable: true })
      )
    )
  }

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
        setFind((now) => now ?? { query: "", at: 0 })
        findField.current?.select()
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
    openDiff,
    openVisual: visualOpener(open, run, project),
    openThread: (other) => open(threadPaneOf(other), "right"),
    // Where the Window puts a Pane picked of its Project, as a toast's
    // click does. Its Harness the Task says itself, once it is read there.
    openFrom: ({ project: to, thread: id, title }) =>
      run?.("pane.pick", {
        project: to,
        pane: paneOf(threadPane, { thread: id, harness: "", title }),
      }),
    fork,
    rewind: (turn, message, files) =>
      void rewind(turn, files).then((back) => {
        if (back && message.body.kind === "message")
          composer.current?.putBack(message.body.text, message.body.images)
      }),
    ...(rewindable && { rewindable }),
    retry,
    retryOn,
    readEarlier: live.readEarlier,
    readWhole: live.readWhole,
    putOff:
      run &&
      ((until, resume) =>
        run("task.later", { project, item: thread, until, resume })),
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
    draft: (text) => composer.current?.putBack(text, []),
  }
  // The Thread's files for the Markdown inside: its replies', and its
  // Question's, which docks apart from them.
  const ownFiles = (children: React.ReactNode) => (
    <MarkdownFiles key={thread} host={files}>
      {children}
    </MarkdownFiles>
  )

  // What names the sub-agent or the Crew's agent that asks `ask`.
  const askerIn = ({ body }: Asked) =>
    state &&
    (askerOf(body.sub, state.subagents) ?? crewAsker(body.crew, state.crews))
  const cardOf = (ask: Asked) => (
    <QuestionCard
      // A new Question opens afresh.
      key={ask.id}
      engine={engine}
      project={project}
      item={ask}
      about={state && aboutOf(state.items, ask)}
      asker={askerIn(ask)}
      name={name}
      short={short}
      answering={acting}
      onAnswer={(choice, values) => answer(ask.id, choice, values)}
      keys={ask.id === drawer?.id ? answerKeys : undefined}
      keyed={ask.id === drawer?.id}
      inChat={inChat}
    />
  )
  const cardInChat = (id: string) => {
    const ask = openOnes.find((one) => one.id === id)
    return (
      ask && (
        <StandsInChat id={id} stands={stands}>
          {cardOf(ask)}
        </StandsInChat>
      )
    )
  }

  return (
    // Files dropped anywhere on the Pane join the message.
    <div
      ref={root}
      className="@container/thread relative flex h-full min-h-0 flex-col"
      style={
        {
          "--thread-zoom": zoom.zoom,
          // The card beside the messages: they keep clear of it.
          ...(details.where === "beside" &&
            detailsShown &&
            !unplaced && { "--chat-left": DETAILS_CHAT_LEFT }),
        } as React.CSSProperties
      }
      onPointerDownCapture={(event) => acted(event.nativeEvent)}
      onKeyDownCapture={(event) => {
        acted(event.nativeEvent)
        written.current = thread !== null && drafted(thread)
      }}
      onKeyDown={(event) => {
        const press =
          (drawer || openOnes.length > 0) && thread !== null && !covered
            ? pressOf(event, root.current, dock.current, written.current)
            : undefined
        const answer = press && keyAnswer(press)
        if (answer === "decline" && waitsBeside) return
        // One waits in the chat out of sight: Enter shows it, and answers
        // nothing (ADR 0199).
        if (answer === "main" && !drawer && openOnes.length > 0) {
          event.preventDefault()
          event.stopPropagation()
          onGo(openOnes[0].id)
          return
        }
        if (answer && answerKeys.current?.(answer)) {
          // Its own: not the workspace drawer's Esc, nor the composer's.
          event.preventDefault()
          event.stopPropagation()
        }
      }}
      onDragOver={(event) => {
        // Under a screen, its composer takes nothing.
        if (covered) return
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
        if (!dropped) return
        event.preventDefault()
        event.stopPropagation()
        setDropping(false)
        const why = dropped
          .map((file) => props.device?.across(file, project))
          .find((words) => words !== undefined)
        if (why) toast.warning(why, { id: `across ${why}` })
        else point(dropped.map((file) => file.path))
      }}
      onDrop={(event) => {
        if (!event.dataTransfer.types.includes("Files")) return
        event.preventDefault()
        setDropping(false)
        composer.current?.take([...event.dataTransfer.files])
      }}
    >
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
              className={cn("relative min-h-0 flex-1", covered && "invisible")}
            />
          }
          // A reply copies as Markdown and HTML (ADR 0063, decision 4).
          onCopy={copyAsMarkdown}
        >
          <ZoomBadge zoom={zoom.shown} />
          <QuoteSelection
            area={area}
            onQuote={(quote) => composer.current?.quote(quote)}
          />
          {!unplaced && (
            <ThreadDetails
              // In its Copy, its card reads the Copy (ADR 0145).
              engine={engine.in(state?.copy)}
              copy={state?.copy}
              project={project}
              thread={thread}
              harness={harness ? { id: harness, name: short } : null}
              plan={state?.plan ?? []}
              told={state?.told}
              run={run}
              working={
                state?.turns.some((turn) => turn.state === "running") ?? false
              }
              onGo={onGo}
              open={open}
              opening={detailsShown ? opening : null}
              opened={() => setOpening(null)}
              at={details}
              scope={scope}
            />
          )}
          {find && (
            <FindBar
              field={findField}
              query={find.query}
              found={found}
              onQuery={(query) => setFind({ ...find, query, at: 0 })}
              onStep={(by) => setFind({ ...find, at: found.current + by })}
              onClose={() => setFind(undefined)}
              label="Find in thread"
            />
          )}
          {thread === null ? (
            <Start
              instead={props.instead}
              now={choice.start.now}
              groups={choice.start.groups}
              engine={engine}
              // Its Project, and the machine it starts on: another
              // machine's opens it there, on its engine (ADR 0095,
              // decision 7). A Project is added on this machine only.
              where={
                <NewThreadBar
                  engine={engine}
                  project={project}
                  host={host}
                  disabled={sending}
                  phrase
                  onProject={(other, same) =>
                    open(
                      paneOf(threadPane, movedArgs(args, harness, same)),
                      "instead",
                      other
                    )
                  }
                  onAddProject={
                    // On its Project's machine: the menu asks no more
                    // (ADR 0120, decision 1).
                    run ? () => run("project.add", { project }) : undefined
                  }
                />
              }
              works={
                works && (
                  <WorksIn
                    engine={engine}
                    project={project}
                    copy={works.copy}
                    disabled={sending}
                    onChange={works.choose}
                    onSettings={
                      run && (() => run("projects.settings", { project }))
                    }
                  />
                )
              }
              why={choice.start.why}
              // Full access never asks; a No Space draft's mode is the
              // engine's, which is Full access where the fence holds
              // whole (ADR 0083).
              asks={
                settings && !(unplaced && holdsWhole(fence))
                  ? modeAsks(settings)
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
                acts={acts}
                opens={opens}
              >
                <AsksInChat value={inChat ? cardInChat : null}>
                  <Transcript
                    // Each Thread scrolls on its own, from where it was left.
                    key={thread}
                    asksInChat={inChat}
                    // The line over the composer says a Question waits.
                    forYou={Boolean((asking && !inChat) || planned)}
                    finding={find?.query ?? ""}
                    state={live.view}
                    waits={waits}
                    name={name}
                    short={short}
                    answering={acting}
                    writers={writers}
                    queue={queue}
                    moves={moves}
                    folder={folder}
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
            quote: (text) => composer.current?.quote(text),
            find: (words) => {
              // A bar not yet open takes the focus itself.
              setFind({ query: words, at: 0 })
              findField.current?.select()
            },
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
      <div
        ref={dock}
        data-chat
        inert={covered}
        className={cn(
          "mr-auto ml-(--chat-left,auto) flex min-h-0 w-full max-w-3xl flex-col gap-1.5 px-(--chat-gutter) pb-4",
          covered && "invisible"
        )}
      >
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
        {docked &&
          // What it asks reads as a reply does: its paths are the Thread's.
          ownFiles(cardOf(docked))}
        {openOnes.length > 0 && (
          <AskBar
            waits={openOnes.map((ask) => ({
              id: ask.id,
              who: askerIn(ask) ?? (byHarness(ask.body) ? short : undefined),
              other: byOther(ask.body),
              words: waitsFor(ask.body),
              at: ask.at,
            }))}
            onGo={onGo}
          />
        )}
        {handoff && (
          <Handoff
            move={handoff.move}
            onStay={handoff.stay}
            onHandOff={handoff.handOff}
          />
        )}
        <Composer
          ref={composer}
          name={name}
          machine={on}
          held={whenBack === undefined ? held : undefined}
          whenBack={whenBack}
          thread={draft}
          history={history}
          placeholder={
            asking
              ? !byOther(asking.body) && !byApp(asking.body)
                ? `Answer above, or write to say no and tell ${name} what to do instead`
                : `Answer above, or write to ${name}`
              : planned
                ? "Write to refine the plan, or implement it"
                : undefined
          }
          plan={plan}
          focused={focused && !covered}
          busy={sending}
          working={turn}
          steering={steering}
          takesOver={takesOver}
          usage={state?.usage}
          commands={suggested(offer)}
          skills={offer.skills}
          about={labels}
          images={images}
          dropping={dropping}
          onPlanMode={setPlan}
          onEditLast={editLast}
          findFiles={findFiles}
          keep={keep}
          onSend={send}
          onStop={stop}
          asked={drawer !== undefined && !waitsBeside}
          paste={
            run && ((plain) => run(plain ? "edit.paste-plain" : "edit.paste"))
          }
        >
          {settings && (
            <>
              {!unplaced && (
                <ModeMenu
                  settings={settings}
                  options={choice.picked.rest}
                  disabled={acting}
                  onChange={configure}
                  fence={{ fence, onLearn: learn }}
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
                  {...howActs}
                />
              )}
            </>
          )}
        </Composer>
      </div>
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

export function Centered({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex h-full items-center justify-center p-6">
      {children}
    </div>
  )
}
