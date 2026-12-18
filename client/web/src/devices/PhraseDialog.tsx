/**
 * The recovery phrase, shown once (ADR 0184, #3231): its words, Copy, and
 * what goes on once the Person ticked that they kept them, as a backup
 * does. The phrase is the network's: `network.phrase` makes it, and
 * `usePhrase` shows it here and has the engine keep it, for a backup and
 * for Settings → Devices alike (#4210).
 */
import { useState } from "react"
import { type Answer, type Engine, Refused } from "@banda/contract"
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
import { problem as words } from "@banda/ui/lib/words"

/** A phrase `network.phrase` made, while its dialog shows it, and its
 * keeping on `engine`: busy, or why the engine did not keep it. `make`
 * shows a new one, or says "kept" where one is kept already and `renew`
 * was not asked, as the engine refuses it then. */
export function usePhrase(engine: Engine) {
  const [shown, setShown] = useState<Answer<"network.phrase">>()
  const [keeping, setKeeping] = useState<{ busy?: true; problem?: string }>({})
  const close = () => {
    setShown(undefined)
    setKeeping({})
  }
  const make = async (renew = false): Promise<"shown" | "kept"> => {
    try {
      setShown(await engine.call("network.phrase", renew ? { new: true } : {}))
      return "shown"
    } catch (error) {
      if (error instanceof Refused && error.refusal.code === "conflict")
        return "kept"
      throw error
    }
  }
  // The dialog stays until the engine kept the phrase, and says why not.
  const keep = async (): Promise<boolean> => {
    if (!shown) return false
    setKeeping({ busy: true })
    try {
      await engine.command("network.keep_phrase", {
        recipient: shown.recipient,
      })
    } catch (error) {
      setKeeping({ problem: words(error) })
      return false
    }
    close()
    return true
  }
  return { shown, make, close, keep, keeping }
}

/** Open while `phrase` shows one. `then` names what its button does, as
 * "Back up", and `onKept` goes on once the engine kept it; `onClose`, once
 * it closed with none kept. */
export function PhraseDialog({
  phrase,
  then,
  onKept,
  onClose,
}: {
  phrase: ReturnType<typeof usePhrase>
  then: string
  onKept: () => void
  onClose?: () => void
}) {
  const { shown, close, keep, keeping } = phrase
  const closed = () => {
    close()
    onClose?.()
  }
  return (
    <Dialog
      open={shown !== undefined}
      onOpenChange={(open) => !open && closed()}
    >
      {shown && (
        <DialogContent showCloseButton={false} className="sm:max-w-lg">
          <Phrase
            words={shown.words}
            then={then}
            onClose={closed}
            onKept={() => void keep().then((kept) => kept && onKept())}
            busy={keeping.busy === true}
            problem={keeping.problem}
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
