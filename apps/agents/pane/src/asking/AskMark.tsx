/** Who asks, as a sign: a sub-agent's satellite, or the dot of what waits
 * for the Person. */
import { Satellite } from "@banda/ui/components/satellite"

export function AskMark({ other = false }: { other?: boolean }) {
  return (
    <span aria-hidden className="flex shrink-0">
      {other ? (
        <Satellite state="asks" size={10} />
      ) : (
        <span className="size-1.5 rounded-full bg-attention" />
      )}
    </span>
  )
}
