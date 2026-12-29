/**
 * A picture or a file sent up beside the API (P4-2, #3135): the engine
 * gives a token for at most what the taking command allows (a module's
 * `upload`), this device sends the bytes to its URL for it, and the
 * command takes them by the token. Where the engine or this device takes
 * none, the bytes go in base64 as before.
 */
import { Refused, lacks } from "@banda/contract"
import type { Engine, Params, ProjectId } from "@banda/contract"
import { readsTokensOf, tokenUrl } from "../hooks/use-file-url"
import { base64Of, dataUrl } from "./files"
import { within } from "./within"

/** How a command takes its bytes: by the token they went up by, or in
 * base64. */
export type Bytes = { bytes: string } | { data: string }

/** Who gives the token, and for what: agents' `attach` or `keep`, or
 * `bytes.keep`, where every dropped file is kept (#4600). */
export type Ticket =
  | { method: "agents.upload"; use: Params<"agents.upload">["use"] }
  | { method: "bytes.upload" }

/**
 * `file`'s bytes as the command `ticket` names takes them in Project
 * `project` of `engine`, a Pane's session: sent up, by their token, where
 * this device sends to that engine and it gives one; in base64 where it
 * does not, as an engine before the ticket's method or a session this
 * device does not read. Fails where the engine refuses them, its machine
 * is away, or the sending breaks or stalls.
 */
export async function bytesOf(
  engine: Engine,
  project: ProjectId,
  ticket: Ticket,
  file: Blob
): Promise<Bytes> {
  const token = await sentUp(engine, project, ticket, file)
  return token === null ? base64(file) : { bytes: token }
}

/**
 * Keeps `file`, dropped on a Pane of Project `project`, in that Project's
 * data on `engine`'s machine, where every dropped file is kept, and
 * answers its path there (`bytes.keep`, or `agents.keep` of an engine
 * from before it).
 */
export async function keepFile(
  engine: Engine,
  project: ProjectId,
  file: File
): Promise<string> {
  const older = olderOf(engine)
  if (!older.has("bytes.keep")) {
    const token = await sentUp(
      engine,
      project,
      { method: "bytes.upload" },
      file
    )
    if (token !== null || !older.has("bytes.upload")) {
      const bytes = token === null ? await base64(file) : { bytes: token }
      const asked = { name: file.name, ...bytes }
      const kept = await engine
        .command("bytes.keep", asked, project)
        .catch((error: unknown) => {
          if (
            !(error instanceof Refused) ||
            !lacks(error.refusal, "bytes.keep")
          )
            throw error
          return null
        })
      if (kept) return kept.path
    }
    older.add("bytes.keep")
  }
  // An engine before `bytes.keep` keeps a file by its old name.
  const old = { method: "agents.upload", use: "keep" } as const
  const bytes = await bytesOf(engine, project, old, file)
  const asked = { name: file.name, ...bytes }
  return (await engine.command("agents.keep", asked, project)).path
}

const base64 = async (file: Blob) => ({ data: base64Of(await dataUrl(file)) })

/** The token `file` went up by, by the ticket `ticket` names; null where
 * this device sends none to `engine` or the engine lacks the method. */
async function sentUp(
  engine: Engine,
  project: ProjectId,
  ticket: Ticket,
  file: Blob
): Promise<string | null> {
  const { method } = ticket
  const older = olderOf(engine)
  if (!readsTokensOf(engine) || older.has(method)) return null
  // A read before an act, so it fails at once while the machine is
  // away, as the act does (ADR 0106, law 4).
  const once = { project, once: true }
  const size = file.size
  const asking =
    ticket.method === "agents.upload"
      ? engine.call(ticket.method, { use: ticket.use, size }, once)
      : engine.call(ticket.method, { size }, once)
  const given = await asking.catch((error: unknown) => {
    if (!(error instanceof Refused) || !lacks(error.refusal, method))
      throw error
    older.add(method)
    return null
  })
  const at = given && tokenUrl(engine, given.token, "upload")
  if (!given || !at) return null
  const sent = await fetch(at, {
    method: "PUT",
    body: file,
    signal: within(STALLED),
  })
  if (sent.status === 507)
    throw new Error("There is not enough space on the receiving machine.")
  if (!sent.ok) throw new Error(`The bytes did not go up: ${sent.status}`)
  return given.token
}

/** The tickets' methods each session's engine lacks, asked no more. */
const lacking = new WeakMap<Engine, Set<string>>()

function olderOf(engine: Engine): Set<string> {
  let older = lacking.get(engine)
  if (!older) lacking.set(engine, (older = new Set()))
  return older
}

/** How long the bytes may take to go up: a machine gone away on the way
 * leaves the request without an end. */
const STALLED = 10 * 60_000
