import type { ReactNode } from "react"
import { Choice, type Worded } from "@banda/ui/components/setting-row"
import type { JsonValue } from "@banda/contract"
import type { Sidebar } from "@banda/contract/sidebar"
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { Switch } from "@banda/ui/components/switch"
import { MENU_LABEL } from "@banda/ui/lib/menu-row"
import { ListFilterIcon } from "lucide-react"
import { useLookSidebar } from "../../look"
import { GROUP_WORDS } from "../model/settings"
import { writeSidebar } from "./write-setting"

type ViewRow = {
  label: string
  key: string
} & (
  | { options: Worded[]; value: (sidebar: Sidebar) => JsonValue }
  | { on: (sidebar: Sidebar) => boolean }
)

/** Inbox or Projects changes the layout alone. Both have the same cards. */
const ROWS: readonly ViewRow[] = [
  {
    label: "Layout",
    key: "group",
    options: Object.entries(GROUP_WORDS).map(([value, title]) => ({
      value,
      title,
    })),
    value: ({ group }) => group,
  },
  {
    label: "Card lines",
    key: "card",
    options: [{ value: 1 }, { value: 2 }],
    value: ({ card }) => (card === 1 ? 1 : 2),
  },
  {
    label: "Your turn first",
    key: "inbox.order",
    options: [{ value: "oldest" }, { value: "newest" }],
    value: (sidebar) => sidebar.inbox.order,
  },
  {
    label: "Show Arc's Tasks in the sidebar",
    key: "arcs.tasks",
    on: (sidebar) => sidebar.arcs.tasks,
  },
]

/** The sidebar's view, written through the settings owner. */
export function ViewMenu() {
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="View"
            title="View"
            className="text-muted-foreground"
          >
            <ListFilterIcon />
          </Button>
        }
      />
      <PopoverContent side="top" align="start" aria-label="View" variant="menu">
        <ViewRows sidebar={useLookSidebar()} />
      </PopoverContent>
    </Popover>
  )
}

// The look can still show the value a second pick returns to. Send both
// picks in order, as Settings does, even before the next read (#5129).
export function ViewRows({ sidebar }: { sidebar: Sidebar }) {
  return (
    <>
      <div className={MENU_LABEL}>View</div>
      {ROWS.map((row) => (
        <Line key={row.key} label={row.label}>
          {"on" in row ? (
            <Switch
              label={row.label}
              on={row.on(sidebar)}
              onChange={(next) => writeSidebar(row.key, next)}
            />
          ) : (
            <Choice
              label={row.label}
              options={row.options}
              value={row.value(sidebar)}
              onPick={(picked) => writeSidebar(row.key, picked)}
            />
          )}
        </Line>
      ))}
    </>
  )
}

/** One row of the view menu: its words on the left, its control on the
 * right. */
function Line({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-7.5 items-center justify-between gap-3 px-2">
      <span>{label}</span>
      {children}
    </div>
  )
}
