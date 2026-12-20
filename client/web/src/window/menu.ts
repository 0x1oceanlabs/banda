/**
 * The Banda menu as the Window opens it (ADR 0017): by its keys, and by
 * a route, from `banda menu ROUTE` or a link; and what a row chosen in it
 * does.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { HereStore, KeptHosts } from "@banda/core"
import { device } from "../boot"
import { openingIn } from "../menu/BandaMenu"
import {
  type At,
  type Branch,
  type Choice,
  type Opening,
  type Own,
  locateRoute,
  openingAt,
  settingsLinkOf,
} from "../menu/menu"
import { writeLook } from "../menu/theme"
import { sources } from "../registry"
import { writeSidebar } from "../sidebar"
import { runAction, type Shell } from "./actions"
import { askedFrom } from "./asked-from"
import { folderGone } from "@banda/ui/lib/projects"
import { toast } from "@banda/ui/components/sonner"

/** The modules' sources, as a route names one for the menu to show alone. */
const menuSources = sources.map(({ source }) => source)

export function useMenuOpening(
  kept: KeptHosts,
  projects: readonly ProjectSummary[],
  /** Opens the settings at a link. */
  settings: (link: string) => void
) {
  const [menu, setMenu] = useState<Opening | null>(null)
  // Alt+Space or Alt+K again, or the other of them, closes the menu.
  const toggleMenu = useCallback(
    (at: At) => setMenu((open) => (open ? null : openingAt(at))),
    []
  )
  const closeMenu = useCallback(() => setMenu(null), [])
  // `banda menu ROUTE` opens the menu there (ADR 0017, decision 7).
  const projectsNow = useRef(projects)
  useEffect(() => {
    projectsNow.current = projects
  }, [projects])
  // A settings route opens the settings there; any other, the menu.
  const route = useCallback(
    (route: string) => {
      const link = settingsLinkOf(route)
      if (link === undefined)
        setMenu(openingIn(kept, route, projectsNow.current, menuSources))
      else settings(link)
    },
    [settings, kept]
  )
  useEffect(() => device.menu.listen(route), [route])
  // Whether a Project's folder is missing, as the list has it now: one
  // that did not open has its folder (#2820).
  const missing = useCallback((project: ProjectId) => {
    const found = projectsNow.current.find((one) => one.id === project)
    return found !== undefined && folderGone(found)
  }, [])
  return { menu, toggleMenu, closeMenu, route, missing }
}

/**
 * What the menu does for the Window: a row chosen in it, a Project it
 * added, and the Projects it offers.
 */
export function useChosen(
  parts: Shell,
  here: Pick<HereStore, "get">,
  {
    route,
    missing,
  }: Pick<ReturnType<typeof useMenuOpening>, "route" | "missing">,
  projects: readonly ProjectSummary[],
  onCreated: (project: ProjectSummary) => void
) {
  // A new Task is asked for by its verb: the App that answers starts it.
  const startThread = useCallback(
    (project: ProjectId, ask?: string) =>
      parts.run("new.task@1", { project, ...(ask && { ask }) }),
    [parts]
  )
  // A Project whose folder is missing finds it first (ADR 0026).
  const newThreadIn = useCallback(
    (project: ProjectId, ask?: string) =>
      missing(project)
        ? route(locateRoute(project))
        : startThread(project, ask),
    [startThread, route, missing]
  )
  // A Project the menu added, as the engine answered it: the list may not
  // know it yet. The menu offers no scratch Space's. One restored from its
  // file brings its Tasks at rest: it says so, and starts none (ADR 0184).
  const added = useCallback(
    (project: ProjectSummary, host?: string, restored?: boolean) => {
      if (host === undefined) onCreated(project)
      if (!restored) return startThread(project.id)
      // Another machine's Project is not this one's route to open.
      toast(`Restored ${project.name}`, {
        ...(host === undefined && {
          action: {
            label: "Open",
            onClick: () => route(`project.${project.id}`),
          },
        }),
      })
    },
    [onCreated, startThread, route]
  )
  const offered = useMemo(
    () => projects.filter((project) => !project.scratch),
    [projects]
  )
  // What a row chosen in the menu does.
  const choose = useCallback(
    (row: Exclude<Choice, Branch | Own>) => {
      switch (row.kind) {
        case "thread":
          // A pick goes as the sidebar's does, and so does one brought
          // beside or to a window of its own, as its Shift+Enter.
          return parts.run(
            row.beside === "window"
              ? "pane.pop-out"
              : row.beside
                ? "pane.beside"
                : "pane.pick",
            { project: row.project, pane: row.listed.pane }
          )
        case "action":
          return runAction(parts, row.action)
        case "ask":
          return newThreadIn(
            row.project ?? here.get().starts,
            row.words || undefined
          )
        case "item":
          return parts.run(row.action, {
            project: row.project,
            item: row.listed.id,
          })
        case "group":
          return writeSidebar("group", row.group)
        case "look":
          return writeLook(parts.writeSetting, row)
        case "found":
          // As the menu's other lines: where a key opens it (#4635).
          return row.row.run(askedFrom(parts))
      }
    },
    [newThreadIn, parts, here]
  )
  return { choose, added, projects: offered }
}
