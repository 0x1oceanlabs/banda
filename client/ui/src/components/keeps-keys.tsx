import { type ComponentProps, useContext, useLayoutEffect } from "react"
import { KeysHeldContext } from "../hooks/use-key-return"

/** How a popup of Banda UI draws its positioner: open, it says so to the
 * Window, whose Pane drawn at a start leaves it the keys (#5228). */
export function keepsKeys(
  props: ComponentProps<"div">,
  { open }: { open: boolean }
) {
  return <KeepsKeys {...props} open={open} />
}

function KeepsKeys({
  open,
  ...props
}: ComponentProps<"div"> & { open: boolean }) {
  const { popup } = useContext(KeysHeldContext)
  useLayoutEffect(() => (open ? popup() : undefined), [open, popup])
  return <div {...props} />
}
