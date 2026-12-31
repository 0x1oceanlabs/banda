import type { ReactNode } from "react"
import { CopyButton } from "./copy-button"

/** Text to take as it is, with its copy button: a command to run, or
 * what the engine found. `children` go before the button, as one that runs
 * the command. */
export function Copyable({
  text,
  label,
  children,
}: {
  text: string
  label: string
  children?: ReactNode
}) {
  return (
    <div className="flex items-start gap-2">
      <code className="min-w-0 flex-1 rounded-control bg-foreground/5 px-2 py-1 font-mono text-meta break-all whitespace-pre-wrap select-text">
        {text}
      </code>
      {children}
      <CopyButton text={text} label={label} />
    </div>
  )
}
