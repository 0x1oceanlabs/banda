/**
 * A Thread's move to another Project, as the Window asks for it (ADR
 * 0125): the Thread's engine carries it, with every window closed, so the
 * Window only looks and asks.
 *
 * - It looks at both folders ({@link look}), to say in the dialog what a
 *   move to another machine does with the folder's work. The engine looks
 *   again as it carries.
 * - It asks ({@link ask}). For another machine it first has that machine
 *   expect the Thread's, by its host key, for this one Project
 *   (`devices.expect`), and hands what that answers to the Thread's
 *   engine, which comes there as a guest (`agents.move_to`).
 *
 * Each call goes `once`: an ask said to have failed never lands later.
 */
import {
  type Answer,
  type Engine,
  newId,
  type ProjectId,
  Refused,
} from "@banda/contract"
import type { There, ThreadId } from "@banda/contract/agents"

/** One end of a move: its machine's engine and name, and the Project. */
export type End = {
  engine: Engine
  project: ProjectId
  /** The machine's name, as the Window shows it. */
  machine: string
  /** The Project's name. */
  name: string
  /** The Copy of the Project's folder the Thread works in, on the end
   * it leaves (ADR 0145). */
  copy?: string
  /** The machine's key, as the Window lists it, its name in this
   * machine's `hosts.toml`; none for this machine. */
  host?: string
}

/** A Thread's move from one machine to another. */
export type Way = { thread: ThreadId; from: End; to: End }

/**
 * What a move does with the folder's work, as both folders say before
 * anything is carried (ADR 0116, decision 8).
 */
export type Looked =
  /** It goes: the branch, how many files are changed and not committed,
   * how many commits its upstream lacks, and the commits the other folder
   * has already. With `copy`, it goes into a Copy there, and that says
   * why (ADR 0150, decisions 1 and 2): the Thread works in a Copy here,
   * the folder there has changes of its own, or its Project starts its
   * Tasks in Copies. */
  | {
      kind: "goes"
      branch?: string
      changed: number
      ahead: number
      have: readonly string[]
      copy?: Answer<"git.folder_for">["into_copy"]
    }
  /** The Thread moves alone, and `why` says so. */
  | { kind: "stays"; why: string }

/** A read of an engine that fails at once while its machine is away. */
const read = <M extends "git.folder_for" | "git.status">(
  { engine, project, copy }: End,
  method: M,
  params: Parameters<Engine["call"]>[1]
): Promise<Answer<M>> =>
  engine.call(method, params as never, {
    project,
    once: true,
    // Where the Thread works: its Copy's folder is what goes.
    ...(copy !== undefined && { copy }),
  }) as Promise<Answer<M>>

/** Whether `error` says a machine's engine has no such method, as one
 * whose Git App is off. */
const lacks = (error: unknown) =>
  error instanceof Refused &&
  (error.refusal.code === "not_found" || error.refusal.code === "invalid")

/**
 * What the move does with the folder's work: it goes when both folders
 * are the same repository, into the other folder when that is free, and
 * else into a Copy of it; where they are not, the Thread moves alone.
 */
export async function look({ from, to }: Omit<Way, "thread">): Promise<Looked> {
  const stays = (why: string): Looked => ({
    kind: "stays",
    why: `${why}, so the code stays on ${from.machine}.`,
  })
  let ours: Answer<"git.folder_for">
  try {
    ours = await read(from, "git.folder_for", { commits: [] })
  } catch (error) {
    if (lacks(error)) return stays("Git is off for this Project")
    throw error
  }
  if (!ours.git) return stays("This folder is not a git repository")
  let theirs: Answer<"git.folder_for">
  try {
    theirs = await read(to, "git.folder_for", {
      commits: ours.tips,
      copied: from.copy !== undefined,
    })
  } catch (error) {
    if (lacks(error)) return stays(`Git is off for ${to.name} on ${to.machine}`)
    throw error
  }
  const there = `${to.name} on ${to.machine}`
  if (!theirs.git) return stays(`${there} is not a git repository`)
  if (theirs.has.length === 0)
    return stays(`${there} has none of this branch's commits`)
  // Into a Copy there, and why, as that folder's git says. An engine
  // before it said so is read by the rule it kept (grace, #2453: drop
  // once every machine runs a Stable that says it).
  const copy =
    theirs.into_copy ??
    (from.copy !== undefined
      ? "had"
      : !theirs.free
        ? "busy"
        : theirs.in_copy
          ? "starts"
          : undefined)
  const status = await read(from, "git.status", {})
  return {
    kind: "goes",
    ...(status.branch && { branch: status.branch }),
    changed: status.files.length,
    ahead: status.ahead ?? 0,
    have: theirs.has,
    ...(copy && { copy }),
  }
}

/** How a Thread moves: what the Person wrote to its Agent there, and
 * whether the turn that runs is stopped, as Stop does, so it moves now. */
export type How = { message?: string; stop?: boolean }

/**
 * Asks the Thread's engine to move it: `from.engine` waits for its rest
 * and carries it, and this device has no more to do. To another machine,
 * that machine first expects the Thread's, for a day at most.
 */
export async function ask(
  { thread, from, to }: Way,
  { message, stop }: How = {}
): Promise<void> {
  const words = message?.trim()
  await from.engine.commandAt(
    "agents.move_to",
    {
      thread,
      project: to.project,
      name: to.name,
      ...(to.host !== from.host && { there: await expected(from, to) }),
      ...(words && { message: words }),
      ...(stop && { stop: true }),
    },
    from.project,
    newId(),
    { once: true }
  )
}

/** Has the machine of `to` expect that of `from` in the Project, and says
 * how the Thread's engine comes there. */
async function expected(from: End, to: End): Promise<There> {
  const { host_key: key } = await from.engine.call(
    "devices.list",
    {},
    { once: true }
  )
  const { answer } = await to.engine.commandAt(
    "devices.expect",
    { key, name: from.machine, project: to.project },
    undefined,
    newId(),
    { once: true }
  )
  return {
    machine: to.machine,
    // The Thread's engine finds its ssh there by this machine's own
    // `hosts.toml` alone.
    ...(from.host === undefined && to.host !== undefined && { host: to.host }),
    host_key: answer.host_key,
    device: answer.guest.id,
    project: to.project,
    doors: answer.doors,
    ...(answer.port !== undefined && { port: answer.port }),
  }
}
