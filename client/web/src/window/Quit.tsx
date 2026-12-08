/**
 * What Quit Banda asks while Agents are working, or a command runs in a
 * terminal (ADR 0086, decision 3; ADR 0175, decision 9): quitting stops
 * the engine and their turns with it, and the terminals' shells, where
 * closing the window does not. It asks in the words Quit says everywhere, `banda
 * stop` in a terminal too (`quitAsks`), Cancel the default.
 */
import { type AtWorkHere, quitAsks } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { isMac } from "@banda/ui/lib/keys"
import { useTop } from "./top"

/** The words kept as the dialog fades out. */
const ONE: AtWorkHere = { agents: 1, terminals: 0 }

/** Asks whether to stop what works and quit; none while it is null. */
export function QuitDialog({
  working,
  onQuit,
  onClose,
}: {
  working: AtWorkHere | null
  onQuit: () => void
  onClose: () => void
}) {
  const asks = quitAsks(working ?? ONE, isMac)
  // A dialog on the Top layer's stack: it closes on its own Esc, and the
  // stack gives the keys back where they were.
  useTop(working !== null, { part: "quit", layer: "top", keys: true })
  return (
    <Dialog
      open={working !== null}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      <DialogContent data-top="quit" showCloseButton={false} finalFocus={false}>
        <DialogHeader>
          <DialogTitle>{asks?.title}</DialogTitle>
          <DialogDescription>{asks?.detail}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button type="button" variant="outline" autoFocus onClick={onClose}>
            {asks?.cancel}
          </Button>
          <Button
            type="button"
            variant="destructive"
            onClick={() => {
              onClose()
              onQuit()
            }}
          >
            {asks?.quit}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
