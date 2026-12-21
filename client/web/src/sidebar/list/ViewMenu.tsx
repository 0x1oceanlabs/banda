import type { ReactNode } from "react"
import { Segment, Segments } from "@banda/ui/components/segments"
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

/** A choice of the view, a key of `sidebar.toml`, its options in words. */
type Choice = {
  label: string
  key: string
  options: readonly (readonly [JsonValue, string])[]
  value: (sidebar: Sidebar) => JsonValue
}

/** A switch of the view, a key of `sidebar.toml` (decision 3). */
type Toggle = {
  label: string
  key: string
  on: (sidebar: Sidebar) => boolean
}

/** The order of Your turn. */
const TURN: Choice = {
  label: "Your turn first",
  key: "inbox.order",
  options: [
    ["oldest", "Oldest"],
    ["newest", "Newest"],
  ],
  value: (sidebar) => sidebar.inbox.order,
}

/** Inbox or Projects changes the layout alone. Both have the same cards. */
const ROWS: readonly (Choice | Toggle)[] = [
  {
    label: "Layout",
    key: "group",
    options: Object.entries(GROUP_WORDS),
    value: ({ group }) => group,
  },
  {
    label: "Card lines",
    key: "card",
    options: [
      [1, "1"],
      [2, "2"],
    ],
    value: ({ card }) => (card === 1 ? 1 : 2),
  },
  TURN,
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

export function ViewRows({ sidebar }: { sidebar: Sidebar }) {
  const row = (one: Choice | Toggle) =>
    "on" in one ? (
      <ToggleRow key={one.key} toggle={one} sidebar={sidebar} />
    ) : (
      <ChoiceRow key={one.key} choice={one} sidebar={sidebar} />
    )
  return (
    <>
      <div className={MENU_LABEL}>View</div>
      {ROWS.map(row)}
    </>
  )
}

/** A choice's row: its options side by side, the one in force picked. */
function ChoiceRow({ choice, sidebar }: { choice: Choice; sidebar: Sidebar }) {
  const { label, key, options, value } = choice
  return (
    <Line label={label}>
      <Segments aria-label={label}>
        {options.map(([option, words]) => {
          const picked = option === value(sidebar)
          return (
            <Segment
              key={words}
              checked={picked}
              onClick={() => {
                if (!picked) writeSidebar(key, option)
              }}
            >
              {words}
            </Segment>
          )
        })}
      </Segments>
    </Line>
  )
}

/** A switch's row. */
function ToggleRow({ toggle, sidebar }: { toggle: Toggle; sidebar: Sidebar }) {
  const { label, key, on } = toggle
  return (
    <Line label={label}>
      <Switch
        label={label}
        on={on(sidebar)}
        onChange={(next) => writeSidebar(key, next)}
      />
    </Line>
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
