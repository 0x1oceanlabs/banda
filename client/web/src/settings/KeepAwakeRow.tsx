/**
 * This machine kept awake by the Person's hand, in Settings → Machines
 * (#3074): off, or for how long, `awake-until` in its machine.toml as the
 * look reads it, so what another window or the file itself says shows
 * here too, and a time that ends shows as off.
 */
import type { Setting } from "@banda/contract/settings"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@banda/ui/components/select"
import { RowFrame } from "@banda/ui/components/setting-row"
import { useMinute } from "@banda/ui/hooks/use-now"
import { useCallback, useRef, useState } from "react"
import {
  AWAKE_UNTIL,
  type ByHand,
  byHandChoices,
  byHandOf,
  byHandPicked,
  byHandValue,
} from "../machines/by-hand"
import { withRefused } from "./machine-settings"

/** Until when this machine is kept awake by hand at `now`, as its file
 * says (`setting`, as the look reads it), or as the Person last picked
 * (`picked`) until the file is heard again: the look heard again says the
 * file afresh. The row here, the cup on the Bar and
 * the Banda menu's switch keep it so. */
export function useByHand(setting: Setting | undefined, now: number) {
  const [picked, setPicked] = useState<{ to: unknown; by: ByHand }>()
  const said =
    picked && picked.to === setting ? byHandValue(picked.by) : setting?.value
  return {
    by: byHandOf(said, now),
    picked: useCallback(
      (by: ByHand) => setPicked({ to: setting, by }),
      [setting]
    ),
  }
}

export function KeepAwakeRow({
  name,
  system,
  setting,
  busy,
  refused,
  onPick,
}: {
  /** The machine's. */
  name: string
  /** As its engine says it: "Windows 11 Pro". */
  system?: string
  /** The key as the look reads it. */
  setting: Setting | undefined
  busy: boolean
  /** Why the Person may not change it, as its engine says. */
  refused?: string
  /** Writes what the key takes; none takes its line out. Whether it was
   * written. */
  onPick: (value: string | null) => Promise<boolean | undefined>
}) {
  const now = useMinute()
  const { by, picked } = useByHand(setting, now)
  // A key is down on the select's button.
  const typing = useRef(false)
  const choices = byHandChoices(by, now)
  const stands = choices.find((one) => one.by === by)!
  const held = !/^Windows\b/.test(system ?? "")
  return (
    <RowFrame
      dataKey={AWAKE_UNTIL}
      title="Keep awake"
      about={withRefused(
        held
          ? `${name} does not sleep by itself until the time you pick, whether Agents work or not. Its screen sleeps as usual.`
          : "Not on Windows yet.",
        refused
      )}
    >
      {refused ? (
        <span className="text-meta text-muted-foreground">{stands.words}</span>
      ) : (
        <Select
          value={stands.id}
          disabled={!held}
          // Not disabled while it is written, which would lose the focus.
          readOnly={busy}
          onValueChange={(id, { reason }) => {
            // An item gone from the list, as a time's once it is past, is
            // no pick of the Person's, though the select says it as it
            // says one typed on its button: only that one is taken.
            if (reason === "none" && !typing.current) return
            const to = byHandPicked(id, by)
            if (to === undefined) return
            void onPick(byHandValue(to)).then((done) => done && picked(to))
          }}
        >
          <SelectTrigger
            size="sm"
            // Before the select's own, which picks what is typed.
            onKeyDownCapture={() => (typing.current = true)}
            onKeyUp={() => (typing.current = false)}
            onBlur={() => (typing.current = false)}
            aria-label={`Keep ${name} awake`}
            className="min-w-28"
          >
            <SelectValue>{stands.words}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            {choices.map((one) => (
              <SelectItem key={one.id} value={one.id}>
                {one.words}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )}
    </RowFrame>
  )
}
