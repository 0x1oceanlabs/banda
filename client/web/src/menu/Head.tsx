import type { ReactNode } from "react"
import { keepFocus } from "./Foot"

/** What a source says over its rows, as a Question or a machine's facts: in
 * at most half of the list's place, and a press on it leaves the keys to
 * the field. */
export const Head = ({ children }: { children?: ReactNode }) =>
  children && (
    <div
      onMouseDown={keepFocus}
      className="flex max-h-1/2 shrink-0 flex-col gap-1 overflow-y-auto px-5 pt-4 pb-1"
    >
      {children}
    </div>
  )
