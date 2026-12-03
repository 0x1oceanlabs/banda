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
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { useProjects } from "@banda/ui/hooks/use-projects"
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

/**
 * Why a Copy of `project`'s folder cannot be made, as its engine says now
 * (`projects.may_copy`): asked as the line is drawn and again each time
 * its menu opens, never kept, as a first commit or a `git init` changes
 * it. None while it can, or while nobody knows yet. An engine that has no
 * such method is from before Copies, and would drop the choice unsaid.
 */
function useWhyNot(engine: Engine, project: ProjectId, open: boolean) {
  const [why, setWhy] = useState<string | undefined>(undefined)
  useEffect(() => {
    let current = true
    engine.call("projects.may_copy", { project }).then(
      (may) => current && setWhy(may.why),
      (refused: unknown) =>
        current &&
        setWhy(
          refused instanceof Refused && refused.refusal.code === "invalid"
            ? TOO_OLD
            : undefined
        )
    )
    return () => {
      current = false
    }
  }, [engine, project, open])
  return why
}

export function WorksIn({
  engine,
  project,
  copy,
  disabled,
  onChange,
}: {
  engine: Engine
  project: ProjectId
  /** It will work in a Copy of its own. */
  copy: boolean
  disabled: boolean
  onChange: (copy: boolean) => void
}) {
  const [open, setOpen] = useState(false)
  const why = useWhyNot(engine, project, open)
  const { listed } = useProjects(engine)
  const name =
    listed.state === "ready"
      ? listed.value.find((one) => one.id === project)?.name
      : undefined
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
            className="-mt-2 font-normal text-muted-foreground"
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
            onValueChange={(value) => onChange(value === "copy")}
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
          {why !== undefined && (
            <p className="px-2.5 pb-1.5 text-meta text-muted-foreground">
              {why}
            </p>
          )}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
