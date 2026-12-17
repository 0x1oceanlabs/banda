/** The card a browser at a machine's door shows in the window's place:
 * Banda's mark, whose door it is, and what it says. */
import { type ReactNode, useId } from "react"
import { BandaMark } from "@banda/ui/components/banda-mark"

export function DoorCard({
  machine,
  stands,
  children,
}: {
  /** The machine at the door, by the name it gives itself, if it did. */
  machine: string | undefined
  /** How the pairing stands, for whoever looks for the card. */
  stands: string
  children: ReactNode
}) {
  const title = useId()
  return (
    <main className="grid h-dvh place-items-center px-4 py-6">
      <section
        aria-labelledby={title}
        data-pairing={stands}
        className="flex w-full max-w-sm flex-col items-center gap-4 rounded-tile border bg-tile px-7 pt-8 pb-6 text-center text-ui shadow-tile"
      >
        <BandaMark variant="logo" playful={0} className="size-9" />
        <h1 id={title} className="text-title font-semibold">
          {machine ?? "Banda"}
        </h1>
        {children}
      </section>
    </main>
  )
}
