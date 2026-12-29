/**
 * A new Arc's draft (#3842; #2742, row 73): what its first message asks
 * of the engine besides. The page gives it its name and shows it before
 * it goes; the engine owns the rest: who may start one, where, and what
 * it is told of from its start (ADR 0227, decision 4). And the folder of
 * any draft in No Project (`draftsFolder`, #3497), which the first Arc's
 * is one of.
 */
import { type RefObject, useEffect, useRef } from "react"
import {
  type Engine,
  newId,
  type Params,
  type ProjectId,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import { useNoArcYet } from "@banda/ui/hooks/use-item"
import { useProjects } from "@banda/ui/hooks/use-projects"
import type { PaneProps } from "@banda/ui/pane"
import type { ThreadArgs } from "./session"

/** What `agents.send` is asked of a Task that is an Arc from its first
 * message. */
export type NewArc = NonNullable<Params<"agents.send">["arc"]>

/** What a new Arc's Pane is called till it is made. */
export const NEW_ARC = "New Arc"

/** The first Arc's name, and its Project's (ADR 0185, decision 3; #3892). */
export const FIRST_ARC = "Arc"

/** The one command that Project is made by, for every first draft: one
 * closed with nothing sent, after a Pane beside it made the Project, leaves
 * it to the next one, from any device (#5495). It is the Person's own ID on
 * the machine, so never another member's, whose "Arc" is their own; the
 * `draft`'s own command where an older engine does not say who asks. */
async function makesArc(engine: Engine, draft: string): Promise<string> {
  const members = await engine.call("members.list", {}, { once: true })
  return members.find(({ you }) => you)?.person ?? draft
}

/** What its empty composer asks for. */
export const ARC_ASKS = "What should it watch and lead?"

/** Why Send waits while no Project is chosen. */
export const ARC_HELD = "Choose the Project it hears first"

/** The same, to a file or an image attached meanwhile. */
const noProjectYet = () =>
  new Refused({ code: "conflict", message: `${ARC_HELD}.` })

/** The longest title an engine takes. */
const LONGEST = 120

/** An Arc's name by the Project it hears, "banda arc"; a long Project's
 * is cut, so the engine takes it. */
export const arcNamed = ({ name }: Pick<ProjectSummary, "name">) =>
  `${[...name]
    .slice(0, LONGEST - 4)
    .join("")
    .trim()} arc`

/** What the draft of `args` in `project` asks for: an Arc that hears that
 * Project, by its name once its machine said it. Nothing to hear while it
 * is in none (`unplaced`), so it does not go; none where the draft is a
 * Task's, or it was sent. The `first` Arc names none, so it hears every
 * Project. An Arc of the Person's listed already is said (`others`), as
 * the window alone lists every one. */
export function useNewArc(
  engine: Engine,
  project: ProjectId,
  { arc, first, thread }: ThreadArgs,
  unplaced: boolean
): NewArc | undefined {
  const { listed } = useProjects(engine)
  const drafts = arc === true && thread === null
  const others = useNoArcYet(drafts) === false ? { others: true } : {}
  if (!drafts) return undefined
  if (first) return { title: FIRST_ARC, ...others }
  if (unplaced) return {}
  const heard =
    listed.state === "ready"
      ? listed.value.find((one) => one.id === project)
      : undefined
  return {
    hears: [project],
    ...(heard && { title: arcNamed(heard) }),
    ...others,
  }
}

/** The Project a No Project draft makes (`draftsFolder`): the first Arc's
 * "Arc" (#3892), else a scratch one (ADR 0046) by its one `command`, so
 * the same draft sent again makes none again. The first Arc takes no
 * Project by its name: one of the Person's own may be called so. Where a
 * folder "Arc" is there already, or its Person has since renamed or
 * archived the one made for it, or trusts it no more, it starts in No
 * Project. */
async function draftsProject(
  engine: Engine,
  command: string,
  first?: boolean
): Promise<ProjectId> {
  if (first) {
    const makes = await makesArc(engine, command)
    const made = await engine
      .command(
        "projects.create",
        { name: FIRST_ARC, trusted: true },
        undefined,
        makes
      )
      .catch((error: unknown) => {
        if (error instanceof Refused && error.refusal.code === "conflict")
          return null
        throw error
      })
    if (made?.name === FIRST_ARC && made.trusted && !made.archived)
      return made.id
  }
  const made = await engine.command(
    "projects.create",
    { scratch: true },
    undefined,
    command
  )
  return made.id
}

/** The folder of the draft of `args` in No Project: the Project its first
 * message, an attachment or a Pane beside it makes, whichever comes
 * first, and what its args are to keep of it, if they do not yet. One
 * they keep stays the draft's, whatever its Person calls it, as its Panes
 * and files are there; another is made for one removed since, and for the
 * first Arc's archived or not trusted any more, as no Arc starts there.
 * No Project is made for an Arc: its Person says which it hears. The
 * first one's is "Arc" (#3892). */
export async function draftsFolder(
  engine: Engine,
  { scratch, scratchCommand = newId(), arc, first }: ThreadArgs
): Promise<{ project: ProjectId; keeps?: Partial<ThreadArgs> }> {
  if (arc && !first) throw noProjectYet()
  if (scratch) {
    // Part of the act: refused at once while its machine is away, never
    // sent by itself once it is back (ADR 0082, decision 16).
    const projects = await engine.call("projects.list", {}, { once: true })
    const own = projects.find(({ id }) => id === scratch)
    if (own && !own.missing && (!first || (own.trusted && !own.archived)))
      return { project: scratch }
    // One listed still keeps its place: the next is by a command of its
    // own, the same for all who ask meanwhile.
    if (own) scratchCommand = scratch
  }
  const project = await draftsProject(engine, scratchCommand, first)
  return { project, keeps: { scratchCommand, scratch: project } }
}

/** How the draft a Pane shows gets the Project its first message, image
 * or file goes to: the Pane's own; for one in none yet (`unplaced`), or
 * whose own may be removed since, the one it makes once (`draftsFolder`),
 * which its args keep. They keep its command from the start, so a reload
 * makes none again. */
export function useDraftsProject(
  pane: Pick<PaneProps<ThreadArgs>, "engine" | "project" | "args" | "update">,
  unplaced: boolean,
  /** The Pane's args as they are once it is made. */
  now: RefObject<ThreadArgs>
): () => Promise<ProjectId> {
  const { engine, project, args, update } = pane
  const command = useRef(args.scratchCommand ?? newId())
  const pending = useRef<Promise<ProjectId>>(undefined)
  useEffect(() => {
    if (unplaced && !args.scratchCommand)
      update({ ...args, scratchCommand: command.current })
  }, [unplaced, args, update])
  return () => {
    // Asked again though it keeps one: that one may be removed since.
    if (!unplaced && (args.thread !== null || !args.scratch))
      return Promise.resolve(project)
    const { scratchCommand = command.current } = now.current
    pending.current ??= draftsFolder(engine, { ...now.current, scratchCommand })
      .then(({ project, keeps }) => {
        if (keeps) update({ ...now.current, ...keeps })
        return project
      })
      .finally(() => {
        pending.current = undefined
      })
    return pending.current
  }
}
