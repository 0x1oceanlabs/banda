/**
 * The frame's colours and lengths, in one place. They follow the Banda
 * look's dark theme by hand: the theme's tokens are CSS, which a native
 * view does not read, and reach the frame with the slice that draws the
 * mock's screens.
 */
export const look = {
  background: "#0b0b0c",
  card: "#161618",
  border: "#27272a",
  foreground: "#fafafa",
  muted: "#a1a1aa",
  primary: "#fafafa",
  primaryForeground: "#0b0b0c",
  warning: "#f59e0b",
  destructive: "#ef4444",
  radius: 10,
  gap: 12,
  pad: 16,
  text: 15,
  small: 13,
  title: 22,
  /** The Send button, across. */
  send: 36,
} as const
