/** Where a new Task works (ADR 0145, decision 1): its Project's folder,
 * or a Copy of its own. One quiet line under the start's phrase says
 * which, and is the button that changes it for this Task before it
 * starts (variant A of the mocks); once started, it stays. */
import { type Engine, type ProjectId, Refused } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { NoHistory } from "@banda/ui/components/no-history"
import { useProjects } from "@banda/ui/hooks/use-projects"
import type { PaneProps } from "@banda/ui/pane"
import { setUpOf } from "@banda/ui/components/no-history"
import { ChevronDownIcon, CopyIcon, FolderIcon } from "lucide-react"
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

/** What the line says: where this Task will work. */
export function worksWords(copy: boolean, name: string | undefined): string {
  return copy ? "Works in a copy of its own" : `Works in ${folderWords(name)}`
}

/** What the menu's foot says: how the Project's new Tasks start. */
export function usualWords(usual: boolean, name: string | undefined): string {
  const of = name?.trim() ? `New Tasks in ${name.trim()}` : "New Tasks here"
  return `${of} start in ${usual ? "a copy" : "its folder"}`
}

/**
 * Why a Copy of `project`'s folder cannot be made, as its engine says now
 * (`projects.may_copy`): asked as the line is drawn and again each time
 * its menu opens, never kept, as a first commit or a `git init` changes
 * it. None while it can, or while nobody knows yet. An engine that has no
 * such method is from before Copies, and would drop the choice unsaid.
 * With it, whether it is as Git is not installed (`noGit`), which the
 * menu offers to set up (#3361).
 */
function useWhyNot(
  engine: Engine,
  project: ProjectId,
  open: boolean
): { why?: string; noGit: boolean } {
  // Set together, so a reason never shows with another's Set up.
  const [said, setSaid] = useState<{ why?: string; noGit: boolean }>({
    noGit: false,
  })
  useEffect(() => {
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
  }, [engine, project, open])
  return said
}

export function WorksIn({
  engine,
  project,
  copy: chosen,
  disabled,
  onChange,
  run,
  harness,
}: {
  engine: Engine
  project: ProjectId
  /** What its Person chose for it: a Copy of its own, or the folder;
   * neither, and its Project's settings say. */
  copy: boolean | undefined
  /** Runs what the menu opens: the Project's settings, where what its
   * new Tasks start in is set, and Agent setup, where Git is not
   * installed; none where no window runs actions. */
  run?: PaneProps<unknown>["run"]
  /** The entry the Task starts on, whose setup it opens. */
  harness?: string
  disabled: boolean
  /** What its Person chooses; none, as its Project's settings say. */
  onChange: (copy: boolean | undefined) => void
}) {
  const [open, setOpen] = useState(false)
  const { why, noGit } = useWhyNot(engine, project, open)
  const onSettings = run && (() => run("projects.settings", { project }))
  const setUp = setUpOf(run, project, harness)
  const { listed } = useProjects(engine)
  const its =
    listed.state === "ready"
      ? listed.value.find((one) => one.id === project)
      : undefined
  const name = its?.name
  // As its Project's new Tasks start, where a Copy can be made here.
  const usual = its?.starts_in_copy === true
  const copy = why === undefined && (chosen ?? usual)
  // A Copy chosen where none can be made now is taken back, so what the
  // line says is what the first message asks for.
  useEffect(() => {
    if (why !== undefined && chosen === true) onChange(undefined)
  }, [why, chosen, onChange])
  const folder = folderWords(name)
  const Icon = copy ? CopyIcon : FolderIcon
  return (
    <DropdownMenu open={open} onOpenChange={setOpen}>
      <DropdownMenuTrigger
        disabled={disabled}
        render={
          <Button
            type="button"
            variant="ghost"
            size="xs"
            className="font-normal text-muted-foreground"
            aria-label={worksWords(copy, name)}
          />
        }
      >
        <Icon />
        {worksWords(copy, name)}
        <ChevronDownIcon data-icon="inline-end" />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="bottom" className="w-80">
        <DropdownMenuGroup>
          <DropdownMenuLabel>This Task works in</DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={copy ? "copy" : "folder"}
            onValueChange={(value) => {
              const to = value === "copy"
              onChange(to === usual ? undefined : to)
            }}
          >
            <DropdownMenuRadioItem value="folder" closeOnClick>
              <FolderIcon />
              <span className="flex flex-col">
                <span className="font-medium">{folder}</span>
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
            (noGit ? (
              <NoHistory
                says={why}
                onSetUp={
                  // The menu goes first, so the sheet has the focus.
                  setUp &&
                  (() => {
                    setOpen(false)
                    setUp()
                  })
                }
                className="pr-1.5 pb-1.5 pl-2.5"
              />
            ) : (
              <p className="px-2.5 pb-1.5 text-meta text-muted-foreground">
                {why}
              </p>
            ))}
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          className="justify-between text-meta text-muted-foreground"
          disabled={!onSettings}
          onClick={onSettings}
        >
          <span>{usualWords(usual, name)}</span>
          {onSettings && <span>Project settings…</span>}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
