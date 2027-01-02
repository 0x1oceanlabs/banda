import type { Bind } from "@banda/contract/look"
import { createContext } from "react"
import type { Action } from "@banda/ui/module"
import type { Shell } from "../window/actions"

/** The Window's actions with the keys in force, and the Person's lines of
 * keys.toml: what the Banda menu lists of them. */
export type InForce = {
  actions: readonly Action<Shell>[]
  binds: readonly Bind[]
  /** The scopes the focus was in as the Banda menu opened: whose actions
   * have somewhere to run. */
  scopes?: readonly string[]
}

export const ActionsInForce = createContext<InForce>({ actions: [], binds: [] })
