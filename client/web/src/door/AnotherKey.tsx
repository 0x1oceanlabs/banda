/**
 * What a browser shows where the door at its machine's address proves
 * another host key than the one it paired with (#2057), as ssh says of a
 * changed one: the pairing is forgotten by the Person's press alone.
 */
import { Button } from "@banda/ui/components/button"
import { DoorCard } from "./DoorCard"

export function AnotherKey({
  machine,
  onPair,
  onAgain,
}: {
  /** The machine at the door now, by the name it gives itself. */
  machine: string | undefined
  /** Forgets the pairing, and asks this door as a first time. */
  onPair: () => void
  /** Looks again who is there, with the pairing kept. */
  onAgain: () => void
}) {
  return (
    <DoorCard machine={machine} stands="another">
      <div role="status" className="flex flex-col gap-1">
        <p className="text-title font-semibold">
          Not the machine you paired with
        </p>
        <p className="text-pretty text-muted-foreground">
          Banda was installed again on {machine ?? "this machine"}, or another
          machine answers at this address now.
        </p>
      </div>
      <div className="flex flex-col items-center gap-2">
        <Button onClick={onPair}>Pair with it</Button>
        <Button variant="ghost" size="sm" onClick={onAgain}>
          Try again
        </Button>
      </div>
    </DoorCard>
  )
}
