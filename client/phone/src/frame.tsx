/**
 * The frame's screens (ADR 0202, decision 1; #4452): take an invitation,
 * then the paired machine's screens side by side, as the window's columns
 * lie: the live list of its Tasks, and beside it a Task as the page
 * (`task.tsx`). A swipe goes between them. They draw what `pairing.ts`,
 * `tasks.ts` and `screens.ts` say and hold no rule of their own.
 */
import { Engine, type ProjectId, type Status } from "@banda/contract"
import {
  type ComponentRef,
  type ReactNode,
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  AppState,
  BackHandler,
  Keyboard,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  SectionList,
  Text,
  TextInput,
  useWindowDimensions,
  View,
} from "react-native"
import {
  SafeAreaProvider,
  useSafeAreaInsets,
} from "react-native-safe-area-context"

import { type Drafts, drafts } from "./drafts"
import type { Link, Native } from "./link"
import { behind, settled } from "./losses"
import { Fade, Glass, Notice } from "./glass"
import { Dot, Icon, Mark, Sign } from "./icons"
import { dim, sheet, size, tone, type, useLook, weight } from "./look"
import { kept, owner, pair, type Paired } from "./pairing"
import { PublicKey, Settings } from "./settings"
import { start } from "./start"
import {
  type Chose,
  type Group,
  grouped,
  asListed,
  second,
  shows,
  startsIn,
  waiting,
} from "./screens"
import { type Shown, Task } from "./task"
import { followTasks, type Named, type Row } from "./tasks"
import {
  agoSaid,
  linkSaid,
  notAsked,
  notPaired,
  listSaid,
  pairSaid,
  rowSaid,
  settingsSaid,
  startSaid,
  titleSaid,
  TRY_NOW,
} from "./words"

/** A group of the list, with its rows. */
type Section = { group: Group; data: Row[] }

/** What the machine shows this phone by until the Person names it. */
const NAME = Platform.OS === "ios" ? "iPhone" : "Android phone"

export function Frame({ native, shown }: { native: Native; shown: Shown }) {
  // Once a process: the link, and the client on its ports. One that did
  // not start is said, and started when the Person asks again.
  const [started, setStarted] = useState(() => start(native))
  const styles = useStyles()
  return (
    <SafeAreaProvider>
      <View style={styles.screen}>
        {"link" in started ? (
          <Linked native={native} link={started.link} shown={shown} />
        ) : (
          <Hello>
            <Text style={styles.calm}>{pairSaid.noStart}</Text>
            <Text style={styles.calm}>{pairSaid.noKey(started.failed)}</Text>
            <Main onPress={() => setStarted(start(native))}>
              {pairSaid.again}
            </Main>
          </Hello>
        )}
      </View>
    </SafeAreaProvider>
  )
}

/** The screen that greets: Banda's Mark and name, and what the phone is
 * for, over what the Person is to do. */
function Hello({ children }: { children: ReactNode }) {
  const styles = useStyles()
  const look = useLook()
  const insets = useSafeAreaInsets()
  return (
    <KeyboardAvoidingView
      style={styles.screen}
      // Neither system lays the screen out again for its keyboard: Android
      // draws edge to edge, as `app.json` asks, so its window is not
      // resized either. The padding is the keyboard's height over this view.
      behavior="padding"
    >
      <ScrollView
        contentContainerStyle={[
          styles.hello,
          { paddingTop: insets.top, paddingBottom: insets.bottom },
        ]}
        keyboardShouldPersistTaps="handled"
      >
        <Mark shows="open" color={look.foreground} at={size.face} />
        <Text style={styles.name}>{pairSaid.title}</Text>
        <Text style={styles.what}>{pairSaid.what}</Text>
        {children}
      </ScrollView>
    </KeyboardAvoidingView>
  )
}

/** The screen's main button: the text's colour, round. */
function Main({
  children,
  off = false,
  onPress,
}: {
  children: string
  off?: boolean
  onPress: () => void
}) {
  const styles = useStyles()
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ disabled: off }}
      disabled={off}
      onPress={onPress}
      style={({ pressed }) => [
        styles.main,
        off && styles.off,
        pressed && styles.pressed,
      ]}
    >
      <Text style={styles.mainText}>{children}</Text>
    </Pressable>
  )
}

function Linked({
  native,
  link,
  shown,
}: {
  native: Native
  link: Link
  shown: Shown
}) {
  const [session, setSession] = useState(() => {
    const paired = kept(native)
    if (!paired) return undefined
    return { paired, written: drafts(native, owner(paired), !paired.scoped) }
  })
  const [again, setAgain] = useState(false)
  const cancel = useCallback(() => setAgain(false), [])
  return session && !again ? (
    <Tasks
      link={link}
      paired={session.paired}
      shown={shown}
      drafts={session.written}
      onPair={() => setAgain(true)}
    />
  ) : (
    <Pair
      native={native}
      link={link}
      previous={session?.written}
      onCancel={session ? cancel : undefined}
      onPaired={(paired) => {
        const key = owner(paired)
        const written = session?.written.afterPair(key) ?? drafts(native, key)
        setSession({ paired, written })
        setAgain(false)
      }}
    />
  )
}

function Pair({
  native,
  link,
  onPaired,
  previous,
  onCancel,
}: {
  native: Native
  link: Link
  previous: Drafts | undefined
  onPaired: (paired: Paired) => void
  onCancel?: () => void
}) {
  const text = useRef("")
  const [empty, setEmpty] = useState(true)
  const [asking, setAsking] = useState(false)
  const [said, setSaid] = useState<string>()

  // An asking the Person leaves is ended at the door.
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [])
  const leave = useCallback(() => {
    stop.current?.()
    stop.current = undefined
    onCancel?.()
  }, [onCancel])
  useEffect(() => {
    if (!onCancel) return
    const back = BackHandler.addEventListener("hardwareBackPress", () => {
      leave()
      return true
    })
    return () => back.remove()
  }, [leave, onCancel])

  const ask = (invitation: string) => {
    if (stop.current) return
    let asked: ReturnType<typeof pair>
    try {
      asked = pair(
        native,
        link,
        invitation,
        NAME,
        (now, relay, paired) => {
          if (now.state === "asked") return
          stop.current = undefined
          if (paired) return onPaired(paired)
          setAsking(false)
          setSaid(
            now.state === "paired"
              ? pairSaid.notKept
              : notPaired(now, relay, link.why())
          )
        },
        previous
      )
    } catch (error) {
      return setSaid(error instanceof Error ? error.message : String(error))
    }
    if (typeof asked !== "function") return setSaid(notAsked(asked))
    stop.current = asked
    setSaid(undefined)
    setAsking(true)
  }

  const styles = useStyles()
  const look = useLook()
  const off = asking || empty
  return (
    <Hello>
      <Text style={styles.how}>{pairSaid.how}</Text>
      <TextInput
        accessibilityLabel={pairSaid.link}
        autoCapitalize="none"
        autoCorrect={false}
        editable={!asking}
        onChangeText={(value) => {
          text.current = value
          setEmpty(!value.trim())
        }}
        onSubmitEditing={({ nativeEvent }) => ask(nativeEvent.text)}
        placeholder={pairSaid.link}
        placeholderTextColor={look.muted}
        returnKeyType="go"
        selectionColor={look.foreground}
        style={styles.field}
      />
      <Main off={off} onPress={() => ask(text.current)}>
        {asking ? pairSaid.pairing : pairSaid.pair}
      </Main>
      {said ? <Text style={styles.calm}>{said}</Text> : null}
      {onCancel ? (
        <Pressable
          accessibilityRole="button"
          onPress={leave}
          style={styles.cancel}
        >
          <Text style={styles.act}>{pairSaid.cancel}</Text>
        </Pressable>
      ) : null}
      <PublicKey value={link.key} />
    </Hello>
  )
}

function Tasks({
  link,
  paired,
  shown,
  drafts,
  onPair,
}: {
  link: Link
  paired: Paired
  shown: Shown
  drafts: Drafts
  onPair: () => void
}) {
  const engine = useMemo(
    () =>
      new Engine(() =>
        Promise.resolve({
          url: paired.address,
          door: {
            device: paired.device,
            hostKey: paired.hostKey,
            sign: link.sign,
          },
        })
      ),
    [link, paired]
  )
  const [status, setStatus] = useState<Status>({ state: "connecting" })
  const [rows, setRows] = useState<Row[]>()
  /** The time the rows' times are said from: when the list was read, and
   * each half minute after while the app is in front. */
  const [read, setRead] = useState(0)
  useEffect(() => {
    const tick = setInterval(() => {
      if (AppState.currentState === "active") setRead(Date.now())
    }, 30_000)
    return () => clearInterval(tick)
  }, [])
  const [projects, setProjects] = useState<Named[]>([])
  const [failed, setFailed] = useState<string>()

  useEffect(() => {
    const unwatch = engine.watch(setStatus)
    const stop = followTasks(
      engine,
      (now, of) => {
        setRows(now)
        setRead(Date.now())
        setProjects(of)
        setFailed(undefined)
      },
      setFailed
    )
    return () => {
      stop()
      unwatch()
      engine.close()
    }
  }, [engine])

  // Behind, the phone has no link (ADR 0202, decision 7): the link
  // pauses, and with it the page's sockets, which are the link's too. In
  // front again, the frame's session dials at once and does not wait out
  // its try; its list goes on from where it stood.
  // What is on its way to the page has its word first, a moment at
  // most; back in front before that, the link never paused.
  useEffect(() => {
    let turn = 0
    const heard = (now: string) => {
      const is = behind(now)
      if (is === undefined) return
      const mine = ++turn
      if (is)
        void settled().then(() => {
          if (turn === mine) void link.pause()
        })
      else {
        link.resume()
        engine.wake()
        setRead(Date.now())
      }
    }
    // A link that starts while the app is behind already is paused too.
    if (AppState.currentState === "background") heard("background")
    const state = AppState.addEventListener("change", heard)
    return () => {
      ++turn
      state.remove()
    }
  }, [engine, link])

  const lost = status.state === "lost" || status.state === "away"
  const said = linkSaid(status, link.why()) ?? failed
  // The name the machine last gave stays while the link is away.
  const named = status.state === "open" ? status.named?.name : undefined
  const [machine, setMachine] = useState<string>()
  if (named !== undefined && named !== machine) setMachine(named)
  // What the Person chose for the second screen, and which screen is in
  // front: the list, or the one beside it.
  const [chose, setChose] = useState<Chose>()
  const beside = useMemo(() => second(rows ?? [], chose), [rows, chose])
  const [front, setFront] = useState(0)
  const { width } = useWindowDimensions()
  const pager = useRef<ComponentRef<typeof ScrollView>>(null)
  // The pager follows the screen in front once it is drawn: the second
  // screen may be made in the same turn as it is turned to.
  const there = beside !== undefined
  useEffect(() => {
    pager.current?.scrollTo({ x: (there ? front : 0) * width, animated: true })
    // The list has no box: the keyboard of the one beside it goes.
    if (front === 0) Keyboard.dismiss()
  }, [front, width, there])
  // With no second screen the list is in front, and stays so when one
  // comes later.
  if (!there && front !== 0) setFront(0)
  // The Task the Person looks at stays: the default rule picks one only
  // for a screen nobody has turned to.
  if (
    front === 1 &&
    beside &&
    "task" in beside &&
    !(chose && "task" in chose && chose.task === beside.task)
  )
    setChose({ project: beside.project, task: beside.task })
  // One that started here is a Task as any other once the list has it:
  // gone from the list later, it gives its place to the next.
  if (asListed(chose, beside) !== chose) setChose(asListed(chose, beside))
  const open = useCallback(({ project, task }: Row) => {
    setChose({ project, task: task.id })
    setFront(1)
  }, [])
  const sections = useMemo(() => grouped(rows ?? []), [rows])
  const renderRow = useCallback(
    ({ item, section }: { item: Row; section: Section }) => (
      <TaskRow row={item} group={section.group} now={read} onOpen={open} />
    ),
    [open, read]
  )
  const styles = useStyles()
  const look = useLook()
  const insets = useSafeAreaInsets()
  // What floats over the list's end, New and a notice with it: the list
  // ends clear of it.
  const [foot, setFoot] = useState(0)
  const [settings, setSettings] = useState(false)
  const here = {
    name: machine ?? listSaid.machine,
    open: status.state === "open",
  }
  const back = useCallback(() => setFront(0), [])
  const started = useCallback(
    (project: ProjectId, task: string) =>
      setChose({ project, task, started: true }),
    []
  )
  const startsOf = useCallback((starts: ProjectId) => setChose({ starts }), [])
  const into = startsIn(projects, beside)
  // Only a link that is down: one still dialing, or refused, is said by
  // the list in its own words.
  const away = lost ? (machine ?? listSaid.yours) : undefined
  return (
    // The screens side by side, paged by the system's own scroll: a swipe
    // left anywhere goes to the next, as the window's columns lie.
    <ScrollView
      ref={pager}
      horizontal
      pagingEnabled
      bounces={false}
      keyboardDismissMode="on-drag"
      keyboardShouldPersistTaps="handled"
      overScrollMode="never"
      scrollEnabled={there}
      showsHorizontalScrollIndicator={false}
      onMomentumScrollEnd={({ nativeEvent }) =>
        setFront(Math.round(nativeEvent.contentOffset.x / width))
      }
    >
      <View style={[styles.screen, { width }]}>
        <SectionList<Row, Section>
          sections={sections}
          keyExtractor={(row) => row.task.id}
          stickySectionHeadersEnabled={false}
          showsVerticalScrollIndicator={false}
          contentContainerStyle={[
            styles.list,
            {
              paddingTop: insets.top + size.s2,
              paddingBottom:
                insets.bottom + Math.max(foot, size.capsule) + size.s6,
            },
          ]}
          ListHeaderComponent={
            <View style={styles.head}>
              <Text accessibilityRole="header" style={styles.big}>
                {listSaid.title}
              </Text>
              <View style={styles.under}>
                <Dot open={here.open} />
                <Text style={styles.meta}>{here.name}</Text>
              </View>
            </View>
          }
          ListEmptyComponent={
            <Text style={styles.empty}>
              {rows ? listSaid.none : listSaid.reading}
            </Text>
          }
          renderSectionHeader={({ section }) => (
            <View style={styles.section}>
              <Text style={styles.meta}>{listSaid.groups[section.group]}</Text>
              {section.group === "turn" ? (
                <Text style={styles.count}>{section.data.length}</Text>
              ) : null}
            </View>
          )}
          renderItem={renderRow}
        />
        {/* The rows go under the clock and under the glass below with no
            line: the ground takes them at both edges. */}
        <Fade solid={insets.top} fades={size.s4} />
        <Fade
          up
          solid={Math.max(insets.bottom, size.s3)}
          fades={size.capsule + size.s4}
        />
        <View
          pointerEvents="box-none"
          onLayout={({ nativeEvent }) => setFoot(nativeEvent.layout.height)}
          style={[styles.foot, { bottom: Math.max(insets.bottom, size.s3) }]}
        >
          {said ? (
            <Notice>
              <Text style={styles.noticeText}>{said}</Text>
              {status.state === "refused" ? (
                <Pressable
                  accessibilityRole="button"
                  hitSlop={size.s3}
                  onPress={onPair}
                >
                  <Text style={styles.act}>{listSaid.pairAgain}</Text>
                </Pressable>
              ) : null}
              {lost ? (
                <Pressable
                  accessibilityRole="button"
                  hitSlop={size.s3}
                  onPress={() => engine.wake()}
                >
                  <Text style={styles.act}>{TRY_NOW}</Text>
                </Pressable>
              ) : null}
            </Notice>
          ) : null}
          <View pointerEvents="box-none" style={styles.actions}>
            <Pressable
              accessibilityLabel={settingsSaid.title}
              accessibilityRole="button"
              onPress={() => setSettings(true)}
            >
              <Glass pressed style={styles.settings}>
                <Icon name="settings" color={look.foreground} at={size.glyph} />
              </Glass>
            </Pressable>
            {into ? (
              <Pressable
                accessibilityLabel={startSaid.title}
                accessibilityRole="button"
                onPress={() => {
                  setChose({ starts: into })
                  setFront(1)
                }}
              >
                <Glass pressed style={styles.new}>
                  <Icon name="plus" color={look.foreground} at={size.glyph} />
                  <Text style={styles.newText}>{startSaid.new}</Text>
                </Glass>
              </Pressable>
            ) : null}
          </View>
          {settings ? (
            <Settings
              machines={[here]}
              publicKey={link.key}
              onPair={onPair}
              onClose={() => setSettings(false)}
            />
          ) : null}
        </View>
      </View>
      {beside ? (
        <View style={{ width }}>
          <Task
            link={link}
            paired={paired}
            second={beside}
            front={front === 1}
            projects={projects}
            machine={machine ?? listSaid.yours}
            waiting={waiting(
              rows ?? [],
              "task" in beside ? beside.task : undefined
            )}
            shown={shown}
            drafts={drafts}
            away={away}
            onBack={back}
            onStarted={started}
            onStartsIn={startsOf}
          />
        </View>
      ) : null}
    </ScrollView>
  )
}

/** How long ago a Task came to stand as it does, said from `now`. */
const agoOf = (task: Row["task"], now: number) =>
  agoSaid(task.stands?.since ?? task.updated_at, now)

/** A row is drawn again only as its own Task reads otherwise: a Project
 * not read again gives the same Tasks. */
const TaskRow = memo(
  TaskLine,
  (was, now) =>
    was.row.task === now.row.task &&
    was.row.in === now.row.in &&
    was.group === now.group &&
    agoOf(was.row.task, was.now) === agoOf(now.row.task, now.now)
)

function TaskLine({
  row,
  group,
  now,
  onOpen,
}: {
  row: Row
  group: Group
  /** The time the list was read at: a row's time is said from it. */
  now: number
  onOpen: (row: Row) => void
}) {
  const styles = useStyles()
  const look = useLook()
  const state = shows(row.task)
  const color = tone(look, state)
  const calls = group === "turn"
  const said = calls ? rowSaid(row.task) : undefined
  return (
    <Pressable
      accessibilityRole="button"
      onPress={() => onOpen(row)}
      style={({ pressed }) => [styles.row, pressed && styles.rowPressed]}
    >
      <View style={styles.rowMark}>
        <Mark shows={state} color={color} />
      </View>
      <View style={styles.rowBody}>
        <View style={styles.rowTop}>
          <Text
            numberOfLines={1}
            style={[styles.rowTitle, group === "working" && styles.rowQuiet]}
          >
            {titleSaid(row.task)}
          </Text>
          <Text style={[styles.time, calls && { color }]}>
            {agoOf(row.task, now)}
          </Text>
        </View>
        {said ? (
          <Text numberOfLines={1} style={styles.rowSaid}>
            {said.word ? <Text style={styles.word}>{said.word} </Text> : null}
            {said.text}
          </Text>
        ) : null}
        {calls && row.in ? (
          <View style={styles.rowIn}>
            <Sign name={row.in} />
            <Text numberOfLines={1} style={styles.meta}>
              {row.in}
            </Text>
          </View>
        ) : null}
      </View>
    </Pressable>
  )
}

const useStyles = sheet((look) => ({
  // A screen keeps its glass's halo to itself: its neighbour stands beside it.
  screen: { backgroundColor: look.background, flex: 1, overflow: "hidden" },
  // The greeting, and the Pair screen under it.
  hello: {
    alignItems: "center",
    flexGrow: 1,
    gap: size.s4,
    justifyContent: "center",
    paddingHorizontal: size.s6,
  },
  name: { ...type.figure, color: look.foreground },
  what: { ...type.prose, color: look.muted, textAlign: "center" },
  how: {
    ...type.ui,
    color: look.muted,
    marginTop: size.s4,
    textAlign: "center",
  },
  field: {
    ...type.prose,
    alignSelf: "stretch",
    backgroundColor: look.block,
    borderColor: look.input,
    borderRadius: size.box,
    borderWidth: 1,
    color: look.foreground,
    lineHeight: undefined,
    minHeight: size.capsule,
    paddingHorizontal: size.s5,
  },
  main: {
    alignItems: "center",
    alignSelf: "stretch",
    backgroundColor: look.foreground,
    borderRadius: size.full,
    justifyContent: "center",
    minHeight: size.touch,
    paddingHorizontal: size.s5,
  },
  mainText: {
    ...type.ui,
    color: look.background,
    fontWeight: weight.medium,
  },
  off: { opacity: dim.off },
  pressed: { opacity: dim.pressed },
  calm: { ...type.ui, color: look.muted, textAlign: "center" },
  // The list.
  list: { paddingHorizontal: size.s2 },
  head: { paddingHorizontal: size.s3, paddingTop: size.s3 },
  big: { ...type.figure, color: look.foreground },
  under: {
    alignItems: "center",
    flexDirection: "row",
    gap: size.s2,
    paddingBottom: size.s2,
    paddingTop: size.s1,
  },
  meta: { ...type.meta, color: look.muted },
  empty: { ...type.ui, color: look.muted, padding: size.s3 },
  section: {
    alignItems: "center",
    flexDirection: "row",
    justifyContent: "space-between",
    paddingBottom: size.s2,
    paddingHorizontal: size.s3,
    paddingTop: size.s4,
  },
  count: { ...type.meta, color: look.faint, fontVariant: ["tabular-nums"] },
  row: {
    borderRadius: size.control,
    flexDirection: "row",
    gap: size.s2,
    minHeight: size.touch,
    paddingHorizontal: size.s3,
    paddingVertical: size.s3,
  },
  rowPressed: { backgroundColor: look.current },
  rowMark: { height: type.prose.lineHeight, justifyContent: "center" },
  rowBody: { flex: 1, gap: size.s1 },
  rowTop: { alignItems: "center", flexDirection: "row", gap: size.s2 },
  rowTitle: {
    ...type.prose,
    color: look.foreground,
    flex: 1,
    fontWeight: weight.medium,
  },
  rowQuiet: { color: look.quiet, fontWeight: type.prose.fontWeight },
  time: {
    ...type.meta,
    color: look.muted,
    fontVariant: ["tabular-nums"],
    fontWeight: weight.medium,
  },
  rowSaid: { ...type.ui, color: look.muted },
  word: { color: look.foreground, fontWeight: weight.medium },
  rowIn: { alignItems: "center", flexDirection: "row", gap: size.s2 },
  // What floats over the list.
  foot: {
    gap: size.s2,
    left: size.edge,
    position: "absolute",
    right: size.edge,
  },
  noticeText: { ...type.ui, color: look.muted },
  act: { ...type.ui, color: look.foreground, fontWeight: weight.medium },
  cancel: { minHeight: size.touch, justifyContent: "center" },
  actions: {
    flexDirection: "row",
    justifyContent: "space-between",
    alignItems: "center",
  },
  settings: {
    alignItems: "center",
    borderRadius: size.full,
    height: size.capsule,
    justifyContent: "center",
    width: size.capsule,
  },
  new: {
    alignItems: "center",
    borderRadius: size.full,
    flexDirection: "row",
    gap: size.s2,
    minHeight: size.capsule,
    paddingHorizontal: size.s5,
  },
  newText: {
    ...type.title,
    color: look.foreground,
    fontWeight: weight.medium,
  },
}))
