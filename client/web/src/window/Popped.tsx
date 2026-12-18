import { useCallback, useContext, useEffect, useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type { Run } from "@banda/core"
import { useMachine, useModules } from "@banda/ui/hooks/use-status"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { paneHost, type PaneState } from "@banda/ui/pane"
import {
  HostsContext,
  RunContext,
  Store,
  useNamedOf,
  useOurs,
} from "@banda/core/react"
import { leads, nameOf, previewers, slotsOf, useLabel } from "../registry"
import { closing } from "../tiling/opening"
import { ROUTING } from "./actions"
import { device } from "../boot"
import { useKeys, usePoppedKeys } from "./keys"
import { Listed, Machines, useSaidProjects } from "./machines"
import { useRemovedClose } from "./removed"
import { NO_VIEW, resolve, send } from "../tiling/arrange"
import { groupLed } from "../tiling/card"
import { loadNext } from "../tiling/store"
import { PoppedTask } from "./PoppedTask"
import { keptPane, Naming } from "../tiling/naming"
import { useArranged } from "../tiling/useArranged"
import { type Entry, samePane } from "../tiling/model"
import { RoutingContext } from "../tiling/mount"
import { type Frame, PaneFrame } from "../tiling/PaneFrame"
import { KeysInForce } from "@banda/ui/hooks/use-key-of"
import { Previewers } from "@banda/ui/lib/previewers"
import { Slots } from "@banda/ui/slots"
import { Toaster } from "@banda/ui/components/sonner"

/**
 * A Pane in a window of its own (ADR 0025, decision 9). The window keeps
 * its place in the workspace; this draws it alone, as the engine keeps it.
 * What it opens or runs goes to the window, which has the workspaces;
 * `Alt+W` closes it, and its pop-out key, as closing this window, brings
 * it back to its place. In the new window, a Task's Agent takes its Group
 * along, the Task's card (`PoppedTask`), and `Alt+W` brings it back.
 */
export function Popped({ engine, pane }: { engine: Engine; pane: string }) {
  const modules = useModules(engine)
  const slots = useMemo(() => slotsOf(modules), [modules])
  const { listed: projects, said: saidHere } = useProjects(engine)
  // This machine's Projects and its Host scope win an ID a host has too,
  // as in the window, and its picker lists the window's machines.
  const hosts = useContext(HostsContext)
  useOurs(hosts, projects, useMachine(engine))
  useSaidProjects(hosts, saidHere)
  const live = useArranged(engine)
  const kept = live.state === "ready" ? live.view : undefined
  // Its args as it asked for them, drawn until the engine's event is.
  const [asked, setAsked] = useState<{ args: unknown; until: number }>()
  const found = kept && keptPane(kept.workspaces, pane)
  const args = asked && kept && asked.until > kept.at ? asked.args : found?.args
  // The same object while it shows the same: an event of another Pane
  // does not draw it again.
  const [entry, setEntry] = useState<Entry>()
  const now: Entry | undefined = found && {
    id: pane,
    project: found.project,
    pane: { kind: found.kind, args: args as PaneState["args"] },
  }
  if (now ? !entry || !samePane(entry, now) : entry) setEntry(now)
  // In the new window, a Task's Agent takes its Group along (#4263).
  const [next] = useState(loadNext)
  const group = useMemo(
    () =>
      next && kept
        ? groupLed(resolve(kept.workspaces, NO_VIEW), pane, leads)
        : undefined,
    [next, kept, pane]
  )
  // Closed, by Alt+W here or by an Agent, it takes its window with it.
  const gone = kept !== undefined && !found
  const back = useCallback(() => device.popped.close(pane), [pane])
  useEffect(() => {
    if (gone) back()
  }, [gone, back])
  // As its header calls it.
  const said = useLabel(pane)
  const title = entry ? nameOf(entry.pane, said, found?.named).title : ""
  // The system's title names another machine, as its header does (ADR
  // 0095, decision 8), and it has no icon there.
  const machine = useNamedOf(entry?.project, entry && paneHost(entry.pane))
  useEffect(() => {
    const named = title && machine ? `${title} · ${machine.name}` : title
    document.title = named ? `${named} — Banda` : "Banda"
  }, [title, machine])

  const closeOf = useCallback(
    (id: string) => {
      send(engine, closing(id).command).catch((error: unknown) =>
        console.warn("The Pane did not close:", error)
      )
    },
    [engine]
  )
  const close = useCallback(() => closeOf(pane), [closeOf, pane])
  // The window leaves it to this one, which knows what is typed in it.
  useRemovedClose(entry, close)
  // What it says it shows is kept by the engine, as in the window: by
  // the Pane as the engine has it once that name has stood.
  const [keptNow] = useState(() => new Store(found))
  useEffect(() => keptNow.set(found), [keptNow, found])
  const naming = useMemo(
    () => new Naming(engine, keptNow.get),
    [engine, keptNow]
  )
  useEffect(() => () => naming.stop(), [naming])
  const frame: Frame = useMemo(
    () => ({
      focus: () => undefined,
      open: (project, opened, from, place) =>
        device.popped.ask({
          open: { project, pane: opened, from, ...(place && { place }) },
        }),
      update: (id, { args }: PaneState) => {
        // A tab of the Task's card is drawn as the engine has it.
        if (id !== pane)
          return void engine
            .commandAt("workspaces.update", { pane: id, args })
            .catch((error: unknown) =>
              console.warn("The workspaces did not change:", error)
            )
        setAsked({ args, until: Infinity })
        engine.commandAt("workspaces.update", { pane, args }).then(
          ({ at }) =>
            setAsked((was) =>
              was?.args === args ? { args, until: at ?? 0 } : was
            ),
          (error: unknown) => {
            console.warn("The workspaces did not change:", error)
            setAsked(undefined)
          }
        )
      },
      name: () => naming.said(pane),
      close: closeOf,
      run: (action, args, from) =>
        device.popped.ask({
          run: { action, ...(args && { args }), ...(from && { from }) },
        }),
      arrange: () => Promise.resolve(),
      popOut: back,
    }),
    [engine, pane, closeOf, back, naming]
  )

  // What a part of its Pane runs, as a click in it: what that opens goes
  // beside it in the window, as from its tile (#4122).
  const clicked: Run = useCallback(
    (action, args) => frame.run(action, args, pane),
    [frame, pane]
  )

  // Of the window's keys, this window takes the two that are its Pane's,
  // and its scopes' (keys.ts).
  const { mod, keyed, keys } = useKeys()
  usePoppedKeys(keyed, mod, group ? back : close, back)

  const projectOf = (of: Entry | undefined) =>
    projects.state === "ready"
      ? projects.value.find((project) => project.id === of?.project)
      : undefined
  return (
    <KeysInForce.Provider value={keys}>
      <RunContext value={clicked}>
        <div className="flex h-svh bg-desk text-foreground">
          {entry ? (
            // Its Pane draws a file with the modules' previewers, what the
            // modules fill the Slots with, a new Thread's picker the
            // machines, and its acts go by the window's router, as in the
            // window.
            <Previewers value={previewers}>
              <Slots value={slots}>
                <RoutingContext value={ROUTING}>
                  <Machines hosts={hosts}>
                    {group ? (
                      <PoppedTask
                        lead={entry}
                        panes={group.panes}
                        modules={modules}
                        project={projectOf}
                        frame={frame}
                      />
                    ) : (
                      <PaneFrame
                        entry={entry}
                        modules={modules}
                        focused
                        marked={false}
                        project={projectOf(entry)}
                        mixed={false}
                        frame={frame}
                        alone
                      />
                    )}
                  </Machines>
                </RoutingContext>
                <Listed />
              </Slots>
            </Previewers>
          ) : (
            <p className="m-auto text-ui text-muted-foreground">
              {live.state === "ready"
                ? "This Pane was closed."
                : "Banda's engine is starting…"}
            </p>
          )}
          {/* What its Pane says, as a message to its Thread that came back
            (ADR 0105), it says here. */}
          <Toaster />
        </div>
      </RunContext>
    </KeysInForce.Provider>
  )
}
