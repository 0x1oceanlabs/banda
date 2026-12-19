/**
 * A word or a count, set apart: shadcn/ui's, with the kit's chips beside
 * its own (#4361). A chip that acts renders a button, `render={<button />}`,
 * and takes a hover and a focus ring.
 */
import { mergeProps } from "@base-ui/react/merge-props"
import { useRender } from "@base-ui/react/use-render"
import { cva, type VariantProps } from "class-variance-authority"
import { cn } from "../lib/utils"

/** The kit's `.b-chip`: 22 px, the small radius, meta, its icon at 13 and
 * 5 from its words. Nothing in it is cut: a truncated word truncates
 * itself, and a sign's corner stands past its edge. */
const CHIP =
  "h-5.5 gap-1.25 overflow-visible rounded-small px-2 text-meta font-normal [&>svg]:size-3.25 [&>svg]:shrink-0 [&>svg]:text-muted-foreground"

const badgeVariants = cva(
  "inline-flex h-5 w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-full border border-transparent px-2 text-small font-medium whitespace-nowrap outline-none focus-visible:ring-3 focus-visible:ring-ring/50 [&>svg]:pointer-events-none [&>svg]:size-3",
  {
    variants: {
      variant: {
        default: "bg-primary text-primary-foreground",
        secondary: "bg-secondary text-secondary-foreground",
        destructive: "bg-destructive/10 text-destructive",
        outline: "border-border text-muted-foreground",
        /** A thing named in a line: the raised fill, the text's colour. */
        chip: `${CHIP} bg-raised text-foreground [button&]:hover:bg-foreground/10`,
        /** A chip that only says where: a line and no fill (a Project). */
        quiet: `${CHIP} border-border text-muted-foreground [button&]:hover:text-foreground`,
        /** A chip with round ends that floats over a Pane: the tile's fill
         * and a line, so it reads over whatever is under it. */
        pill: `${CHIP} rounded-full border-border bg-tile text-muted-foreground`,
        /** The kit's `.b-tag`: a word that says how a thing stands. */
        tag: "h-4.5 rounded-small bg-raised px-1.5 text-muted-foreground",
        /** A count on a mark: 16 px, the text's colour turned over. */
        count:
          "h-4 min-w-4 bg-foreground px-1 font-semibold text-background tabular-nums",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  }
)

function Badge({
  className,
  variant = "default",
  render,
  ...props
}: useRender.ComponentProps<"span"> & VariantProps<typeof badgeVariants>) {
  return useRender({
    defaultTagName: "span",
    props: mergeProps<"span">(
      { className: cn(badgeVariants({ variant }), className) },
      props
    ),
    render,
    state: { slot: "badge", variant },
  })
}

export { Badge, badgeVariants }
