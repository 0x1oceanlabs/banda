/**
 * The theme as the Banda menu finds it (ADR 0098, decision 21): a row
 * among the Actions that leads to the schemes, and Themes… in them to the
 * themes there are. The rows are Settings → Appearance's cards, without
 * the pictures.
 */
import type { Listed, Look } from "@banda/contract/look"
import { useLook } from "@banda/ui/lib/look"
import type { FindProps, MenuRow, Source } from "@banda/ui/module"
import {
  type LucideIcon,
  MoonIcon,
  SunIcon,
  SunMoonIcon,
  SwatchBookIcon,
} from "lucide-react"
import { useLayoutEffect, useMemo } from "react"
import { device } from "../boot"
import { useThemes } from "../look"
import {
  type LookRow,
  schemeRows,
  type Shown,
  themeDetail,
  type ThemeNow,
  themeNowOf,
  themeRows,
  writeLook,
} from "../menu/theme"

/** Each scheme's icon. */
const ICONS: Record<Shown, LucideIcon> = {
  light: SunIcon,
  dark: MoonIcon,
  system: SunMoonIcon,
}

/** A scheme's row or a theme's: it writes look.toml's key. */
function rowOf(row: LookRow): MenuRow {
  const Icon = row.key === "mode" ? ICONS[row.value] : undefined
  return {
    id: row.id,
    title: row.title,
    words: row.about ? [row.about] : [],
    icon: Icon && <Icon className="size-4 shrink-0 text-muted-foreground" />,
    aside: row.about,
    chosen: row.current,
    run: (window) => writeLook(window.writeSetting, row),
  }
}

/** The one row at the root, among the Actions, which have no icon. */
export const rootRows = (now: ThemeNow): MenuRow[] => [
  { id: "theme", title: "Theme", aside: themeDetail(now), inside: schemes },
]

/** The schemes of the theme in force, then the way to the themes. */
export const schemesIn = (now: ThemeNow): MenuRow[] => [
  ...schemeRows(now).map(rowOf),
  {
    id: "theme.themes",
    title: "Themes…",
    icon: <SwatchBookIcon className="size-4 shrink-0 text-muted-foreground" />,
    aside: now.label,
    inside: themes,
  },
]

export const themesIn = (now: ThemeNow, listed: readonly Listed[]): MenuRow[] =>
  themeRows(now, listed).map(rowOf)

const NONE: readonly MenuRow[] = []
const whole = (look: Look) => look

/** The theme in force, as the look says it. */
function useThemeNow(): ThemeNow {
  const look = useLook(whole, null)
  return useMemo(() => themeNowOf(look), [look])
}

/** A source of the theme's that says the rows `useRows` gives. */
const listing = (
  id: string,
  label: string,
  useRows: () => readonly MenuRow[]
): Source => ({
  id,
  label,
  sift: Infinity,
  Find: function FindTheme({ found }: FindProps) {
    const rows = useRows()
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
})

export const themeSource = listing("theme.menu", "Actions", () => {
  const now = useThemeNow()
  // A device that is not its machine's own window has no pick of a theme:
  // it shows its machine's look, and is offered no row that would only
  // refuse (ADR 0146, decision 4).
  const own = device.settings.own()
  return useMemo(() => (own ? rootRows(now) : NONE), [own, now])
})

const schemes = listing("theme", "Theme", () => {
  const now = useThemeNow()
  return useMemo(() => schemesIn(now), [now])
})

const themes = listing("theme.themes", "Themes", () => {
  const now = useThemeNow()
  const listed = useThemes(true)
  return useMemo(() => themesIn(now, listed), [now, listed])
})
