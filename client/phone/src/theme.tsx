import type { Look } from "@banda/contract/look"
import { StatusBar } from "expo-status-bar"
import type { ReactNode } from "react"
import { Theme, usePalette } from "./look"

/** Each screen keeps its own colours throughout a swipe. Only the
 * screen in front overrides the status bar. */
export function MachineTheme({
  source,
  front = true,
  children,
}: {
  source?: Look | undefined
  front?: boolean
  children: ReactNode
}) {
  const look = usePalette(source)
  return (
    <Theme.Provider value={look}>
      {front && <StatusBar style={look.scheme === "dark" ? "light" : "dark"} />}
      {children}
    </Theme.Provider>
  )
}
