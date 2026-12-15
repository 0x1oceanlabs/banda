import { useEffect, useState } from "react"
import { CheckIcon, CopyIcon } from "lucide-react"
import { type Copied, copyRich } from "../lib/clipboard"
import { Button } from "./button"

/** How long the check stays after a copy. */
const SHOWN_MS = 1500

/** A button that copies `text`, and shows a check for a moment after.
 * `text` may be given as it is pressed, as a large value is written out
 * only then, and with its HTML beside (`Copied`). */
function CopyButton({
  text,
  label = "Copy",
  title = label,
  icon = <CopyIcon />,
  className,
}: {
  text: string | (() => string | Copied)
  label?: string
  /** Its tooltip; its label unless said. */
  title?: string
  icon?: React.ReactNode
  className?: string
}) {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), SHOWN_MS)
    return () => clearTimeout(timer)
  }, [copied])
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label={label}
      title={title}
      className={className}
      // The device's own clipboard, whichever machine the text came from
      // (ADR 0106, decision 2).
      onClick={() => {
        const given = typeof text === "string" ? text : text()
        const copied = typeof given === "string" ? { text: given } : given
        if (!copied.text) return
        copyRich(copied)
        setCopied(true)
      }}
    >
      {copied ? <CheckIcon /> : icon}
    </Button>
  )
}

export { CopyButton }
