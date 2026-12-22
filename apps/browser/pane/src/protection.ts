/**
 * What the browser says where this window's pages run without Chromium's
 * sandbox: the Pane's line and Settings' row, by the step that brings it
 * back. Pure, so plain tests cover it; `ProtectionLine.tsx` only draws it.
 */
import type { WindowStep } from "@banda/contract/browser"

/** The row's key in Settings → Browser, where the line leads. */
export const PROTECTION_KEY = "protection"
export const PROTECTION_LINK = `browser/${PROTECTION_KEY}`

export const PROTECTION_TITLE = "This browser is missing a protection."

export type ProtectionWords = {
  /** What it means, or what is left. */
  says: string
  /** What the row adds: how the step is taken, or that there is none. */
  how?: string
}

/** Who takes the step: the row runs it; the Person does, in Banda, whose
 * terminals have the engine's own `banda`; or none yet, while an engine
 * older than this window runs, whose `banda` may not know the step. Banda
 * quit and opened again runs this window's. */
export type By = "row" | "person" | "older"

export function protectionWords(
  step: WindowStep,
  by: By = "row"
): ProtectionWords {
  const says = "A web page that attacks it could reach your files."
  switch (step.state) {
    case "needed":
      if (by === "older") return { says, how: "Quit Banda and open it again." }
      return {
        says,
        how: `${
          by === "row"
            ? "Run this once. It asks for your password in a terminal."
            : "Run this once in a terminal in Banda. It asks for your password."
        } Then quit Banda and open it again.`,
      }
    case "taken":
      return {
        says: "It is allowed now: quit Banda and open it again to turn it on.",
      }
    case "none":
      return { says, how: "Banda has no way to turn it on here." }
  }
}
