/**
 * Where a tab an Agent opened goes (ADR 0029, decision 4; ADR 0132,
 * slice 2): beside its Thread, in the browser of the column right of the
 * Thread's Pane, or a new one there; with the Thread not shown, in its
 * Project's browser the Person was in last, or a new one. The Person's
 * Pane keeps the focus. It is a machine's tab, which the Pane watches;
 * a tab an extension asks for goes by the same rule, with no Thread. A phone shows one Pane: there one
 * browser watches its Project's machine tabs, and comes to the front.
 */
import type { ProjectId } from "@banda/contract"
import type { WindowApi } from "@banda/ui/module"
import { paneOf, type PaneState } from "@banda/ui/pane"
import { browserPane } from "./BrowserPane"
import { frontHolder, type Holder, holderOf, holdersOf } from "./pages"
import {
  type BrowserArgs,
  browserWatching,
  type KeptArgs,
  readArgs,
  watchingAt,
} from "./tabs"

/** The browser Pane among `panes`, by its first tab's page. */
function browserIn(panes: readonly PaneState[]) {
  const pane = panes.find((each) => each.kind === browserPane.kind)
  const tab = pane && readArgs(pane.args as KeptArgs).tabs[0]
  return tab && holderOf(tab.id)
}

/**
 * Puts a tab beside the Thread of `agent`: `into` adds it to the browser
 * Pane found there, else a new Pane opens with `fresh`. Of `project`
 * alone, where it is said: a machine's tab is its Project's. `own`, it
 * is always a new Pane, with the focus, as on a phone, which shows one
 * Pane.
 */
export function placeBeside(
  window: WindowApi,
  agent: string | undefined,
  into: (holder: Holder) => void,
  fresh: BrowserArgs,
  { project, own = false }: { project?: ProjectId; own?: boolean } = {}
): void {
  const at = agent ? window.beside(agent) : null
  const inProject = project ?? at?.project
  const found = at?.right ? browserIn(at.right) : frontHolder(inProject)
  if (found && !own && (!project || found.project === project))
    return into(found)
  window.open(paneOf(browserPane, fresh), inProject, {
    focus: own,
    ...(agent ? { beside: agent } : {}),
  })
}

/** The browser Pane of `project` that shows the machine's tab `tab`
 * now, as its shown tab; none when none does. */
export function watcherOf(project: ProjectId, tab: number): Holder | undefined {
  return holdersOf(project).find((holder) => {
    const args = holder.args()
    return args.tabs[args.shown]?.machine === tab
  })
}

/** The browser Pane of `project` a phone shows the machine's tab `tab`
 * in: one that holds it, else one that watches any tab of the machine. */
function phonePane(project: ProjectId, tab: number): Holder | undefined {
  const holders = holdersOf(project)
  return (
    holders.find((holder) => watchingAt(holder.args(), tab) >= 0) ??
    holders.find((holder) =>
      holder.args().tabs.some((each) => each.machine !== undefined)
    )
  )
}

/**
 * Shows the machine's tab `tab` of `project`, last seen at `url`, beside
 * the Thread `thread`, whose Agent opened it; a Pane that shows it
 * already stays as it is. `own`, as on a phone, the tab takes the whole
 * screen: in the browser that watches the Project's machine tabs
 * already, brought to the front, and in a new one only when there is
 * none.
 */
export function watchBeside(
  window: WindowApi,
  {
    project,
    thread,
    tab,
    url,
  }: { project: ProjectId; thread: string; tab: number; url?: string },
  own: boolean
): void {
  if (own) {
    const there = phonePane(project, tab)
    if (there) {
      there.front()
      return there.watch(tab, url)
    }
  } else if (watcherOf(project, tab)) return
  const listed = window.items.get()[project] ?? []
  const agent = listed.find((each) => each.id === thread)?.agent
  placeBeside(
    window,
    agent,
    (holder) => holder.watch(tab, url),
    browserWatching(tab, url),
    { project, own }
  )
}
