/**
 * The Thread menu (ADR 0077, decision 5): one menu of an Item, the same
 * at its title in a Pane's header and at its row in the sidebar. Its rows
 * are the Item's item actions (ADR 0087, decision 12), those that name it
 * first: the Window draws them and runs each by its id, and the Item's App
 * does it.
 */
import {
  type ComponentType,
  createContext,
  type ReactNode,
  useContext,
  useState,
} from "react"
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { useAfterMenu } from "@banda/ui/components/context-menu"
import {
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
} from "@banda/ui/components/dropdown-menu"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { useNow } from "@banda/ui/hooks/use-now"
import { useHosts, useRun } from "@banda/core/react"
import type { Listed } from "@banda/ui/pane"
import { rowsOf, type Shown } from "../window/items"
import { ArcAsk, ArcItem, useArcOffer } from "./MakeArc"
import { Making } from "./MakeProject"

// What the card's menu draws of it too.
export { ArcAsk, ArcItem, useArcOffer }

/** The window's Projects, for the Thread menu wherever it opens; it runs
 * its rows by the Window's `run` (`useRun`). */
const ProjectsContext = createContext<readonly ProjectSummary[]>([])

/** Gives the Thread menus inside it the window's Projects, and holds the
 * dialog that makes a Project. */
export function ThreadMenus({
  engine,
  projects,
  children,
}: {
  engine: Engine
  projects: readonly ProjectSummary[]
  children: ReactNode
}) {
  return (
    <ProjectsContext value={projects}>
      {children}
      <Making engine={engine} projects={projects} />
    </ProjectsContext>
  )
}

/** The window's Projects, as the Thread menus have them. */
export const useMenuProjects = () => useContext(ProjectsContext)

/** Those, and the other machines' after them. */
export function useEveryProject(): readonly ProjectSummary[] {
  const projects = useMenuProjects()
  const hosts = useHosts()
  return [...projects, ...hosts.flatMap((host) => host.projects ?? [])]
}

/** One row of a Thread's menu: its icon, its title, and its key in force,
 * where it has one, at its right. */
export function MenuRow({
  icon: Icon,
  title,
  shortcut,
  off,
  danger,
  onClick,
}: {
  icon: ComponentType
  title: string
  /** Its key, as it reads; an empty one keeps the key's room. */
  shortcut?: string
  off?: boolean
  /** It cannot be undone, as Delete…. */
  danger?: boolean
  onClick: () => void
}) {
  return (
    <DropdownMenuItem
      disabled={off}
      variant={danger ? "destructive" : "default"}
      onClick={onClick}
    >
      <Icon />
      {title}
      {shortcut !== undefined && (
        <DropdownMenuShortcut>{shortcut}</DropdownMenuShortcut>
      )}
    </DropdownMenuItem>
  )
}

/**
 * The Thread menu's rows for `listed`, in its order: its App's item
 * actions that name it (Rename…, Suggest a title, Previous title, Mark as
 * unread or read), then the rest (Make a Project from it…, Later… or
 * Wake now) and the sidebar list's Archive thread; in the new window,
 * after those that name it, Make this Arc…, which asks in their place. A
 * row that does not
 * apply is not there; Later while the Thread asks, and Archive while it
 * works or asks, are there but off.
 */
export function ThreadRows({
  project,
  listed,
  where,
  later: given,
}: {
  project: ProjectId
  listed: Listed
  /** Where Rename… opens the field: the header, or the row. */
  where: "head" | "row"
  /** Runs an act once the menu has gone, as the field that takes the
   * focus must; a context menu's own, by default. */
  later?: (act: () => void) => void
}) {
  const keyFor = useKeyLabel()
  const projects = useContext(ProjectsContext)
  const run = useRun()
  // Whether it sleeps, by a clock that moves as the menu stays open.
  const now = useNow(30_000)
  const ours = useAfterMenu()
  const later = given ?? ours
  const shown = rowsOf(listed, {
    project: projects.find((one) => one.id === project),
    now,
  })
  const offer = useArcOffer(listed)
  const [asking, setAsking] = useState(false)
  const naming = shown.filter(({ action }) => action.group === "name")
  const others = shown.filter(({ action }) => action.group === "other")
  const drawn = ({ action, row }: Shown) => {
    // Where it opens a field, to one that takes it, as Rename….
    const from = "from" in action.args.properties && { from: where }
    const act = () => run(action.id, { project, item: listed.id, ...from })
    // A key of its own, or one the Person gave it.
    const key = keyFor(action.id)
    return (
      <MenuRow
        key={action.id}
        icon={row.icon}
        title={row.title}
        shortcut={key || action.keys?.length ? key : undefined}
        off={row.off}
        onClick={() => (action.later ? later(act) : act())}
      />
    )
  }
  if (asking) return <ArcAsk project={project} listed={listed} />
  return (
    <>
      {naming.map(drawn)}
      {offer && (
        <ArcItem
          project={project}
          listed={listed}
          offer={offer}
          onAsk={() => setAsking(true)}
        />
      )}
      {naming.length > 0 && others.length > 0 && <DropdownMenuSeparator />}
      {others.map(drawn)}
    </>
  )
}
