/**
 * A Task's screen (ADR 0202, decisions 1 and 2): the frame's own bar over
 * the page, which shows the Task's Thread as its one Pane. The bar's
 * title is what the page says of its Pane; the rest of what crosses is
 * `page.ts`'s.
 */
import { type ComponentType, useEffect, useMemo, useState } from "react"
import {
  BackHandler,
  Pressable,
  StyleSheet,
  Text,
  View,
  type ViewStyle,
} from "react-native"

import { oneRoute } from "@banda/contract/one"

import type { Link } from "./link"
import { look } from "./look"
import { bridge } from "./page"
import type { Paired } from "./pairing"
import type { Row } from "./tasks"

/** The page's native view (`modules/banda-page`), as the frame uses it. */
export type Shown = {
  View: ComponentType<{
    /** What the page shows, as its address's fragment. */
    route: string
    style?: ViewStyle
    /** A load of the main document began, with the token written into it. */
    onLoad: (event: { nativeEvent: { token: string } }) => void
    /** A line the main document wrote. */
    onSays: (event: { nativeEvent: { line: string } }) => void
    /** The page's renderer died: it loads anew. */
    onGone: () => void
  }>
  /** Writes `line` to the main document that carries `token`. */
  say: (token: string, line: string) => unknown
}

/** The page's route to a Task as its one Pane, without its `#`: the
 * Task's kind is the Agents module's, and the place writes for the Pane,
 * so the page draws no message box of its own. */
export const routeTo = ({ project, task }: Row): string =>
  oneRoute({
    project,
    kind: "agents.task",
    shows: task.id,
    writes: true,
  }).slice(1)

export function Task({
  link,
  paired,
  row,
  shown,
  onBack,
}: {
  link: Link
  paired: Paired
  row: Row
  shown: Shown
  onBack: () => void
}) {
  const [title, setTitle] = useState<string>()
  const page = useMemo(
    () =>
      bridge(link, paired, {
        say: (token, line) => void shown.say(token, line),
        // A Pane the page would open has no place yet: the frame's three
        // screens take it (#2993, slice 4).
        told: (tells) => {
          if (tells.says === "title") setTitle(tells.title)
        },
      }),
    [link, paired, shown]
  )
  // The screen closed: the page's sockets end with it.
  useEffect(() => page.gone, [page])
  useEffect(() => {
    const back = BackHandler.addEventListener("hardwareBackPress", () => {
      onBack()
      return true
    })
    return () => back.remove()
  }, [onBack])

  return (
    <View style={styles.screen}>
      <View style={styles.bar}>
        <Pressable
          accessibilityLabel="Back to Tasks"
          accessibilityRole="button"
          hitSlop={look.gap}
          onPress={onBack}
        >
          <Text style={styles.back}>‹ Tasks</Text>
        </Pressable>
        <Text numberOfLines={1} style={styles.title}>
          {title || row.task.title || "New Task"}
        </Text>
      </View>
      <shown.View
        route={routeTo(row)}
        style={styles.page}
        onLoad={({ nativeEvent }) => page.loaded(nativeEvent.token)}
        onSays={({ nativeEvent }) => page.heard(nativeEvent.line)}
        onGone={page.gone}
      />
    </View>
  )
}

const styles = StyleSheet.create({
  screen: { flex: 1 },
  bar: {
    alignItems: "center",
    borderBottomColor: look.border,
    borderBottomWidth: StyleSheet.hairlineWidth,
    flexDirection: "row",
    gap: look.gap,
    paddingHorizontal: look.pad,
    paddingVertical: look.gap,
  },
  back: { color: look.muted, fontSize: look.text },
  title: {
    color: look.foreground,
    flex: 1,
    fontSize: look.text,
    fontWeight: "600",
  },
  page: { flex: 1 },
})
