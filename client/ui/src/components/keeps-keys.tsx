import {
  type ComponentProps,
  createContext,
  type RefObject,
  useContext,
  useLayoutEffect,
} from "react"
import { KeysHeldContext } from "../hooks/use-key-return"

/** How the popup around closes itself. */
export type Closes = RefObject<{ close: () => void } | null>
export const ClosesContext = createContext<Closes | null>(null)

/** Whether the Pane around is drawn out of sight, behind another. */
export const BehindContext = createContext(false)

/** How a popup of Banda UI draws its positioner: open, it says so to the
 * Window, whose Pane drawn at a start leaves it the keys (#5228); and it
 * closes as its Pane gives way to another (#5794), out of sight at once,
 * as what it stood by has no place to fade at. */
export function keepsKeys(
  props: ComponentProps<"div">,
  { open }: { open: boolean }
) {
  return <KeepsKeys {...props} open={open} />
}

function KeepsKeys({
  open,
  style,
  ...props
}: ComponentProps<"div"> & { open: boolean }) {
  const { popup } = useContext(KeysHeldContext)
  const closes = useContext(ClosesContext)
  useLayoutEffect(() => (open ? popup() : undefined), [open, popup])
  const behind = useContext(BehindContext)
  useLayoutEffect(() => {
    if (open && behind) closes?.current?.close()
  }, [open, behind, closes])
  return (
    <div
      {...props}
      style={behind ? { ...style, visibility: "hidden" } : style}
    />
  )
}
