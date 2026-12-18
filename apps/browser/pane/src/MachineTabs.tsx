/**
 * The Project's tabs on its machine, as a browser Pane offers them: the
 * new-tab button's menu on a desktop (#2739), and the sheet a phone's
 * count opens. Each tab is shown by a click and closed on its machine.
 */
import type { ProjectId } from "@banda/contract"
import type { SeenTab } from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@banda/ui/components/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@banda/ui/components/dropdown-menu"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { cn } from "@banda/ui/lib/utils"
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  ChevronDownIcon,
  GlobeIcon,
  PlusIcon,
  RotateCwIcon,
  XIcon,
} from "lucide-react"
import type { Named, TabsProps } from "./BrowserPane"
import { actionOf } from "./keys"
import { titleOf } from "./tabs"
import { PageIcon } from "./TabsInView"
import { useProjectName } from "./threads"

/**
 * The new-tab button. Where the Pane holds tabs of this device it opens
 * one, and where it holds none, one on the Project's machine. Where it
 * may open one on that machine, a chevron beside it offers both (slice 3,
 * pick 1), and lists the Project's tabs there: each shown by a click, and
 * closed on its machine by its button (#2739), as a phone's sheet does.
 */
export function NewTab({
  onNew,
  onThere,
  onWatch,
  onCloseThere,
  machine,
  there = [],
}: Pick<
  TabsProps,
  "onNew" | "onThere" | "onWatch" | "onCloseThere" | "machine" | "there"
>) {
  const key = useKeyLabel()
  const name = machine?.name ?? "its machine"
  const newThere = `New tab on ${name}`
  if (!onNew && !onThere) return null
  const title = onNew ? key(actionOf("tab-new"), "New tab") : newThere
  return (
    <span className="flex shrink-0 items-center">
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={onNew ? "New tab" : newThere}
        title={title}
        onClick={onNew || onThere || undefined}
      >
        <PlusIcon />
      </Button>
      {onThere && (onNew || there.length > 0) && (
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                variant="ghost"
                size="icon-xs"
                aria-label="Where to open a tab"
                title="Where to open a tab"
                className="w-4"
              />
            }
          >
            <ChevronDownIcon />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="w-64">
            {onNew && (
              <DropdownMenuItem onClick={onNew}>
                <GlobeIcon />
                New tab
                <DropdownMenuShortcut>
                  {key(actionOf("tab-new"))}
                </DropdownMenuShortcut>
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onClick={onThere}>
              {machine ? <MachineIcon icon={machine.icon} size={14} /> : null}
              {newThere}
            </DropdownMenuItem>
            {there.length > 0 && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  <DropdownMenuLabel>Tabs on {name}</DropdownMenuLabel>
                  {there.map((each) => {
                    const words = titleOf(each)
                    return (
                      <div key={each.id} className="flex items-center">
                        <DropdownMenuItem
                          className="min-w-0 flex-1"
                          onClick={() => onWatch(each.id, each.url)}
                        >
                          <PageIcon icon={each.icon} />
                          <span className="truncate">{words}</span>
                        </DropdownMenuItem>
                        {!each.driven && (
                          <Button
                            variant="ghost"
                            size="icon-xs"
                            aria-label={`Close ${words} on ${name}`}
                            title={`Close tab on ${name}`}
                            onClick={() => onCloseThere(each.id)}
                          >
                            <XIcon />
                          </Button>
                        )}
                      </div>
                    )
                  })}
                </DropdownMenuGroup>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </span>
  )
}

/**
 * What a phone's count of the machine's tabs opens (slice 3): back,
 * forward and reload for the shown tab; the Project's tabs on the
 * machine, each shown by a tap and closed there by its button; and a new
 * tab there. A phone's row has no place for them.
 */
export function MachineSheet({
  open,
  onOpen,
  there,
  project,
  machine,
  shown,
  live,
  nowhere,
  onGo,
  onWatch,
  onClose,
  onThere,
}: {
  open: boolean
  onOpen: (open: boolean) => void
  /** The Project's tabs on its machine. */
  there: readonly SeenTab[]
  project: ProjectId
  machine: Named | undefined
  /** The machine's tab the Pane shows. */
  shown: number
  live: boolean
  /** Where the tab's history goes nowhere: its button is dimmed. */
  nowhere: (to: string) => boolean
  onGo: (to: "back" | "forward" | "reload") => void
  onWatch: (machine: number, url?: string) => void
  onClose: (machine: number) => void
  onThere: (() => void) | false
}) {
  const name = machine?.name ?? "its machine"
  const projectName = useProjectName(project)
  const then = (run: () => void) => () => {
    onOpen(false)
    run()
  }
  return (
    <Dialog open={open} onOpenChange={onOpen}>
      <DialogContent
        showCloseButton={false}
        className="top-auto bottom-0 left-0 max-w-full translate-x-0 translate-y-0 gap-2 rounded-b-none p-2"
      >
        <DialogTitle className="sr-only">Tabs on {name}</DialogTitle>
        <div className="flex justify-around">
          {GOES.map(([to, words, Icon]) => (
            <Button
              key={to}
              variant="ghost"
              size="icon"
              aria-label={words}
              disabled={!live || nowhere(to)}
              onClick={then(() => onGo(to))}
            >
              <Icon />
            </Button>
          ))}
        </div>
        <DialogDescription className="px-2 text-meta">
          Tabs on {name}
          {projectName && ` · ${projectName}`}
        </DialogDescription>
        <ul className="flex max-h-60 flex-col gap-0.5 overflow-y-auto">
          {there.map((each) => {
            const words = titleOf(each)
            return (
              <li
                key={each.id}
                className={cn(
                  "flex items-center gap-1 rounded-control pr-1",
                  each.id === shown && "bg-muted"
                )}
              >
                <button
                  type="button"
                  onClick={then(() => onWatch(each.id, each.url))}
                  className="flex h-10 min-w-0 flex-1 items-center gap-2 px-2 text-left text-ui"
                >
                  <PageIcon icon={each.icon} />
                  <span className="min-w-0 flex-1 truncate">{words}</span>
                </button>
                {!each.driven && (
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={`Close ${words} on ${name}`}
                    onClick={() => onClose(each.id)}
                  >
                    <XIcon />
                  </Button>
                )}
              </li>
            )
          })}
        </ul>
        {onThere && (
          <div className="flex justify-end border-t pt-2">
            <Button variant="ghost" onClick={then(onThere)}>
              <PlusIcon />
              New tab on {name}
            </Button>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}

/** Where a phone's sheet takes the shown tab. */
const GOES = [
  ["back", "Back", ArrowLeftIcon],
  ["forward", "Forward", ArrowRightIcon],
  ["reload", "Reload", RotateCwIcon],
] as const
