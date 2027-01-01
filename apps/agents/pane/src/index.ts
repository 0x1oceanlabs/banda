/** The agents module's window part: its Panes, its Watch on what calls
 * for the Person, its action, what the Banda menu finds of it (ADR 0022),
 * what the Person does to a Thread it lists, its item actions (ADR 0087,
 * decision 12), what it puts in a Slot: a Thread's Mark in its Pane's
 * header (ADR 0062, decision 17), and its section of Settings (ADR 0016,
 * decision 7). */
import { newId, type ProjectId } from "@banda/contract"
import {
  type Action,
  defineModule,
  scoped,
  takes,
  zoomActions,
} from "@banda/ui/module"
import { toast } from "@banda/ui/components/sonner"
import { INTENTS } from "@banda/ui/intents"
import { SquarePenIcon } from "lucide-react"
import { actOnTile } from "@banda/ui/hooks/use-scope"
import type { Key } from "@banda/ui/lib/keys"
import { noArcYet } from "@banda/ui/status"
import { COMPOSER, CREW, SUBAGENT, THREAD, VISUAL } from "./scopes"
import { paneOf } from "@banda/ui/pane"
import { threadPane } from "./ThreadPane"
import { imagePane, showImage } from "./image/ImagePane"
import { showTable, tablePane } from "./table/TablePane"
import { showVisual, visualPane } from "./visual/VisualPane"
import { diagramPane, showDiagram } from "./diagram/DiagramPane"
import { openBeside, subagentPane } from "./thread/SubagentPane"
import { crewPane, openCrew } from "./thread/CrewPane"
import { ledPane, openLed } from "./thread/LedPane"
import { sidePane } from "./thread/SidePane"
import { askInSide } from "./thread/side"
import { threadsInbox, threadsWatch } from "./list/ThreadsWatch"
import { askSource } from "./list/sources"
import { NEW_THREAD } from "./thread/session"
import { draftKey, goingWith, holds, putBack } from "./composer/drafts"
import { hearBack } from "./thread/WhenBack"
import { makeArc, threadItems } from "./list/items"
import { leavingArc } from "./list/LeavingArc"
import { moveThread } from "./list/MoveThread"
import { threadHeader } from "./list/header"
import { usageTask } from "./list/usage"
import { waitingThreads } from "./list/waiting"
import { carries, placesDraft } from "./composer/carries"
import { answering, showTask, textOf } from "./list/answering"
import { agentsSection } from "./settings/Section"
import { startsWith } from "./settings/StartsWith"
import { arrangeDetails } from "./thread/arrange"
import { inboundRows } from "./settings/Inbound"

/**
 * A new Thread, in a new column, on this computer's first Harness (ADR
 * 0006): a new one at each press, as a browser's new window. Its args: the
 * `project` (else the one in front, `Here.starts`, ADR 0102), and, from
 * the Banda menu, the words to `ask` at once and the `harness` (ADR 0017,
 * decision 6).
 */
const newThread: Action = {
  id: "task.new",
  // What the Window asks for a new Task by, and names no App (ADR 0157).
  answers: "new.task@1",
  args: INTENTS["new.task@1"].args,
  // Its `ask` goes to the new Thread's Agent at once.
  runsAsPerson: ["ask"],
  title: "New Task",
  icon: SquarePenIcon,
  section: "Tasks",
  keys: [{ code: "Enter", mod: true }],
  usual: true,
  run: (window, args = {}) => {
    const { project, ask, harness, place } = args
    const thread = paneOf(threadPane, {
      ...NEW_THREAD,
      ...(typeof ask === "string" && ask && { ask }),
      ...(typeof harness === "string" && harness && { harness }),
    })
    window.open(
      thread,
      typeof project === "string"
        ? (project as ProjectId)
        : window.here.get().starts,
      place === "drawer" ? { drawer: true } : undefined
    )
  },
}

/**
 * A new Arc's page, its draft (#3842; #2742, row 73): the Project it
 * hears, its name and its first message, which starts it. "+" at the
 * Arcs' head asks it. For a Person with no Arc listed it is their first
 * Arc's, whatever Project was asked: it hears every Project, and it lives
 * in a Project "Arc" its first message makes, so its draft is in this
 * machine's No Project till then (#3892). Who asked hears once it opened.
 */
const newArc: Action = {
  id: "agents.arc.new",
  answers: "new.arc@1",
  args: INTENTS["new.arc@1"].args,
  title: "New Arc",
  section: "Tasks",
  unlisted: true,
  run: (window, args, report) => {
    const first = noArcYet(window.items.get())
    const here = window.machines().find((one) => one.host === undefined)
    if (first && here?.machine === undefined) {
      toast("This machine has not answered yet")
      return
    }
    window.open(
      paneOf(threadPane, { ...NEW_THREAD, arc: true, ...(first && { first }) }),
      first
        ? here?.machine
        : ((textOf(args, "project") as ProjectId | undefined) ??
            window.here.get().starts)
    )
    report?.(Promise.resolve(true))
  },
}

/**
 * Words written into a Task's composer and shown there, never sent: the
 * Person reads them and sends, as an App's "Fix with the Agent" asks
 * (ADR 0154, decision 5). With no `task`, into a New Task's.
 */
const draftMessage: Action = {
  id: "agents.task.draft",
  answers: "draft.message@1",
  args: INTENTS["draft.message@1"].args,
  // Words before the Person's own unsent ones are theirs alone to put.
  runsAsPerson: true,
  title: "Write a message in a Task",
  section: "Tasks",
  unlisted: true,
  run: (window, args) => {
    const [project, task, text] = ["project", "task", "text"].map((key) =>
      textOf(args, key)
    )
    if (!text?.trim()) return
    if (task) {
      // A Task is found in its own Project only.
      if (!project) return
      // Asked again, as by a second click, they are there once.
      if (!holds(task, text)) putBack(task, text)
      return showTask(window, project, task)
    }
    // A New Task's draft, under the key its Pane's args keep.
    const draft = newId()
    putBack(draftKey(null, draft), text)
    window.open(
      paneOf(threadPane, { ...NEW_THREAD, draft }),
      (project as ProjectId | undefined) ?? window.here.get().starts
    )
  },
}

/** T3 Code's Ctrl+Shift+B: the Thread's details card shown, or hidden;
 * with `part`, shown with that part of its rows open, as git's Switch
 * branch asks for its picker (ADR 0034, decision 4). The Thread in focus
 * takes it, or else the focused Pane's, when that is a Thread. */
const showDetails: Action["run"] = (_, args) =>
  void actOnTile(THREAD, "agents.task.details", args)

const details: Action = {
  id: "agents.task.details",
  title: "Show or hide the Task's details",
  section: "Task",
  scope: THREAD,
  keys: [{ code: "KeyB", primary: true, shift: true }],
  args: takes({
    part: "a part of its rows to open, as git's branch picker, git.branch",
  }),
  run: showDetails,
  // The Task in front, from the sidebar too.
  outside: showDetails,
}

/** A key of one of its scopes (ADR 0071, decision 1), `agents.<scope>.<id>`,
 * which keys.toml binds in that scope's table. */
const own =
  (scope: string, section: string, sheetOnly?: true) =>
  (id: string, title: string, key: Key) =>
    scoped(scope, {
      id: `agents.${scope}.${id}`,
      title,
      section,
      keys: [key],
      ...(sheetOnly && { sheetOnly }),
    })

/** The composer's keys: its element runs them (`Composer`); a key its
 * suggestions or its text take, as Enter in code, stays theirs. They act on
 * the message at the caret, so no word of the Banda menu's sends it. */
const composer = own(COMPOSER, "Composer", true)

/** A Thread's keys: its details card and its find are T3 Code's. */
const thread = own(THREAD, "Task")
/** What costs the Task something, so no word of the Banda menu's does it. */
const account = own(THREAD, "Task", true)

/** A sub-agent's Pane's key, and its screen's: Esc, one level up. */
const subagent = own(SUBAGENT, "Sub-agent")

/** The Crew Pane's key, and its screen's: Esc, back. */
const crew = own(CREW, "Crew")

export const agents = defineModule({
  id: "agents",
  engine: true,
  panes: [
    threadPane,
    subagentPane,
    sidePane,
    crewPane,
    ledPane,
    visualPane,
    imagePane,
    tablePane,
    diagramPane,
  ],
  watches: [threadsWatch],
  inbox: threadsInbox,
  actions: [
    newThread,
    newArc,
    makeArc,
    draftMessage,
    ...answering,
    carries,
    placesDraft,
    openBeside,
    openCrew,
    openLed,
    composer("send", "Send the message, as agents.toml says Enter does", {
      code: "Enter",
    }),
    composer("send-other", "Send it the other way: queued, or steering", {
      code: "Enter",
      primary: true,
    }),
    composer("newline", "A new line in the message", {
      code: "Enter",
      shift: true,
    }),
    composer("back", "The message sent before, from the first line", {
      code: "ArrowUp",
    }),
    composer("forward", "The message sent after, from the last line", {
      code: "ArrowDown",
    }),
    composer("plan", "Plan mode on or off", { code: "Tab", shift: true }),
    composer("stop", "Stop the turn that runs; what is written stays", {
      code: "Escape",
    }),
    // Its zoom sizes its words (ADR 0063, decision 5).
    ...zoomActions(THREAD, "agents.task", "the Task", "Task"),
    details,
    arrangeDetails,
    askInSide,
    thread("find", "Find in the Task", { code: "KeyF", primary: true }),
    thread("message-previous", "Go to your message before", {
      code: "ArrowUp",
      primary: true,
    }),
    thread("message-next", "Go to your next message, or to the Task's end", {
      code: "ArrowDown",
      primary: true,
    }),
    // T3 Code's keys for the provider, on Ctrl (⌘): Banda's Mod+Shift+↑/↓
    // move the Pane (ADR 0078, decision 11).
    account(
      "account-previous",
      "Move the Task to the previous account of its Agent",
      { code: "ArrowUp", primary: true, shift: true }
    ),
    account("account-next", "Move the Task to the next account of its Agent", {
      code: "ArrowDown",
      primary: true,
      shift: true,
    }),
    subagent(
      "up",
      "Go back up, to the sub-agent that started this one or to its Task",
      { code: "Escape" }
    ),
    crew(
      "back",
      "Close the agent's detail, or go back to the Task from its Crew",
      { code: "Escape" }
    ),
    ...zoomActions(VISUAL, "agents.visual", "the Visual", "Visual"),
    showImage,
    showTable,
    showVisual,
    showDiagram,
  ],
  scopes: [
    { id: COMPOSER, title: "Composer", field: true },
    { id: THREAD, title: "Task" },
    { id: SUBAGENT, title: "Sub-agent" },
    { id: CREW, title: "Crew" },
    { id: VISUAL, title: "Visual" },
  ],
  sources: [askSource],
  items: threadItems,
  top: [moveThread, leavingArc],
  settings: agentsSection,
  // A Project's Tasks go with it, as its removal says.
  goesWith: (engine, project) =>
    engine.call("agents.tasks", {}, { project }).then(
      ({ tasks }) => goingWith(tasks.map((task) => task.id)),
      () => "Tasks"
    ),
  slots: [threadHeader, waitingThreads, usageTask, inboundRows, startsWith],
  // A message that waited for its machine and did not go comes back here
  // (ADR 0105).
  start: hearBack,
})
