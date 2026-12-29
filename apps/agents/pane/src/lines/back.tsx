import { Quiet } from "./quiet"
import type { LineProps } from "./types"

/**
 * A Crew or a sub-agent that ended after its turn had (ADR 0103, decision
 * 19): "↩ Crew audit-routes finished · 14m", then, muted, "Claude went on
 * by itself", before what Claude then wrote; or "↩ Reviewer finished".
 */
export function BackLine({ line }: LineProps<"back">) {
  return <Quiet parts={[line.words, line.then]} />
}
