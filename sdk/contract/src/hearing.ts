/** A stream as the client keeps it while it is heard (`Engine.stream`), and
 * how the engine is asked for it. */
import type { ClientFrame } from "./generated/ClientFrame"
import type { JsonValue } from "./generated/serde_json/JsonValue"
import type { ProjectId } from "./generated/ProjectId"
import type { Refusal } from "./generated/Refusal"

export type Hearing = {
  project: ProjectId | undefined
  /** A Copy of that Project it is heard in, by its name. */
  copy?: string
  method: string
  /** What it is asked with: as given, or as its caller says each time it
   * is asked, so one heard again goes on from what it heard. */
  params: JsonValue | (() => JsonValue)
  onPiece: (piece: unknown) => void
  onEnd: (refusal?: Refusal, error?: Error) => void
  /** Never said again after a reconnect: a stream that acts, or one heard
   * `once`. */
  once: boolean
  /** The engine was asked for it on this connection. */
  sent: boolean
  /** The engine opened it, as it was asked last. */
  opened: boolean
  /** The engine refused it as one its caller may not hear, and `onEnd`
   * heard why: it is heard again once they may. */
  refused: boolean
}

/**
 * Asks the engine for `hearing` as stream `id`, anew. One that only
 * watches is asked `again`: refused as its caller may not hear it, the
 * engine keeps it, and opens it once they may. One heard `once` is not, as
 * it would act late.
 */
export function asked(id: number, hearing: Hearing): ClientFrame {
  hearing.sent = true
  hearing.opened = false
  const { project, copy, method, params, once } = hearing
  return {
    type: "stream",
    id,
    project,
    ...(copy !== undefined && { copy }),
    method,
    params: typeof params === "function" ? params() : params,
    ...(!once && { again: true }),
  }
}
