/**
 * The frame's pictures (#4494): lucide's icons, as the window's, by their
 * paths (ISC; `docs/design/kit/LICENSE-LUCIDE`), and Banda's Mark, still,
 * as the design kit draws it (`marks.ts`, written by `scripts/marks.mjs`).
 * One stroke, in the colour given.
 */
import { Text, View } from "react-native"
import Svg, { Path, SvgXml } from "react-native-svg"

import { sheet, size, type } from "./look"
import { MARKS } from "./marks"

/** lucide's paths, on its grid of 24. */
const PATHS = {
  "chevron-left": ["m15 18-6-6 6-6"],
  "chevron-down": ["m6 9 6 6 6-6"],
  settings: [
    "M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915",
    "M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  ],
  scan: [
    "M3 7V5a2 2 0 0 1 2-2h2m10 0h2a2 2 0 0 1 2 2v2m0 10v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2M7 12h10",
  ],
  plus: ["M5 12h14", "M12 5v14"],
  "arrow-up": ["m5 12 7-7 7 7", "M12 19V5"],
  check: ["M20 6 9 17l-5-5"],
  monitor: [
    "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
    "M12 17v4",
    "M8 21h8",
  ],
  folder: [
    "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
  ],
} as const

/** lucide's grid and stroke. */
const GRID = 24
const STROKE = 2

export function Icon({
  name,
  color,
  at = size.icon,
}: {
  name: keyof typeof PATHS
  color: string
  at?: number
}) {
  return (
    <Svg
      width={at}
      height={at}
      viewBox={`0 0 ${GRID} ${GRID}`}
      fill="none"
      stroke={color}
      strokeWidth={STROKE}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {PATHS[name].map((d) => (
        <Path key={d} d={d} />
      ))}
    </Svg>
  )
}

/** What a Mark shows, by the kit's names. */
export type Shows = keyof typeof MARKS

/** Banda's Mark, still: its shape says the state, its colour is given. */
export const Mark = ({
  shows,
  color,
  at = size.mark,
}: {
  shows: Shows
  color: string
  at?: number
}) => <SvgXml xml={MARKS[shows]} width={at} height={at} color={color} />

/** A Project's sign in small: its first letter on a quiet square. */
export function Sign({ name }: { name: string }) {
  const styles = useStyles()
  return (
    <View style={styles.sign}>
      <Text style={styles.signText}>{[...name][0]?.toUpperCase()}</Text>
    </View>
  )
}

/** Whether the link to a machine is open. */
export function Dot({ open }: { open: boolean }) {
  const styles = useStyles()
  return <View style={[styles.dot, open && styles.dotOn]} />
}

const useStyles = sheet((look) => ({
  dot: {
    backgroundColor: look.muted,
    borderRadius: size.full,
    height: size.s2,
    width: size.s2,
  },
  dotOn: { backgroundColor: look.linked },
  sign: {
    alignItems: "center",
    backgroundColor: look.raised,
    borderRadius: size.s1,
    height: size.sign,
    justifyContent: "center",
    width: size.sign,
  },
  signText: { ...type.small, color: look.muted },
}))
