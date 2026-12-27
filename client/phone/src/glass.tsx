/**
 * Glass, the control layer's material (#4494; the phone's decision 11):
 * the system's Liquid Glass where the phone has it, and a solid material
 * where it does not, Android among them: the same layout, and no
 * imitation of glass. Content never takes it.
 */
import { GlassView, isLiquidGlassAvailable } from "expo-glass-effect"
import type { ReactNode } from "react"
import { Platform, type StyleProp, View, type ViewStyle } from "react-native"
import Svg, { Defs, LinearGradient, Rect, Stop } from "react-native-svg"

import { float, sheet, size, useLook } from "./look"

/** Whether this phone draws the system's glass: asked once. */
const GLASS = Platform.OS === "ios" && isLiquidGlassAvailable()

export function Glass({
  children,
  pressed = false,
  style,
}: {
  children?: ReactNode
  /** Whether it answers a finger as the system's glass buttons do. */
  pressed?: boolean
  style?: StyleProp<ViewStyle>
}) {
  const styles = useStyles()
  const look = useLook()
  return GLASS ? (
    <GlassView
      colorScheme={look.scheme}
      glassEffectStyle="regular"
      isInteractive={pressed}
      style={style}
    >
      {children}
    </GlassView>
  ) : (
    <View style={[styles.solid, style]}>{children}</View>
  )
}

/** Calm words where something is missing, floating over the content:
 * grey, never red. */
export function Notice({ children }: { children: ReactNode }) {
  const styles = useStyles()
  return <Glass style={styles.notice}>{children}</Glass>
}

/**
 * The edge where content goes under the glass: the ground whole for
 * `solid` from the screen's edge, then fading out over `fades`, with no
 * line. `up` for the bottom edge.
 */
export function Fade({
  solid,
  fades,
  up = false,
}: {
  solid: number
  fades: number
  up?: boolean
}) {
  const look = useLook()
  const styles = useStyles()
  if (solid + fades <= 0) return null
  // One gradient a direction, the same wherever it is drawn: two of one
  // id share the first's, on this screen and on the one beside it. So
  // the whole part is a view of its own, and no stop moves with it.
  const id = up ? "fade-up" : "fade-down"
  return (
    <View
      pointerEvents="none"
      style={[styles.fade, up ? styles.fadeUp : styles.fadeDown]}
    >
      <View style={[styles.ground, { height: Math.max(solid, 0) }]} />
      <Svg width="100%" height={Math.max(fades, 0)}>
        <Defs>
          <LinearGradient
            id={id}
            x1="0"
            y1={up ? "1" : "0"}
            x2="0"
            y2={up ? "0" : "1"}
          >
            <Stop offset="0" stopColor={look.background} stopOpacity="1" />
            <Stop offset="1" stopColor={look.background} stopOpacity="0" />
          </LinearGradient>
        </Defs>
        <Rect width="100%" height="100%" fill={`url(#${id})`} />
      </Svg>
    </View>
  )
}

const useStyles = sheet((look) => ({
  solid: {
    ...float,
    backgroundColor: look.popover,
    borderColor: look.input,
    borderWidth: size.line,
    shadowColor: look.shadow,
  },
  notice: {
    alignItems: "flex-start",
    borderRadius: size.box,
    gap: size.s2,
    paddingHorizontal: size.s4,
    paddingVertical: size.s3,
  },
  fade: { left: 0, position: "absolute", right: 0 },
  fadeDown: { top: 0 },
  fadeUp: { bottom: 0, flexDirection: "column-reverse" },
  ground: { backgroundColor: look.background },
}))
