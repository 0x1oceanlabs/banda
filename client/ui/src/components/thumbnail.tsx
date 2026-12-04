import { mergeProps } from "@base-ui/react/merge-props"
import { useRender } from "@base-ui/react/use-render"
import { cn } from "../lib/utils"
import { XIcon } from "lucide-react"

/** The two sizes of one family a picture shows at (ADR 0058): `sm`, 64,
 * while it waits to go, in the composer, where it only says what the
 * message carries and keeps the box a box; `lg`, 96, once it is in the
 * Thread, where it is content to look at. Both on the 16px step, half as
 * big again, with the same corner and ring, so a picture reads as the
 * same one at two distances. `wide`, 220 across and as tall as the
 * picture is, up to 220, where a longer one shows its top, with a card's
 * corner: what an Agent saw, as a screen, shown to be read (ADR 0155,
 * decision 5); until the picture is read, it keeps a screen's shape. */
const SIZES = {
  sm: "size-16",
  lg: "size-24",
  wide: "max-h-55 w-55 max-w-full rounded-card not-has-[img]:aspect-video *:data-[slot=thumbnail-image]:aspect-[auto_16/9] *:data-[slot=thumbnail-image]:h-auto",
}

/** A small picture in a frame: an image waiting to be sent, or one a
 * message carries. Holds a `ThumbnailImage`, and maybe a
 * `ThumbnailRemove` or a `ThumbnailBusy` while it loads. Rendered as a
 * button, it opens the picture. */
function Thumbnail({
  className,
  render,
  size = "sm",
  ...props
}: useRender.ComponentProps<"div"> & { size?: keyof typeof SIZES }) {
  return useRender({
    defaultTagName: "div",
    props: mergeProps<"div">(
      {
        className: cn(
          "group/thumbnail relative block shrink-0 overflow-hidden rounded-control bg-muted ring-1 ring-foreground/10 outline-none focus-visible:ring-2 focus-visible:ring-ring",
          SIZES[size],
          className
        ),
      },
      props
    ),
    render,
    state: { slot: "thumbnail" },
  })
}

function ThumbnailImage({
  className,
  alt,
  ...props
}: React.ComponentProps<"img">) {
  return (
    <img
      data-slot="thumbnail-image"
      alt={alt}
      className={cn("size-full object-cover", className)}
      {...props}
    />
  )
}

/** Takes the picture away; shows on hover and on focus. */
function ThumbnailRemove({
  className,
  ...props
}: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      data-slot="thumbnail-remove"
      className={cn(
        "absolute top-0.5 right-0.5 flex size-5 items-center justify-center rounded-full bg-popover text-popover-foreground opacity-0 shadow-float ring-1 ring-foreground/10 transition-opacity outline-none group-hover/thumbnail:opacity-100 focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring [&_svg]:size-3",
        className
      )}
      {...props}
    >
      <XIcon />
    </button>
  )
}

/** Covers the picture while it is busy, such as being added. */
function ThumbnailBusy({ className, ...props }: React.ComponentProps<"span">) {
  return (
    <span
      data-slot="thumbnail-busy"
      className={cn(
        "absolute inset-0 flex items-center justify-center bg-background/60",
        className
      )}
      {...props}
    />
  )
}

export { Thumbnail, ThumbnailBusy, ThumbnailImage, ThumbnailRemove }
