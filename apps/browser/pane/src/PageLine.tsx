/** A quiet line over the Person's own page: what it is about, what it
 * says, and its buttons. */
import type { ReactNode } from "react"

export function PageLine({
  label,
  icon,
  title,
  says,
  children,
}: {
  label: string
  icon?: ReactNode
  title: string
  says: ReactNode
  children: ReactNode
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex shrink-0 items-center gap-2 border-b bg-tile py-1.5 pr-1.5 pl-3 text-ui"
    >
      {icon}
      <span className="min-w-0 flex-1">
        <span className="font-medium">{title}</span>{" "}
        <span className="text-muted-foreground">{says}</span>
      </span>
      {children}
    </div>
  )
}
