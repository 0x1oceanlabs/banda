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
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  AppState,
  FlatList,
  Keyboard,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  useWindowDimensions,
  View,
} from "react-native"
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context"

import { type Drafts, drafts } from "./drafts"
import type { Link, Native } from "./link"
import { behind, settled } from "./losses"
import { look } from "./look"
import { type Asking, forget, kept, pair, type Paired } from "./pairing"
import { start } from "./start"
import { type Chose, second, asListed, startsIn, waiting } from "./screens"
import { type Shown, Task } from "./task"
import { followTasks, type Named, type Row } from "./tasks"
import {
  linkSaid,
  notAsked,
  standSaid,
  startSaid,
  titleSaid,
  TRY_NOW,
} from "./words"

/** What the machine shows this phone by until the Person names it. */
const NAME = Platform.OS === "ios" ? "iPhone" : "Android phone"

export function Frame({ native, shown }: { native: Native; shown: Shown }) {
  // Once a process: the link, and the client on its ports. One that did
  // not start is said, and started when the Person asks again.
  const [started, setStarted] = useState(() => start(native))
  return (
    <SafeAreaProvider>
      <SafeAreaView style={styles.screen}>
        {"link" in started ? (
          <Linked native={native} link={started.link} shown={shown} />
        ) : (
          <View style={styles.pair}>
            <Text style={styles.title}>Banda could not start</Text>
            <Text style={styles.refused}>
              This phone did not give Banda its key: {started.failed}. Unlock
              the phone, then try again.
            </Text>
            <Pressable
              accessibilityRole="button"
              onPress={() => setStarted(start(native))}
              style={styles.button}
            >
              <Text style={styles.buttonText}>Try again</Text>
            </Pressable>
          </View>
        )}
      </SafeAreaView>
    </SafeAreaProvider>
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
  const [paired, setPaired] = useState(() => kept(native))
  const written = useMemo(() => drafts(native), [native])
  // What was written for one machine's Tasks is not another's. Once the
  // screens are gone, so after an open box kept its draft as it closed.
  useEffect(() => {
    if (!paired) written.clear()
  }, [paired, written])
  return paired ? (
    <Tasks
      link={link}
      paired={paired}
      shown={shown}
      drafts={written}
      onForget={() => {
        forget(native)
        setPaired(undefined)
      }}
    />
  ) : (
    <Pair native={native} link={link} onPaired={setPaired} />
  )
}

/** Why a pairing did not happen, in the frame's words, with the link's
 * own where it said why no socket opened. An invitation has a link for
 * each place the machine's door is served, the relay's first, and they
 * read alike: the phone reaches a machine through its relay alone, so a
 * link for a tailnet's door ends here too. */
function notPaired(asking: Asking, why?: string): string | undefined {
  if (asking.state === "refused") return asking.refusal.message
  if (asking.state === "lost")
    return [
      "The machine did not answer",
      why ? ` (${why})` : "",
      ". Check that it is on, and that this is the invitation's first link: ",
      "the phone reaches a machine through its relay only. Then try again.",
    ].join("")
  return undefined
}

function Pair({
  native,
  link,
  onPaired,
}: {
  native: Native
  link: Link
  onPaired: (paired: Paired) => void
}) {
  const [text, setText] = useState("")
  const [asking, setAsking] = useState(false)
  const [said, setSaid] = useState<string>()

  // An asking the Person leaves is ended at the door.
  const stop = useRef<() => void>(undefined)
  useEffect(() => () => stop.current?.(), [])

  const ask = () => {
    if (asking) return
    let asked: ReturnType<typeof pair>
    try {
      asked = pair(native, link, text, NAME, (now, paired) => {
        if (now.state === "asked") return
        stop.current = undefined
        if (paired) return onPaired(paired)
        setAsking(false)
        setSaid(notPaired(now, link.why()))
      })
    } catch (error) {
      return setSaid(error instanceof Error ? error.message : String(error))
    }
    if (typeof asked !== "function") return setSaid(notAsked(asked))
    stop.current = asked
    setSaid(undefined)
    setAsking(true)
  }

  return (
    // Neither system lays the screen out again for its keyboard: Android
    // draws edge to edge, as `app.json` asks, so its window is not resized
    // either. The padding is the keyboard's height over this view.
    <KeyboardAvoidingView style={styles.screen} behavior="padding">
      <View style={styles.pair}>
        <Text style={styles.title}>Pair with your machine</Text>
        <Text style={styles.muted}>
          On your machine, open Banda's Settings, Devices, and make an
          invitation. Paste its link here.
        </Text>
        <TextInput
          accessibilityLabel="Invitation link"
          autoCapitalize="none"
          autoCorrect={false}
          autoFocus
          editable={!asking}
          onChangeText={setText}
          onSubmitEditing={ask}
          placeholder="Invitation link"
          placeholderTextColor={look.muted}
          returnKeyType="go"
          style={styles.input}
          value={text}
        />
        <Pressable
          accessibilityRole="button"
          disabled={asking || text.trim() === ""}
          onPress={ask}
          style={[styles.button, (asking || text.trim() === "") && styles.dim]}
        >
          <Text style={styles.buttonText}>{asking ? "Pairing…" : "Pair"}</Text>
        </Pressable>
        {said ? <Text style={styles.refused}>{said}</Text> : null}
      </View>
    </KeyboardAvoidingView>
  )
}

function Tasks({
  link,
  paired,
  shown,
  drafts,
  onForget,
}: {
  link: Link
  paired: Paired
  shown: Shown
  drafts: Drafts
  onForget: () => void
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
  const [projects, setProjects] = useState<Named[]>([])
  const [failed, setFailed] = useState<string>()

  useEffect(() => {
    const unwatch = engine.watch(setStatus)
    const stop = followTasks(
      engine,
      (now, of) => {
        setRows(now)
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
      }
    }
    // A link that starts while the app is behind already is paused too.
    if (AppState.currentState === "background") heard("background")
    const state = AppState.addEventListener("change", heard)
    return () => state.remove()
  }, [engine, link])

  const lost = status.state === "lost" || status.state === "away"
  const said =
    linkSaid(status, status.state === "open" ? undefined : link.why()) ?? failed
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
  const turn = setFront
  const open = useCallback(
    ({ project, task }: Row) => {
      setChose({ project, task: task.id })
      turn(1)
    },
    [turn]
  )
  const renderRow = useCallback(
    ({ item }: { item: Row }) => <TaskRow row={item} onOpen={open} />,
    [open]
  )
  const back = useCallback(() => turn(0), [turn])
  const started = useCallback(
    (project: ProjectId, task: string) =>
      setChose({ project, task, started: true }),
    []
  )
  const startsOf = useCallback((starts: ProjectId) => setChose({ starts }), [])
  const into = startsIn(projects, beside)
  // Only a link that is down: one still dialing, or refused, is said by
  // the list in its own words.
  const away =
    status.state === "lost" || status.state === "away"
      ? (machine ?? "your machine")
      : undefined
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
      <View style={{ width }}>
        <View style={styles.bar}>
          <Text style={styles.title}>Tasks</Text>
          <Text style={styles.muted}>{machine ?? "Your machine"}</Text>
        </View>
        {said ? (
          <View style={styles.notice}>
            <Text style={styles.noticeText}>{said}</Text>
            {status.state === "refused" ? (
              <Pressable accessibilityRole="button" onPress={onForget}>
                <Text style={styles.link}>Pair again</Text>
              </Pressable>
            ) : null}
            {lost ? (
              <Pressable
                accessibilityRole="button"
                hitSlop={look.gap}
                onPress={() => engine.wake()}
              >
                <Text style={styles.link}>{TRY_NOW}</Text>
              </Pressable>
            ) : null}
          </View>
        ) : null}
        <FlatList
          data={rows ?? []}
          keyExtractor={(row) => row.task.id}
          ItemSeparatorComponent={Separator}
          ListEmptyComponent={
            <Text style={styles.empty}>
              {rows ? "No Tasks on this machine yet." : "Reading your Tasks…"}
            </Text>
          }
          renderItem={renderRow}
        />
        {into ? (
          <Pressable
            accessibilityLabel={startSaid.title}
            accessibilityRole="button"
            onPress={() => {
              setChose({ starts: into })
              turn(1)
            }}
            style={styles.new}
          >
            <Text style={styles.newText}>+ {startSaid.new}</Text>
          </Pressable>
        ) : null}
      </View>
      {beside ? (
        <View style={{ width }}>
          <Task
            link={link}
            paired={paired}
            second={beside}
            front={front === 1}
            projects={projects}
            machine={machine ?? "your machine"}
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

const Separator = () => <View style={styles.separator} />

/** A row is drawn again only as its own Task reads otherwise: a Project
 * not read again gives the same Tasks. */
const TaskRow = memo(
  TaskLine,
  (was, now) => was.row.task === now.row.task && was.row.in === now.row.in
)

function TaskLine({ row, onOpen }: { row: Row; onOpen: (row: Row) => void }) {
  const stand = standSaid(row.task)
  return (
    <Pressable
      accessibilityRole="button"
      onPress={() => onOpen(row)}
      style={styles.row}
    >
      <Text numberOfLines={1} style={styles.rowTitle}>
        {titleSaid(row.task)}
      </Text>
      <Text numberOfLines={1} style={styles.muted}>
        {[stand, row.in].filter(Boolean).join(" · ")}
      </Text>
    </Pressable>
  )
}

const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: look.background },
  pair: { flex: 1, padding: look.pad, gap: look.gap, justifyContent: "center" },
  new: {
    backgroundColor: look.card,
    borderColor: look.border,
    borderRadius: look.radius * 2,
    borderWidth: StyleSheet.hairlineWidth,
    bottom: look.pad,
    paddingHorizontal: look.pad,
    paddingVertical: look.gap,
    position: "absolute",
    right: look.pad,
  },
  newText: { color: look.foreground, fontSize: look.text, fontWeight: "600" },
  bar: { padding: look.pad, gap: 2 },
  title: { color: look.foreground, fontSize: look.title, fontWeight: "600" },
  muted: { color: look.muted, fontSize: look.small },
  input: {
    borderColor: look.border,
    borderRadius: look.radius,
    borderWidth: 1,
    color: look.foreground,
    fontSize: look.text,
    padding: look.gap,
  },
  button: {
    alignItems: "center",
    backgroundColor: look.primary,
    borderRadius: look.radius,
    padding: look.gap,
  },
  dim: { opacity: 0.5 },
  buttonText: {
    color: look.primaryForeground,
    fontSize: look.text,
    fontWeight: "600",
  },
  refused: { color: look.destructive, fontSize: look.small },
  notice: {
    backgroundColor: look.card,
    borderRadius: look.radius,
    gap: look.gap / 2,
    marginHorizontal: look.pad,
    marginBottom: look.gap,
    padding: look.gap,
  },
  noticeText: { color: look.warning, fontSize: look.small },
  link: { color: look.foreground, fontSize: look.small, fontWeight: "600" },
  empty: { color: look.muted, fontSize: look.text, padding: look.pad },
  row: { gap: 2, paddingHorizontal: look.pad, paddingVertical: look.gap },
  rowTitle: { color: look.foreground, fontSize: look.text },
  separator: {
    backgroundColor: look.border,
    height: StyleSheet.hairlineWidth,
    marginLeft: look.pad,
  },
})
