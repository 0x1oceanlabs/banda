import { type Here, useHere, useRun } from "@banda/core/react"
import { ChevronRightIcon, SettingsIcon } from "lucide-react"

const nextOf = (here: Here) => here.next

/**
 * The end of the card a widget with settings opens (`Widget.settings`):
 * the way to them in Edit bar (#3926), so the Person learns that it has
 * some. The old window has no Edit bar, and none of this.
 */
export function WidgetFoot({
  widget,
  onLeave,
}: {
  /** The widget's id. */
  widget: string
  /** Takes the card away, as it goes. */
  onLeave: () => void
}) {
  const next = useHere(nextOf)
  const run = useRun()
  if (!next) return null
  return (
    <button
      type="button"
      onClick={() => {
        onLeave()
        run("bar.edit", { widget })
      }}
      className="mt-1 flex h-7 shrink-0 items-center gap-2 rounded-control px-2 text-left text-meta text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
    >
      <SettingsIcon aria-hidden className="size-3.5" />
      <span className="flex-1">Widget settings</span>
      <ChevronRightIcon aria-hidden className="size-3" />
    </button>
  )
}
