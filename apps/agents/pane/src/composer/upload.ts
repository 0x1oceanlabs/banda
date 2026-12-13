/**
 * A picture or a file sent up beside the API (P4-2, #3135): the engine
 * gives a token for at most what the taking command allows
 * (`agents.upload`), this device sends the bytes to its URL for it, and
 * `agents.attach` or `agents.keep` takes them by the token. Where the
 * engine or this device takes none, the bytes go in base64 as before.
 */
import { Refused } from "@banda/contract"
import type { Engine, Params, ProjectId } from "@banda/contract"
import { readsTokensOf, tokenUrl } from "@banda/ui/hooks/use-file-url"
import { base64Of, dataUrl } from "./images"

/** How a command takes its bytes: by the token they went up by, or in
 * base64. */
export type Bytes = { bytes: string } | { data: string }

/**
 * `file`'s bytes as `used` takes them in Project `project` of `engine`,
 * a Pane's session: sent up, by their token, where this device sends to
 * that engine and it gives one; in base64 where it does not, as an engine
 * before `agents.upload` (#3213) or a session this device does not read.
 * Fails where the engine refuses them, as too large, or the sending
 * breaks.
 */
export async function bytesOf(
  engine: Engine,
  project: ProjectId,
  used: Params<"agents.upload">["use"],
  file: Blob
): Promise<Bytes> {
  const base64 = async () => ({ data: base64Of(await dataUrl(file)) })
  if (!readsTokensOf(engine)) return base64()
  const asked = { use: used, size: file.size }
  const given = await engine
    .call("agents.upload", asked, { project })
    .catch((error: unknown) => {
      if (older(error)) return null
      throw error
    })
  const at = given && tokenUrl(engine, given.token, "upload")
  if (!given || !at) return base64()
  const sent = await fetch(at, { method: "PUT", body: file })
  if (!sent.ok) throw new Error(`The bytes did not go up: ${sent.status}`)
  return { bytes: given.token }
}

/** Whether `error` says the engine has no such method: one before
 * `agents.upload`. */
const older = (error: unknown) =>
  error instanceof Refused && error.refusal.code === "not_found"
