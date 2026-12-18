import type { ReactNode } from "react"
import type { JsonValue } from "@banda/contract"
import type { Sidebar } from "@banda/contract/sidebar"
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import { Switch } from "@banda/ui/components/switch"
import { MENU_BUTTON, MENU_LABEL, MENU_SEPARATOR } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import { FileCogIcon, ListFilterIcon } from "lucide-react"
import { device } from "../../boot"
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

/** Your turn's order, in both windows' menus. */
const TURN: Choice = {
  label: "Your turn first",
  key: "inbox.order",
  options: [
    ["oldest", "Oldest"],
    ["newest", "Newest"],
  ],
  value: (sidebar) => sidebar.inbox.order,
}

/** The old window's choices, in the menu's order (ADR 0098, decisions 3,
 * 7 and 9): how the list is grouped, as it is drawn; how many lines a
 * card has, its 3 being by section, which it draws so and the new window
 * draws by place (#4241); and Your turn's order. */
export const CHOICES: readonly Choice[] = [
  {
    label: "Group by",
    key: "group",
    options: Object.entries(GROUP_WORDS),
    value: ({ group }) => group,
  },
  {
    label: "Card lines",
    key: "card",
    options: [
      ["section", "3"],
      [2, "2"],
      [1, "1"],
    ],
    value: ({ card }) => (card === 3 ? "section" : card),
  },
  TURN,
]

/** The old window's switches (decision 3). */
export const SWITCHES: readonly Toggle[] = [
  {
    label: "Open in the inbox",
    key: "inbox.open",
    on: (sidebar) => sidebar.inbox.open,
  },
  {
    label: "Working shelf in the inbox",
    key: "inbox.working",
    on: (sidebar) => sidebar.inbox.working,
  },
]

/** The new window's rows, what its list in sections reads (Roma,
 * 2026-12-18; #4241): Your turn's order, the Tasks an Arc leads, and a
 * card's lines, by its section or one or two everywhere, three being two
 * there. */
export const NEXT_ROWS: readonly (Choice | Toggle)[] = [
  TURN,
  {
    label: "Show Arc's Tasks in the sidebar",
    key: "arcs.tasks",
    on: (sidebar) => sidebar.arcs.tasks,
  },
  {
    label: "Card lines",
    key: "card",
    options: [
      ["section", "By section"],
      [1, "1"],
      [2, "2"],
    ],
    value: ({ card, bySection }) =>
      bySection ? "section" : card === 3 ? 2 : card,
  },
]

/**
 * The sidebar's view menu, in its foot (ADR 0098, decisions 7, 9 and 21):
 * how the list is grouped, how many lines a card has, Your turn's order,
 * and what the Inbox shows, each written into `sidebar.toml` by the
 * settings, whose look brings the list back so; and the file itself, in
 * the Person's editor. The new window's (`next`) has its own three rows,
 * and Settings holds the file.
 */
export function ViewMenu({ next = false }: { next?: boolean }) {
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
      <PopoverContent
        side="top"
        align="start"
        aria-label="View"
        className="w-80 gap-0 p-1"
      >
        <ViewRows sidebar={useLookSidebar()} next={next} />
      </PopoverContent>
    </Popover>
  )
}

/** The view menu's rows for `sidebar` as the look has it: the old
 * window's, or the new one's (`next`). */
export function ViewRows({
  sidebar,
  next = false,
}: {
  sidebar: Sidebar
  next?: boolean
}) {
  const row = (one: Choice | Toggle) =>
    "on" in one ? (
      <ToggleRow key={one.key} toggle={one} sidebar={sidebar} />
    ) : (
      <ChoiceRow key={one.key} choice={one} sidebar={sidebar} />
    )
  return (
    <>
      <div className={MENU_LABEL}>View</div>
      {next ? (
        NEXT_ROWS.map(row)
      ) : (
        <>
          {CHOICES.map(row)}
          <div role="separator" className={MENU_SEPARATOR} />
          {SWITCHES.map(row)}
          <div role="separator" className={MENU_SEPARATOR} />
          <button
            type="button"
            className={MENU_BUTTON}
            onClick={() => device.sidebar.edit()}
          >
            <FileCogIcon />
            Edit sidebar.toml
          </button>
        </>
      )}
    </>
  )
}

/** A choice's row: its options side by side, the one in force picked. */
function ChoiceRow({ choice, sidebar }: { choice: Choice; sidebar: Sidebar }) {
  const { label, key, options, value } = choice
  return (
    <Line label={label}>
      <div
        role="radiogroup"
        aria-label={label}
        className="inline-flex shrink-0 rounded-control bg-muted p-0.5"
      >
        {options.map(([option, words]) => {
          const picked = option === value(sidebar)
          return (
            <button
              key={words}
              type="button"
              role="radio"
              aria-checked={picked}
              className={cn(
                "h-6 rounded-control px-2 text-meta outline-none focus-visible:ring-2 focus-visible:ring-ring/50",
                picked
                  ? "bg-background text-foreground"
                  : "text-muted-foreground hover:text-foreground"
              )}
              onClick={() => {
                if (!picked) writeSidebar(key, option)
              }}
            >
              {words}
            </button>
          )
        })}
      </div>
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
