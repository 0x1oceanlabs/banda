import { useCallback, useContext, useEffect, useMemo, useState } from "react"
import type { Engine } from "@banda/contract"
import type { Run } from "@banda/core"
import { useMachine, useModules } from "@banda/ui/hooks/use-status"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { paneHost } from "@banda/ui/pane"
import {
  HostsContext,
  RunContext,
  Store,
  useNamedOf,
  useOurs,
  useSelected,
} from "@banda/core/react"
import { leads, nameOf, previewers, slotsOf, useLabel } from "../registry"
import { ROUTING } from "./actions"
import { device } from "../boot"
import { useKeys, usePoppedKeys } from "./keys"
import { Listed, Machines, useSaidProjects } from "./machines"
import { logged, NO_VIEW, resolve, send } from "../tiling/arrange"
import { groupLed } from "../tiling/card"
import { apartThere } from "../tiling/opening"
import { loadNext } from "../tiling/store"
import { type Around, PoppedPane, usePoppedPane } from "./popped-pane"
import { PoppedTask } from "./PoppedTask"
import { keptNames, keptPane, Naming } from "../tiling/naming"
import { useArranged } from "../tiling/useArranged"
import type { Entry } from "../tiling/model"
import { RoutingContext } from "../tiling/mount"
import { PaneFrame } from "../tiling/PaneFrame"
import { KeysInForce } from "@banda/ui/hooks/use-key-of"
import { Previewers } from "@banda/ui/lib/previewers"
import { Slots } from "@banda/ui/slots"
import { Toaster } from "@banda/ui/components/sonner"
import { Asks } from "./Asks"
import { PageLayer } from "./PageLayer"
import { askingFirst, Closing } from "./closing"
import { useLetsGo } from "./let-go"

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
  // In the new window, a Task's Agent takes its Group along (#4263).
  const [next] = useState(loadNext)
  const group = useMemo(
    () =>
      next && kept
        ? groupLed(resolve(kept.workspaces, NO_VIEW), pane, leads)
        : undefined,
    [next, kept, pane]
  )
  const back = useCallback(() => device.popped.close(pane), [pane])
  // What its Panes say they show is kept by the engine, as in the window:
  // by the Pane as the engine has it once that name has stood.
  const [keptNow] = useState(() => new Store(kept))
  useEffect(() => keptNow.set(kept), [keptNow, kept])
  const naming = useMemo(
    () =>
      new Naming(engine, (id) => {
        const now = keptNow.get()
        return now && keptPane(now.workspaces, id)
      }),
    [engine, keptNow]
  )
  useEffect(() => () => naming.stop(), [naming])
  // In the new window a hand's close asks first where the Pane says what
  // closing it ends (`closing.ts`, row 56), here, where the Pane is drawn
  // and says it (#4277): a Pane alone by its × and Alt+W, a Task's tabs
  // in `PoppedTask`.
  const [closing] = useState(
    () =>
      new Closing(
        keptNames(() => keptNow.get()?.workspaces ?? null, keptNow.subscribe)
      )
  )
  const asked = useSelected(closing.subscribe, closing.get)
  const around: Around = useMemo(
    () => ({
      focus: () => undefined,
      open: (project, opened, from, place) => {
        if (place !== "apart")
          return device.popped.ask({
            open: { project, pane: opened, from, ...(place && { place }) },
          })
        // Its window has no second tile: a Task's own tab takes it.
        const now = keptNow.get()?.workspaces
        const there =
          now && apartThere(resolve(now, NO_VIEW), project, opened, from)
        if (there) send(engine, there.command).catch(logged)
      },
      name: (id) => naming.said(id),
      run: (action, args, from) =>
        device.popped.ask({
          run: { action, ...(args && { args }), ...(from && { from }) },
        }),
      arrange: () => Promise.resolve(),
      popOut: back,
    }),
    [back, naming, engine, keptNow]
  )
  const { entry, found, frame, close } = usePoppedPane(
    engine,
    kept,
    pane,
    around
  )
  // What it draws no more, as a tab closed here, its module lets go of.
  useLetsGo(
    useMemo(
      () => kept && (group?.panes ?? (entry ? [entry] : [])),
      [kept, group, entry]
    )
  )
  // Its head's × and Alt+W, as the hand's close.
  const byHand = useCallback(
    () => (next ? askingFirst(closing, pane, close) : close()),
    [next, closing, pane, close]
  )
  const own = useMemo(
    () => ({ ...frame, closeByHand: byHand }),
    [frame, byHand]
  )
  // Closed, by Alt+W here or by an Agent, it takes its window with it;
  // a Task's card Alt+W brings back instead.
  const gone = kept !== undefined && !found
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

  // What a part of its Pane runs, as a click in it: what that opens goes
  // beside it in the window, as from its tile (#4122).
  const clicked: Run = useCallback(
    (action, args) => frame.run(action, args, pane),
    [frame, pane]
  )

  // Of the window's keys, this window takes the two that are its Pane's,
  // and its scopes' (keys.ts).
  const { mod, keyed, keys } = useKeys()
  usePoppedKeys(keyed, mod, group ? back : byHand, back)

  const projectOf = (of: Entry | undefined) =>
    projects.state === "ready"
      ? projects.value.find((project) => project.id === of?.project)
      : undefined
  return (
    <KeysInForce.Provider value={keys}>
      <RunContext value={clicked}>
        <div className="relative flex h-svh bg-desk text-foreground">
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
                        closing={closing}
                        tab={(id, own, draw) => (
                          <PoppedPane
                            key={id}
                            engine={engine}
                            kept={kept}
                            id={id}
                            around={own}
                            draw={draw}
                          />
                        )}
                      />
                    ) : (
                      <PaneFrame
                        entry={entry}
                        modules={modules}
                        focused
                        marked={false}
                        project={projectOf(entry)}
                        mixed={false}
                        frame={own}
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
          <PageLayer />
          {asked && <Asks asked={asked} closing={closing} />}
          {/* What its Pane says, as a message to its Thread that came back
            (ADR 0105), it says here. */}
          <Toaster />
        </div>
      </RunContext>
    </KeysInForce.Provider>
  )
}
