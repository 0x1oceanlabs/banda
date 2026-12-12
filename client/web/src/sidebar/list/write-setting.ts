import type { JsonValue } from "@banda/contract"
import { tomlOf } from "@banda/contract/settings"
import { logged, onThisDevice } from "../../settings/write"

const SIDEBAR = "sidebar.toml"

/** Writes `key` of sidebar.toml as `value`, through this machine's
 * engine; the look brings it back. */
export function writeSidebar(key: string, value: JsonValue) {
  logged(SIDEBAR, onThisDevice.set(SIDEBAR, key, tomlOf(value)))
}
