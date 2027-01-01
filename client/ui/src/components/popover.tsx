"use client"

import { Popover as PopoverPrimitive } from "@base-ui/react/popover"
import { cva } from "class-variance-authority"
import { type ComponentProps, useRef } from "react"
import { cn } from "../lib/utils"
import { ClosesContext, keepsKeys } from "./keeps-keys"

/**
 * A popover's look, one of two kinds (#4350; the Banda look, "The Top
 * layer"): a `card`, 12 px inside, a head of a title and a line, its
 * buttons at the foot; a `menu`, 4 px inside, rows of `MENU_ROW` or
 * `MENU_BUTTON`. Each kind has one width, 320 or 288, and 384 when it is
 * `wide`, a list, and never wider than the window. A popover takes no
 * width or padding of its own (`client/web/src/popovers.test.ts`). A
 * panel that is no popover, as Edit bar's tray, draws with it too.
 */
const popoverVariants = cva(
  "flex max-w-[calc(100vw-1rem)] flex-col rounded-card bg-popover text-ui text-popover-foreground shadow-float ring-1 ring-foreground/10 outline-none",
  {
    variants: {
      variant: {
        card: "w-80 gap-2 p-3",
        menu: "w-72 gap-0 p-1",
      },
      size: {
        default: "",
        wide: "w-96",
      },
    },
    defaultVariants: { variant: "card", size: "default" },
  }
)

function Popover({ ...props }: PopoverPrimitive.Root.Props) {
  const actions = useRef<PopoverPrimitive.Root.Actions>(null)
  return (
    <ClosesContext value={actions}>
      <PopoverPrimitive.Root
        data-slot="popover"
        actionsRef={actions}
        {...props}
      />
    </ClosesContext>
  )
}

function PopoverTrigger({ ...props }: PopoverPrimitive.Trigger.Props) {
  return <PopoverPrimitive.Trigger data-slot="popover-trigger" {...props} />
}

function PopoverClose({ ...props }: PopoverPrimitive.Close.Props) {
  return <PopoverPrimitive.Close data-slot="popover-close" {...props} />
}

function PopoverContent({
  align = "end",
  alignOffset = 0,
  side = "bottom",
  sideOffset = 4,
  anchor,
  collisionAvoidance,
  variant = "card",
  size = "default",
  keepMounted,
  className,
  ...props
}: PopoverPrimitive.Popup.Props & {
  variant?: "card" | "menu"
  size?: "default" | "wide"
} & Pick<PopoverPrimitive.Portal.Props, "keepMounted"> &
  Pick<
    PopoverPrimitive.Positioner.Props,
    | "align"
    | "alignOffset"
    | "side"
    | "sideOffset"
    | "anchor"
    | "collisionAvoidance"
  >) {
  return (
    <PopoverPrimitive.Portal keepMounted={keepMounted}>
      <PopoverPrimitive.Positioner
        render={keepsKeys}
        className="isolate z-top outline-none"
        anchor={anchor}
        align={align}
        alignOffset={alignOffset}
        side={side}
        sideOffset={sideOffset}
        collisionAvoidance={collisionAvoidance}
      >
        <PopoverPrimitive.Popup
          data-slot="popover-content"
          data-variant={variant}
          className={cn(
            "z-top origin-(--transform-origin) duration-(--dur-fast) data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95 data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95",
            popoverVariants({ variant, size }),
            className
          )}
          {...props}
        />
      </PopoverPrimitive.Positioner>
    </PopoverPrimitive.Portal>
  )
}

/** A popover's head: its title and a line under it. In a menu it stands
 * at a row's inset. */
function PopoverHeader({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      data-slot="popover-header"
      className={cn(
        "flex flex-col gap-0.5 in-data-[variant=menu]:px-2 in-data-[variant=menu]:pt-1.5 in-data-[variant=menu]:pb-1",
        className
      )}
      {...props}
    />
  )
}

function PopoverTitle({ className, ...props }: PopoverPrimitive.Title.Props) {
  return (
    <PopoverPrimitive.Title
      data-slot="popover-title"
      className={cn("text-ui font-medium", className)}
      {...props}
    />
  )
}

function PopoverDescription({
  className,
  ...props
}: PopoverPrimitive.Description.Props) {
  return (
    <PopoverPrimitive.Description
      data-slot="popover-description"
      className={cn("text-meta text-muted-foreground", className)}
      {...props}
    />
  )
}

export {
  Popover,
  PopoverClose,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger,
  popoverVariants,
}
