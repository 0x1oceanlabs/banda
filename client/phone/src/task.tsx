/**
 * A Task's screen (ADR 0202, decisions 1 and 2): the frame's own bar over
 * the page, which shows the Task's Thread as its one Pane. The bar's
 * title is what the page says of its Pane; the rest of what crosses is
 * `page.ts`'s.
 */
import {
  type ComponentType,
  memo,
  useCallback,
  type RefAttributes,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  AppState,
  BackHandler,
  KeyboardAvoidingView,
  Pressable,
  StyleSheet,
  Text,
  View,
  type ViewStyle,
} from "react-native"

import { oneRoute } from "@banda/contract/one"

import type { Link } from "./link"
import { look } from "./look"
import { MessageBox, type Writes } from "./message"
import { bridge, deaths } from "./page"
import type { Paired } from "./pairing"
import type { Row } from "./tasks"
import { noPageSaid, titleSaid } from "./words"

/** What a view of the page does when asked. */
type Says = {
  /** Writes `line` to its main document, if that still carries `token`. */
  say: (token: string, line: string) => unknown
}

/** The page's native view (`modules/banda-page`), as the frame uses it. */
export type Shown = {
  View: ComponentType<
    {
      /** What the page shows, as its address's fragment. */
      route: string
      style?: ViewStyle
      /** A load of the main document began, with its token. */
      onLoad: (event: { nativeEvent: { token: string } }) => void
      /** A line the main document wrote. */
      onSays: (event: { nativeEvent: { line: string } }) => void
      /** The page's renderer died, and the view shows nothing more: a
       * new view loads the page anew. */
      onGone: () => void
    } & RefAttributes<Says>
  >
  /** Whether this phone's WebView can show the page at all. */
  able: () => boolean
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

export const Task = memo(function Task({
  link,
  paired,
  row,
  shown,
  away,
  onBack,
}: {
  link: Link
  paired: Paired
  row: Row
  shown: Shown
  /** The machine there is no link to now, by its name. */
  away: string | undefined
  onBack: () => void
}) {
  const [title, setTitle] = useState<string>()
  // The page's view, by its number: a new one loads the page anew.
  const [view, setView] = useState(0)
  const anew = () => setView((was) => was + 1)
  const at = useRef<Says>(null)
  const [stopped, setStopped] = useState(false)
  const life = useMemo(() => deaths(), [])
  /** The renderer died while the app was not in front: the page loads
   * anew when it is. */
  const waits = useRef(false)
  const able = useMemo(() => shown.able(), [shown])
  /** The message box's way to take what the page would write. */
  const writes = useRef<((tells: Writes) => void) | null>(null)
  const takes = useCallback((put: (tells: Writes) => void) => {
    writes.current = put
    return () => {
      writes.current = null
    }
  }, [])
  const page = useMemo(
    () =>
      bridge(link, paired, {
        say: (token, line) => void at.current?.say(token, line),
        // A Pane the page would open has no place yet: the frame's three
        // screens take it (#2993, slice 4).
        told: (tells) => {
          if (tells.says === "title") setTitle(tells.title)
          else if (tells.says === "writes") writes.current?.(tells)
        },
      }),
    [link, paired]
  )
  // The screen closed: the page's sockets end with it.
  useEffect(() => page.gone, [page])
  useEffect(() => {
    const state = AppState.addEventListener("change", (now) => {
      if (now !== "active" || !waits.current) return
      waits.current = false
      anew()
    })
    return () => state.remove()
  }, [])
  const route = routeTo(row)
  const written = useCallback(
    (text: string) => page.written(text, route),
    [page, route]
  )
  const died = () => {
    page.gone()
    if (!life.died(Date.now())) setStopped(true)
    else if (AppState.currentState === "active") anew()
    else waits.current = true
  }
  useEffect(() => {
    const back = BackHandler.addEventListener("hardwareBackPress", () => {
      onBack()
      return true
    })
    return () => back.remove()
  }, [onBack])

  const bar = (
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
        {title || titleSaid(row.task)}
      </Text>
    </View>
  )
  if (!able)
    return (
      <View style={styles.screen}>
        {bar}
        <View style={styles.said}>
          <Text style={styles.words}>{noPageSaid.old}</Text>
        </View>
      </View>
    )
  return (
    // Neither system lays the screen out again for its keyboard: the
    // padding is the keyboard's height over this view, so the box and the
    // page stay above it.
    <KeyboardAvoidingView style={styles.screen} behavior="padding">
      {bar}
      {stopped ? (
        <View style={styles.said}>
          <Text style={styles.words}>{noPageSaid.stopped}</Text>
          <Pressable
            accessibilityRole="button"
            hitSlop={look.gap}
            onPress={() => {
              life.again()
              setStopped(false)
              anew()
            }}
          >
            <Text style={styles.again}>Try again</Text>
          </Pressable>
        </View>
      ) : (
        <shown.View
          key={view}
          ref={at}
          route={route}
          style={styles.page}
          onLoad={({ nativeEvent }) => page.loaded(nativeEvent.token)}
          onSays={({ nativeEvent }) => page.heard(nativeEvent.line)}
          onGone={died}
        />
      )}
      {stopped ? null : (
        <MessageBox
          task={row.task.id}
          away={away}
          written={written}
          takes={takes}
        />
      )}
    </KeyboardAvoidingView>
  )
})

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
  said: {
    alignItems: "center",
    flex: 1,
    gap: look.pad,
    justifyContent: "center",
    padding: look.pad,
  },
  words: { color: look.muted, fontSize: look.text, textAlign: "center" },
  again: { color: look.foreground, fontSize: look.text, fontWeight: "600" },
})
