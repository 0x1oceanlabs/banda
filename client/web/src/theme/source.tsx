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
  PaletteIcon,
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
import { onThisDevice } from "../settings/write"

/** Each scheme's icon. */
const ICONS: Record<Shown, LucideIcon> = {
  light: SunIcon,
  dark: MoonIcon,
  system: SunMoonIcon,
}

/** A scheme's row or a theme's: it writes look.toml's key, and the menu
 * stays, for the next to be tried. */
function rowOf(row: LookRow): MenuRow {
  const Icon = row.key === "mode" ? ICONS[row.value] : undefined
  return {
    id: row.id,
    title: row.title,
    words: row.about ? [row.about] : [],
    icon: Icon ? <Icon /> : <SwatchBookIcon />,
    aside: row.about,
    chosen: row.current,
    verb: "Use",
    here: async () => {
      await writeLook(onThisDevice.set, row)
      return `${row.title} now`
    },
  }
}

/** The one row among the actions. */
export const themeRow = (now: ThemeNow): MenuRow => ({
  id: "theme",
  title: "Theme",
  icon: <PaletteIcon />,
  aside: themeDetail(now),
  inside: schemes,
})

/** The schemes of the theme in force, then the way to the themes. */
export const schemesIn = (now: ThemeNow): MenuRow[] => [
  ...schemeRows(now).map(rowOf),
  {
    id: "theme.themes",
    title: "Themes…",
    icon: <SwatchBookIcon />,
    aside: now.label,
    inside: themes,
  },
]

export const themesIn = (now: ThemeNow, listed: readonly Listed[]): MenuRow[] =>
  themeRows(now, listed).map(rowOf)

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
  placeholder: "Search themes",
  sift: Infinity,
  Find: function FindTheme({ found }: FindProps) {
    const rows = useRows()
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
})

/** The theme's row, for the actions' source to list. */
export function useThemeRow(): MenuRow | undefined {
  const now = useThemeNow()
  // A device that is not its machine's own window has no pick of a theme:
  // it shows its machine's look, and is offered no row that would only
  // refuse (ADR 0146, decision 4).
  const own = device.settings.own()
  return useMemo(() => (own ? themeRow(now) : undefined), [own, now])
}

const schemes = listing("theme", "Theme", () => {
  const now = useThemeNow()
  return useMemo(() => schemesIn(now), [now])
})

const themes = listing("theme.themes", "Themes", () => {
  const now = useThemeNow()
  const listed = useThemes(true)
  return useMemo(() => themesIn(now, listed), [now, listed])
})
