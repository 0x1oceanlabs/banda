/**
 * The settings' files (ADR 0016), which main changes through this
 * machine's engine (client/desktop/src/settings.ts, P1-4).
 */
import type { JsonValue } from "@banda/contract"
import { Context, type Effect } from "effect"
import type { Broke, Refused } from "./errors"

export class Settings extends Context.Service<
  Settings,
  {
    /** Sets `key` in `file` to `value`, written as TOML; a refusal fails,
     * saying what was wrong. */
    write(
      file: string,
      key: string,
      value: JsonValue
    ): Effect.Effect<void, Refused | Broke>
    /** Opens `file`, in the config folder `config`, in the Person's
     * editor; the folder when it is not there yet, or for "". */
    reveal(config: string, file: string): Effect.Effect<void, Refused>
  }
>()("banda/Settings") {}
