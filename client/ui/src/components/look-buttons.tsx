import { Maximize2Icon, PanelRightIcon } from "lucide-react"
import { Button } from "./button"

/**
 * The two ways a block of a reply opens larger (ADR 0193): Quick Look,
 * over the desk, and Open as Pane, kept beside. A table, a diagram and a
 * Visual show them above themselves, always.
 */
export function LookButtons({ open }: { open: (keep?: boolean) => void }) {
  return (
    <>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label="Quick Look"
        title="Quick Look"
        onClick={() => open()}
      >
        <Maximize2Icon />
      </Button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label="Open as Pane"
        title="Open as Pane"
        onClick={() => open(true)}
      >
        <PanelRightIcon />
      </Button>
    </>
  )
}
