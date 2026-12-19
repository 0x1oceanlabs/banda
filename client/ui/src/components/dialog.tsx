"use client"

import * as React from "react"
import { AlertDialog as AlertDialogPrimitive } from "@base-ui/react/alert-dialog"
import { Dialog as DialogPrimitive } from "@base-ui/react/dialog"
import { cn } from "../lib/utils"
import { focusedTile } from "../pane"

import { Button } from "@banda/ui/components/button"
import { XIcon } from "lucide-react"

function Dialog({ ...props }: DialogPrimitive.Root.Props) {
  return <DialogPrimitive.Root data-slot="dialog" {...props} />
}

/** A dialog that asks before what cannot be undone, as a delete: an
 * `alertdialog`, which a press outside leaves open. Its parts are the
 * dialog's. */
function AlertDialog({ ...props }: AlertDialogPrimitive.Root.Props) {
  return <AlertDialogPrimitive.Root data-slot="alert-dialog" {...props} />
}

function DialogTrigger({ ...props }: DialogPrimitive.Trigger.Props) {
  return <DialogPrimitive.Trigger data-slot="dialog-trigger" {...props} />
}

function DialogPortal({ ...props }: DialogPrimitive.Portal.Props) {
  return <DialogPrimitive.Portal data-slot="dialog-portal" {...props} />
}

function DialogClose({ ...props }: DialogPrimitive.Close.Props) {
  return <DialogPrimitive.Close data-slot="dialog-close" {...props} />
}

function DialogOverlay({
  className,
  ...props
}: DialogPrimitive.Backdrop.Props) {
  return (
    <DialogPrimitive.Backdrop
      data-slot="dialog-overlay"
      className={cn(
        "fixed inset-0 isolate z-top bg-black/10 duration-100 supports-backdrop-filter:backdrop-blur-xs data-open:animate-in data-open:fade-in-0 data-closed:animate-out data-closed:fade-out-0",
        className
      )}
      {...props}
    />
  )
}

/** What has the focus, in a tree of its own too, as the file tree's. */
function focused(): Element | null {
  let at = document.activeElement
  while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement
  return at
}

/** The button of the menu whose row is `element`. */
function menuButton(element: Element | null): Element | null {
  const menu = element?.closest("[role=menu]")
  return document.getElementById(menu?.getAttribute("aria-labelledby") ?? "")
}

/** A popup whose row may open a dialog, and go. */
const POPUP = '[role=menu], [data-slot="popover-content"]'

/** Gives the focus back once the dialog has closed: to what had it as the
 * dialog came, read before a field of the dialog's takes it; a menu's row
 * is gone by then, and its button has it. Where none takes it, as a button
 * its own press disabled, it goes to the Pane they were in, else to the one
 * in front or the Sheet over it (`focusedTile`), never to what had it
 * before some earlier popup, which is where base-ui ends (#3240). Only the
 * button of a popup that does not name it is base-ui's to find. What moved
 * on meanwhile, as to a Pane the dialog opened, stays there. */
function useFocusBack(popup: React.RefObject<HTMLElement | null>) {
  const [before] = React.useState(() => {
    const at = focused()
    const button = menuButton(at)
    return {
      places: [at, button, at?.closest("[data-tile], [data-sheet]")],
      unnamed: !button && at?.closest(POPUP) != null,
    }
  })
  return () => {
    const own = popup.current
    const moved = () => {
      const now = document.activeElement
      return now && now !== document.body && !own?.contains(now)
    }
    if (before.unnamed && !before.places[0]?.isConnected) return !moved()
    queueMicrotask(() => {
      if (moved()) return
      for (const to of [...before.places, focusedTile()]) {
        if (!(to instanceof HTMLElement) || to === document.body) continue
        to.focus({ preventScroll: true })
        if (focused() === to) return
      }
    })
    return false
  }
}

type ContentProps = Omit<DialogPrimitive.Popup.Props, "ref">

/** The popup itself, drawn as the dialog comes. */
function DialogPopup({
  className,
  children,
  showCloseButton,
  finalFocus,
  ...props
}: ContentProps & { showCloseButton: boolean }) {
  const popup = React.useRef<HTMLDivElement>(null)
  const back = useFocusBack(popup)
  return (
    <DialogPrimitive.Popup
      ref={popup}
      data-slot="dialog-content"
      className={cn(
        "fixed top-1/2 left-1/2 z-top grid w-full max-w-[calc(100%-2rem)] -translate-x-1/2 -translate-y-1/2 grid-cols-1 gap-4 rounded-card bg-popover p-4 text-ui text-popover-foreground shadow-float ring-1 ring-foreground/10 duration-100 outline-none sm:max-w-sm data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95 data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95",
        className
      )}
      finalFocus={finalFocus ?? back}
      {...props}
    >
      {children}
      {showCloseButton && (
        <DialogPrimitive.Close
          data-slot="dialog-close"
          render={
            <Button
              variant="ghost"
              className="absolute top-2 right-2"
              size="icon-sm"
            />
          }
        >
          <XIcon />
          <span className="sr-only">Close</span>
        </DialogPrimitive.Close>
      )}
    </DialogPrimitive.Popup>
  )
}

function DialogContent({
  showCloseButton = true,
  ...props
}: ContentProps & {
  showCloseButton?: boolean
}) {
  return (
    <DialogPortal>
      <DialogOverlay />
      <DialogPopup showCloseButton={showCloseButton} {...props} />
    </DialogPortal>
  )
}

function DialogHeader({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="dialog-header"
      className={cn("flex flex-col gap-2", className)}
      {...props}
    />
  )
}

function DialogFooter({
  className,
  showCloseButton = false,
  children,
  ...props
}: React.ComponentProps<"div"> & {
  showCloseButton?: boolean
}) {
  return (
    <div
      data-slot="dialog-footer"
      className={cn(
        "-mx-4 -mb-4 flex flex-col-reverse gap-2 rounded-b-card border-t bg-muted/50 p-4 sm:flex-row sm:justify-end",
        className
      )}
      {...props}
    >
      {children}
      {showCloseButton && (
        <DialogPrimitive.Close render={<Button variant="outline" />}>
          Close
        </DialogPrimitive.Close>
      )}
    </div>
  )
}

function DialogTitle({ className, ...props }: DialogPrimitive.Title.Props) {
  return (
    <DialogPrimitive.Title
      data-slot="dialog-title"
      className={cn(
        "font-heading text-title leading-none font-medium",
        className
      )}
      {...props}
    />
  )
}

function DialogDescription({
  className,
  ...props
}: DialogPrimitive.Description.Props) {
  return (
    <DialogPrimitive.Description
      data-slot="dialog-description"
      className={cn(
        "text-ui text-muted-foreground *:[a]:underline *:[a]:underline-offset-3 *:[a]:hover:text-foreground",
        className
      )}
      {...props}
    />
  )
}

export {
  AlertDialog,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogOverlay,
  DialogPortal,
  DialogTitle,
  DialogTrigger,
}
