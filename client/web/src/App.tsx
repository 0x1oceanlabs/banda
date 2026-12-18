import { useCallback, useEffect, useMemo, useState } from "react"
import type { Engine, ProjectSummary } from "@banda/contract"
import type { Shown } from "@banda/core"
import {
  HostsContext,
  KeptHosts,
  onDevice,
  useOurs,
  useStore,
} from "@banda/core/react"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { Previewers } from "@banda/ui/lib/previewers"
import {
  followNamed,
  followThisNamed,
  seenNamed,
  useMachine,
  useModules,
  useStatus,
} from "@banda/ui/hooks/use-status"
import { shownProjects } from "@banda/ui/lib/projects"
import { Slots } from "@banda/ui/slots"
import { previewers, slotsOf } from "./registry"
import { device } from "./boot"
import { Machines, useSaidProjects } from "./window/machines"
import { ROUTING } from "./window/actions"
import { Shell } from "./window/Shell"
import { DIRECTORY } from "./directory"
import { AS_OF } from "./calls/as-of"
import { RoutingContext } from "./tiling/mount"
import { AskToShare } from "./sharing/AskToShare"
import { DevicesAsking } from "./devices/AskingDialog"
import { Looking, PushKept, SealKept, Told } from "./devices/PushAsk"
import { relayBytesFrom } from "@banda/ui/hooks/use-file-url"
import { Updates } from "./bar/update/heard"
import { NoAnswer } from "./door/NotCome"
import { NotLetInCard, notLetInOf } from "./safe/NotLetIn"

/**
 * The page: the engine's Projects, then the window. With no Project, a new
 * Thread is held on the machine until its first message or attachment.
 * The other machines of `hosts.toml` show below this one's (ADR 0081).
 */
export function App({ engine }: { engine: Engine }) {
  const machine = useMachine(engine)
  const modules = useModules(engine)
  const slots = useMemo(() => slotsOf(modules), [modules])
  // A Project added here shows at once, as the engine answered it.
  const { listed, said, put } = useProjects(engine)
  // The names it shows each host by, as this device last saw them, are
  // the device's to keep (ADR 0081, decision 1), and so is which machine
  // has each Project (ADR 0106, decision 1); this machine's own Projects
  // are its engine's. What waits for a host is the device's too, and this
  // window sends it (ADR 0105, Q6).
  const [hosts] = useState(
    () =>
      new KeptHosts(
        device.hosts,
        { seen: seenNamed, follow: followNamed, followHere: followThisNamed },
        engine,
        {
          waiting: onDevice(() => localStorage, window),
          directory: DIRECTORY,
          relay: relayBytesFrom,
          asOf: AS_OF.rows,
        }
      )
  )
  useEffect(() => hosts.follow(), [hosts])
  useOurs(hosts, listed, machine)
  useSaidProjects(hosts, said)
  // A Project made here is this machine's before the list says so, for
  // what opens in it at once.
  const created = useCallback(
    (project: ProjectSummary) => {
      hosts.added(project)
      put(project)
    },
    [hosts, put]
  )

  // Nothing drawn yet leaves the logo showing that the window starts
  // (index.html); not let in, why, in its place.
  if (listed.state === "loading")
    return <NotLetIn hosts={hosts} engine={engine} />
  if (listed.state === "refused") {
    return (
      <p role="alert" className="p-6 text-ui text-muted-foreground">
        {listed.refusal.message}
      </p>
    )
  }
  const projects = [
    ...shownProjects(listed.value),
    ...listed.value.filter((s) => s.scratch && !s.archived),
  ]
  // The first Project is home until Banda makes a default one (ADR 0006);
  // one whose folder is missing opens nothing.
  const home = projects.find((project) => !project.missing && !project.scratch)
  if (!machine) return null
  // Every Pane draws a file with the modules' previewers (ADR 0073),
  // every Slot's owner what the modules that run fill it with, and every
  // Pane's host weighs its acts by the window's (ADR 0106, law 3).
  return (
    <Previewers value={previewers}>
      <Slots value={slots}>
        <HostsContext value={hosts}>
          <RoutingContext value={ROUTING}>
            <Machines hosts={hosts}>
              <Updates>
                <Shell
                  engine={engine}
                  modules={modules}
                  projects={projects}
                  home={home?.id ?? machine}
                  onCreated={created}
                />
              </Updates>
              <DevicesAsking engine={engine} />
              <PushKept engine={engine} />
              <SealKept engine={engine} />
              <Looking engine={engine} />
              <Told engine={engine} />
            </Machines>
          </RoutingContext>
        </HostsContext>
      </Slots>
      {projects.length > 0 && <AskToShare engine={engine} />}
    </Previewers>
  )
}

/** Why this machine's engine has not let this window in, while it has
 * not, as the hosts judge it: a card where the desktop says why (#3591),
 * else their words (P1-12); else nothing, and the logo shows. A browser
 * shows the logo until it has waited long, then a card of its own, which
 * stays until it is let in (#2241). */
function NotLetIn({ hosts, engine }: { hosts: KeptHosts; engine: Engine }) {
  const notLetIn = useStore(hosts.here, notLetInOf)
  const why = useStore(hosts.here, awayWhy)
  const status = useStatus(engine)
  if (!device.has("webview"))
    return (
      <NoAnswer
        refused={
          status.state === "refused" ? status.refusal.message : undefined
        }
        answers={status.state === "open" && !why}
        engine={engine}
      />
    )
  if (notLetIn) return <NotLetInCard key={notLetIn.cause} notLetIn={notLetIn} />
  return why ? (
    <p role="alert" className="p-6 text-ui text-muted-foreground">
      {why}
    </p>
  ) : null
}

const awayWhy = (shown: Shown | undefined) =>
  shown?.state.state === "away" ? shown.state.why : undefined
