// Written by banda's tests from the list of Apps (engine/src/apps.rs): do not edit.
import type { ProjectsMethods } from "./ProjectsMethods"
import type { WindowMethods } from "./WindowMethods"
import type { MembersMethods } from "./MembersMethods"
import type { AgentsMethods } from "./agents/AgentsMethods"
import type { BrowserMethods } from "./browser/BrowserMethods"
import type { FilesMethods } from "./files/FilesMethods"
import type { GitMethods } from "./git/GitMethods"
import type { PullsMethods } from "./pulls/PullsMethods"
import type { TerminalMethods } from "./terminal/TerminalMethods"
import type { AppsMethods } from "./apps/AppsMethods"
import type { BytesMethods } from "./bytes/BytesMethods"
import type { CallsMethods } from "./calls/CallsMethods"
import type { HarnessesMethods } from "./harnesses/HarnessesMethods"
import type { KeysMethods } from "./keys/KeysMethods"
import type { LookMethods } from "./look/LookMethods"
import type { MachinesMethods } from "./machines/MachinesMethods"
import type { NetworkMethods } from "./network/NetworkMethods"
import type { NotificationsMethods } from "./notifications/NotificationsMethods"
import type { ProblemsMethods } from "./problems/ProblemsMethods"
import type { ScreenMethods } from "./screen/ScreenMethods"
import type { SettingsMethods } from "./settings/SettingsMethods"
import type { SharingMethods } from "./sharing/SharingMethods"
import type { UpdatesMethods } from "./updates/UpdatesMethods"
import type { WorkspacesMethods } from "./workspaces/WorkspacesMethods"

/** A part's methods under its prefix: `send` becomes `agents.send`. */
type Prefixed<P extends string, M> = {
  [K in keyof M & string as `${P}.${K}`]: M[K]
}

/** A part's methods by the names they had in another's table:
 * `set` was `keys.settings_set` (`was-methods`). */
type Moved<P extends string, M> = {
  [K in keyof M & string as `${P}${K}`]: M[K]
}

/** Every method of the engine: the kernel's own, then each engine
 * part's, in the list of Apps (ADR 0062, decision 11). */
export type Methods = Prefixed<"projects", ProjectsMethods> &
  Prefixed<"window", WindowMethods> &
  Prefixed<"members", MembersMethods> &
  Prefixed<"agents", AgentsMethods> &
  Prefixed<"browser", BrowserMethods> &
  Prefixed<"files", FilesMethods> &
  Prefixed<"git", GitMethods> &
  Prefixed<"pulls", PullsMethods> &
  Prefixed<"terminal", TerminalMethods> &
  Prefixed<"apps", AppsMethods> &
  Prefixed<"bytes", BytesMethods> &
  Prefixed<"calls", CallsMethods> &
  Prefixed<"harnesses", HarnessesMethods> &
  Prefixed<"keys", KeysMethods> &
  Prefixed<"look", LookMethods> &
  Prefixed<"machines", MachinesMethods> &
  Prefixed<"network", NetworkMethods> &
  Prefixed<"devices", NetworkMethods> &
  Prefixed<"notifications", NotificationsMethods> &
  Prefixed<"problems", ProblemsMethods> &
  Prefixed<"screen", ScreenMethods> &
  Prefixed<"settings", SettingsMethods> &
  Moved<"keys.settings_", SettingsMethods> &
  Prefixed<"sharing", SharingMethods> &
  Prefixed<"updates", UpdatesMethods> &
  Prefixed<"workspaces", WorkspacesMethods>
