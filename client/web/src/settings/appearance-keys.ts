/**
 * What Settings → Appearance draws itself (ADR 0100, decision 6): the
 * corners and the accent, as a few choices over two keys of look.toml.
 * The theme's cards and the mode are the Banda menu's rows
 * (`../menu/theme`).
 */
import type { JsonValue } from "@banda/contract"
import { BANDA, type Token } from "@banda/contract/look"
import { type Row, rowsOf, type Setting } from "@banda/contract/settings"

export const LOOK = "look.toml"

/** The keys of look.toml the page draws itself, not as the schema's
 * rows. The old `radius` goes from the page: `shape.roundness` took its
 * place, and a file that says it still reads. */
export const DRAWN = [
  "theme",
  "mode",
  "desk.glass",
  "shape.roundness",
  "colors",
  "radius",
]

const ROWS = rowsOf(LOOK)

/** A row of the page's own, as a search finds it and a link names it:
 * the schema's, by `from` where the key is one of a table's the schema
 * draws whole, in the page's words. */
function own(key: string, title: string, about: string, from = key): Row {
  return { ...ROWS.find((row) => row.key === from)!, key, title, about }
}

export const THEME_ROW = own(
  "theme",
  "Theme",
  "This device's own, Banda's, or one of yours."
)
export const MODE_ROW = own(
  "mode",
  "Mode",
  "Light, dark, or as the system has it."
)
export const GLASS_ROW = own(
  "desk.glass",
  "Glass",
  "The desk and the sidebar let the wallpaper through."
)
export const CORNERS_ROW = own(
  "shape.roundness",
  "Corners",
  "The theme's own, squarer or rounder."
)
export const ACCENT_ROW = own(
  "colors.accent",
  "Accent",
  "Focus, selection and links.",
  "colors"
)

/** The page's own rows, for a search to find. */
export const FOUND = [THEME_ROW, MODE_ROW, GLASS_ROW, CORNERS_ROW, ACCENT_ROW]

/** Whether the Person's file says the key. */
const mine = (setting?: Setting) => setting?.from.layer === "file"

/** The corners' choice that leaves them to the theme: the key reset. */
export const THEMES_OWN = "theme"

/** The corners to pick, each `[shape] roundness`: the theme's corners
 * times it. */
export const CORNERS: readonly { value: JsonValue; words: string }[] = [
  { value: 0, words: "Square" },
  { value: 0.6, words: "Softer" },
  { value: THEMES_OWN, words: "Theme's" },
  { value: 1.2, words: "Rounder" },
]

/** The corners' choice in force: the theme's own while the file says no
 * roundness, else the one of its number; none for another number. */
export function cornersOf(setting?: Setting): JsonValue | undefined {
  if (!mine(setting)) return THEMES_OWN
  return CORNERS.find((corner) => corner.value === setting?.value)?.value
}

/** An accent to pick. */
export type Accent = {
  title: string
  /** The token its dot is drawn in: the theme's own colour of that name. */
  token: Token
  /** What `[colors] accent` takes for it, each as good as another; none
   * for the theme's own, which takes the key out. */
  values: readonly string[]
}

/** An accent by a colour of the theme's palette, named as its title is:
 * the theme's own red, in each of its schemes. */
const named = (title: string, token: Token, key = title.toLowerCase()) => ({
  title,
  token,
  values: [key],
})

/**
 * The accents: the theme's own, then seven colours. Six are the theme's
 * palette's, by name, so each theme gives its own and each scheme its
 * shade; grey is its `muted`. A palette has no violet: it is the first
 * account's colour, by its value in each of Banda's schemes.
 */
export const ACCENTS: readonly Accent[] = [
  { title: "Theme's", token: "ansi-4", values: [] },
  {
    title: "Violet",
    token: "account-1",
    values: [BANDA.light["account-1"], BANDA.dark["account-1"]],
  },
  named("Magenta", "ansi-5"),
  named("Red", "ansi-1"),
  named("Orange", "attention"),
  named("Yellow", "ansi-3"),
  named("Green", "ansi-2"),
  named("Grey", "ansi-8", "muted"),
]

/** The accent in force: the theme's own while the file says none, else
 * the one the file's value is of; none for another colour. */
export function accentOf(setting?: Setting): Accent | undefined {
  if (!mine(setting)) return ACCENTS[0]
  return ACCENTS.find((accent) =>
    accent.values.some((value) => value === setting?.value)
  )
}

/** What picking `accent` writes: its value, the dark scheme's where it
 * has one for each and Banda shows dark; none takes the key out. */
export function accentValue(accent: Accent, dark: boolean): string | undefined {
  return accent.values[dark ? accent.values.length - 1 : 0]
}

/** How much smaller than the window a theme's picture is: its corners
 * are the theme's times this. */
const SCALE = 0.35

/** A corner of `px` in a theme's picture, in whole pixels, and no more
 * than `most`, half of what it rounds. */
export function pictured(px: number, most: number): number {
  return Math.min(Math.round(px * SCALE), most)
}
