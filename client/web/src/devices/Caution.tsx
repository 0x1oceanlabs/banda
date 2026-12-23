/** What to weigh before the button below it, in a dialog that lets a
 * Person or a device in. */
import type { ReactNode } from "react"
import { TriangleAlertIcon } from "lucide-react"

export function Caution({ children }: { children: ReactNode }) {
  return (
    <p className="flex gap-2 rounded-control bg-muted p-3 text-meta">
      <TriangleAlertIcon className="mt-0.5 size-3.5 shrink-0" />
      <span>{children}</span>
    </p>
  )
}
