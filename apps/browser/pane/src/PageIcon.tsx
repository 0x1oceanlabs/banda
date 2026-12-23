import { cn } from "@banda/ui/lib/utils"
import { GlobeIcon } from "lucide-react"

/** A page's icon, a tab's of the window or a machine's (#4343), or a
 * globe where it has none. */
export function PageIcon({
  icon,
  className,
}: {
  icon: string | undefined
  className?: string
}) {
  const at = cn("size-4 shrink-0", className)
  return icon ? (
    <img src={icon} alt="" className={at} />
  ) : (
    <GlobeIcon className={at} />
  )
}
