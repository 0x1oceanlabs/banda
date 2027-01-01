/** The path field of "Add Project" (ADR 0026): what the engine says of a
 * path as it is typed. */
import { useEffect, useState } from "react"
import type { Engine } from "@banda/contract"
import { useAct } from "@banda/ui/hooks/use-act"
import type { Browsing } from "./menu"
import { device } from "../boot"

/** The path field's words before it is typed into (ADR 0026). */
export const PATH_PLACEHOLDER = "Enter Project path (e.g. ~/code/my-app)"

/** The button that opens the system's folder picker, in T3 Code's words. */
export const PICK_FOLDER = "Open in Files"

/** The system's folder picker, opened in the folder the path field is
 * at (the engine's `parent`), or at home: `onPicked` hears the folder
 * picked, or none when the Person cancels. None in a bare page, which
 * has no desktop. */
export function usePickFolder(
  browsed: Browsing | undefined,
  onPicked: (folder: string | null) => void
) {
  const { busy, problem, act } = useAct()
  if (!device.has("pick_file")) return undefined
  const pick = async () =>
    onPicked(
      (await act(() => device.folder.pick(browsed?.parent ?? null))) ?? null
    )
  return { busy, problem, pick }
}

/** The folders that fit `partial`, from the engine, and the files of
 * `ending` beside them where it says one: the last it said, so the list
 * stays while the next is read; none for no `partial`, nor another
 * machine's. */
export function useBrowsed(
  engine: Engine,
  partial: string | undefined,
  ending?: string
): Browsing | undefined {
  const [said, setSaid] = useState<{ engine: Engine; browsed: Browsing }>()
  const typed = partial?.trim()
  useEffect(() => {
    if (!typed) return
    let stale = false
    engine
      .call("projects.browse", { partial: typed, ...(ending && { ending }) })
      .then(
        (browsed) =>
          !stale &&
          setSaid({ engine, browsed: { ...browsed, partial: typed } }),
        () => {}
      )
    return () => {
      stale = true
    }
  }, [engine, typed, ending])
  return typed && said?.engine === engine ? said.browsed : undefined
}
