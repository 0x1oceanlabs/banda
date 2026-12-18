/**
 * The network's recovery phrase, in Settings → Devices (ADR 0184, #4210):
 * when it was made, and Make one, or Make a new one, which asks first.
 * The section draws it only where the engine says the caller makes it
 * (`network.list`'s `makes_recovery`, the owner alone): the page never
 * tells who that is itself. Its words show once, in `PhraseDialog`, and
 * the engine keeps the phrase once the Person ticked they kept them.
 */
import { useState } from "react"
import type { Engine } from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import {
  AlertDialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { Group, RowFrame, Rows } from "@banda/ui/components/setting-row"
import { useAct } from "@banda/ui/hooks/use-act"
import { monthDay } from "@banda/ui/lib/words"
import { PhraseDialog, usePhrase } from "./PhraseDialog"

export function Recovery({
  engine,
  made,
  onChanged,
}: {
  engine: Engine
  /** When the phrase kept was made; none where none was. */
  made: number | undefined
  /** The phrase may have changed: the section reads the network again. */
  onChanged: () => void
}) {
  // Asking before a new one replaces the one kept.
  const [asking, setAsking] = useState(false)
  const phrase = usePhrase(engine)
  const { busy, problem, act } = useAct()
  const renew = made !== undefined

  const make = async () => {
    setAsking(false)
    // One kept since, as by a first backup, is read, and replaced only
    // when asked.
    const said = await act(() => phrase.make(renew), "Make")
    if (said === "kept") onChanged()
  }

  return (
    <Group title="Recovery phrase · for all your machines">
      <Rows>
        <RowFrame
          dataKey="recovery"
          title={made === undefined ? "None yet" : `Made ${monthDay(made)}`}
          about={
            made === undefined
              ? "Your backups open on your devices, and by a phrase of 24 words. Banda makes it once and shows it once: keep it in your password manager or on paper."
              : "Every backup made since opens by it. Banda never shows it again: lost, make a new one."
          }
          wrong={problem ? [problem] : undefined}
        >
          <Button
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() => (made === undefined ? void make() : setAsking(true))}
          >
            {made === undefined ? "Make one…" : "Make a new one…"}
          </Button>
        </RowFrame>
      </Rows>
      <AlertDialog open={asking} onOpenChange={setAsking}>
        <DialogContent showCloseButton={false}>
          <DialogHeader>
            <DialogTitle>Make a new recovery phrase?</DialogTitle>
            <DialogDescription>
              Backups made from now on open by the new phrase. Backups made
              before open by the old one, or on your devices: keep the old words
              while you still need those files.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              variant="outline"
              autoFocus
              onClick={() => setAsking(false)}
            >
              Cancel
            </Button>
            <Button disabled={busy} onClick={() => void make()}>
              Make a new phrase
            </Button>
          </DialogFooter>
        </DialogContent>
      </AlertDialog>
      <PhraseDialog phrase={phrase} then="Keep it" onKept={onChanged} />
    </Group>
  )
}
