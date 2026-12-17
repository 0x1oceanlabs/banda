import type { Problem } from "@banda/contract/look"
import { tomlOf } from "@banda/contract/settings"
import { sameData, type Shown } from "@banda/core"
import { HostsContext, useHostsBy } from "@banda/core/react"
import type { Widget, WidgetMachine, WidgetProps } from "@banda/ui/module"
import { sameOrder } from "@banda/ui/lib/order"
import { type ReactNode, useCallback, useContext, useMemo } from "react"
import { useLookBar, useLookSettings } from "../../look"
import { runs, widgets } from "../../registry"
import { onThisDevice as writer } from "../../settings/write"
import { WORKSPACES } from "../../tiling/widget-ids"
import { AWAKE, FLOW } from "../widget-ids"
import type { Layout } from "./arrange"
import { type Known, PARTS, type Part, placed } from "./placed"

/** The widgets that go to Workspaces, which the new window does not
 * show (ADR 0188, decision 5): there they are off. The pill of the
 * workspaces set aside stays: a start that went wrong is said in both. */
const OLD_ONLY: ReadonlySet<string> = new Set([WORKSPACES, FLOW])

/** The widgets that came after the old window was frozen (ADR 0188),
 * which it takes as off: the cup (#3074). */
const NEXT_ONLY: ReadonlySet<string> = new Set([AWAKE])

/** A widget drawn, by its id: for the bar, or for the tray of those off
 * it. */
export type Drawn = { id: string; node: ReactNode } & Pick<
  Widget,
  "name" | "icon" | "when" | "settings"
>

/** The other machines the Window shows, live or away, as a widget is
 * given them but for their sessions. */
const shownOf = (hosts: readonly Shown[]): Omit<WidgetMachine, "engine">[] =>
  hosts.flatMap(({ name, named, state: { state }, asOf }) =>
    state === "live" || state === "away"
      ? [
          {
            name,
            named,
            away: state === "away",
            ...(state === "away" && asOf !== undefined && { asOf }),
          },
        ]
      : []
  )

/**
 * The widgets of each part of the bar, drawn, as the look's `[bar]` lists
 * them, and a Problem for each id the window has no widget for. A
 * module's widget shows only while the engine runs its module (ADR 0022,
 * decision 5); the window's own, the counts and the Tiling's, always.
 * Each is given the same, the other machines with their sessions too
 * (ADR 0120, decision 5), and reads where the Person is from Here. With
 * them, `[bar]`'s lists, for a widget moved with Alt to write (ADR 0064).
 * The new window (`next`) draws no Workspaces, so it takes the Pager and
 * the Flow's picker as off (`OLD_ONLY`): left out, the lists untouched;
 * the old one so takes what came after it (`NEXT_ONLY`).
 * `off` is every other one it could show: no list names it, and for
 * Banda's own in the new window `[bar]`'s `off` too (`takenOff`, #3920),
 * and what else `off` names though a list does, as Banda's clock (#2742,
 * row 57).
 */
export function useWidgets(
  running: readonly string[],
  { engine, projects }: Omit<WidgetProps, "machines">,
  next = false
): {
  widgets: Record<Part, Drawn[]>
  off: Drawn[]
  listed: Layout
  /** `[bar]`'s `off`, as the engine decides it: what the new window keeps
   * in its tray, Banda's own the Person took off and by default the
   * clock. */
  takenOff: readonly string[]
} {
  const bar = useLookBar()
  const settings = useLookSettings()["look.toml"]
  const { parts, off } = useMemo(() => {
    const known = (id: string): Known => {
      const theirs = widgets.get(id)
      if (!theirs) return undefined
      if (next ? OLD_ONLY.has(id) : NEXT_ONLY.has(id)) return "off"
      return runs(theirs.module, running) ? "shown" : "off"
    }
    const { parts } = placed(bar, known, settings, next)
    const on = new Set(PARTS.flatMap((part) => parts[part]))
    const off = [...widgets.keys()].filter(
      (id) => !on.has(id) && known(id) === "shown"
    )
    return { parts, off }
  }, [bar, running, settings, next])
  const hosts = useContext(HostsContext)
  const shown = useHostsBy(shownOf, sameData)
  const machines = useMemo(
    () => shown.map((one) => ({ ...one, engine: hosts.engine(one.name) })),
    [shown, hosts]
  )
  const draw = (id: string): Drawn => {
    const { Widget, name, icon, when, settings } = widgets.get(id)!.widget
    return {
      id,
      name,
      icon,
      when,
      settings,
      node: <Widget engine={engine} projects={projects} machines={machines} />,
    }
  }
  const drawn = {} as Record<Part, Drawn[]>
  for (const part of PARTS) drawn[part] = parts[part].map(draw)
  const listed = useMemo(
    () => ({ left: bar.left, center: bar.center, right: bar.right }),
    [bar]
  )
  return {
    widgets: drawn,
    off: off.map(draw),
    listed,
    takenOff: bar.off ?? NONE,
  }
}

/** Each id `[bar]` names that no module has a widget for, as a Problem at
 * its line (`placed`), for the look's problems to say. */
export function useBarProblems(): Problem[] {
  const bar = useLookBar()
  const settings = useLookSettings()["look.toml"]
  return useMemo(
    () =>
      placed(bar, (id) => (widgets.has(id) ? "shown" : undefined), settings)
        .problems,
    [bar, settings]
  )
}

const NONE: readonly string[] = []

/** The writes of `[bar]` not yet done, every move's in the order it was
 * made: so a move's lists never land after the next move's. */
let writing: Promise<void> = Promise.resolve()

/**
 * What a widget moved with the mod writes (ADR 0064): the parts of `[bar]`
 * it changed, one after another, as they are one file, and its `off` where
 * the new window says it (#3920): gone once it names none. It writes them
 * on this device, after what the moves before it wrote.
 */
export function useArrangeBar(
  listed: Layout,
  takenOff: readonly string[]
): (after: Layout, off?: readonly string[]) => void {
  return useCallback(
    (after, off) => {
      // `off` first: so the file never holds one taken off that no list
      // names and `off` does not, which would stand last on the right.
      // The new window writes it whole with any list, `[]` too: a list
      // of the file's that names the clock and no `off` would put it on
      // the Bar, which the engine takes for the Person's word (#2742,
      // row 57).
      const lists = PARTS.filter(
        (part) => !sameOrder(after[part], listed[part])
      )
      const writes: (() => Promise<string[]>)[] = []
      if (off && (lists.length > 0 || !sameOrder(off, takenOff)))
        writes.push(() => writer.set("look.toml", "bar.off", tomlOf([...off])))
      for (const part of lists)
        writes.push(() =>
          writer.set("look.toml", `bar.${part}`, tomlOf([...after[part]]))
        )
      writing = writes
        .reduce(
          (before, write) =>
            before.then(() =>
              write().then((wrong) => {
                if (wrong.length > 0) console.warn(...wrong)
              })
            ),
          writing
        )
        .catch((error: unknown) => console.warn(error))
    },
    [listed, takenOff]
  )
}
