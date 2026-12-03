/**
 * The agents module's part in the window's main process (ADR 0028): it
 * serves the Visuals Agents show in their Threads at `app://visuals`
 * (ADR 0037). The check before one shows is the machine's browser's (ADR
 * 0132, decision 7). It has no channel of the bridge: a reply's paths and media go through the Pane's
 * session, as any file's (ADR 0106, steps 3c and 4c).
 */
import { Engine } from "@banda/desktop-kit"
import { VISUALS } from "@banda/agents-pane/visual"
import type { DesktopModule } from "@banda/desktop-kit"
import { Effect, Layer } from "effect"
import { served } from "./visuals"

export const agentsDesktop: DesktopModule<
  Record<never, never>,
  never,
  Engine
> = {
  layer: Layer.empty,
  answers: {},
  asked: {},
  served: { [VISUALS]: served },
  opened: () => Effect.void,
}
