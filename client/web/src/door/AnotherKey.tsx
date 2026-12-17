/**
 * What a browser shows where the door at its machine's address proves
 * another host key than the one it paired with (#2057), as ssh says of a
 * changed one: the pairing is forgotten by the Person's press alone.
 */
import { useEffect } from "react"
import { Button } from "@banda/ui/components/button"
import { toast } from "@banda/ui/components/sonner"
import { useAct } from "@banda/ui/hooks/use-act"
import { servedAgain, WELL, wentWell } from "../safe/starts"
import { DoorCard } from "./DoorCard"

/** What a window in use says of it: it stays, with what is written on it,
 * until the Person loads the page, which shows the card. */
export const sayAnotherKey = () =>
  toast("Another machine answers at this address. Reload to see it.", {
    duration: Infinity,
    action: { label: "Reload", onClick: servedAgain },
  })

export function AnotherKey({
  machine,
  onPair,
}: {
  /** The machine at the door now, by the name it gives itself. */
  machine: string | undefined
  /** Forgets the pairing, and asks this door as a first time. */
  onPair: () => Promise<void>
}) {
  const { busy, problem, act } = useAct()
  // The page did not break: standing a while, it counts as a start that
  // went well, as `NotLetInCard`'s does.
  useEffect(() => {
    const well = setTimeout(wentWell, WELL)
    return () => clearTimeout(well)
  }, [])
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
        <Button disabled={busy} onClick={() => void act(onPair)}>
          Pair with it
        </Button>
        <Button variant="ghost" size="sm" onClick={servedAgain}>
          Try again
        </Button>
        {problem && (
          <p role="alert" className="text-meta text-destructive">
            {problem}
          </p>
        )}
      </div>
    </DoorCard>
  )
}
