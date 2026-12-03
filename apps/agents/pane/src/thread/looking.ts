/**
 * Whether the Person looks at a Thread, not only passes it (ADR 0096,
 * decision 3): its Pane has the focus and they did something in it, a click
 * or a key, or it kept the focus for `seen-after` seconds in agents.toml. A Pane the focus only
 * passes, as the Strip scrolls by it or `Alt+arrow` goes through it, leaves
 * the Thread's mark as it is. Work that ends is new to look at: the look
 * starts again there, so its Done shows in a Thread the Person has open
 * too, until they do something in it or the focus rests that long more.
 */
import { AGENTS_FILE } from "@banda/contract/agents"
import { useFile } from "@banda/ui/lib/look"
import { useCallback, useEffect, useState } from "react"
import { type WhenPresent, whenPresent } from "./presence"

/**
 * Whether an input in the Thread's Pane is the Person working there: a
 * click, or a key with no mod. A key with the mod is the window's, as
 * `Alt+arrow` moving on, and says nothing of this Thread.
 */
export function actsHere(event: { type: string } & Partial<KeyboardEvent>) {
  if (event.type !== "keydown") return event.type === "pointerdown"
  return !event.altKey && !event.ctrlKey && !event.metaKey
}

/** What a look is of: whether the Pane has the focus, and what there is
 * to see in it: how many of the Thread's turns ended, `null` while it
 * works, and nothing said until the Thread is read. */
export type Looked = { focused: boolean; what?: number | null }

/** Whether a look is over as the Pane goes from `was` to `now`: the focus
 * gone, or the Thread's work ended, which is new to see. A Thread only
 * now read, or one that goes back to an earlier turn as its Person
 * rewinds it, ended nothing. */
export function over(was: Looked, now: Looked): boolean {
  if (was.focused && !now.focused) return true
  if (typeof now.what !== "number" || was.what === undefined) return false
  return was.what === null || now.what > was.what
}

/**
 * `looking`, and `acted` for the Pane's pointer and key inputs. A click
 * on a Pane comes before its focus: it counts once the focus follows.
 * `what` is what there is to see (`Looked`): as the Thread's work ends,
 * the look starts again; while it is not said, the last said stands. The
 * focus rests only with the Person at the window (`when`): one that waits
 * for them counts from their first input.
 */
export function useLooking(
  focused: boolean,
  what?: number | null,
  when: WhenPresent = whenPresent
) {
  // How long the focus rests before it is a look (ADR 0096, decision 3).
  const after = useFile(AGENTS_FILE).seen_after * 1000
  const [looking, setLooking] = useState(false)
  // The focus gone or the work ended, the look is over: it starts again,
  // `looks` counting them.
  const [was, setWas] = useState<Looked>({ focused, what })
  const [looks, setLooks] = useState(0)
  const now = { focused, what: what === undefined ? was.what : what }
  if (was.focused !== now.focused || was.what !== now.what) {
    setWas(now)
    if (over(was, now)) {
      setLooking(false)
      setLooks(looks + 1)
    }
  }
  useEffect(() => {
    if (!focused) return
    let timer: ReturnType<typeof setTimeout> | undefined
    const stop = when(() => {
      timer = setTimeout(() => setLooking(true), after)
    })
    return () => {
      stop()
      clearTimeout(timer)
    }
  }, [focused, after, looks, when])
  const acted = useCallback(
    (event: { type: string } & Partial<KeyboardEvent>) => {
      if (actsHere(event)) setLooking(true)
    },
    []
  )
  return { looking: focused && looking, acted }
}
