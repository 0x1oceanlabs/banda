/**
 * Whose settings `settings.open` shows (ADR 0106, step 5b), at the section
 * and row its `link` says: with `here`, this device's, whatever Pane is in
 * front (#5264); with `machine`, that machine's, as a notice about one
 * machine names it (#5288), which the router found first (`Act.machine`);
 * else the machine's of the Pane in front.
 */
import type { ProjectId } from "@banda/contract"
import type { Args } from "@banda/ui/module"
import type { Shell } from "./actions"

export function openSettings(
  shell: Pick<Shell, "settings" | "here" | "hosts">,
  args: Args | undefined
): void {
  const { link, machine, here } = args ?? {}
  const host =
    here === true
      ? undefined
      : typeof machine === "string"
        ? (shell.hosts.hostOf(machine as ProjectId) ?? undefined)
        : shell.here.get().pane?.host
  shell.settings(typeof link === "string" ? link : undefined, host)
}
