/**
 * Rows a section draws itself (ADR 0016, decision 4), where the schema
 * alone draws them less well: a sound to hear before it is chosen.
 */
import { Button } from "@banda/ui/components/button"
import { type Chime, player } from "@banda/ui/sound"
import { PlayIcon } from "lucide-react"
import { useLookSound } from "../look"
import type { CustomRow } from "@banda/ui/settings"
import { tomlOf } from "@banda/contract/settings"
import { Choice } from "@banda/ui/components/setting-row"

/** A call's sound, `sound.done`, as the schema draws it, and a button to
 * hear it; on `sound.family`, the family's `done`. */
export const PlaySound: CustomRow = ({ row, control }) => {
  const sound = useLookSound()
  const family = row.key === "sound.family"
  const chime = (family ? "done" : row.key.split(".")[1]) as Chime
  return (
    <div className="flex items-center gap-1">
      <Button
        variant="ghost"
        size="icon-sm"
        className="text-muted-foreground"
        aria-label={family ? "Play the sounds" : `Play ${chime}`}
        title="Hear it"
        onClick={() => player.play(chime, sound)}
      >
        <PlayIcon />
      </Button>
      {control}
    </div>
  )
}

/** The sidebar shows the default and a saved three as two (#4976).
 * A second pick can come before the first write shows here (#5129). */
export const LinesPerCard: CustomRow = ({ row, setting, set }) => (
  <Choice
    label={row.title}
    options={[{ value: 1 }, { value: 2 }]}
    value={setting?.value === 1 ? 1 : 2}
    onPick={(picked) => set(tomlOf(picked))}
  />
)
