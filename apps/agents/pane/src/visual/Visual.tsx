/**
 * A Visual in its Thread (ADR 0037): the Agent's page in its Frame, with
 * its title under it. Its buttons above it, always shown, open it larger
 * as a reply's table and diagram do (ADR 0193; #3636): in Quick Look, or
 * as a Pane of its own (decision 6), where it zooms.
 */
import { LookButtons } from "@banda/ui/components/look-buttons"
import { type VisualArgs, VisualFrame, type VisualPlace } from "./Frame"

/** A Visual in its Thread, with its title under it and, above the page,
 * the ways to open it larger. */
export function Visual({
  place,
  visual,
  onOpen,
}: {
  place: VisualPlace
  visual: VisualArgs
  /** Opens it in Quick Look, or with `keep` as a Pane beside. */
  onOpen: (keep?: boolean) => void
}) {
  return (
    <figure>
      <div className="mb-1 flex justify-end gap-0.5">
        <LookButtons open={onOpen} />
      </div>
      <VisualFrame
        place={place}
        {...visual}
        // The page's own gutter sits in the Thread's margin.
        className="-mx-2"
      />
      <figcaption className="mt-1.5 text-meta text-muted-foreground">
        {visual.title}
      </figcaption>
    </figure>
  )
}
