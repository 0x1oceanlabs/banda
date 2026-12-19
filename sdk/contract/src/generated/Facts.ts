// Written by banda's tests from the list of Apps (engine/src/apps.rs): do not edit.
import type { Fact as agents_facts } from "./agents/Fact"
import type { Fact as browser_facts } from "./browser/Fact"
import type { Fact as git_facts } from "./git/Fact"
import type { Fact as pulls_facts } from "./pulls/Fact"
import type { Fact as apps_facts } from "./apps/Fact"
import type { Fact as harnesses_facts } from "./harnesses/Fact"
import type { Fact as network_facts } from "./network/Fact"
import type { Fact as problems_facts } from "./problems/Fact"
import type { Fact as settings_facts } from "./settings/Fact"
import type { Fact as workspaces_facts } from "./workspaces/Fact"

/** Every fact a part declares, by the module the log names: each
 * kind with its payload (ADR 0082, decision 2). */
export type Facts = {
  agents: agents_facts
  browser: browser_facts
  git: git_facts
  pulls: pulls_facts
  apps: apps_facts
  harnesses: harnesses_facts
  network: network_facts
  problems: problems_facts
  settings: settings_facts
  workspaces: workspaces_facts
}
