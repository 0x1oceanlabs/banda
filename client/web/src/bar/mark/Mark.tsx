/**
 * The Mark: Banda's sign at the Bar's left edge, as the Apple menu stands
 * (ADR 0098, decisions 18, 21 and 22).
 *
 *   in    engine     this machine's engine: whether it answers
 *         calls      what the modules' work calls the Person for
 *                    (`barAttention`, the Window's stores)
 *         projects   this machine's: one that waits in Your turn calls
 *                    too (`useProjectsMark`; ADR 0161, decision 6)
 *         Quiet      whether the Person put calls off (`useQuiet`)
 *         hosts      the machines, for one away with Agents at work
 *   draws the Mark alone, in the loudest state of the work, and a crossed
 *         bell while Quiet is on; who waits and who works the sidebar's
 *         counts say, in the Bar's middle (decision 22, as amended). Its
 *         lower tile is Banda Dev's orange, a checkout's yellow, as the
 *         engine says which Banda it is (ADR 0141, decision 5)
 *   runs  `sidebar.toggle` on the Mark: a click shows or hides the
 *         sidebar, as Alt+A does (decision 21, as amended)
 *   says  in its name what it shows, "Banda: Asks you, Quiet on", and
 *         which machine is away with Agents at work: then it sleeps,
 *         offline (decision 18)
 */
import type { Channel, Engine, ProjectSummary, Status } from "@banda/contract"
import {
  BandaMark,
  loudest,
  MARK_WORDS,
  type MarkState,
} from "@banda/ui/components/banda-mark"
import { Button } from "@banda/ui/components/button"
import {
  keyNamed,
  namedIn,
  type Shown,
  useHosts,
  useRun,
} from "@banda/core/react"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { useChannel, useStatus } from "@banda/ui/hooks/use-status"
import type { Lists } from "@banda/ui/pane"
import { awayAtWork } from "@banda/ui/status"
import { BellOffIcon } from "lucide-react"
import { useCallback } from "react"
import { useQuiet } from "../../calls/quiet"
import {
  barAttention,
  useCalls,
  useItems,
  useLaterClock,
} from "../../calls/stores"
import { useProjectsMark } from "../../sidebar"

export function Mark({
  engine,
  projects,
}: {
  engine: Engine
  projects: readonly ProjectSummary[]
}) {
  const status = useStatus(engine)
  const channel = useChannel(engine)
  const keyFor = useKeyLabel()
  const run = useRun()
  const attention = useCalls(barAttention)
  const waiting = useProjectsMark(projects)
  const mark = loudest([attention.mark, waiting, markOf(status)])
  const quiet = useQuiet() !== "off"
  const away = useAwayAtWork()
  const words = logoWords(
    mark,
    quiet,
    status.state === "open" ? away : undefined
  )
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={logoName(words)}
      title={`${keyFor("sidebar.toggle", "Sidebar")}${words && ` · ${words}`}`}
      className="relative"
      // The new window's hidden sidebar slides out from it (`next/Side.tsx`).
      data-logo=""
      onClick={() => run("sidebar.toggle")}
    >
      <BandaMark state={mark} tile={tileOf(channel)} className="size-5" />
      {/* Quiet (ADR 0098, decision 21): at the prototype's corner. */}
      {quiet && (
        <BellOffIcon
          aria-hidden
          data-quiet
          className="absolute -right-1 -bottom-1 size-2.5 text-muted-foreground transition-opacity duration-(--dur-fast) ease-(--ease) starting:opacity-0"
        />
      )}
    </Button>
  )
}

/** The class of the logo's lower tile of each Banda with a colour of its
 * own (ADR 0141, decision 5): Banda's is the text's. */
export const tileOf = (channel: Channel | undefined): string | undefined =>
  channel && TILES[channel]

/** Each Banda's tile, so a channel the contract gains is named here. */
const TILES: Readonly<Record<Channel, string | undefined>> = {
  stable: undefined,
  dev: "fill-channel-dev",
  local: "fill-channel-local",
}

/**
 * What the Mark says after its name (ADR 0098, decision 22, as amended):
 * the state it shows, "Asks you" or "Offline", or which machine is away
 * while its Agents were at work (`away`, decision 18); and "Quiet on"
 * while Quiet is on. Nothing, with nothing to say.
 */
export function logoWords(
  mark: MarkState,
  quiet: boolean,
  away?: string
): string {
  return [
    ...(mark === "rest" ? [] : [away ?? MARK_WORDS[mark]]),
    ...(quiet ? ["Quiet on"] : []),
  ].join(", ")
}

/** The Mark's name: "Banda: Asks you, Quiet on", or "Banda". */
export const logoName = (words: string): string =>
  words ? `Banda: ${words}` : "Banda"

/** Which other machines out of reach had Agents at work, as the Mark's
 * name says them: "arc is away with Agents at work"; none while none. */
function useAwayAtWork(): string | undefined {
  const now = useLaterClock()
  const hosts = useHosts()
  const said = useItems(
    useCallback((lists: Lists) => awayNames(lists, now, hosts), [now, hosts])
  )
  return said || undefined
}

function awayNames(lists: Lists, now: number, hosts: readonly Shown[]): string {
  const names = [...awayAtWork(lists, now).keys()].map(
    (key) => namedIn(hosts, key, keyNamed).name
  )
  if (names.length === 0) return ""
  return `${names.join(", ")} ${names.length === 1 ? "is" : "are"} away with Agents at work`
}

/** The Mark sleeps while the engine does not answer, and fails if it
 * refused. */
function markOf(status: Status): MarkState {
  if (status.state === "open") return "rest"
  return status.state === "refused" ? "failed" : "offline"
}
