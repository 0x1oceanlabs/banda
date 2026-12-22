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
  type ReactNode,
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
  ScrollView,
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
import { type Bridge, bridge, deaths } from "./page"
import type { Paired } from "./pairing"
import {
  boxOf,
  projectOf,
  routeTo,
  type Second,
  type Start,
  startsIn,
  tabOf,
  taskOf,
} from "./screens"
import type { Reached } from "./tasks"
import { boxSaid, listSaid, noPageSaid, startSaid, titleSaid } from "./words"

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
  machines,
  waiting,
  shown,
  drafts,
  onBack,
  onStarted,
  sending,
  onSending,
  onStartsIn,
}: {
  link: Link
  paired: Paired
  /** What the screen holds. */
  second: Second
  /** Whether this screen is the one in front. */
  front: boolean
  /** The machines and Projects a Task can start in. */
  machines: readonly Reached[]
  /** How many other Tasks wait for the Person. */
  waiting: number
  shown: Shown
  /** What was written and not sent, by the Task. */
  drafts: Drafts
  onBack: () => void
  /** A Task the Person was starting is one now. */
  onStarted: (machine: string, project: ProjectId, task: string) => void
  /** Keep the destination while its first message is on the way. */
  sending: boolean
  onSending: (pending: boolean) => void
  /** The Person names another Project to start a Task in. */
  onStartsIn: (where: Start) => void
}) {
  // Back leaves the page mounted. Retire this visit's route so a late
  // reply cannot open a tab when the Person returns to the same Task.
  const starts = "starts" in second ? second.starts : undefined
  const [picks, setPicks] = useState<"project" | "machine">()
  const [on, setOn] = useState({ starts, front, visit: 0 })
  if (on.starts !== starts || on.front !== front) {
    const visit = on.front && !front ? on.visit + 1 : on.visit
    setOn({ starts, front, visit })
    setPicks(undefined)
  }
  const owner = routeTo(second, undefined, on.visit)
  const [tab, setTab] = useState<{
    paired: Paired
    owner: string
    thread: string
  }>()
  const side =
    front && tab?.paired === paired && tab.owner === owner
      ? tab.thread
      : undefined
  if (tab && !side) setTab(undefined)
  const route = side ? routeTo(second, side, on.visit) : owner
  const name = boxOf(second, side)
  const back = useCallback(() => {
    if (side) setTab(undefined)
    else onBack()
  }, [side, onBack])
  // A route can occur on two machines. A title or a Question belongs
  // to the document that spoke, even if the route stays the same.
  const [said, setSaid] = useState<{
    paired: Paired
    route: string
    title: string
  }>()
  // Whether a Question stands open in the Pane at a route, as the page
  // says: while one does, its card has the message box's place (#4513).
  const [asked, setAsked] = useState<{
    paired: Paired
    route: string
    open: boolean
  }>()
  const showing = useRef(route)
  const box = useRef(name)
  const started = useRef(onStarted)
  const starting = useRef(starts)
  // What the page's words are read against is what the screen shows now.
  useLayoutEffect(() => {
    showing.current = route
    box.current = name
    started.current = onStarted
    starting.current = starts
  })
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
  // Wire the view after it mounts. A callback from the previous
  // document must never send a message through another machine's page.
  const current = useRef<{ paired: Paired; page: Bridge } | null>(null)
  useLayoutEffect(() => {
    const page = bridge(link, paired, {
      say: (token, line) => void at.current?.say(token, line),
      // Only the visible route on this document can write or change tabs.
      told: (tells) => {
        const route = showing.current
        if (tells.route !== `#${route}`) return
        if (tells.says === "title") {
          setSaid((was) =>
            was?.paired === paired &&
            was.route === route &&
            was.title === tells.title
              ? was
              : { paired, route, title: tells.title }
          )
        } else if (tells.says === "writes") {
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
          setAsked({ paired, route, open: tells.open })
        else {
          const task = starting.current && taskOf(tells.pane)
          if (task) return started.current(second.machine, tells.project, task)
          const next = tabOf(route, tells)
          if (next === null) setTab(undefined)
          else if (next) setTab({ paired, owner: route, thread: next })
        }
      },
    })
    current.current = { paired, page }
    return () => {
      current.current = null
      page.gone()
    }
  }, [link, paired, drafts, second.machine])
  useEffect(() => {
    const state = AppState.addEventListener("change", (now) => {
      if (now !== "active" || !waits.current) return
      waits.current = false
      anew()
    })
    return () => state.remove()
  }, [])
  const written = useCallback(
    (text: string) => {
      if (current.current?.paired !== paired || showing.current !== route)
        return Promise.resolve({ unsent: boxSaid.gone })
      const sent = current.current.page.written(text, route)
      if (!starts) return sent
      onSending(true)
      return sent.finally(() => onSending(false))
    },
    [paired, route, starts, onSending]
  )
  const died = () => {
    setTab(undefined)
    current.current?.page.gone()
    if (!life.died(Date.now())) setStopped(true)
    else if (AppState.currentState === "active") anew()
    else waits.current = true
  }
  // Back on a tab returns to its Task. From the Task it opens the list.
  useEffect(() => {
    if (!front) return
    const presses = BackHandler.addEventListener("hardwareBackPress", () => {
      back()
      return true
    })
    return () => presses.remove()
  }, [front, back])

  const row = "row" in second ? second.row : undefined
  const title = side
    ? startSaid.side
    : starts
      ? startSaid.title
      : (said?.paired === paired && said.route === route && said.title) ||
        (row ? titleSaid(row.task) : startSaid.title)
  const its = machines.find(({ key }) => key === second.machine)
  const machine = its?.name || listSaid.yours
  const away = its && its.status.state !== "open" ? machine : undefined
  const within =
    side && row
      ? titleSaid(row.task)
      : starts
        ? undefined
        : [row?.in, machine].filter(Boolean).join(" · ")
  /** The Project a Task being started is in, by its name. */
  const projects = its?.projects ?? []
  const { named, canPick } = projectOf(
    projects,
    "starts" in second ? second : undefined
  )

  const styles = useStyles()
  const look = useLook()
  const insets = useSafeAreaInsets()
  const asking =
    !starts && asked?.paired === paired && asked.route === route && asked.open
  // The page fills the screen, under the bar and the box (#4512): it is
  // told how much of it they cover and pads what scrolls by them itself.
  // The foot's top moves with the keyboard, the box and its notices.
  const [high, setHigh] = useState(0)
  const [top, setTop] = useState(0)
  const [foot, setFoot] = useState<number>()
  const laid = top > 0 && high > 0 && foot !== undefined
  const bottom = laid ? Math.max(high - foot, insets.bottom) : 0
  useEffect(() => {
    if (laid) current.current?.page.under(top, bottom)
  }, [paired, laid, top, bottom])
  const tall =
    (set: (height: number) => void, of: "height" | "y") =>
    ({ nativeEvent }: LayoutChangeEvent) =>
      set(nativeEvent.layout[of])
  const pick = (into: Start) => {
    setPicks(undefined)
    if (!sending) onStartsIn(into)
  }
  // The bar: no strip and no line, a glass button in its corner, and the
  // title in the middle whatever the button holds.
  const bar = (
    <View
      onLayout={tall(setTop, "height")}
      style={[styles.bar, { paddingTop: insets.top }]}
    >
      <View style={styles.side}>
        <Pressable
          accessibilityLabel={side ? startSaid.toTask : startSaid.back(waiting)}
          accessibilityRole="button"
          onPress={back}
        >
          <Glass pressed style={styles.back}>
            <Icon name="chevron-left" color={look.foreground} at={size.glyph} />
            {!side && waiting > 0 ? (
              <Text style={styles.count}>{waiting}</Text>
            ) : null}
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
              key={`${paired.address} ${paired.device} ${view}`}
              ref={at}
              route={route}
              style={styles.page}
              onLoad={({ nativeEvent }) => {
                // What the old document said of a Question is not the
                // new one's, which says its own.
                setAsked(undefined)
                setSaid(undefined)
                current.current?.page.loaded(nativeEvent.token)
              }}
              onSays={({ nativeEvent }) =>
                current.current?.page.heard(nativeEvent.line)
              }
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
              {sending ? null : picks === "machine" ? (
                <ScrollView
                  keyboardShouldPersistTaps="handled"
                  style={[styles.menu, styles.machines]}
                >
                  {machines.map((one) => {
                    const into = startsIn([one], second)
                    return (
                      <PickerItem
                        key={one.key}
                        selected={one.key === second.machine}
                        label={one.name || listSaid.machine}
                        pick={into && (() => pick(into))}
                      >
                        <Icon name="monitor" color={look.muted} />
                      </PickerItem>
                    )
                  })}
                </ScrollView>
              ) : picks === "project" ? (
                <ScrollView
                  keyboardShouldPersistTaps="handled"
                  style={styles.menu}
                >
                  {projects.map(({ id, name, none }) => (
                    <View key={id}>
                      {none && projects.length > 1 ? (
                        <View style={styles.apart} />
                      ) : null}
                      <PickerItem
                        selected={id === named?.id}
                        label={name}
                        pick={() =>
                          pick({ machine: second.machine, starts: id })
                        }
                      >
                        {none ? (
                          <Icon name="folder" color={look.muted} />
                        ) : (
                          <Sign name={name} />
                        )}
                      </PickerItem>
                    </View>
                  ))}
                </ScrollView>
              ) : null}
              <View style={styles.labels}>
                <Pressable
                  accessibilityLabel={
                    named ? startSaid.project : startSaid.choose
                  }
                  accessibilityRole="button"
                  accessibilityState={{ expanded: picks === "project" }}
                  disabled={sending || !canPick}
                  hitSlop={size.s2}
                  onPress={() =>
                    setPicks(picks === "project" ? undefined : "project")
                  }
                  style={({ pressed }) => [styles.label, pressed && styles.dim]}
                >
                  {!named || named.none ? null : <Sign name={named.name} />}
                  <Text numberOfLines={1} style={styles.labelText}>
                    {named?.name ?? startSaid.choose}
                  </Text>
                  {canPick ? (
                    <Icon name="chevron-down" color={look.muted} at={size.s3} />
                  ) : null}
                </Pressable>
                <Pressable
                  accessibilityRole="button"
                  accessibilityLabel={startSaid.agent(machine)}
                  accessibilityState={{ expanded: picks === "machine" }}
                  disabled={sending || machines.length < 2}
                  hitSlop={size.s2}
                  onPress={() =>
                    setPicks(picks === "machine" ? undefined : "machine")
                  }
                  style={({ pressed }) => [styles.label, pressed && styles.dim]}
                >
                  <Text
                    numberOfLines={1}
                    ellipsizeMode="middle"
                    style={styles.labelText}
                  >
                    {startSaid.agent(machine)}
                  </Text>
                  {machines.length > 1 ? (
                    <Icon name="chevron-down" color={look.muted} at={size.s3} />
                  ) : null}
                </Pressable>
              </View>
            </View>
          )}
          {stopped || asking ? null : (
            <MessageBox
              // A Task's box is its own: what was written for one is not
              // another's.
              key={name}
              task={name}
              to={starts ? `${second.machine}:${starts}` : undefined}
              drafts={drafts}
              asks={starts ? startSaid.box : undefined}
              away={away}
              written={starts && !named ? undefined : written}
              takes={takes}
            />
          )}
        </View>
      </KeyboardAvoidingView>
    </View>
  )
})

/** The same menu item for choosing a Project and its machine. */
function PickerItem({
  children,
  label,
  selected,
  pick,
}: {
  children: ReactNode
  label: string
  selected: boolean
  pick: (() => void) | undefined
}) {
  const look = useLook()
  const styles = useStyles()
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ selected, disabled: !pick }}
      disabled={!pick}
      onPress={pick}
      style={({ pressed }) => [
        styles.item,
        !pick && styles.off,
        pressed && styles.itemPressed,
      ]}
    >
      {children}
      <Text numberOfLines={1} ellipsizeMode="middle" style={styles.itemText}>
        {label}
      </Text>
      {selected ? <Icon name="check" color={look.foreground} /> : null}
    </Pressable>
  )
}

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
  machines: { alignSelf: "flex-end" },
  off: { opacity: dim.off },
  menu: {
    ...float,
    maxHeight: size.touch * 5,
    flexGrow: 0,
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
