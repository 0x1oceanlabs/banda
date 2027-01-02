/**
 * The settings' sections as the Banda menu finds them, and a few places of
 * their pages, by the names the pages give them (`names.ts`): a row opens
 * the settings there. It takes no page, which load with the settings alone.
 */
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import { isNoProject } from "@banda/ui/lib/projects"
import type { LucideIcon } from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { modules } from "../modules"
import { useEveryProject } from "../titles/ThreadMenu"
import { LINES, NAMES, PLACES, TRUST } from "./names"

const KIND = "Settings"

const rowOf = (
  link: string,
  title: string,
  Icon: LucideIcon,
  id = link
): MenuRow => ({
  id: `settings.${id}`,
  title,
  // As the row reads, its kind at its end. A section has the name of what
  // it sets, as Browser: the thing itself comes before it.
  name: `${title} ${KIND}`,
  icon: <Icon />,
  run: (window) => window.run("settings.open", { link }),
})

const ROWS: readonly MenuRow[] = [
  ...Object.entries(NAMES).map(([id, { title, icon }]) =>
    rowOf(id, title, icon)
  ),
  ...modules
    .flatMap((module) => module.settings ?? [])
    .map(({ id, title, icon }) => rowOf(id, title, icon)),
  // A line opens the first it holds.
  ...Object.entries(LINES).map(([id, { title, icon, ids }]) =>
    rowOf(ids[0]!, title, icon, `line.${id}`)
  ),
  ...Object.values(PLACES).map(({ title, of, key }) =>
    rowOf(`${of}/${key}`, title, NAMES[of].icon)
  ),
]

const NONE: readonly MenuRow[] = []

export const settingsSource: Source = {
  id: "settings",
  label: KIND,
  kind: KIND,
  sift: 5,
  Find: function FindSettings({ words, at, found }: FindProps) {
    const projects = useEveryProject()
    const { project } = at
    // The trust of the Project the Person is in; none of No Project's.
    const own = !isNoProject(projects.find((one) => one.id === project))
    const rows = useMemo(() => {
      if (!own) return ROWS
      const link = `projects/${TRUST.key(project)}`
      const { icon } = NAMES.projects
      return [...ROWS, rowOf(link, TRUST.title, icon, "trust")]
    }, [own, project])
    const shown = words === "" || at.entered ? NONE : rows
    useLayoutEffect(() => found(shown), [found, shown])
    return null
  },
}
