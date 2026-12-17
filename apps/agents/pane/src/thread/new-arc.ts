/**
 * A new Arc's draft (#3842; #2742, row 73): what its first message asks
 * of the engine besides. The page gives it its name and shows it before
 * it goes; the engine owns the rest: who may start one, where, and which
 * is the main Arc (ADR 0187).
 */
import {
  type Engine,
  type Params,
  type ProjectId,
  type ProjectSummary,
  Refused,
} from "@banda/contract"
import { useProjects } from "@banda/ui/hooks/use-projects"
import type { ThreadArgs } from "./session"

/** What `agents.send` is asked of a Task that is an Arc from its first
 * message. */
export type NewArc = NonNullable<Params<"agents.send">["arc"]>

/** What a new Arc's Pane is called till it is made. */
export const NEW_ARC = "New Arc"

/** What its empty composer asks for. */
export const ARC_ASKS = "What should it watch and lead?"

/** Why Send waits while no Project is chosen. */
export const ARC_HELD = "Choose the Project it hears first"

/** The same, to a file or an image attached meanwhile. */
export const noProjectYet = () =>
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
 * Task's, or it was sent. */
export function useNewArc(
  engine: Engine,
  project: ProjectId,
  { arc, thread }: ThreadArgs,
  unplaced: boolean
): NewArc | undefined {
  const { listed } = useProjects(engine)
  if (!arc || thread !== null) return undefined
  if (unplaced) return {}
  const heard =
    listed.state === "ready"
      ? listed.value.find((one) => one.id === project)
      : undefined
  return { hears: [project], ...(heard && { title: arcNamed(heard) }) }
}
