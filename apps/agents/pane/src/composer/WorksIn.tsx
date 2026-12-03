/** Where a new Task works (ADR 0145, decision 1): its Project's folder,
 * or a Copy of its own. One quiet line under the start's phrase says
 * which, and is the button that changes it for this Task before it
 * starts (variant A of the mocks); once started, it stays. */
import type { Engine, ProjectId } from "@banda/contract"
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

/** What the Copy is, under its name in the menu. */
export const COPY_ABOUT =
  "It works apart, on a copy of the folder. You look at its changes, then take them or drop them."

/** What the folder is, under its name in the menu. */
export const FOLDER_ABOUT =
  "Its changes are in the folder at once, beside your own and other Tasks'."

/** The Project's folder, in words: "banda's folder", or "the Project's
 * folder" before its name is known. */
export function folderWords(name: string | undefined): string {
  const said = name?.trim()
  if (!said) return "the Project's folder"
  return `${said}${/s$/i.test(said) ? "'" : "'s"} folder`
}

/** What the line says: where this Task will work. */
export function worksWords(copy: boolean, name: string | undefined): string {
  return copy ? "Works in a copy of its own" : `Works in ${folderWords(name)}`
}

export function WorksIn({
  engine,
  project,
  copy,
  why,
  disabled,
  onChange,
}: {
  engine: Engine
  project: ProjectId
  /** It will work in a Copy of its own. */
  copy: boolean
  /** Why it cannot here, in the engine's words; none when it can. */
  why: string | undefined
  disabled: boolean
  onChange: (copy: boolean) => void
}) {
  const { listed } = useProjects(engine)
  const name =
    listed.state === "ready"
      ? listed.value.find((one) => one.id === project)?.name
      : undefined
  const folder = folderWords(name)
  const Icon = copy ? CopyIcon : FolderIcon
  return (
    <DropdownMenu>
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
                <span className="text-meta text-muted-foreground">
                  {why ?? COPY_ABOUT}
                </span>
              </span>
            </DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
