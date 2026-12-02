/**
 * Watch, on the line of a `browser_open` that opened a machine's tab
 * (ADR 0132, slice 2), and of a `browser_handoff` that handed one to the
 * Person (slice 3): the browser's part of Threads' Slot `thread.call`.
 * It shows the tab in a browser Pane beside the Thread, to look at and
 * to act in; it is there only while the machine still has the tab.
 *
 * A tab whose call's turn still runs while its line is drawn, so while
 * its Thread is shown, appears there by itself, once in a window's run,
 * and the Person's Pane keeps the focus. Not on a phone, where it would
 * take the Person out of the Thread: Watch opens it there, the whole
 * screen.
 */
import { Button } from "@banda/ui/components/button"
import { usePhone } from "@banda/ui/hooks/use-phone"
import type { CallProps, Filler } from "@banda/ui/slots"
import { EyeIcon } from "lucide-react"
import { useEffect } from "react"
import { readMachineTabs, useMachineTabs } from "./machine-tabs"
import { watchBeside } from "./placing"
import { windowNow } from "./threads"
import { handedTab, openedTab } from "./watching"

/** The tabs this window showed by itself already, each by its Project
 * and its id: one the Person stopped watching stays away. */
const shownOnce = new Set<string>()

function WatchCall({ answer, ...call }: CallProps) {
  const tab = openedTab(answer) ?? handedTab(answer)
  return tab === undefined ? null : <WatchTab {...call} tab={tab} />
}

function WatchTab({
  engine,
  project,
  thread,
  live,
  tab,
}: Omit<CallProps, "answer"> & { tab: number }) {
  const phone = usePhone()
  const there = useMachineTabs(engine, project).find((each) => each.id === tab)
  // Asked again: the list may be from before this tab opened.
  useEffect(() => {
    void readMachineTabs(engine, project)
  }, [engine, project, tab])
  const url = there?.url
  const by = `${project}:${tab}`
  useEffect(() => {
    if (!live || phone || url === undefined || shownOnce.has(by)) return
    const window = windowNow()
    if (!window) return
    shownOnce.add(by)
    watchBeside(window, { project, thread, tab, url }, false)
  }, [live, phone, url, by, project, thread, tab])
  if (!there) return null
  return (
    <Button
      variant="outline"
      size="xs"
      title="Watch this tab beside the Task"
      className="shrink-0 rounded-full"
      onClick={() => {
        const window = windowNow()
        if (window)
          watchBeside(window, { project, thread, tab, url: there.url }, phone)
      }}
    >
      <EyeIcon />
      Watch
    </Button>
  )
}

export const watchCall: Filler<"thread.call"> = {
  id: "browser.watch",
  slot: "thread.call",
  Fill: WatchCall,
}
