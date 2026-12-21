import { Fragment, type ReactElement, useContext } from "react"
import type { ProjectSummary } from "@banda/contract"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  useAfterMenu,
} from "@banda/ui/components/context-menu"
import {
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "@banda/ui/components/dropdown-menu"
import { useRun, useRuns, useHereNamed } from "@banda/core/react"
import {
  CopyIcon,
  ListStartIcon,
  FolderOpenIcon,
  FolderSearchIcon,
  type LucideIcon,
  SettingsIcon,
  Trash2Icon,
} from "lucide-react"
import { LOCATE } from "../../menu/menu"
import { MenuRow } from "../../titles/ThreadMenu"
import { useOpen } from "./open"
import { THIS_MACHINE } from "@banda/core"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { HeadingCount } from "@banda/ui/components/heading"
import { copyText } from "@banda/ui/lib/clipboard"
import type { Named } from "@banda/contract/machines"
import type { Folder } from "../model/groups"
import { PickActions } from "./usePick"
import { folderGone } from "@banda/ui/lib/projects"

/**
 * A Project's menu (ADR 0098, decision 16), around what opens it: its
 * group header, whose ⋯ opens it as a right click does, Shift+F10 and the
 * Menu key on that header picked, a card's Project sign, and a Project's
 * own card. Locate folder for a Project whose folder is missing; Open
 * folder; Project settings…; then Remove from Banda…, which asks first.
 * No Archive its Tasks: a Task is archived one at a time (Roma,
 * 2026-12-19). Each runs
 * by the Window's actions, as their keys would. Only this machine's
 * folders offer actions on a Project, even under a shared heading.
 */
export function ProjectMenu({
  project,
  folders,
  className,
  children,
}: {
  project: ProjectSummary
  folders?: readonly Folder[]
  /** Its trigger's place in its line. */
  className?: string
  children: ReactElement
}) {
  return (
    <ContextMenu>
      <ContextMenuTrigger className={className}>{children}</ContextMenuTrigger>
      <ContextMenuContent aria-label="Project menu" className="min-w-56">
        {folders ? (
          <DropdownMenuGroup>
            <DropdownMenuLabel className="flex w-60 items-baseline gap-1">
              <span className="truncate">{project.name}</span>
              <HeadingCount count={folders.length} /> folders
            </DropdownMenuLabel>
            {folders.map((folder) => (
              <FolderMenu
                key={`${folder.host ?? ""}/${folder.project.id}`}
                folder={folder}
              />
            ))}
          </DropdownMenuGroup>
        ) : (
          <Entries project={project} />
        )}
      </ContextMenuContent>
    </ContextMenu>
  )
}

function machineOf(folder: Folder, here?: Named): Named {
  return folder.host === undefined
    ? (here ?? THIS_MACHINE)
    : (folder.named ?? { name: folder.host, icon: "desktop" })
}

/** The full path also tells apart clones on the same machine. */
export function folderLabel(folder: Folder, here?: Named): string {
  const { name } = machineOf(folder, here)
  return `${name}${folder.offline ? " · Offline" : ""} · ${folder.project.folder}`
}

function FolderMenu({ folder }: { folder: Folder }) {
  const here = useHereNamed()
  const { name, icon } = machineOf(folder, here)
  const { project, first } = folder
  const picking = useContext(PickActions)
  const after = useAfterMenu()
  return (
    <DropdownMenuSub>
      <DropdownMenuSubTrigger
        title={folderLabel(folder, here)}
        className="w-60"
      >
        <MachineIcon icon={icon} size={14} />
        <span className="flex min-w-0 flex-1 flex-col items-start">
          <span className="w-full truncate">
            {name}
            {folder.offline && (
              <span className="text-muted-foreground"> · Offline</span>
            )}
          </span>
          <span
            dir="rtl"
            className="w-full truncate text-left text-meta text-muted-foreground"
          >
            <bdi dir="ltr">{project.folder}</bdi>
          </span>
        </span>
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent className="max-w-72 min-w-52" finalFocus={false}>
        <DropdownMenuGroup>
          {first && (
            <MenuRow
              title="Show first Task"
              icon={ListStartIcon}
              onClick={() => after(() => picking?.reveal(first))}
            />
          )}
          <MenuRow
            title="Copy folder path"
            icon={CopyIcon}
            onClick={() => void copyText(project.folder)}
          />
        </DropdownMenuGroup>
        {folder.host === undefined && (
          <>
            <DropdownMenuSeparator />
            <Entries project={project} />
          </>
        )}
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  )
}

/** A row of a Project's menu, by what it does. */
export type ProjectEntry = "locate" | "folder" | "settings" | "remove"

/** Each row's icon and title. */
const LOOK: Record<ProjectEntry, { icon: LucideIcon; title: string }> = {
  locate: { icon: FolderSearchIcon, title: LOCATE },
  folder: { icon: FolderOpenIcon, title: "Open folder" },
  settings: { icon: SettingsIcon, title: "Project settings…" },
  remove: { icon: Trash2Icon, title: "Remove from Banda…" },
}

/**
 * A Project's menu in groups a line apart (ADR 0098, decision 16): Locate
 * folder where its folder is gone (`folderGone`), Open folder and Project
 * settings…, Open folder where this device opens one (`outside`, which a
 * browser tab does not); then Remove from Banda…. No New
 * Thread here: the sidebar starts no Thread (Roma, 2026-11-12). Pure, so
 * plain tests cover it.
 */
export function entriesOf(
  project: Pick<ProjectSummary, "missing" | "closed">,
  outside = true
): ProjectEntry[][] {
  const gone = folderGone(project)
  return [
    [
      ...(gone ? ["locate" as const] : []),
      ...(outside ? ["folder" as const] : []),
      "settings",
    ],
    ["remove"],
  ]
}

/** The menu's rows, worked out only while it is open, as its popup is
 * there only then. Open folder is off where the folder is missing. */
function Entries({ project }: { project: ProjectSummary }) {
  // Settings and Locate open a Pane or a menu; the rest act in place.
  const open = useOpen()
  const run = useRun()
  const routes = useRuns()
  const later = useAfterMenu()
  const { id } = project
  const runs: Record<ProjectEntry, () => void> = {
    locate: () => open("projects.locate", { project: id }),
    folder: () => run("file.outside", { file: project.folder }),
    settings: () => open("projects.settings", { project: id }),
    // The question takes the focus once the menu has gone.
    remove: () => later(() => run("projects.remove", { project: id })),
  }
  const off = (entry: ProjectEntry) => entry === "folder" && folderGone(project)
  const outside = routes("file.outside", { file: project.folder }).runs
  return entriesOf(project, outside).map((group, at) => (
    <Fragment key={group.join()}>
      {at > 0 && <DropdownMenuSeparator />}
      <DropdownMenuGroup>
        {at === 0 && (
          <DropdownMenuLabel className="flex min-w-0 gap-1.5">
            <span className="truncate text-foreground">{project.name}</span>
            <span className="min-w-0 truncate font-normal">
              {project.folder}
            </span>
          </DropdownMenuLabel>
        )}
        {group.map((entry) => (
          <MenuRow
            key={entry}
            icon={LOOK[entry].icon}
            title={LOOK[entry].title}
            off={off(entry)}
            danger={entry === "remove"}
            onClick={runs[entry]}
          />
        ))}
      </DropdownMenuGroup>
    </Fragment>
  ))
}
