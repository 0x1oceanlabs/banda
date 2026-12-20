/**
 * Edit bar's state, which the Window keeps (`bar.edit` starts it too), and
 * whether the Bar may be arranged here (#4642): its lists are this
 * machine's own window's (ADR 0146, decision 4), so where its engine
 * refuses them, as at a door, Edit bar starts not and says why in
 * Settings' words.
 *
 *   in     engine   this machine's engine, which says what it refuses
 *   gives  edit     Edit bar while it is on
 *          editBar  starts, changes or ends it, or says why it may not,
 *                   and gives those words back
 *          fixed    the Bar stays as its engine keeps it
 */
import type { Engine } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import { useCallback, useLayoutEffect, useRef, useState } from "react"
import { useMay } from "../../settings/machine-settings"
import type { BarEdit } from "./Bar"

/** The file the Bar's lists are in. */
const FILES = ["look.toml"]

export function useBarEdit(engine: Engine | undefined) {
  const [edit, setEdit] = useState<BarEdit>()
  // None until the engine answers, or where it answers not: the Bar is
  // offered, and the engine still refuses the write.
  const refused = useMay(engine, FILES)("look.toml", "bar")
  const words = useRef(refused)
  useLayoutEffect(() => {
    words.current = refused
  }, [refused])
  // One function for the Window's life, as the state's own setter was: a
  // new one would end Edit bar (`Bar.tsx`'s cleanup).
  const editBar = useCallback((to: BarEdit | undefined) => {
    const no = to && words.current
    // One toast however often it is asked, which names what "This" is.
    if (no) toast("The Bar", { id: "bar.fixed", description: no })
    else setEdit(to)
    return no
  }, [])
  return { edit, editBar, fixed: refused !== undefined }
}
