/**
 * What the Person does to a Thread as one of the Items Threads lists (ADR
 * 0087, decision 12): rename it, have its Harness's small model suggest a
 * title, give back the title it had before, mark it unread or read (ADR
 * 0077), go to where its unseen begins (ADR 0094), make a Project of the
 * No Project it is in (ADR 0046), put it off and wake it (ADR 0074), stop
 * it waiting (#3323), archive it as the sidebar list asks (ADR 0096),
 * delete it for good, move
 * it to another Project, stop it, fork it and copy it as Markdown (ADR
 * 0098, decision 14). The Window draws their rows in the Thread menu, the
 * card's menu, the Pane menu and the Banda menu, and runs them by id, as
 * any action; Threads does them, on the engine of the host that lists the
 * Thread (ADR 0081).
 */
import { type Engine, newId, type ProjectId } from "@banda/contract"
import type { ThreadId, ThreadView } from "@banda/contract/agents"
import { toast } from "@banda/ui/components/sonner"
import { copyText } from "@banda/ui/lib/clipboard"
import {
  asking,
  cleanTitle,
  namingNow,
  offer,
  startNaming,
  think,
  thinkingNow,
} from "@banda/ui/lib/naming"
import { problem } from "@banda/ui/lib/words"
import { clock } from "@banda/core/react"
import { actOnTile } from "@banda/ui/hooks/use-scope"
import { INTENTS } from "@banda/ui/intents"
import {
  type Action,
  type Args,
  type ItemAction,
  itemArgs,
  itemOf,
  takes,
  type WindowApi,
} from "@banda/ui/module"
import { type Listed, paneOf } from "@banda/ui/pane"
import { asleep, may, mayChange, noArcYet } from "@banda/ui/status"
import {
  AlarmClockIcon,
  CircleDotIcon,
  CircleIcon,
  FolderInputIcon,
  FolderPlusIcon,
  MessagesSquareIcon,
  PencilIcon,
  SparklesIcon,
  TimerOffIcon,
  Undo2Icon,
} from "lucide-react"
import { THREAD } from "../scopes"
import { draftIn } from "../thread/ask-about"
import { forkAt } from "../thread/entry-facts"
import { OPEN_SIDE, openSide } from "../thread/side"
import { sidePane } from "../thread/SidePane"
import { stopTurn } from "../thread/turns"
import { textOf } from "./answering"
import { markdownOf } from "./copy"
import { handWork, leaving, olderBanda, workNow } from "./leaving"
import { busy, MOVE } from "./moving"
import { SHOW } from "./rows"
import { actOf, mark, type PersonMark } from "./sent"

/** A Thread as an item action finds it: its Project, and how the lists
 * hold it. */
type At = { project: ProjectId; listed: Listed }

/** The Thread `args` name, else the one the Pane in focus shows; none
 * when it is not a Thread, as Threads acts only on its own Items. */
function threadAt(window: WindowApi, args?: Args): At | undefined {
  const at = itemOf(window, args)
  return at?.listed.pane.kind.startsWith("agents.") ? at : undefined
}

/** Whether the Pane in focus shows a Thread: F2 and Shift+F2 are not the
 * mod's (ADR 0077), and a Thread takes them only while one has the
 * focus, as a terminal's program has them else. */
const inSight = (window: WindowApi) => threadAt(window) !== undefined

/** The engine of the host that lists the Thread: this machine's, or
 * another host's (ADR 0081). One the Window does not reach now refuses
 * at once (`WindowApi.sessionOf`), and nothing is sent there. */
const engineOf = (window: WindowApi, { project, listed }: At) =>
  window.sessionOf(project, listed.pane)

/** `engineOf`, for an act named `what` that says itself what went
 * wrong: none when that host refuses, and a toast says why. */
function reached(window: WindowApi, at: At, what: string): Engine | undefined {
  try {
    return engineOf(window, at)
  } catch (error) {
    toast.error(problem(error, what))
    return undefined
  }
}

/** Names the Thread `title`; with none, gives back the title it had by
 * itself, as its first message's. */
async function renaming(window: WindowApi, at: At, title: string | null) {
  const thread = at.listed.id as ThreadId
  return engineOf(window, at).command(
    "agents.rename",
    title === null ? { thread } : { thread, title },
    at.project
  )
}

/** A title for the Thread, from what it says lately; renames nothing. */
async function suggesting(window: WindowApi, at: At): Promise<string> {
  return engineOf(window, at).command(
    "agents.suggest_title",
    { thread: at.listed.id as ThreadId },
    at.project
  )
}

/**
 * Names the Thread with `text`, as its field gives it; an empty one gives
 * back the title it had by itself, and the one it has already keeps it
 * from being named after its first turn. What the engine refuses, a toast
 * says, but of a title that stays as it is.
 */
function renamed(window: WindowApi, at: At, text: string) {
  const title = cleanTitle(text)
  renaming(window, at, title || null).catch((error: unknown) => {
    if (title !== at.listed.title) toast.error(problem(error, "Rename"))
  })
}

/**
 * Suggest a title, in one press (ADR 0077, decision 3): the model writes
 * one while the title shimmers, and the Thread is renamed with it. A toast
 * says so, with Undo, which gives back the title before. A suggestion the
 * title already says renames nothing.
 */
export async function suggestTitle(window: WindowApi, at: At): Promise<void> {
  const { project, listed } = at
  if (thinkingNow(project, listed.id)) return
  think(project, listed.id, true)
  try {
    const title = await suggesting(window, at)
    if (cleanTitle(title) === listed.title) {
      toast("The title already says it")
      return
    }
    await renaming(window, at, title)
    toast(`Renamed to ${title}`, {
      action: {
        label: "Undo",
        onClick: () =>
          void renaming(window, at, listed.title).catch((error: unknown) =>
            toast.error(problem(error, "Undo"))
          ),
      },
    })
  } catch (error) {
    toast.error(problem(error, "Suggest a title"))
  } finally {
    think(project, listed.id, false)
  }
}

/** Puts the model's title in the Thread's open field, selected, as its ✨
 * does; once at a time. */
async function suggestIntoField(window: WindowApi, at: At): Promise<void> {
  const { project, listed } = at
  if (namingNow(project, listed.id)?.asking !== false) return
  asking(project, listed.id, true)
  try {
    offer(project, listed.id, await suggesting(window, at))
  } catch (error) {
    toast.error(problem(error, "Suggest a title"))
  } finally {
    asking(project, listed.id, false)
  }
}

/** The Thread's own title, renamed: its field, or a title given. */
const rename: ItemAction = {
  id: "task.rename",
  section: "Tasks",
  title: "Rename the Task you look at",
  keys: [{ code: "F2" }],
  args: itemArgs({
    title: "its new title; an empty one gives back the title it had by itself",
    from: "where its field opens, without a title: head or row",
  }),
  group: "name",
  does: "rename",
  // A title given renames as the Person; an Agent of a Project they trust
  // calls `agents.rename` itself (ADR 0162, decision 6).
  runsAsPerson: ["title"],
  // Its field takes the focus.
  later: true,
  when: inSight,
  row: () => ({ title: "Rename…", icon: PencilIcon }),
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    if (typeof args?.title === "string") renamed(window, at, args.title)
    else if (mayChange(at.listed))
      startNaming(
        at.project,
        at.listed.id,
        args?.from === "row" ? "row" : "head"
      )
  },
}

/** A title from the Thread's Harness's small model: in its field while it
 * is open, else at once, with Undo. */
const suggest: ItemAction = {
  id: "task.suggest-title",
  section: "Tasks",
  title: "Suggest a title for the Task you look at, and rename it",
  keys: [{ code: "F2", shift: true }],
  args: itemArgs(),
  group: "name",
  does: "suggest",
  when: inSight,
  row: () => ({ title: "Suggest a title", icon: SparklesIcon }),
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    if (namingNow(at.project, at.listed.id)) void suggestIntoField(window, at)
    else void suggestTitle(window, at)
  },
}

/** The title the Thread had before its last rename. */
const previous: ItemAction = {
  id: "agents.previous-title",
  section: "Tasks",
  title: "Give the Task you look at the title it had before",
  unlisted: true,
  args: itemArgs(),
  group: "name",
  row: (item) =>
    item.was === undefined
      ? null
      : { title: "Previous title", icon: Undo2Icon },
  run: (window, args) => {
    const at = threadAt(window, args)
    if (at?.listed.was !== undefined) renamed(window, at, at.listed.was)
  },
}

/** Takes back the Person's "seen" of what the Thread last finished, which
 * then calls them again, or gives it (ADR 0077, decision 6); nothing for a
 * Thread with nothing finished to see. The Thread's host keeps the mark,
 * so it goes there (ADR 0096); a Pane that shows the Thread leaves it as
 * it is until the Person leaves the Thread and comes back. */
const unread: ItemAction = {
  id: "task.unread",
  section: "Tasks",
  title: "Mark the Task you look at as unread, or as read",
  keys: [{ code: "KeyU", mod: true, shift: true }],
  args: itemArgs(),
  group: "name",
  does: "unread",
  row: (item) =>
    item.seen === undefined
      ? null
      : item.seen
        ? { title: "Mark as unread", icon: CircleDotIcon }
        : { title: "Mark as read", icon: CircleIcon },
  run: (window, args) => {
    const at = threadAt(window, args)
    if (at?.listed.seen === undefined) return
    const thread = at.listed.id as ThreadId
    // Read: the latest turn that ended, as its host knows it.
    const seen = at.listed.seen ? null : "latest"
    const engine = reached(window, at, actOf({ seen }))
    if (engine) void mark(engine, at.project, thread, { seen })
  },
}

/** Takes the Person to where what they have not seen begins in the Thread
 * in focus (ADR 0094, rule 3), as the sidebar's Enter does on the card
 * already open: the Thread's Pane does it, by its scope. It has no row. */
const unseen: ItemAction = {
  id: "agents.task.unseen",
  section: "Tasks",
  title: "Go to where the unseen begins in the Task you look at",
  unlisted: true,
  args: itemArgs(),
  group: "other",
  does: "unseen",
  row: () => null,
  run: (_, args) => void actOnTile(THREAD, "agents.task.unseen", args),
}

/** "Make a Project from it…" for a Thread in No Project (ADR 0046): the
 * Window's dialog, which keeps the Thread and its history. */
const makeProject: ItemAction = {
  id: "agents.make-project",
  section: "Tasks",
  title: "Make a Project from the Task you look at, in No Project",
  unlisted: true,
  args: itemArgs(),
  group: "other",
  does: "make-project",
  // The dialog takes the focus.
  later: true,
  row: (_, at) =>
    at.project?.scratch
      ? { title: "Make a Project from it…", icon: FolderPlusIcon }
      : null,
  run: (window, args) => {
    const at = threadAt(window, args)
    if (at) window.run("project.make", { project: at.project })
  },
}

/**
 * Makes a Task an Arc, which hears the Project `hears` names or every
 * one, or turns an Arc back into a Task (#3842): the new window's Task
 * menu asks it by its verb, `make.arc@1`. Its engine says who may and
 * where; what it refuses, a toast says. It is told whether an Arc of the
 * Person's is listed already, as the window alone lists every one. It
 * goes `once`, as a move does. Only the Person runs it or binds a key to
 * it (ADR 0083, decision 3): an Arc is told of other Tasks.
 */
export const makeArc: Action = {
  id: "agents.arc.make",
  answers: "make.arc@1",
  args: INTENTS["make.arc@1"].args,
  runsAsPerson: true,
  title: "Make a Task an Arc, or turn one back into a Task",
  section: "Tasks",
  unlisted: true,
  run: (window, args) => {
    const at =
      typeof args?.task === "string" &&
      threadAt(window, { project: args.project, item: args.task })
    const arc = args?.arc
    if (!at || typeof arc !== "boolean") return
    const ask = {
      task: at.listed.id as ThreadId,
      arc,
      ...(typeof args?.hears === "string" && {
        hears: [args.hears as ProjectId],
      }),
      ...(arc && !noArcYet(window.items.get()) && { others: true }),
    }
    const what = arc ? "Make Arc" : "Turn back into a Task"
    const engine = reached(window, at, what)
    if (!engine) return
    const send = () =>
      engine
        .commandAt("agents.make_arc", ask, at.project, newId(), { once: true })
        .then(
          () => {
            if (arc) toast(`${at.listed.title} is an Arc now`)
            return true
          },
          (error: unknown) => {
            toast.error(problem(error, what))
            return false
          }
        )
    void (arc ? send() : leaving(window, at, "back", send))
  },
}

/** Wakes the Thread now; what the engine refuses, a toast says. */
function waking(window: WindowApi, at: At) {
  reached(window, at, "Wake now")
    ?.command("agents.wake", { thread: at.listed.id as ThreadId }, at.project)
    .catch((error: unknown) => toast.error(problem(error, "Wake now")))
}

/** Until when a Thread is put off: a time, its turn's end, or Someday,
 * with no time, till something wakes it (ADR 0098, decision 12). */
type Until = number | "done" | "someday"

/**
 * Puts the Thread off till `until` (ADR 0074). One that asks may be put
 * off too, by its Person: it waits with its question (ADR 0098, decision
 * 11). Put off, it is put away as an archived one is, its Panes closed; a
 * toast says till when, with Undo, which wakes it.
 */
function putOff(window: WindowApi, at: At, until: Until, args?: Args) {
  const thread = at.listed.id as ThreadId
  const asked =
    until === "done"
      ? { thread }
      : until === "someday"
        ? { thread, someday: true }
        : typeof args?.resumeTurn === "string"
          ? // An older host refuses this field (ADR 0183, decision 9).
            // Never retry whichever turn happened to fail last (#5101).
            { thread, until, resume_turn: args.resumeTurn }
          : { thread, until, resume: args?.resume === true }
  reached(window, at, "Later")
    ?.command("agents.later", asked, at.project)
    .then(
      () => {
        // Undo is bringing the card back. A late reply must not put
        // it away again or offer another Undo (#3425).
        if (args?.restore === true) return
        window.run("pane.put-away", { project: at.project, item: thread })
        toast(
          until === "done"
            ? "Later, until it's done"
            : until === "someday"
              ? "Later, someday"
              : `Later, until ${clock(until)}`,
          { action: { label: "Undo", onClick: () => waking(window, at) } }
        )
      },
      (error: unknown) => toast.error(problem(error, "Later"))
    )
}

/** Until when `args` put a Thread off; none when they say no time. */
function untilOf(args?: Args): Until | undefined {
  if (typeof args?.until === "number") return args.until
  if (args?.someday === true) return "someday"
  return args?.done === true ? "done" : undefined
}

/** Later…: till a time, till its turn ends, or Someday; asked for none,
 * the Window's picker asks when, and wakes one that sleeps. */
const later: ItemAction = {
  id: "task.later",
  section: "Tasks",
  title: "Move the Task you look at to Later, or wake it",
  keys: [{ code: "KeyZ", mod: true }],
  args: itemArgs({
    until: { number: "when it wakes, in milliseconds since 1970" },
    resume: { flag: "with until, its failed turn goes again then" },
    resumeTurn: "with until, try only this failed turn again",
    done: { flag: "it sleeps until its turn ends" },
    someday: { flag: "it sleeps with no time, until something wakes it" },
    restore: { flag: "on Undo, restore Later and keep the card open" },
  }),
  // Only a Person can ask a failed turn to go on by itself (ADR 0074).
  runsAsPerson: ["resume", "resumeTurn", "restore"],
  group: "other",
  does: "later",
  offered: ["pane", "menu"],
  // The picker takes the focus.
  later: true,
  row: (item, at) =>
    item.archived === "closed" || asleep(item, at.now)
      ? null
      : { title: "Later…", icon: AlarmClockIcon },
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    const until = untilOf(args)
    // Undo restores a Later after Reopen, while the row can still say Closed.
    if (until !== undefined) putOff(window, at, until, args)
    else if (at.listed.archived !== "closed")
      window.run("sidebar.later-picker", {
        project: at.project,
        item: at.listed.id,
      })
  },
}

/** Wake now, for a Thread that sleeps. */
const wake: ItemAction = {
  id: "task.wake",
  section: "Tasks",
  title: "Wake the Task you look at from Later",
  args: itemArgs(),
  group: "other",
  does: "wake",
  offered: ["pane", "menu"],
  row: (item, at) =>
    asleep(item, at.now) ? { title: "Wake now", icon: AlarmClockIcon } : null,
  run: (window, args) => {
    const at = threadAt(window, args)
    if (at) waking(window, at)
  },
}

/** Stop waiting (#3323): every wait of the Thread ends on its host, of
 * a fact and of a time, and its Agent reads so; the row is there only
 * while it waits on something. What the engine refuses, a toast says. */
const stopWaiting: ItemAction = {
  id: "agents.task.stop-waiting",
  section: "Tasks",
  title: "Stop the Task you look at waiting",
  args: itemArgs(),
  group: "other",
  does: "stop-waiting",
  offered: ["pane", "menu"],
  row: (item) =>
    item.waitsOn?.length ? { title: "Stop waiting", icon: TimerOffIcon } : null,
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    const thread = at.listed.id as ThreadId
    reached(window, at, "Stop waiting")
      ?.command("agents.stop_waiting", { thread }, at.project)
      .catch((error: unknown) => toast.error(problem(error, "Stop waiting")))
  },
}

/**
 * Archives the Thread, or brings it back, on its host, which keeps the
 * mark (ADR 0096): the sidebar list's Archive asks it so, with
 * `archived`, as only Threads knows the Thread's commands, and draws its
 * row. Archived, the Thread is put away at once, as its mark goes, and
 * nothing waits for the host's answer: an answer that came late would
 * close a Pane opened since, or one of a Thread brought back meanwhile
 * (Roma, 2026-11-09, #974). One the host refuses, as a Thread that began
 * a turn there, or whose host goes before it answers, comes back in the
 * list and a toast says why; its Panes stay closed. One whose host is
 * away is not sent, and keeps its Panes. Without `archived`, nothing.
 */
const archive: ItemAction = {
  id: "agents.archive-task",
  section: "Tasks",
  title: "Archive a Task on its host, or bring it back",
  unlisted: true,
  args: {
    ...itemArgs({
      archived: { flag: "true archives it, false brings it back" },
      scope:
        "mine for a personal archive, everyone for Close or Reopen, plain to undo an ordinary archive",
      closeId: "the command ID of this Close or the Close to undo",
    }),
    required: ["archived"],
  },
  // The Window sends a scope only for a Person's gesture (#3425).
  runsAsPerson: ["scope"],
  group: "other",
  does: "archive",
  row: () => null,
  run: (window, args, report) => {
    const at = threadAt(window, args)
    const archived = args?.archived
    if (!at || typeof archived !== "boolean") return
    const { listed } = at
    const scope = args?.scope
    const closeId = args?.closeId
    if (
      closeId !== undefined &&
      (scope !== "everyone" || typeof closeId !== "string")
    )
      return
    if (scope === "plain") {
      // A newer personal archive or Close is not what Undo meant.
      if (
        archived ||
        listed.archived === "mine" ||
        listed.archived === "closed"
      )
        return
    } else if (scope !== undefined && scope !== "mine" && scope !== "everyone")
      return
    if (
      scope === "everyone" &&
      archived &&
      (listed.archived || !may(listed, "close"))
    )
      return
    // A personal Undo may clear the reader's own mark even after
    // somebody else closed it. Only an explicit Reopen clears Close.
    if (listed.archived === "closed" && (archived || scope === undefined))
      return
    const mine = archived ? may(listed, "close") : listed.archived === "mine"
    // A host that offers Close says can.close, even when false. Its
    // ordinary Unarchive must still leave a later Close alone (#5081).
    const plain = !archived && listed.can?.close !== undefined
    const change: PersonMark = {
      archived,
      scope: scope ?? (mine ? "mine" : plain ? "plain" : undefined),
      ...(closeId !== undefined && { closeId }),
    }
    const thread = at.listed.id as ThreadId
    // A host away is sent no mark (decision 8): its Thread stays as it
    // was, Panes and all, and a toast says why.
    const engine = reached(window, at, actOf(change))
    if (!engine) return
    const send = () => {
      const goes = engine.status.state === "open"
      const sent = mark(engine, at.project, thread, change)
      // Its Group goes with it (#4249).
      if (archived && goes)
        window.run("pane.put-away", {
          project: at.project,
          item: thread,
          group: true,
        })
      return sent
    }
    // An Arc hidden for its reader alone goes on as it was, and loses
    // nothing (#5370).
    const how = change.scope === "everyone" ? "close" : "archive"
    const sent =
      archived && change.scope !== "mine"
        ? leaving(window, at, how, send)
        : send()
    report?.(sent)
  },
}

/**
 * Pins the Thread, or takes its pin off, on its host, which keeps it as
 * it keeps the other marks (#3205): the card menu asks it
 * so, with `pinned`, and draws Pinned from the list's `pinned`.
 * A host away is sent nothing, as for an archive, and a toast says why;
 * so does one the host refuses. Without `pinned`, nothing.
 */
const pin: ItemAction = {
  id: "agents.pin-task",
  section: "Tasks",
  title: "Pin a Task on its host, or take its pin off",
  unlisted: true,
  args: {
    ...itemArgs({
      pinned: { flag: "true pins it, false takes its pin off" },
    }),
    required: ["pinned"],
  },
  group: "other",
  does: "pin",
  row: () => null,
  run: (window, args) => {
    const at = threadAt(window, args)
    const pinned = args?.pinned
    if (!at || typeof pinned !== "boolean") return
    const engine = reached(window, at, actOf({ pinned }))
    if (engine)
      void mark(engine, at.project, at.listed.id as ThreadId, { pinned })
  },
}

/**
 * Puts an Arc at `place` among the Person's (ADR 0227, decision 6), on its
 * host, which keeps it as it keeps a pin: the sidebar asks it so as an
 * Arc's line is dropped, and works the place out, as the window alone
 * lists every machine's. A host away is sent nothing, nor is one of an
 * older Banda, whose Arcs say no place, and a toast says why; who asked
 * hears whether the host took it. Without `place`, or for what is no
 * Arc, nothing.
 */
const place: ItemAction = {
  id: "agents.place-arc",
  section: "Tasks",
  title: "Put an Arc at its place among the Arcs",
  unlisted: true,
  args: {
    ...itemArgs({ place: "its place, as text the Arcs stand in order by" }),
    required: ["place"],
  },
  group: "other",
  does: "place",
  row: () => null,
  run: (window, args, report) => {
    const at = threadAt(window, args)
    const place = args?.place
    if (!at?.listed.arc || typeof place !== "string") return
    const engine = reached(window, at, actOf({ place }))
    if (!engine) return
    if (at.listed.arc.place === undefined) {
      toast.error(olderBanda(window, at.listed, "put its Arcs in order"))
      return
    }
    const sent = mark(engine, at.project, at.listed.id as ThreadId, { place })
    report?.(sent)
  },
}

/**
 * Deletes the Thread for good, on its host (ADR 0098, decision 14): the
 * Window's Delete… in Archive asks it so once its Person confirmed, and
 * draws that row and that dialog, as only Threads knows the Thread's
 * commands. It names its Thread, never the one in focus, as a delete is
 * never a guess. It goes `once`, as a mark does: a host away is sent
 * nothing, and a delete whose host goes on its way is not sent again once
 * that host is back, so one said to have failed never lands later (ADR
 * 0096, decision 8). Once the host took it, every Pane that shows the
 * Thread closes, as nothing is left there to show; one the host refuses,
 * as a Thread at work, keeps its Panes, and a toast says why. Only the
 * Person runs it or binds a key to it (ADR 0083, decision 3): the engine
 * lets no Agent delete a Thread, and the window deletes as its Person. An
 * Arc's work goes `to` the Arc its Person picked first, and it stays where
 * any of it is refused (ADR 0227, decision 8).
 */
const remove: ItemAction = {
  id: "agents.delete-task",
  section: "Tasks",
  title: "Delete a Task on its host, for good",
  unlisted: true,
  args: takes(
    {
      project: "the Project of the Task it deletes",
      item: "the Task's id in its Project",
      lose: { flag: "true: its Copy goes with the work that is only there" },
      to: "of an Arc, the Arc its Tasks are handed on to first",
    },
    ["project", "item"]
  ),
  runsAsPerson: true,
  group: "other",
  does: "delete",
  row: () => null,
  run: async (window, args) => {
    const at = typeof args?.item === "string" && threadAt(window, args)
    if (!at) return
    const { project } = at
    const thread = at.listed.id as ThreadId
    // Its Copy with what is only there, as its Person said (ADR 0145).
    const ask = { thread, ...(args?.lose === true && { lose: true }) }
    const engine = reached(window, at, "Delete")
    if (!engine) return
    if (args?.to !== undefined) {
      const { leaves, others } = workNow(window, at)
      const to = others.find(({ listed }) => listed.id === args.to)
      // Never deleted with its work left behind unsaid.
      const refused = !may(at.listed, "delete")
        ? `“${at.listed.title}” is in use again: nothing was deleted.`
        : to
          ? await handWork(window, at, leaves, to)
          : "The Arc picked is gone: nothing was deleted."
      if (refused !== undefined) return void toast.error(refused)
    }
    engine
      .commandAt("agents.delete", ask, project, newId(), { once: true })
      .then(
        () =>
          window.run("pane.put-away", { project, item: thread, group: true }),
        (error: unknown) => toast.error(problem(error, "Delete"))
      )
  },
}

/** The machine a Project is on, as the Window lists them: its key in
 * `hosts.toml`, `undefined` for this machine; `null` when no machine the
 * Window reaches has it. */
function hostOf(window: WindowApi, project: string): string | undefined | null {
  const on = window
    .machines()
    .find((machine) => machine.projects.some((one) => one.id === project))
  return on ? on.host : null
}

/**
 * Moves the Thread to another Project, whole (ADR 0098, decision 14; ADR
 * 0116): "Move to Project…" in the Thread menu. With no `to` it opens
 * "Move Thread", which lists the Projects of every machine the Window
 * reaches and moves it to the one picked. With `to`, a Project of the
 * Thread's own machine, a Thread at rest moves at once: once that machine
 * moved it, its Panes here are put away, as they show a Thread this
 * Project no longer has; the other Project's list has it now. One the
 * machine refuses, as one whose sub-agent is at work, stays as it was,
 * Panes and all, and a toast says why. With `to` a Project on another
 * machine, or for a Thread at work, which moves when its turn ends (ADR
 * 0125), or for an Arc, the dialog opens with it picked, as it says first
 * what goes and what stays, and when. With its own Project, nothing. It
 * goes `once`, as a delete does, so a move said to have failed never lands
 * later (ADR 0096, decision 8). Only the Person binds a key to it (ADR
 * 0083, decision 3): it takes a Thread across the wall between Projects,
 * where the other Project's Agents read it.
 */
const move: ItemAction = {
  id: "agents.move-task",
  section: "Tasks",
  title: "Move a Task to another Project",
  unlisted: true,
  args: itemArgs({
    to: "the Project it moves to, on its machine or another; none asks",
  }),
  runsAsPerson: true,
  group: "other",
  does: "move",
  // It opens a dialog, which takes the focus once the menu closed.
  later: true,
  row: (item) =>
    item.archived ? null : { title: "Move to Project…", icon: FolderInputIcon },
  run: (window, args) => {
    const at = threadAt(window, args)
    const to = args?.to
    if (!at || to === at.project) return
    if (
      typeof to !== "string" ||
      hostOf(window, to) !== (at.listed.host ?? undefined) ||
      busy(at.listed.mark) ||
      at.listed.arc
    ) {
      window.top(MOVE, {
        project: at.project,
        item: at.listed.id,
        ...(typeof to === "string" && { to }),
      })
      return
    }
    const thread = at.listed.id as ThreadId
    const asked = { thread, project: to as ProjectId }
    reached(window, at, "Move to Project")
      ?.commandAt("agents.move_task", asked, at.project, newId(), {
        once: true,
      })
      .then(
        () =>
          window.run("pane.put-away", { project: at.project, item: thread }),
        (error: unknown) => toast.error(problem(error, "Move to Project"))
      )
  },
}

/** Reads the Thread whole on its host, for what is named `what` on its
 * turns or its items, and does `then` with it; what goes wrong, a toast
 * says. Read as part of an `act` it is asked once, so nothing acts later
 * by itself (ADR 0106, law 4). */
function withView(
  window: WindowApi,
  at: At,
  what: string,
  act: boolean,
  then: (engine: Engine, view: ThreadView) => unknown
) {
  const engine = reached(window, at, what)
  const thread = at.listed.id as ThreadId
  engine
    ?.call("agents.task", { thread }, { project: at.project, once: act })
    .then((view) => then(engine, view))
    .catch((error: unknown) => toast.error(problem(error, what)))
}

/** Stops the turn the Thread works on, as its Pane's Stop does: the
 * card's Stop (ADR 0098, decision 14), whose row the Window draws. One
 * that ended meanwhile has nothing to stop. */
const stop: ItemAction = {
  id: "agents.stop-task",
  section: "Tasks",
  title: "Stop the turn a Task works on",
  unlisted: true,
  args: itemArgs(),
  group: "other",
  does: "stop",
  row: () => null,
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    withView(window, at, "Stop", true, (engine, { turns }) => {
      const turn =
        turns.findLast((one) => one.can.stop && one.state === "running") ??
        turns.findLast((one) => one.can.stop)
      return turn && stopTurn(engine, turn.id, at.project)
    })
  },
}

/** Forks the Thread at its last reply that may be forked (ADR 0027), as the
 * Fork under that reply does, and opens the fork: the card's Fork (ADR 0098, decision 14), whose row
 * the Window draws. One with no such reply yet says so. */
const fork: ItemAction = {
  id: "agents.fork-task",
  section: "Tasks",
  title: "Fork a Task at its last reply, and open the fork",
  unlisted: true,
  args: itemArgs(),
  group: "other",
  does: "fork",
  row: () => null,
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    withView(window, at, "Fork", true, async (engine, view) => {
      const turns = new Map(view.turns.map((turn) => [turn.id, turn]))
      const turn = view.items
        .map((item) => forkAt(turns, item))
        .findLast((at) => at)
      if (!turn) {
        toast("Nothing to fork yet", {
          description: "A fork starts at a reply of its Agent.",
        })
        return
      }
      const forked = await engine.command(
        "agents.fork",
        { turn: turn.id },
        at.project
      )
      window.run(SHOW, {
        project: at.project,
        thread: forked.thread,
        harness: at.listed.harness ?? "",
      })
    })
  },
}

/**
 * Opens the Task's side chat beside it (ADR 0209), and asks it `ask`, if
 * given: its host makes one, or gives the one there while the Task went no
 * further. The Task comes into view first, so the side chat joins its
 * Group. What the host refuses, a toast says.
 */
const side: ItemAction = {
  id: OPEN_SIDE,
  section: "Tasks",
  title: "Open the side chat of the Task you look at",
  // The key sheet lists the Task's own gesture (`askInSide`).
  unlisted: true,
  args: itemArgs({
    ask: "what to ask there at once",
    question: "the Question whose answer to draft",
    quote: "words to quote in its draft without sending",
  }),
  // Only the Person sends words or puts them in their draft (ADR 0127).
  runsAsPerson: ["ask", "quote"],
  group: "other",
  does: "side",
  offered: ["pane", "menu", "beside"],
  row: (item) =>
    item.archived ? null : { title: "Side chat", icon: MessagesSquareIcon },
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    const { project, listed } = at
    if (listed.archived === "closed") return
    const engine = reached(window, at, "Side chat")
    if (!engine) return
    const quote = textOf(args, "quote")
    const opened = openSide(
      engine,
      project,
      listed.id,
      textOf(args, "question"),
      (thread) => {
        window.run("pane.pick", { project, pane: listed.pane })
        window.open(
          paneOf(sidePane, { thread, harness: listed.harness ?? "" }),
          project,
          { again: false, ...(listed.agent && { beside: listed.agent }) }
        )
      },
      { quote, present: () => !!threadAt(window, { project, item: listed.id }) }
    ).then((tab) => {
      if (quote !== undefined) return
      const text = textOf(args, "ask")
      if (!text) return
      if (!tab) {
        toast.error("The Task moved or closed. Your message wasn’t sent.")
        return
      }
      return tab.send(text).catch((error: unknown) => {
        draftIn(project, tab.thread, text)
        throw error
      })
    })
    opened.catch((error: unknown) => toast.error(problem(error, "Side chat")))
  },
}

/** Copies the Thread as Markdown, what was said in it (`markdownOf`): the
 * card's Copy as Markdown (ADR 0098, decision 14), whose row the Window
 * draws. */
const copy: ItemAction = {
  id: "agents.copy-task",
  section: "Tasks",
  title: "Copy a Task as Markdown",
  unlisted: true,
  args: itemArgs(),
  group: "other",
  does: "copy",
  row: () => null,
  run: (window, args) => {
    const at = threadAt(window, args)
    if (!at) return
    const { listed } = at
    withView(window, at, "Copy as Markdown", false, (_, view) =>
      copyText(markdownOf(view, listed.title, listed))
    )
  },
}

/** Threads' item actions, in the order the Thread menu lists their rows. */
export const threadItems: readonly ItemAction[] = [
  rename,
  suggest,
  previous,
  unread,
  unseen,
  makeProject,
  later,
  wake,
  stopWaiting,
  archive,
  pin,
  place,
  remove,
  move,
  stop,
  fork,
  side,
  copy,
]
