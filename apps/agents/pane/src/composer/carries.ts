/**
 * What a new Task's draft has of its Project goes along to another, by an
 * action of the App's, as each Project's engine is the one the Window's
 * directory gives (`WindowApi.sessionOf`, ADR 0106, decision 1). Its Pane
 * asks for it, hears how it went ({@link answers}), and opens there once
 * all is kept; until then the draft is where it was, whole (`useGoing` of
 * `drafts.ts`). A Pane in a window of its own asks the Window too, which
 * is another page: so the ask says all the draft has, and the answer goes
 * to every page.
 */
import type { ProjectId } from "@banda/contract"
import { problem as wordsOf } from "@banda/ui/lib/words"
import { INTENTS } from "@banda/ui/intents"
import type { Action, WindowApi } from "@banda/ui/module"
import { draftsFolder } from "../thread/new-arc"
import type { ThreadArgs } from "../thread/session"
import { answers, carriedBy } from "./drafts"
import { type Brought, carry, type Carried, keptIn, NotCarried } from "./carry"
import type { MovesTo } from "./NewThread"

export const CARRY = "agents.draft.carry"

/** Whether the draft under `key`, in `project`, has anything of that
 * Project's own. */
export const hasOwn = (key: string, project: ProjectId): boolean => {
  const { text, images } = carriedBy(key)
  return images.length > 0 || keptIn(text, project).length > 0
}

/** What its Pane asks: the draft's `key` and what it has, the Project that
 * keeps it, where it goes and the args it has there. */
export type Asked = {
  key: string
  has: Carried
  project: ProjectId
  to: MovesTo
  args: ThreadArgs
  /** What of it went before. */
  brought?: Brought
}

async function take(
  window: WindowApi,
  { key, has, project, to, args, brought: before }: Asked
) {
  try {
    const engine = window.sessionOf(to.project)
    const from = { engine: window.sessionOf(project), project }
    const folder = to.none
      ? await draftsFolder(engine, args)
      : { project: to.project }
    const there = { engine, project: folder.project }
    const brought = await carry(has, from, there, before)
    // The folder made for it, where its args name it already too.
    const { scratch, scratchCommand } = {
      ...args,
      ...("keeps" in folder && folder.keeps),
    }
    const keeps = { scratch, scratchCommand }
    answers(key, { is: "there", to, brought, ...(to.none && { keeps }) })
  } catch (error) {
    const why =
      error instanceof NotCarried
        ? `${error.named} cannot go to ${to.on}. Take it out of the message to start there.`
        : wordsOf(error, "the move")
    answers(key, { is: "stayed", why })
  }
}

/** The Project added for a draft, from its own message box, goes to its
 * Pane, which moves there as by a pick (`useStarting`). */
export const placesDraft: Action = {
  id: "agents.draft.place",
  answers: "place.draft@1",
  args: INTENTS["place.draft@1"].args,
  title: "Start a new Task in the Project just added for it",
  section: "Tasks",
  unlisted: true,
  // It moves the Person's own unsent words and files.
  runsAsPerson: true,
  run: (_, args) => {
    const { draft, project, host } = args ?? {}
    if (typeof draft !== "string" || typeof project !== "string") return
    answers(draft, {
      is: "added",
      project: project as ProjectId,
      ...(typeof host === "string" && { host }),
    })
  },
}

export const carries: Action = {
  id: CARRY,
  title: "Take a new Task's files to another Project",
  section: "Tasks",
  unlisted: true,
  // The Person's own unsent words and files.
  runsAsPerson: true,
  run: (window, args) => {
    const asked = args as Asked | undefined
    // Its Pane alone asks, with all of it.
    if (asked?.key && asked.has && asked.to) void take(window, asked)
  },
}
