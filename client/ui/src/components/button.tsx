import { useCallback, useLayoutEffect, useRef } from "react"
import { Button as ButtonPrimitive } from "@base-ui/react/button"
import { cva, type VariantProps } from "class-variance-authority"
import { cn } from "../lib/utils"
import { TIP_ATTRIBUTE } from "./tooltip"

const buttonVariants = cva(
  "group/button inline-flex shrink-0 items-center justify-center rounded-control border border-transparent bg-clip-padding text-ui font-medium whitespace-nowrap transition-all outline-none select-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 active:not-aria-[haspopup]:translate-y-px disabled:pointer-events-none disabled:opacity-50 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40 [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
  {
    variants: {
      variant: {
        default: "bg-primary text-primary-foreground hover:bg-primary/90",
        outline:
          "border-border bg-background hover:bg-foreground/5 hover:text-foreground aria-expanded:bg-foreground/8 aria-expanded:text-foreground dark:border-input dark:bg-input/30 dark:hover:bg-input/50",
        secondary:
          "bg-secondary text-secondary-foreground hover:bg-[color-mix(in_oklch,var(--secondary),var(--foreground)_5%)] aria-expanded:bg-secondary aria-expanded:text-secondary-foreground",
        // Pressed or on (`pressed:`, globals.css), it stands on the fill
        // of where one is, as the list's open row, under the pointer too
        // (#4341).
        ghost:
          "hover:bg-foreground/5 hover:text-foreground aria-expanded:bg-foreground/8 aria-expanded:text-foreground pressed:bg-foreground/8 pressed:text-foreground pressed:hover:bg-foreground/8",
        destructive:
          "bg-destructive/10 text-destructive hover:bg-destructive/20 focus-visible:border-destructive/40 focus-visible:ring-destructive/20 dark:bg-destructive/20 dark:hover:bg-destructive/30 dark:focus-visible:ring-destructive/40",
        link: "text-primary underline-offset-4 hover:underline",
      },
      // The measures (ADR 0228, decision 3): 32, the small one 28, a
      // control of 12 is 24; 12 to its words and 8 to a sign; a sign 16
      // and 8 from words of 14, 14 and 4 from words of 12.
      size: {
        default:
          "h-8 gap-2 px-3 has-data-[icon=inline-end]:pr-2 has-data-[icon=inline-start]:pl-2",
        xs: "h-6 gap-1 rounded-control px-2 text-meta in-data-[slot=button-group]:rounded-control [&_svg:not([class*='size-'])]:size-3.5",
        sm: "h-7 gap-1 rounded-control px-3 text-meta in-data-[slot=button-group]:rounded-control has-data-[icon=inline-end]:pr-2 has-data-[icon=inline-start]:pl-2 [&_svg:not([class*='size-'])]:size-3.5",
        icon: "size-8",
        "icon-xs":
          "size-6 rounded-control in-data-[slot=button-group]:rounded-control [&_svg:not([class*='size-'])]:size-3.5",
        // An act inside a row or a tab, 20 px (#4341).
        "icon-row":
          "size-5 rounded-control in-data-[slot=button-group]:rounded-control [&_svg:not([class*='size-'])]:size-3.5",
        "icon-sm":
          "size-7 rounded-control in-data-[slot=button-group]:rounded-control",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  }
)

/** A button. Its `title`, a string, shows as Banda's one tip, not the
 * system's (`Tips`, #4428). Where the button draws no words the title
 * names it; where it does, the title describes it. */
function Button({
  className,
  variant = "default",
  size = "default",
  title,
  ref,
  ...props
}: ButtonPrimitive.Props & VariantProps<typeof buttonVariants>) {
  const own = useRef<HTMLElement>(null)
  const named = props["aria-label"] !== undefined
  // What it draws is read once drawn: a child may draw words of its own.
  useLayoutEffect(() => {
    const button = own.current
    if (!button || named) return
    const words = button.textContent?.trim() ?? ""
    const label = title && !words ? title : undefined
    const description = title && words && title !== words ? title : undefined
    for (const [name, value] of [
      ["aria-label", label],
      ["aria-description", description],
    ] as const)
      if (value) button.setAttribute(name, value)
      else button.removeAttribute(name)
  })
  const both = useCallback(
    (node: HTMLElement | null) => {
      own.current = node
      if (typeof ref === "function") ref(node as HTMLButtonElement)
      else if (ref) ref.current = node as HTMLButtonElement
    },
    [ref]
  )
  return (
    <ButtonPrimitive
      data-slot="button"
      className={cn(buttonVariants({ variant, size, className }))}
      {...(title && { [TIP_ATTRIBUTE]: title })}
      ref={both}
      {...props}
    />
  )
}

export { Button, buttonVariants }
