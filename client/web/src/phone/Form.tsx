import type { ProjectSummary } from "@banda/contract"
import {
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useState,
} from "react"
import { useYourTurn } from "../sidebar"
import { usePhone } from "./is"

/** How many call the Person, for a phone's way back to the list. */
const Calls = createContext(0)

/** How many call the Person now, where the window shows one at a time;
 * none elsewhere, where the Bar's counts say it. */
export const useCalls = (): number => useContext(Calls)

/** Whether the window shows one at a time, the list or a Pane, each the
 * whole width: a phone, or the new window too narrow for both (#2742,
 * row 95). Its Pane then has a way back to the list (`back.tsx`). */
const Single = createContext(false)

export const useSingle = (): boolean => useContext(Single)

/**
 * Says to the page's styles that the window has the phone's form
 * (`data-phone` on the root, read in Banda UI's styles): no bar, the
 * list the whole screen wide, a header with its own buttons alone. And
 * says to the window it holds how many call the Person, as the list's
 * Your turn counts them: a phone has no Bar to say so over a Thread, so
 * its way back does (`back.tsx`).
 */
export function PhoneForm({
  projects,
  single = false,
  children,
}: {
  projects: readonly ProjectSummary[]
  /** The new window, too narrow for the list and the card side by side. */
  single?: boolean
  children: ReactNode
}) {
  const phone = usePhone()
  const [calls, setCalls] = useState(0)
  useEffect(() => {
    document.documentElement.toggleAttribute("data-phone", phone)
  }, [phone])
  return (
    <Calls value={phone || single ? calls : 0}>
      {/* Counted where it shows one at a time, beside the window, which stays the
          one it was as the form changes. */}
      {(phone || single) && <Counted projects={projects} onCount={setCalls} />}
      <Single value={phone || single}>{children}</Single>
    </Calls>
  )
}

function Counted({
  projects,
  onCount,
}: {
  projects: readonly ProjectSummary[]
  onCount: (calls: number) => void
}) {
  const calls = useYourTurn(projects)
  useEffect(() => onCount(calls), [calls, onCount])
  return null
}
