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

/** A card's lines as the new window offers them (Roma, 2026-12-18;
 * #4241): by its section, or one or two everywhere, as its view menu
 * does; three, which the old window may have written, stands as two. */
export const LinesPerCard: CustomRow = ({ row, setting, set }) => {
  const shown = setting?.value === 3 ? 2 : setting?.value
  return (
    <Choice
      label={row.title}
      options={[
        { value: "section", title: "By section" },
        { value: 1, title: "1" },
        { value: 2, title: "2" },
      ]}
      value={shown}
      onPick={(picked) => {
        if (picked !== shown) set(tomlOf(picked))
      }}
    />
  )
}
