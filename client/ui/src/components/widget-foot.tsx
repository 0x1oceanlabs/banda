import { useRun } from "@banda/core/react"
import { Button } from "./button"
import { ChevronRightIcon, SettingsIcon } from "lucide-react"

type Way = {
  /** The widget's id. */
  widget: string
  /** Takes the card away, as it goes. */
  onLeave: () => void
}

function useSettings({ widget, onLeave }: Way) {
  const run = useRun()
  return () => {
    onLeave()
    run("bar.edit", { widget })
  }
}

/** The same way as `WidgetFoot`, an icon in a card's foot that says more. */
export function WidgetGear(props: Way) {
  const leave = useSettings(props)
  return (
    <Button
      size="icon-xs"
      variant="ghost"
      aria-label="Widget settings"
      title="Widget settings"
      onClick={leave}
    >
      <SettingsIcon />
    </Button>
  )
}

/**
 * The end of the card a widget with settings opens (`Widget.settings`):
 * the way to them in Edit bar (#3926), so the Person learns that it has
 * some.
 */
export function WidgetFoot(props: Way) {
  const leave = useSettings(props)
  return (
    <button
      type="button"
      onClick={leave}
      className="mt-1 flex h-7 shrink-0 items-center gap-2 rounded-control px-2 text-left text-meta text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
    >
      <SettingsIcon aria-hidden className="size-3.5" />
      <span className="flex-1">Widget settings</span>
      <ChevronRightIcon aria-hidden className="size-3" />
    </button>
  )
}
