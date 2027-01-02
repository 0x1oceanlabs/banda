/**
 * The Banda menu as the Window opens it (ADR 0017): by its keys, and by
 * a route, from `banda menu ROUTE` or a link; and what a row chosen in it
 * does.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import type { ProjectId, ProjectSummary } from "@banda/contract"
import type { HereStore, KeptHosts } from "@banda/core"
import { device } from "../boot"
import {
  type Branch,
  type Choice,
  type Opening,
  type Own,
  locateRoute,
  openingAt,
  openingIn,
  settingsLinkOf,
} from "../menu"
import { sources } from "../registry"
import { keySheet } from "../actions/source"
import { ACTIONS, type Shell } from "./actions"
import { askedFrom } from "./asked-from"
import { type Focused, focusedNow } from "@banda/ui/hooks/use-scope"
import { offeredProjects } from "./sources"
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
  const [shown, setShown] = useState<{ menu: Opening; from: Focused }>()
  // It remembers where the focus was, for a Pane's own actions (#865): as
  // it came, though it goes from a row of its own to another opening.
  const show = useCallback((opening: Opening, toggle = false) => {
    const from = focusedNow()
    setShown((was) =>
      was && toggle ? undefined : { menu: opening, from: was?.from ?? from }
    )
  }, [])
  // Alt+Space or Alt+K again, or the other of them, closes the menu.
  const toggleMenu = useCallback(
    (at: "root" | "actions") =>
      show(openingAt(at === "actions" ? keySheet : undefined), true),
    [show]
  )
  const closeMenu = useCallback(() => setShown(undefined), [])
  // `banda menu ROUTE` opens the menu there (ADR 0017, decision 7).
  const projectsNow = useRef(projects)
  useEffect(() => {
    projectsNow.current = projects
  }, [projects])
  // `actions` opens it at the key sheet, as Alt+K does; a settings route
  // opens the settings there; any other, the menu.
  const route = useCallback(
    (route: string, draft?: string) => {
      const link = settingsLinkOf(route)
      if (route.trim() === "actions") show(openingAt(keySheet))
      else if (link === undefined)
        show({
          ...openingIn(kept, route, projectsNow.current, menuSources),
          draft,
        })
      else settings(link)
    },
    [settings, kept, show]
  )
  useEffect(() => device.menu.listen((at) => route(at)), [route])
  // Whether a Project's folder is missing, as the list has it now: one
  // that did not open has its folder (#2820).
  const missing = useCallback((project: ProjectId) => {
    const found = projectsNow.current.find((one) => one.id === project)
    return found !== undefined && folderGone(found)
  }, [])
  return {
    menu: shown?.menu ?? null,
    from: shown?.from,
    toggleMenu,
    closeMenu,
    route,
    missing,
  }
}

/**
 * What the menu does for the Window: a row chosen in it, a Project it
 * added, and the Projects it offers.
 */
export function useChosen(
  parts: Shell,
  here: Pick<HereStore, "get">,
  {
    menu,
    from,
    route,
    missing,
  }: Pick<
    ReturnType<typeof useMenuOpening>,
    "menu" | "from" | "route" | "missing"
  >,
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
  // One added from a new Task's own message box is for that one (#5795).
  const draft = menu?.draft
  const added = useCallback(
    (project: ProjectSummary, host?: string, restored?: boolean) => {
      if (host === undefined) onCreated(project)
      if (draft !== undefined)
        parts.run("place.draft@1", {
          draft,
          project: project.id,
          ...(host !== undefined && { host }),
        })
      else if (!restored) startThread(project.id)
      // Another machine's Project is not this one's route to open.
      if (restored)
        toast(`Restored ${project.name}`, {
          ...(host === undefined && {
            action: {
              label: "Open",
              onClick: () => route(`project.${project.id}`),
            },
          }),
        })
    },
    [onCreated, startThread, route, draft, parts]
  )
  const offered = useMemo(() => offeredProjects(projects), [projects])
  // A Pane's own action runs there, once the menu has shut and given the
  // focus back: one that takes it, as a find, would lose it otherwise.
  const once = useRef<() => void>(undefined)
  useEffect(() => {
    if (menu) return
    once.current?.()
    once.current = undefined
  }, [menu])
  const inMenu = useMemo((): Shell => {
    const shell = askedFrom(parts)
    return {
      ...shell,
      run: (id, args, ...more) => {
        const action = ACTIONS.find((one) => one.id === id)
        if (action?.scope !== undefined && from?.scopes.includes(action.scope))
          once.current = () => {
            if (!from.act(action.scope!, id, args))
              toast(`“${action.title}” has nothing to act on now`)
          }
        else if (action?.outside) action.outside(shell, args)
        else shell.run(id, args, ...more)
      },
    }
  }, [parts, from])
  // What a row chosen in the menu does.
  const choose = useCallback(
    (row: Exclude<Choice, Branch | Own>) => {
      switch (row.kind) {
        case "ask":
          return newThreadIn(
            row.project ?? here.get().starts,
            row.words || undefined
          )
        case "found":
          // As the menu's other lines: where a key opens it (#4635).
          return row.row.run?.(inMenu)
      }
    },
    [newThreadIn, inMenu, here]
  )
  return { choose, added, projects: offered }
}
