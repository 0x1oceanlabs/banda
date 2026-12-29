/** Where a new Task works (ADR 0145, decision 1): its Project's folder,
 * or a Copy of its own. The Project's menu says which, on a line that
 * changes it for this Task before it starts (ADR 0231, decision 3); once
 * started, it stays. */
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import {
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "@banda/ui/components/dropdown-menu"
import { NoHistory, setUpOf } from "@banda/ui/components/no-history"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { MENU_KEY } from "@banda/ui/lib/menu-row"
import type { PaneProps } from "@banda/ui/pane"
import { CopyIcon, FolderIcon } from "lucide-react"
import { useEffect, useState } from "react"

/** What the Copy is, under its name in the menu. */
export const COPY_ABOUT =
  "It works apart, on a copy of the folder. You look at its changes, then take them or drop them."

/** What the folder is, under its name in the menu. */
export const FOLDER_ABOUT =
  "Its changes are in the folder at once, beside your own and other Tasks'."

/** What the menu says where a Copy cannot be made because its machine's
 * Banda is from before Copies. */
export const TOO_OLD = "This machine's Banda makes no copies yet: update it."

/** The Project's folder, in words: "banda's folder", or "the Project's
 * folder" before its name is known. */
export function folderWords(name: string | undefined): string {
  const said = name?.trim()
  return said ? `${said}'s folder` : "the Project's folder"
}

/** What the menu's foot says: how the Project's new Tasks start. */
export function usualWords(usual: boolean, name: string | undefined): string {
  const of = name?.trim() ? `New Tasks in ${name.trim()}` : "New Tasks here"
  return `${of} start in ${usual ? "a copy" : "its folder"}`
}

/**
 * Why a Copy of `project`'s folder cannot be made, as its engine says now
 * (`projects.may_copy`): asked as the draft is drawn and again as `asked`
 * changes, each time its menu opens, never kept, as a first commit or a
 * `git init` changes it. None while it can, or while nobody knows yet. An
 * engine that has no such method is from before Copies, and would drop
 * the choice unsaid.
 * With it, whether it is as Git is not installed (`noGit`), which the
 * menu offers to set up (#3361).
 */
function useWhyNot(
  engine: Engine,
  project: ProjectId | undefined,
  asked: number
): { why?: string; noGit: boolean } {
  // Set together, so a reason never shows with another's Set up.
  const [said, setSaid] = useState<{ why?: string; noGit: boolean }>({
    noGit: false,
  })
  useEffect(() => {
    if (project === undefined) return
    let current = true
    engine.call("projects.may_copy", { project }).then(
      ({ why }) => {
        if (!current) return
        setSaid({ why, noGit: false })
        // Whether that is as Git is not installed, which Set up mends
        // (#3361): the status says it, never the words.
        if (why === undefined) return
        engine.call("git.status", {}, { project, once: true }).then(
          (status) =>
            current &&
            status.set_up === true &&
            setSaid((now) => (now.why === why ? { why, noGit: true } : now)),
          () => {}
        )
      },
      (refused: unknown) =>
        current &&
        setSaid({
          why:
            refused instanceof Refused && refused.refusal.code === "invalid"
              ? TOO_OLD
              : undefined,
          noGit: false,
        })
    )
    return () => {
      current = false
    }
  }, [engine, project, asked])
  return said
}

/** Where a new Task works, as it stands: in a Copy of its own or the
 * Project's folder; why no Copy can be made, and what mends it. */
export type Works = {
  copy: boolean
  /** Its Project's new Tasks start in a Copy. */
  usual: boolean
  why?: string
  /** Sets up Git, where that is what is missing. */
  onSetUp?: () => void
  /** Opens the Project's settings, where the usual is set. */
  onSettings?: () => void
  choose: (copy: boolean) => void
  /** Asks again whether a Copy can be made. */
  ask: () => void
}

/** {@link Works} of the draft in `project`, for which its Person chose
 * `chosen`; none with no `project`, as in No Project. */
export function useWorks({
  engine,
  project,
  chosen,
  onChange,
  run,
  harness,
}: {
  engine: Engine
  project: ProjectId | undefined
  /** What its Person chose for it: a Copy of its own, or the folder;
   * neither, and its Project's settings say. */
  chosen: boolean | undefined
  /** What its Person chooses; none, as its Project's settings say. */
  onChange: (copy: boolean | undefined) => void
  /** Runs what the menu opens: the Project's settings, and Agent setup,
   * where Git is not installed; none where no window runs actions. */
  run?: PaneProps<unknown>["run"]
  /** The entry the Task starts on, whose setup it opens. */
  harness?: string
}): Works | undefined {
  const [asked, setAsked] = useState(0)
  const { why, noGit } = useWhyNot(engine, project, asked)
  const { listed } = useProjects(engine)
  // As its Project's new Tasks start, where a Copy can be made here.
  const usual =
    listed.state === "ready" &&
    listed.value.find((one) => one.id === project)?.starts_in_copy === true
  // A Copy chosen where none can be made now is taken back, so what the
  // row says is what the first message asks for.
  useEffect(() => {
    if (why !== undefined && chosen === true) onChange(undefined)
  }, [why, chosen, onChange])
  if (project === undefined) return undefined
  return {
    copy: why === undefined && (chosen ?? usual),
    usual,
    why,
    onSetUp: noGit ? setUpOf(run, project, harness) : undefined,
    onSettings: run && (() => run("projects.settings", { project })),
    choose: (copy) => onChange(copy === usual ? undefined : copy),
    ask: () => setAsked((times) => times + 1),
  }
}

/** The line of a new one's Project menu that says where it works, and
 * opens the two there are. */
export function WorksIn({
  works,
  name,
  close,
}: {
  works: Works
  /** Closes the menu it is a line of. */
  close: () => void
  /** Its Project's. */
  name: string | undefined
}) {
  const { copy, usual, why, onSetUp, onSettings, choose, ask } = works
  const Icon = copy ? CopyIcon : FolderIcon
  return (
    <DropdownMenuSub onOpenChange={(open) => open && ask()}>
      <DropdownMenuSubTrigger>
        <Icon />
        Works in
        <span className={`${MENU_KEY} grow pl-4 text-right`}>
          {copy ? "a copy of its own" : "its folder"}
        </span>
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent className="w-80">
        <DropdownMenuRadioGroup
          value={copy ? "copy" : "folder"}
          onValueChange={(value) => choose(value === "copy")}
        >
          <DropdownMenuRadioItem value="folder" closeOnClick>
            <FolderIcon />
            <span className="flex flex-col">
              <span className="font-medium">{folderWords(name)}</span>
              <span className="text-meta text-muted-foreground">
                {FOLDER_ABOUT}
              </span>
            </span>
          </DropdownMenuRadioItem>
          <DropdownMenuRadioItem
            value="copy"
            disabled={why !== undefined}
            closeOnClick
          >
            <CopyIcon />
            <span className="flex flex-col">
              <span className="font-medium">A copy of its own</span>
              {why === undefined && (
                <span className="text-meta text-muted-foreground">
                  {COPY_ABOUT}
                </span>
              )}
            </span>
          </DropdownMenuRadioItem>
        </DropdownMenuRadioGroup>
        {/* Outside the row it turns off, so it reads at full strength. */}
        {why !== undefined &&
          (onSetUp ? (
            <NoHistory
              says={why}
              // The menu goes first, so the sheet has the focus.
              onSetUp={() => {
                close()
                onSetUp()
              }}
              className="pr-1.5 pb-1.5 pl-2.5"
            />
          ) : (
            <p className="pr-2.5 pb-1.5 pl-8.5 text-meta text-muted-foreground">
              {why}
            </p>
          ))}
        <DropdownMenuSeparator />
        <DropdownMenuItem
          className="justify-between text-meta text-muted-foreground"
          disabled={!onSettings}
          onClick={onSettings}
        >
          <span>{usualWords(usual, name)}</span>
          {onSettings && <span className="shrink-0">Project settings…</span>}
        </DropdownMenuItem>
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  )
}
