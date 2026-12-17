/**
 * This machine kept awake by the Person's hand, in Settings → Machines
 * (#3074): off, or for how long, `awake-until` in its machine.toml as the
 * look reads it, so what another window or the file itself says shows
 * here too, and a time that ends shows as off.
 */
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@banda/ui/components/select"
import { RowFrame } from "@banda/ui/components/setting-row"
import { useMinute } from "@banda/ui/hooks/use-now"
import {
  AWAKE_UNTIL,
  byHandChoices,
  byHandOf,
  byHandValue,
  byHandWords,
} from "../machines/by-hand"
import { withRefused } from "./machine-settings"

const OFF = { words: "Off", by: "off" } as const

export function KeepAwakeRow({
  name,
  said,
  busy,
  refused,
  onPick,
}: {
  /** The machine's. */
  name: string
  /** The key as the look reads it. */
  said: unknown
  busy: boolean
  /** Why the Person may not change it, as its engine says. */
  refused?: string
  /** What the key takes; none takes its line out. */
  onPick: (value: string | null) => void
}) {
  const now = useMinute()
  const by = byHandOf(said, now)
  const words = byHandWords(by, now)
  return (
    <RowFrame
      dataKey={AWAKE_UNTIL}
      title="Keep awake"
      about={withRefused(
        `By hand, ${name} does not sleep by itself until then, Agents or none. Its screen sleeps as usual.`,
        refused
      )}
    >
      {refused ? (
        <span className="text-meta text-muted-foreground">{words}</span>
      ) : (
        <Select
          value={words}
          disabled={busy}
          onValueChange={(picked) => {
            // From the moment it is picked.
            const choice = [OFF, ...byHandChoices(Date.now())].find(
              (one) => one.words === picked
            )
            if (choice) onPick(byHandValue(choice.by))
          }}
        >
          <SelectTrigger
            size="sm"
            aria-label={`Keep ${name} awake`}
            className="min-w-28"
          >
            <SelectValue>{words}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            {[OFF, ...byHandChoices(now)].map((one) => (
              <SelectItem key={one.words} value={one.words}>
                {one.words}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )}
    </RowFrame>
  )
}
