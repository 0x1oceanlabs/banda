/**
 * The frame's look (#4494), in one place: the Banda look's tokens
 * (`docs/design/README.md`: colours, the type scale, the five radii) as a
 * native view takes them, in dark and in light. The theme's tokens are
 * CSS. Unsupported colours fall back to the same scheme of Banda.
 * A test holds that no colour and no length is written
 * anywhere else in the frame.
 */
import { createContext, useContext, useMemo } from "react"
import { shown, type Look as Resolved } from "@banda/contract/look"
import {
  StyleSheet,
  type TextStyle,
  useColorScheme,
  type ViewStyle,
} from "react-native"

/** The colours of one scheme, by the theme's names. */
export type Look = {
  scheme: "light" | "dark"
  background: string
  foreground: string
  /** Meta and quiet words: `--muted-foreground`. */
  muted: string
  /** Fainter than muted: a count, a hint. */
  faint: string
  /** A title that needs nothing of the Person: the text at 45%. */
  quiet: string
  /** The Top layer, and glass where the phone has none: `--popover`. */
  popover: string
  /** A block: the text at 4% over the ground. */
  block: string
  /** Raised: a chip, a control at rest, the text at 8%. */
  raised: string
  /** The row under the finger, the one chosen: the text at 8%. */
  current: string
  /** A line 1 px wide, and an input's: the text at 8% and 12%. */
  border: string
  input: string
  /** A call's colours, on its mark and time: asks; failed; done; woke. */
  attention: string
  destructive: string
  added: string
  woke: string
  /** A Mark at work, the one working colour, thinned. */
  working: string
  /** The dot of a machine that is linked. */
  linked: string
  /** A float's shadow. */
  shadow: string
}

const dark: Look = {
  scheme: "dark",
  background: "#19191c",
  foreground: "#ededef",
  muted: "#a1a1aa",
  faint: "rgba(161, 161, 170, 0.6)",
  quiet: "rgba(237, 237, 239, 0.45)",
  popover: "#202024",
  block: "rgba(237, 237, 239, 0.04)",
  raised: "rgba(237, 237, 239, 0.08)",
  current: "rgba(237, 237, 239, 0.08)",
  border: "rgba(255, 255, 255, 0.08)",
  input: "rgba(255, 255, 255, 0.12)",
  attention: "#ff8a3d",
  destructive: "#ff6467",
  added: "#22c55e",
  woke: "#f5c542",
  working: "rgba(106, 167, 244, 0.6)",
  linked: "#22c55e",
  shadow: "#000000",
}

const light: Look = {
  scheme: "light",
  background: "#ffffff",
  foreground: "#18181b",
  muted: "#71717a",
  faint: "rgba(113, 113, 122, 0.6)",
  quiet: "rgba(24, 24, 27, 0.45)",
  popover: "#ffffff",
  block: "rgba(24, 24, 27, 0.04)",
  raised: "rgba(24, 24, 27, 0.08)",
  current: "rgba(24, 24, 27, 0.08)",
  border: "rgba(0, 0, 0, 0.08)",
  input: "rgba(0, 0, 0, 0.12)",
  attention: "#e5590a",
  destructive: "#e7000b",
  added: "#15803d",
  woke: "#f5c542",
  working: "rgba(58, 129, 215, 0.8)",
  linked: "#15803d",
  shadow: "#000000",
}

const LOOKS = { dark, light }

/** The look's lengths, the same in both schemes. */
export const size = {
  /** A hairline. */
  line: StyleSheet.hairlineWidth,
  /** Tailwind's steps, 4 px. */
  s1: 4,
  s2: 8,
  s3: 12,
  s4: 16,
  s5: 20,
  s6: 24,
  /** The room round the glass. */
  edge: 12,
  /** What a finger takes: 44 pt. */
  touch: 44,
  /** The bar's corner, so the title stays in the middle; a chip; a
   * menu at its narrowest. */
  side: 72,
  chip: 32,
  menuWide: 220,
  /** The message box at rest, and its round buttons. */
  capsule: 52,
  round: 40,
  /** The radii: a control's; a capsule's and a menu's; round. */
  control: 11,
  box: 26,
  menu: 18,
  full: 999,
  /** Icons: in a row, in a button, the Mark in a row and alone. */
  icon: 16,
  glyph: 20,
  mark: 18,
  face: 40,
  /** The widest the invitation scanner opens. */
  finder: 256,
  /** A Project's sign in a row. */
  sign: 16,
  /** The longest the message box grows, in lines of prose. */
  lines: 6,
} as const

/** The type scale: each level's size and line (`docs/design/README.md`,
 * Type), in the system's font. */
export const type = {
  figure: {
    fontSize: 28,
    lineHeight: 32,
    fontWeight: "700",
    letterSpacing: -0.3,
  },
  title: { fontSize: 16, lineHeight: 24, fontWeight: "600" },
  prose: { fontSize: 15, lineHeight: 24, fontWeight: "400" },
  ui: { fontSize: 14, lineHeight: 20, fontWeight: "400" },
  meta: { fontSize: 12, lineHeight: 16, fontWeight: "400" },
  small: { fontSize: 11, lineHeight: 14, fontWeight: "600" },
} as const

/** The weights a level's words take beside their own. */
export const weight = { medium: "500", strong: "600" } as const

/** A float's lift over the content, where the system draws no glass. */
export const float = {
  elevation: 3,
  shadowOffset: { width: 0, height: 2 },
  shadowOpacity: 0.12,
  shadowRadius: 6,
} as const

/** How far a pressed thing dims, and a thing that cannot be pressed. */
export const dim = { pressed: 0.6, off: 0.4 } as const

export const Theme = createContext<Look>(light)

/** A native view cannot parse CSS like oklch() or var(). Keep the
 * fallback of the selected scheme for tokens it cannot display. */
export function palette(
  machine: Resolved | undefined,
  systemDark: boolean
): Look {
  if (!machine) return systemDark ? LOOKS.dark : LOOKS.light
  const { dark, colors } = shown(machine, systemDark)
  const base = dark ? LOOKS.dark : LOOKS.light
  const color = (key: Exclude<keyof Look, "scheme">, token: string = key) => {
    const value = colors["--" + token]
    return value && /^#(?:[a-f0-9]{3,4}|[a-f0-9]{6}|[a-f0-9]{8})$/i.test(value)
      ? value
      : base[key]
  }
  return {
    ...base,
    background: color("background"),
    foreground: color("foreground"),
    muted: color("muted", "muted-foreground"),
    popover: color("popover"),
    block: color("block"),
    raised: color("raised"),
    current: color("current", "raised"),
    border: color("border"),
    input: color("input"),
    attention: color("attention"),
    destructive: color("destructive"),
    added: color("added"),
    woke: color("woke"),
    working: color("working"),
  }
}

export function usePalette(machine?: Resolved): Look {
  const dark = useColorScheme() === "dark"
  return useMemo(() => palette(machine, dark), [machine, dark])
}

export const useLook = () => useContext(Theme)

/** Styles by their names, a view's or a text's. */
type Styles = Record<string, ViewStyle | TextStyle>

/** Styles made of the look: made once for each scheme, and taken by the
 * scheme the system has now. */
export function sheet<T extends Styles>(make: (look: Look) => T): () => T {
  const made = new WeakMap<Look, T>()
  return () => {
    const look = useLook()
    return useMemo(() => {
      const styles = made.get(look) ?? StyleSheet.create(make(look))
      made.set(look, styles)
      return styles
    }, [look])
  }
}

/** A Mark's colour by what it shows, the design kit's names. */
export const tone = (look: Look, shows: keyof typeof TONES): string =>
  look[TONES[shows]]
const TONES = {
  asks: "attention",
  failed: "destructive",
  done: "added",
  woke: "woke",
  working: "working",
  later: "muted",
  waits_on: "muted",
  open: "foreground",
} as const satisfies Record<string, keyof Look>
