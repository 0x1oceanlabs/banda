/**
 * The sidebar list's counts in the bar's middle (ADR 0035): who waits for
 * the Person and who works, each by its mark, as `[bar]` in `sidebar.toml`
 * says. A click opens the small inbox under them (`SmallInbox`, ADR 0098,
 * decision 22, as amended). While the Sidebar is hidden they name the
 * Thread the Pane in focus shows, an Agent's (ADR 0065, decision 9). What
 * it counts it reads from what the sidebar draws, so the two never
 * differ, and where the Person is from Here.
 *
 *   in    drawn      what the sidebar draws (`useDrawn`): each count,
 *                    how many work, whether all is calm
 *         lists      what every App lists, for the Thread in focus
 *         Here       whether the Sidebar shows, and the Project and the
 *                    one thing the Pane in focus shows (`useHere`)
 *         settings   `sidebar.toml`'s `[bar]`: what it counts, when it
 *                    shows, colour, words and what shows with nothing
 *                    to count (`useLookSidebar`)
 *   draws nothing where `[bar]`'s `show` says not to; with nothing to
 *         count, the calm Mark, or nothing; else each count's Mark, its
 *         number and its words, after the title of the Agent's Thread
 *         the Pane in focus shows while the Sidebar is hidden. A click
 *         opens the small inbox, Your turn in the sidebar's cards; while
 *         the Sidebar shows, its list takes the focus
 *   runs  what the small inbox's cards and its "7 at work ›" run
 */
import type { ProjectSummary } from "@banda/contract"
import type { Count } from "@banda/contract/sidebar"
import {
  BandaMark,
  type MarkState,
  toneOf,
  works,
} from "@banda/ui/components/banda-mark"
import { type Here, useHere } from "@banda/core/react"
import { cn } from "@banda/ui/lib/utils"
import type { Widget, WidgetProps } from "@banda/ui/module"
import type { Lists } from "@banda/ui/pane"
import { LoaderCircleIcon } from "lucide-react"
import { useMemo, useState } from "react"
import { useLookSidebar } from "../../look"
import { SmallInbox } from "./SmallInbox"
import type { SidebarInput } from "../model/drawn"
import { useDrawn } from "../list/useOrdered"

/** Each count's words, after its number: the sidebar's own, its Your
 * turn and "7 at work" (ADR 0098), as the bar's count says them. */
const WORDS: Record<Count, string> = {
  asking: "ask you",
  done: "done",
  waiting: "your turn",
  working: "at work",
}

/** A count's colour, by its loudest mark: work is muted; what calls is in
 * its colour, or the text's. */
function colourOf(mark: MarkState, color: boolean): string {
  if (works(mark)) return "text-muted-foreground"
  return (color && toneOf(mark)) || "text-foreground"
}

/** Whether the Sidebar shows: with it, the counts say the same. */
const sidebarOf = (here: Here) => here.sidebar
/** The title of the Agent's Thread the Pane in focus shows, of what
 * every App `lists`: a word, so a move of the focus that keeps it, or
 * between Panes that show none, as two terminals, draws the counts not. */
const aheadOf =
  (lists: Lists) =>
  (here: Here): string | undefined => {
    const pane = here.pane
    if (pane?.subject === undefined) return undefined
    const row = lists[pane.project]?.find((one) => one.id === pane.subject)
    return row?.agent !== undefined ? row.title : undefined
  }

/** The sidebar's Inbox, as the counts read it: whatever tab the list
 * shows, its counts are the same. */
const INBOX: SidebarInput["view"] = { tab: "inbox" }

/** How many call the Person, as Your turn's head in the Inbox says it:
 * a phone's way back to the list says it beside its chevron (SE6). */
export function useYourTurn(projects: readonly ProjectSummary[]): number {
  return useDrawn(projects, useLookSidebar(), INBOX).drawn.yours
}

/** The counts, as the top of this file says. */
function Counts({ engine, projects }: WidgetProps) {
  const sidebarShown = useHere(sidebarOf)
  const look = useLookSidebar()
  // What the sidebar draws says the counts, so they say what it says.
  const { drawn, lists } = useDrawn(projects, look, INBOX)
  const settings = look.bar
  // The counts in `[bar] counts`' order; a count of none is left out.
  const tallies = settings.counts.flatMap((count) =>
    drawn.counts[count].count > 0 ? [{ of: count, ...drawn.counts[count] }] : []
  )
  // How many work, for the small inbox's way to Working, whatever the
  // bar counts.
  const working = drawn.tabs.working.count
  const shows =
    settings.show === "always" || (settings.show === "closed" && !sidebarShown)
  // A title appears only beside counts. With nothing to count, moving
  // in and out of the Agent leaves the calm Mark alone.
  const title = shows && !sidebarShown && tallies.length > 0
  const ahead = useHere(
    useMemo(() => (title ? aheadOf(lists) : () => undefined), [title, lists])
  )
  if (!shows) return null
  if (tallies.length === 0) {
    if (settings.empty === "hide" || !drawn.calm) return null
    // The calm square, where the counts come.
    return (
      <span className="flex h-6 items-center px-2">
        <BandaMark
          variant="agent"
          state="rest"
          playful={0}
          label="Nothing waits for you, nothing works"
          className="size-4 text-muted-foreground"
        />
      </span>
    )
  }
  const words = tallies.map((t) => `${t.count} ${WORDS[t.of]}`).join(" · ")
  return (
    <SmallInbox engine={engine} working={working} label={words}>
      {ahead !== undefined && (
        <span className="max-w-40 truncate border-r border-border pr-2.5 font-medium text-foreground">
          {ahead}
        </span>
      )}
      {tallies.map((t) => (
        <span
          key={t.of}
          className={cn(
            "flex items-center gap-1",
            colourOf(t.mark, settings.color)
          )}
        >
          <BandaMark
            variant="agent"
            state={t.mark}
            playful={0}
            tone={settings.color}
            className="size-4"
          />
          <Number value={t.count} />
          {settings.words && (
            <span className="font-normal text-muted-foreground">
              {WORDS[t.of]}
            </span>
          )}
        </span>
      ))}
    </SmallInbox>
  )
}

/** The counts' widget, the sidebar list's, which the window's own module
 * lists. */
export const countsWidget: Widget = {
  id: "sidebar.counts",
  name: "Agents",
  icon: LoaderCircleIcon,
  when: "shows while the sidebar is hidden",
  about:
    "Your turn and who is at work, by their marks; click for the small inbox, Your turn in the sidebar's cards.",
  settings: {
    file: "sidebar.toml",
    keys: ["bar.show", "bar.counts", "bar.color", "bar.words", "bar.empty"],
  },
  Widget: Counts,
  compact: true,
}

/** A number that rolls in from below as it grows, from above as it falls. */
function Number({ value }: { value: number }) {
  const [last, setLast] = useState({ value, from: "" })
  if (last.value !== value)
    setLast({ value, from: value > last.value ? "below" : "above" })
  const { from } = last
  return (
    <span className="inline-flex h-4 overflow-hidden">
      <span
        key={value}
        className={cn(
          "leading-4 motion-safe:duration-300",
          from && "motion-safe:animate-in motion-safe:fade-in-0",
          from === "below" && "motion-safe:slide-in-from-bottom-3",
          from === "above" && "motion-safe:slide-in-from-top-3"
        )}
      >
        {value}
      </span>
    </span>
  )
}
