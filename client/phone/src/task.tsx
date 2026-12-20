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
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  AppState,
  BackHandler,
  KeyboardAvoidingView,
  type LayoutChangeEvent,
  Pressable,
  Text,
  View,
  type ViewStyle,
} from "react-native"
import { useSafeAreaInsets } from "react-native-safe-area-context"

import type { ProjectId } from "@banda/contract"

import { boxed } from "./box"
import type { Drafts } from "./drafts"
import type { Link } from "./link"
import { Fade, Glass } from "./glass"
import { Icon, Mark, Sign } from "./icons"
import { dim, float, sheet, size, type, useLook, weight } from "./look"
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
  // Whether a Question stands open in the Pane at a route, as the page
  // says: while one does, its card has the message box's place (#4513).
  const [asked, setAsked] = useState<{ route: string; open: boolean }>()
  const showing = useRef(route)
  const box = useRef(boxOf(second))
  const started = useRef(onStarted)
  const starts = "starts" in second ? second.starts : undefined
  const starting = useRef(starts)
  // What the page's words are read against is what the screen shows now.
  useLayoutEffect(() => {
    showing.current = route
    box.current = boxOf(second)
    started.current = onStarted
    starting.current = starts
  })
  // The list of Projects is open only on the screen it was opened on.
  const [picks, setPicks] = useState(false)
  const [on, setOn] = useState({ starts, front })
  if (on.starts !== starts || on.front !== front) {
    setOn({ starts, front })
    setPicks(false)
  }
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
      // The page speaks later: nothing here reads a ref while the screen
      // is drawn.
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
          else if (tells.says === "writes") {
            // With no box open, as while a Question has its place, the
            // text waits in the Task's draft as it would in the box.
            if (writes.current) writes.current(tells)
            else
              drafts.keep(
                box.current,
                boxed(
                  { text: drafts.of(box.current) },
                  {
                    does: "writes",
                    text: tells.text,
                    ...(tells.quote && { quote: true }),
                  }
                ).text
              )
          } else if (tells.says === "asking")
            setAsked({ route: showing.current, open: tells.open })
          else {
            const task = starting.current && taskOf(tells.pane)
            if (task) started.current(tells.project, task)
          }
        },
      }),
    [link, paired, drafts]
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
  /** The Project a Task being started is in, by its name. */
  const named = projects.find(({ id }) => id === starts)?.name ?? ""

  const styles = useStyles()
  const look = useLook()
  const insets = useSafeAreaInsets()
  const asking = !starts && asked?.route === route && asked.open
  // The page fills the screen, under the bar and the box (#4512): it is
  // told how much of it they cover and pads what scrolls by them itself.
  // The foot's top moves with the keyboard, the box and its notices.
  const [high, setHigh] = useState(0)
  const [top, setTop] = useState(0)
  const [foot, setFoot] = useState<number>()
  const laid = top > 0 && high > 0 && foot !== undefined
  const bottom = laid ? Math.max(high - foot, insets.bottom) : 0
  useEffect(() => {
    if (laid) page.under(top, bottom)
  }, [page, laid, top, bottom])
  const tall =
    (set: (height: number) => void, of: "height" | "y") =>
    ({ nativeEvent }: LayoutChangeEvent) =>
      set(nativeEvent.layout[of])
  // The bar: no strip and no line, a glass button in its corner, and the
  // title in the middle whatever the button holds.
  const bar = (
    <View
      onLayout={tall(setTop, "height")}
      style={[styles.bar, { paddingTop: insets.top }]}
    >
      <View style={styles.side}>
        <Pressable
          accessibilityLabel={startSaid.back(waiting)}
          accessibilityRole="button"
          onPress={onBack}
        >
          <Glass pressed style={styles.back}>
            <Icon name="chevron-left" color={look.foreground} at={size.glyph} />
            {waiting > 0 ? <Text style={styles.count}>{waiting}</Text> : null}
          </Glass>
        </Pressable>
      </View>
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
      {/* The bar's other corner holds a Task's tabs (#3573): none yet, and
          the title stays in the middle. */}
      <View style={styles.side} />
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
    <View onLayout={tall(setHigh, "height")} style={styles.screen}>
      {stopped ? (
        <View style={styles.said}>
          <Text style={styles.words}>{noPageSaid.stopped}</Text>
          <Pressable
            accessibilityRole="button"
            hitSlop={size.s3}
            onPress={() => {
              life.again()
              setStopped(false)
              anew()
            }}
          >
            <Text style={styles.again}>{noPageSaid.again}</Text>
          </Pressable>
        </View>
      ) : (
        <View style={styles.fill}>
          {/* Under the cover of a Task not started the page is no one's
              to read: a screen reader passes it too. */}
          <View
            accessibilityElementsHidden={Boolean(starts)}
            importantForAccessibility={starts ? "no-hide-descendants" : "auto"}
            style={styles.page}
          >
            <shown.View
              // Another machine's page is another document: its place is
              // asked for as it loads.
              key={`${paired.hostKey} ${view}`}
              ref={at}
              route={route}
              style={styles.page}
              onLoad={({ nativeEvent }) => {
                // What the old document said of a Question is not the
                // new one's, which says its own.
                setAsked(undefined)
                page.loaded(nativeEvent.token)
              }}
              onSays={({ nativeEvent }) => page.heard(nativeEvent.line)}
              onGone={died}
            />
          </View>
          {starts ? (
            // Until its first message a Task has nothing to show: the
            // frame says what the screen is for, over the page, and takes
            // the touches the page under it would. Its words stand in the
            // room the keyboard and the box leave.
            <View style={[styles.starts, { paddingBottom: bottom }]}>
              <Mark shows="open" color={look.foreground} at={size.face} />
              <Text style={styles.asks}>{startSaid.asks}</Text>
              <Text style={styles.words}>{startSaid.how}</Text>
            </View>
          ) : (
            // The feed goes under the glass with no line: the ground
            // takes it at both edges.
            <>
              <Fade
                solid={Math.max(top - size.s3, insets.top)}
                fades={size.s6}
              />
              <Fade up solid={insets.bottom} fades={size.s6} />
            </>
          )}
        </View>
      )}
      {/* The controls lie over the page. Neither system lays the screen
          out again for its keyboard: the padding is the keyboard's height
          under them, so the box stays above it. */}
      <KeyboardAvoidingView
        behavior="padding"
        pointerEvents="box-none"
        style={styles.fill}
      >
        {bar}
        <View pointerEvents="none" style={styles.page} />
        <View onLayout={tall(setFoot, "y")}>
          {stopped || !starts ? null : (
            <View style={styles.picks}>
              {picks ? (
                <View style={styles.menu}>
                  {projects.map(({ id, name }) => {
                    // A Task of no Project is the last, apart, as the window
                    // has it.
                    const none = name === startSaid.none
                    return (
                      <View key={id}>
                        {none && projects.length > 1 ? (
                          <View style={styles.apart} />
                        ) : null}
                        <Pressable
                          accessibilityRole="button"
                          accessibilityState={{ selected: id === starts }}
                          onPress={() => {
                            setPicks(false)
                            onStartsIn(id)
                          }}
                          style={({ pressed }) => [
                            styles.item,
                            pressed && styles.itemPressed,
                          ]}
                        >
                          {none ? (
                            <Icon name="folder" color={look.muted} />
                          ) : (
                            <Sign name={name} />
                          )}
                          <Text numberOfLines={1} style={styles.itemText}>
                            {name}
                          </Text>
                          {id === starts ? (
                            <Icon name="check" color={look.foreground} />
                          ) : null}
                        </Pressable>
                      </View>
                    )
                  })}
                </View>
              ) : null}
              <View style={styles.labels}>
                <Pressable
                  accessibilityLabel={startSaid.project}
                  accessibilityRole="button"
                  accessibilityState={{ expanded: picks }}
                  disabled={projects.length < 2}
                  hitSlop={size.s2}
                  onPress={() => setPicks((open) => !open)}
                  style={({ pressed }) => [styles.label, pressed && styles.dim]}
                >
                  {named === startSaid.none ? null : <Sign name={named} />}
                  <Text numberOfLines={1} style={styles.labelText}>
                    {named}
                  </Text>
                  {projects.length > 1 ? (
                    <Icon name="chevron-down" color={look.muted} at={size.s3} />
                  ) : null}
                </Pressable>
                <View style={styles.label}>
                  <Text numberOfLines={1} style={styles.labelText}>
                    {startSaid.agent(machine)}
                  </Text>
                </View>
              </View>
            </View>
          )}
          {stopped || asking ? null : (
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
        </View>
      </KeyboardAvoidingView>
    </View>
  )
})

const useStyles = sheet((look) => ({
  // A screen keeps its glass's halo to itself: the list stands beside it.
  screen: { backgroundColor: look.background, flex: 1, overflow: "hidden" },
  // Over the page, so the glass's halo falls on it and is not cut at its edge.
  bar: {
    alignItems: "center",
    flexDirection: "row",
    paddingBottom: size.s2,
    paddingHorizontal: size.edge,
    zIndex: 1,
  },
  side: { alignItems: "flex-start", width: size.side },
  back: {
    alignItems: "center",
    borderRadius: size.full,
    flexDirection: "row",
    gap: size.s1,
    justifyContent: "center",
    minHeight: size.touch,
    minWidth: size.touch,
    paddingHorizontal: size.s3,
  },
  count: {
    ...type.ui,
    color: look.attention,
    fontVariant: ["tabular-nums"],
    fontWeight: weight.strong,
  },
  titles: { alignItems: "center", flex: 1 },
  title: { ...type.ui, color: look.foreground, fontWeight: weight.strong },
  within: { ...type.meta, color: look.muted },
  page: { flex: 1 },
  fill: { bottom: 0, left: 0, position: "absolute", right: 0, top: 0 },
  starts: {
    alignItems: "center",
    backgroundColor: look.background,
    bottom: 0,
    gap: size.s3,
    justifyContent: "center",
    left: 0,
    paddingHorizontal: size.s6 + size.s4,
    position: "absolute",
    right: 0,
    top: 0,
  },
  asks: { ...type.title, color: look.foreground, marginTop: size.s2 },
  picks: { gap: size.s2, paddingHorizontal: size.edge },
  menu: {
    ...float,
    alignSelf: "flex-start",
    backgroundColor: look.popover,
    borderColor: look.input,
    borderRadius: size.menu,
    borderWidth: size.line,
    minWidth: size.menuWide,
    padding: size.s1 + size.s1 / 2,
    shadowColor: look.shadow,
  },
  apart: {
    backgroundColor: look.border,
    height: size.line,
    marginHorizontal: size.s3,
    marginVertical: size.s1,
  },
  item: {
    alignItems: "center",
    borderRadius: size.control,
    flexDirection: "row",
    gap: size.s3,
    minHeight: size.touch,
    paddingHorizontal: size.s3,
  },
  itemPressed: { backgroundColor: look.current },
  itemText: { ...type.ui, color: look.foreground, flex: 1 },
  labels: { flexDirection: "row", gap: size.s2 },
  label: {
    alignItems: "center",
    borderColor: look.input,
    borderRadius: size.full,
    borderWidth: size.line,
    flexDirection: "row",
    flexShrink: 1,
    gap: size.s2,
    minHeight: size.chip,
    paddingHorizontal: size.s3,
  },
  labelText: { ...type.meta, color: look.foreground, flexShrink: 1 },
  dim: { opacity: dim.pressed },
  said: {
    alignItems: "center",
    flex: 1,
    gap: size.s4,
    justifyContent: "center",
    padding: size.s6,
  },
  words: { ...type.ui, color: look.muted, textAlign: "center" },
  again: { ...type.ui, color: look.foreground, fontWeight: weight.strong },
}))
