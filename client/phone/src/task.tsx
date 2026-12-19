/**
 * The second screen (ADR 0202, decisions 1 and 2; #4452): the frame's own
 * bar over the page, which shows a Task's Thread as its one Pane, or one
 * not started yet. One view of the page serves every Task: its route
 * changes, and the page keeps its document and its session. The bar's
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

import type { ProjectId } from "@banda/contract"

import type { Drafts } from "./drafts"
import type { Link } from "./link"
import { look } from "./look"
import { MessageBox, type Writes } from "./message"
import { bridge, deaths } from "./page"
import type { Paired } from "./pairing"
import { boxOf, routeTo, type Second, taskOf } from "./screens"
import type { Named } from "./tasks"
import { noPageSaid, startSaid, titleSaid } from "./words"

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

export const Task = memo(function Task({
  link,
  paired,
  second,
  front,
  projects,
  machine,
  waiting,
  shown,
  drafts,
  away,
  onBack,
  onStarted,
  onStartsIn,
}: {
  link: Link
  paired: Paired
  /** What the screen holds. */
  second: Second
  /** Whether this screen is the one in front. */
  front: boolean
  /** The Projects a Task can start in. */
  projects: readonly Named[]
  /** The machine's name. */
  machine: string
  /** How many other Tasks wait for the Person. */
  waiting: number
  shown: Shown
  /** What was written and not sent, by the Task. */
  drafts: Drafts
  /** The machine there is no link to now, by its name. */
  away: string | undefined
  onBack: () => void
  /** A Task the Person was starting is one now. */
  onStarted: (project: ProjectId, task: string) => void
  /** The Person names another Project to start a Task in. */
  onStartsIn: (project: ProjectId) => void
}) {
  const route = routeTo(second)
  // What the page said of the Pane at a route: another route's is not
  // this one's.
  const [said, setSaid] = useState<{ route: string; title: string }>()
  const showing = useRef(route)
  showing.current = route
  const started = useRef(onStarted)
  started.current = onStarted
  const starts = "starts" in second ? second.starts : undefined
  const starting = useRef(starts)
  starting.current = starts
  // The list of Projects is open only on the screen it was opened on.
  const [picks, setPicks] = useState(false)
  useEffect(() => setPicks(false), [starts, front])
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
        // A Pane the page would open is taken where it is the Task a
        // Thread just started as, while the screen still holds the one
        // being started; any other has no screen yet (#3573).
        told: (tells) => {
          if (tells.says === "title")
            setSaid((was) =>
              was?.route === showing.current && was.title === tells.title
                ? was
                : { route: showing.current, title: tells.title }
            )
          else if (tells.says === "writes") writes.current?.(tells)
          else {
            const task = starting.current && taskOf(tells.pane)
            if (task) started.current(tells.project, task)
          }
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
  // The system's back goes to the list from the screen in front only.
  useEffect(() => {
    if (!front) return
    const back = BackHandler.addEventListener("hardwareBackPress", () => {
      onBack()
      return true
    })
    return () => back.remove()
  }, [front, onBack])

  const row = "row" in second ? second.row : undefined
  const title = starts
    ? startSaid.title
    : (said?.route === route && said.title) ||
      (row ? titleSaid(row.task) : startSaid.title)
  const within = starts
    ? undefined
    : [row?.in, machine].filter(Boolean).join(" · ")

  const bar = (
    <View style={styles.bar}>
      <Pressable
        accessibilityLabel={startSaid.back(waiting)}
        accessibilityRole="button"
        hitSlop={look.gap}
        onPress={onBack}
        style={styles.back}
      >
        <Text style={styles.chevron}>‹</Text>
        {waiting > 0 ? <Text style={styles.count}>{waiting}</Text> : null}
      </Pressable>
      <View style={styles.titles}>
        <Text numberOfLines={1} style={styles.title}>
          {title}
        </Text>
        {within ? (
          <Text numberOfLines={1} style={styles.within}>
            {within}
          </Text>
        ) : null}
      </View>
      {/* The bar's other end holds a Task's tabs (#3573): none yet, and
          the title stays in the middle. */}
      <View style={styles.back} />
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
        <View style={styles.page}>
          <shown.View
            key={view}
            ref={at}
            route={route}
            style={styles.page}
            onLoad={({ nativeEvent }) => page.loaded(nativeEvent.token)}
            onSays={({ nativeEvent }) => page.heard(nativeEvent.line)}
            onGone={died}
          />
          {starts ? (
            // Until its first message a Task has nothing to show: the
            // frame says what the screen is for, over the page, and takes
            // the touches the page under it would.
            <View style={styles.starts}>
              <Text style={styles.asks}>{startSaid.asks}</Text>
              <Text style={styles.words}>{startSaid.how}</Text>
            </View>
          ) : null}
        </View>
      )}
      {stopped || !starts ? null : (
        <View style={styles.picks}>
          {picks
            ? projects.map(({ id, name }) => (
                <Pressable
                  key={id}
                  accessibilityRole="button"
                  accessibilityState={{ selected: id === starts }}
                  onPress={() => {
                    setPicks(false)
                    onStartsIn(id)
                  }}
                  style={styles.pick}
                >
                  <Text style={id === starts ? styles.picked : styles.within}>
                    {name}
                  </Text>
                </Pressable>
              ))
            : null}
          <View style={styles.labels}>
            <Pressable
              accessibilityLabel={startSaid.project}
              accessibilityRole="button"
              disabled={projects.length < 2}
              hitSlop={look.gap}
              onPress={() => setPicks((open) => !open)}
              style={styles.label}
            >
              <Text numberOfLines={1} style={styles.picked}>
                {projects.find(({ id }) => id === starts)?.name ?? ""}
                {projects.length > 1 ? " ⌄" : ""}
              </Text>
            </Pressable>
            <View style={styles.label}>
              <Text numberOfLines={1} style={styles.within}>
                {startSaid.agent(machine)}
              </Text>
            </View>
          </View>
        </View>
      )}
      {stopped ? null : (
        <MessageBox
          // A Task's box is its own: what was written for one is not
          // another's.
          key={boxOf(second)}
          task={boxOf(second)}
          drafts={drafts}
          asks={starts ? startSaid.box : undefined}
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
  back: {
    alignItems: "center",
    flexDirection: "row",
    gap: look.gap / 3,
    minWidth: look.send,
  },
  chevron: { color: look.foreground, fontSize: look.title },
  count: { color: look.warning, fontSize: look.text, fontWeight: "600" },
  titles: { alignItems: "center", flex: 1, gap: 2 },
  title: { color: look.foreground, fontSize: look.text, fontWeight: "600" },
  within: { color: look.muted, fontSize: look.small },
  page: { flex: 1 },
  starts: {
    bottom: 0,
    left: 0,
    position: "absolute",
    right: 0,
    top: 0,
    alignItems: "center",
    backgroundColor: look.background,
    gap: look.gap,
    justifyContent: "center",
    padding: look.pad * 2,
  },
  asks: { color: look.foreground, fontSize: look.text, fontWeight: "600" },
  picks: { gap: look.gap / 2, paddingHorizontal: look.gap },
  labels: { flexDirection: "row", gap: look.gap / 2 },
  label: {
    borderColor: look.border,
    borderRadius: look.radius * 2,
    borderWidth: StyleSheet.hairlineWidth,
    paddingHorizontal: look.gap,
    paddingVertical: look.gap / 2,
  },
  pick: { paddingHorizontal: look.gap, paddingVertical: look.gap / 2 },
  picked: { color: look.foreground, fontSize: look.small },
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
