/**
 * The recovery phrase, shown once (ADR 0184, #3231): its words, Copy, and
 * what goes on once the Person ticked that they kept them, as a backup
 * does. The phrase is the network's: `network.phrase` makes it, and this
 * only shows it.
 */
import { type RefObject, useState } from "react"
import { Button } from "@banda/ui/components/button"
import { Checkbox } from "@banda/ui/components/checkbox"
import { CopyButton } from "@banda/ui/components/copy-button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"

/** Open while `words` holds the phrase. `then` names what its button does,
 * as "Back up", off while it is `busy`, and `problem` says why it did not
 * go; the keys go `back` as it closes, rather than fall out of a Sheet,
 * which would take it away. */
export function PhraseDialog({
  words,
  then,
  back,
  onClose,
  onKept,
  busy,
  problem,
}: {
  words: readonly string[] | undefined
  then: string
  back: RefObject<HTMLElement | null>
  onClose: () => void
  onKept: () => void
  busy: boolean
  problem: string | undefined
}) {
  return (
    <Dialog
      open={words !== undefined}
      onOpenChange={(open) => !open && onClose()}
    >
      {words && (
        <DialogContent
          showCloseButton={false}
          finalFocus={back}
          className="sm:max-w-lg"
        >
          <Phrase
            words={words}
            then={then}
            onClose={onClose}
            onKept={onKept}
            busy={busy}
            problem={problem}
          />
        </DialogContent>
      )}
    </Dialog>
  )
}

/** The dialog's inside, whose box starts empty each time it opens. */
function Phrase({
  words,
  then,
  onClose,
  onKept,
  busy,
  problem,
}: {
  words: readonly string[]
  then: string
  onClose: () => void
  onKept: () => void
  busy: boolean
  problem: string | undefined
}) {
  const [kept, setKept] = useState(false)
  return (
    <>
      <DialogHeader>
        <DialogTitle>Your recovery phrase</DialogTitle>
        <DialogDescription>
          Your backups open on your devices, and by these {words.length} words
          on any machine. Banda shows them now and keeps them nowhere.
        </DialogDescription>
      </DialogHeader>
      <p className="text-ui text-muted-foreground">
        Write them down, or keep them in your password manager. Lose every
        device and these words, and no one can open your backups.
      </p>
      <ol className="grid grid-cols-4 gap-x-4 gap-y-1.5 rounded-card bg-muted/50 p-3 font-mono text-ui">
        {words.map((word, at) => (
          <li key={at} className="flex gap-2">
            <span className="w-5 text-right text-muted-foreground">
              {at + 1}
            </span>
            {word}
          </li>
        ))}
      </ol>
      <label className="flex items-center gap-2 text-ui">
        <Checkbox checked={kept} onCheckedChange={setKept} />I kept these words
        somewhere safe
      </label>
      {problem && (
        <p role="alert" className="text-meta text-destructive">
          {problem}
        </p>
      )}
      <DialogFooter className="sm:justify-between">
        <CopyButton text={words.join(" ")} label="Copy words" />
        <span className="flex gap-2">
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button disabled={!kept || busy} onClick={onKept}>
            {then}
          </Button>
        </span>
      </DialogFooter>
    </>
  )
}
