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
  plus: ["M5 12h14", "M12 5v14"],
  "arrow-up": ["m5 12 7-7 7 7", "M12 19V5"],
  check: ["M20 6 9 17l-5-5"],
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

const useStyles = sheet((look) => ({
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
