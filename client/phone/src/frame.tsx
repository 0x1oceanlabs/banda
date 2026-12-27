/**
 * The frame's screens (ADR 0202, decision 1; #4452): take an invitation,
 * then the screens side by side, as the window's columns lie: the live
 * list of the Tasks of every machine the phone reaches (`hosts.ts`,
 * #4532), and beside it a Task as its machine's page
 * (`task.tsx`). A swipe goes between them. They draw what `pairing.ts`,
 * `tasks.ts` and `screens.ts` say and hold no rule of their own.
 */
import type { ProjectId } from "@banda/contract"
import { NEW } from "@banda/contract/one"
import {
  type ComponentRef,
  type ReactNode,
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
  Linking,
  type Permission,
  PermissionsAndroid,
  Platform,
  Pressable,
  ScrollView,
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
import { FIRST, followNetwork, hosts } from "./hosts"
import { behind, settled } from "./losses"
import { Fade, Glass, Notice } from "./glass"
import { Icon, Mark } from "./icons"
import { Inbox } from "./inbox"
import { MachineTheme } from "./theme"
import { dim, sheet, size, type, useLook, weight } from "./look"
import { kept, owner, pair, type Paired, type Entry, scanned } from "./pairing"
import { Scanner } from "./scanner"
import { PublicKey, Settings } from "./settings"
import {
  hearTaps,
  notifyMachines,
  rowForTap,
  type Tap,
  type Ports,
  pushes,
  type Pushes,
  type PushNative,
  type Stand,
} from "./push"
import { start } from "./start"
import {
  type Chose,
  asListed,
  canStart,
  missing,
  onSwipe,
  second,
  startsIn,
  waiting,
} from "./screens"
import { type Shown, Task } from "./task"
import { type Listed, type Reached, type Row } from "./tasks"
import {
  linksSaid,
  joinedSaid,
  notAsked,
  notPaired,
  listSaid,
  pairSaid,
  settingsSaid,
  startSaid,
  TRY_NOW,
} from "./words"

/** What the machine shows this phone by until the Person names it. */
const NAME = Platform.OS === "ios" ? "iPhone" : "Android phone"

/** The system's leave to show a notice. Android asks for it by name from
 * its version 13 on, and before that an app has it; on an iPhone this
 * build has no push service to show one for. */
const NOTICES = "android.permission.POST_NOTIFICATIONS" as Permission
const asked = Platform.OS === "android" && Number(Platform.Version) >= 33
const permission = (native: PushNative): Ports["leave"] => {
  const has = async () => native.pushAllowed?.() === true
  return {
    has,
    ask: async () => {
      if (asked && (await PermissionsAndroid.request(NOTICES)) !== "granted")
        return false
      return has()
    },
  }
}

/** The link's native module, with what it has for pushes. */
type Phone = Native & PushNative

export function Frame({ native, shown }: { native: Phone; shown: Shown }) {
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
function Hello({
  children,
  title = pairSaid.title,
  what = pairSaid.what,
}: {
  children: ReactNode
  title?: string
  what?: string
}) {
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
        <Text style={styles.name}>{title}</Text>
        <Text style={styles.what}>{what}</Text>
        {children}
      </ScrollView>
    </KeyboardAvoidingView>
  )
}

/** The screen's main button: the text's colour, round. */
function Main({
  children,
  off = false,
  icon,
  onPress,
}: {
  children: string
  icon?: ReactNode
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
      {icon}
      <Text style={styles.mainText}>{children}</Text>
    </Pressable>
  )
}

function Linked({
  native,
  link,
  shown,
}: {
  native: Phone
  link: Link
  shown: Shown
}) {
  // Pair again closes the list, but Cancel returns to the same pairing.
  // Keep even a pending return of its push address across that visit.
  const joined = (paired: Paired, previous?: Drafts) => {
    const key = owner(paired)
    return {
      paired,
      written: previous?.afterPair(key) ?? drafts(native, key, !paired.scoped),
      delivery: pushes({ native, leave: permission(native) }),
    }
  }
  const [session, setSession] = useState(() => {
    const paired = kept(native)
    return paired && joined(paired)
  })
  const [source, setSource] = useState<Reached["look"]>()
  const [again, setAgain] = useState(false)
  const cancel = useCallback(() => setAgain(false), [])
  return session && !again ? (
    <MachineTheme source={source}>
      <Tasks
        onLook={setSource}
        native={native}
        link={link}
        paired={session.paired}
        shown={shown}
        drafts={session.written}
        delivery={session.delivery}
        onPair={() => {
          setSource(undefined)
          setAgain(true)
        }}
      />
    </MachineTheme>
  ) : (
    <Pair
      native={native}
      link={link}
      previous={session?.written}
      onCancel={session ? cancel : undefined}
      onPaired={(paired) => {
        setSession(joined(paired, session?.written))
        setAgain(false)
      }}
    />
  )
}

function PairAction({
  children,
  onPress,
}: {
  children: string
  onPress: () => void
}) {
  const styles = useStyles()
  return (
    <Pressable
      accessibilityRole="button"
      onPress={onPress}
      style={styles.cancel}
    >
      <Text style={styles.act}>{children}</Text>
    </Pressable>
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
  const [entry, setEntry] = useState<Entry>("start")
  const [text, setText] = useState("")
  const [asking, setAsking] = useState(false)
  const [said, setSaid] = useState<string>()

  // An asking the Person leaves is ended at the door.
  const stop = useRef<() => void>(undefined)
  const stopAsking = useCallback(() => {
    stop.current?.()
    stop.current = undefined
    setAsking(false)
  }, [])
  // Tasks and its AppState listener are unmounted during Pair again.
  // Stop the handshake before a queued reply can replace the old pairing.
  useEffect(() => {
    const changed = (now: string) => {
      const is = behind(now)
      if (is === undefined) return
      if (!is) return link.resume()
      stopAsking()
      void link.pause()
    }
    if (AppState.currentState) changed(AppState.currentState)
    const state = AppState.addEventListener("change", changed)
    return () => {
      state.remove()
      stop.current?.()
    }
  }, [link, stopAsking])
  const leave = useCallback(() => {
    stopAsking()
    setSaid(undefined)
    setText("")
    setEntry("start")
    onCancel?.()
  }, [onCancel, stopAsking])
  const start = entry === "start" || entry === "invalid"
  const canLeave = !!onCancel || !start
  useEffect(() => {
    if (!canLeave) return
    const back = BackHandler.addEventListener("hardwareBackPress", () => {
      leave()
      return true
    })
    return () => back.remove()
  }, [leave, canLeave])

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
  const camera =
    typeof entry === "object" && "camera" in entry ? entry : undefined
  const code = typeof entry === "object" && "relay" in entry ? entry : undefined
  const choose = (next: Entry) => {
    setText("")
    setSaid(undefined)
    setEntry(next)
  }
  const title = camera
    ? pairSaid.aim
    : code && previous
      ? pairSaid.switch
      : entry === "paste"
        ? pairSaid.pasteTitle
        : pairSaid.start
  const submit = code?.text ?? text
  const begin = () => choose({ camera: true })
  return (
    <Hello title={title} what={code ? pairSaid.confirm : pairSaid.how}>
      {camera && (
        <Scanner
          read={(data) => setEntry((current) => scanned(current, camera, data))}
        />
      )}
      {code && (
        <>
          <Text style={styles.act}>{code.relay}</Text>
          {previous && <Text style={styles.calm}>{pairSaid.replace}</Text>}
        </>
      )}
      {entry === "paste" && (
        <TextInput
          accessibilityLabel={pairSaid.link}
          autoCapitalize="none"
          autoCorrect={false}
          editable={!asking}
          value={text}
          onChangeText={setText}
          onSubmitEditing={({ nativeEvent }) => ask(nativeEvent.text)}
          placeholder={pairSaid.link}
          placeholderTextColor={look.muted}
          returnKeyType="go"
          selectionColor={look.foreground}
          style={styles.field}
        />
      )}
      {start && (
        <Main
          onPress={begin}
          icon={<Icon name="scan" color={look.background} at={size.glyph} />}
        >
          {pairSaid.scan}
        </Main>
      )}
      {(code || entry === "paste") && (
        <Main off={asking || !submit.trim()} onPress={() => ask(submit)}>
          {asking ? pairSaid.pairing : pairSaid.pair}
        </Main>
      )}
      {entry === "invalid" && (
        <Text style={styles.calm}>{pairSaid.wrongCode}</Text>
      )}
      {said && <Text style={styles.calm}>{said}</Text>}
      {!asking && !camera && !start && (
        <PairAction onPress={begin}>{pairSaid.scan}</PairAction>
      )}
      {!asking && entry !== "paste" && (
        <PairAction onPress={() => choose("paste")}>
          {pairSaid.paste}
        </PairAction>
      )}
      {canLeave && <PairAction onPress={leave}>{pairSaid.cancel}</PairAction>}
      {!camera && <PublicKey value={link.key} />}
    </Hello>
  )
}

function Tasks({
  native,
  link,
  paired,
  shown,
  drafts,
  delivery,
  onLook,
  onPair,
}: {
  native: Phone
  link: Link
  paired: Paired
  shown: Shown
  drafts: Drafts
  delivery: Pushes
  onLook: (source: Reached["look"]) => void
  onPair: () => void
}) {
  // The machines this phone reaches (#4532): the one it paired at and
  // those that one hands it, each with an engine of its own, kept as
  // the client keeps its hosts.
  // `fronts` are told as the app is in front again.
  const { machines, fronts } = useMemo(() => {
    const fronts = new Set<() => void>()
    const machines = hosts(native, link, paired, (take) => {
      fronts.add(take)
      return () => void fronts.delete(take)
    })
    return { machines, fronts }
  }, [native, link, paired])
  const notices = useMemo(
    () => notifyMachines(delivery, AppState.currentState !== "background"),
    [delivery]
  )
  const [listed, setListed] = useState<Listed>({ machines: [] })
  const { rows } = listed
  /** The time the rows' times are said from: when the list was read, and
   * each half minute after while the app is in front. */
  const [read, setRead] = useState(0)
  useEffect(() => {
    const tick = setInterval(() => {
      if (AppState.currentState === "active") setRead(Date.now())
    }, 30_000)
    return () => clearInterval(tick)
  }, [])

  useEffect(
    () =>
      followNetwork(
        machines,
        (now) => {
          onLook(now.machines.find(({ key }) => key === FIRST)?.look)
          setListed(now)
          setRead(Date.now())
        },
        notices.follow
      ),
    [machines, notices, onLook]
  )

  // Behind, the phone has no link (ADR 0202, decision 7): the link
  // pauses, and with it the page's sockets, which are the link's too. In
  // front again, each machine's session dials at once and does not wait
  // out its try (`KeptHosts`, as the hosts say the app is shown); the
  // list goes on from where it stood.
  // What is on its way to the page has its word first, a moment at
  // most; back in front before that, the link never paused.
  useEffect(() => {
    let turn = 0
    const heard = (now: string) => {
      const is = behind(now)
      if (is === undefined) return
      notices.front(!is)
      const mine = ++turn
      if (is)
        void settled().then(() => {
          if (turn === mine) void link.pause()
        })
      else {
        link.resume()
        for (const take of fronts) take()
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
  }, [fronts, link, notices])

  const reached = listed.machines
  const said = linksSaid(reached, link.why())
  const [stand, setStand] = useState<Stand>()
  const [asking, setAsking] = useState(false)
  const system = stand === "denied" || stand === "on"
  const turnOn = () => {
    if (asking) return
    if (system) {
      void Linking.openSettings().catch(() => undefined)
      return
    }
    setAsking(true)
    void delivery
      .turnOn()
      .then(setStand)
      .catch(() => setStand("later"))
      .finally(() => setAsking(false))
  }
  useEffect(() => {
    let over = false
    const refresh = () => {
      void delivery
        .stand()
        .then((next) => {
          if (!over) setStand(next)
        })
        .catch(() => {})
      notices.refresh()
    }
    refresh()
    fronts.add(refresh)
    const tokens = native.pushToken
      ? native.addListener("onPushToken", notices.refresh)
      : undefined
    return () => {
      over = true
      tokens?.remove()
      fronts.delete(refresh)
    }
  }, [fronts, native, notices, delivery])
  useEffect(() => {
    if (stand === "on" || stand === "denied") notices.refresh()
  }, [stand, notices])
  // What the Person chose for the second screen, and which screen is in
  // front: the list, or the one beside it.
  const [chose, setChose] = useState<Chose>()
  const gone = missing(reached, chose)
  const beside = useMemo(
    () => (gone ? undefined : second(rows ?? [], chose)),
    [rows, chose, gone]
  )
  if (gone) setChose(undefined)
  const [front, setFront] = useState(0)
  const { width } = useWindowDimensions()
  const pager = useRef<ComponentRef<typeof ScrollView>>(null)
  // The pager follows the screen in front once it is drawn: the second
  // screen may be made in the same turn as it is turned to.
  // The place its page is shown at: its machine's, while the phone
  // reaches it.
  const place = beside && machines.at(beside.machine)
  const there = place !== undefined
  useEffect(() => {
    pager.current?.scrollTo({ x: (there ? front : 0) * width, animated: true })
    // The list has no box: the keyboard of the one beside it goes.
    if (front === 0) Keyboard.dismiss()
  }, [front, width, there])
  // With no second screen the list is in front, and stays so when one
  // comes later.
  if (!there && front !== 0) setFront(0)
  // Reserve the width for a first swipe. Mount the machine's page only
  // when the Person turns to it, then keep it when they turn back.
  const opening = onSwipe(chose, beside)
  if (front === 1 && opening !== chose) setChose(opening)
  // One that started here is a Task as any other once the list has it:
  // gone from the list later, it gives its place to the next.
  if (asListed(chose, beside) !== chose) setChose(asListed(chose, beside))
  const [tap, setTap] = useState<Tap>()
  useEffect(() => hearTaps(native, setTap), [native])
  // Each choice, including another Project in New, supersedes a
  // notification that is still waiting for a machine to answer.
  const choose = useCallback((next: Chose) => {
    setTap(undefined)
    setChose(next)
    setFront(1)
  }, [])
  const open = useCallback(
    ({ machine, project, task }: Row) =>
      choose({ machine, project, task: task.id }),
    [choose]
  )
  const styles = useStyles()
  const look = useLook()
  const insets = useSafeAreaInsets()
  // What floats over the list's end, New and a notice with it: the list
  // ends clear of it.
  const [foot, setFoot] = useState(0)
  const [settings, setSettings] = useState(false)
  // A tap names a Project and a Task. Wait for the list to supply
  // their machine rather than opening the first machine by default.
  const tapped = tap && rowForTap(listed, tap)
  if (tapped === null) setTap(undefined)
  else if (tapped) {
    setSettings(false)
    open(tapped)
  }
  useEffect(() => {
    if (!tap) return
    const giveUp = setTimeout(() => setTap(undefined), 30_000)
    return () => clearTimeout(giveUp)
  }, [tap])
  const back = useCallback(() => {
    setTap(undefined)
    setFront(0)
  }, [])
  // An old page's reply cannot open its Task on the new machine.
  const started = useCallback(
    (machine: string, project: ProjectId, task: string) =>
      setChose((was) =>
        was && "starts" in was && was.machine === machine
          ? { machine, project, task, started: true }
          : was
      ),
    []
  )
  // Until the first message has an answer, even New in the Inbox
  // must not redirect that message or its retry to another Project.
  const [sending, setSending] = useState(false)
  const sendingChanged = useCallback((pending: boolean) => {
    if (pending) setTap(undefined)
    setSending(pending)
  }, [])
  const canOpen = !sending && reached.some(canStart)
  const connected = reached.find(({ status }) => status.state === "open")
  if (stand === "ask" && (connected || asking))
    return (
      <Hello title={joinedSaid.title} what={joinedSaid.sees(connected?.name)}>
        {connected?.name ? (
          <View style={styles.joined}>
            <Text style={styles.joinedName}>{connected.name}</Text>
            <Text style={styles.noticeText}>{joinedSaid.connected}</Text>
          </View>
        ) : null}
        <Text style={styles.how}>{joinedSaid.asks}</Text>
        <Main off={asking} onPress={turnOn}>
          {joinedSaid.on}
        </Main>
        <Pressable
          accessibilityRole="button"
          disabled={asking}
          onPress={() => {
            setStand("later")
            delivery.later()
          }}
          style={({ pressed }) => [styles.quiet, pressed && styles.pressed]}
        >
          <Text style={styles.quietText}>{joinedSaid.later}</Text>
        </Pressable>
      </Hello>
    )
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
      onScrollBeginDrag={() => {
        setTap(undefined)
        if (opening !== chose) setChose(opening)
      }}
      onMomentumScrollEnd={({ nativeEvent }) =>
        setFront(Math.round(nativeEvent.contentOffset.x / width))
      }
    >
      <View style={[styles.screen, { width }]}>
        <Inbox listed={listed} now={read} foot={foot} onOpen={open} />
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
              <Text style={styles.noticeText}>{said.text}</Text>
              {said.action === "pair" ? (
                <Pressable
                  accessibilityRole="button"
                  hitSlop={size.s3}
                  onPress={onPair}
                >
                  <Text style={styles.act}>{listSaid.pairAgain}</Text>
                </Pressable>
              ) : null}
              {said.action === "retry" ? (
                <Pressable
                  accessibilityRole="button"
                  hitSlop={size.s3}
                  onPress={() => {
                    for (const take of fronts) take()
                  }}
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
              onPress={() => {
                setTap(undefined)
                setSettings(true)
              }}
            >
              <Glass pressed style={styles.settings}>
                <Icon name="settings" color={look.foreground} at={size.glyph} />
              </Glass>
            </Pressable>
            {reached.some(({ projects }) => projects.length) ? (
              <Pressable
                disabled={!canOpen}
                accessibilityState={{ disabled: !canOpen }}
                style={!canOpen && styles.off}
                accessibilityLabel={startSaid.title}
                accessibilityRole="button"
                onPress={() => {
                  if (!canOpen) return
                  // Read after the old box has closed and saved its text.
                  const into = startsIn(reached, beside, !!drafts.of(NEW))
                  if (into) choose(into)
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
              machines={reached.map(({ name, status }) => ({
                name: name || listSaid.machine,
                open: status.state === "open",
              }))}
              publicKey={link.key}
              notices={
                stand && stand !== "none"
                  ? {
                      label: system
                        ? settingsSaid.notifications
                        : joinedSaid.on,
                      onPress: turnOn,
                      asking,
                    }
                  : undefined
              }
              onPair={onPair}
              onClose={() => {
                setTap(undefined)
                setSettings(false)
              }}
            />
          ) : null}
        </View>
      </View>
      {beside && place ? (
        <View style={{ width }}>
          <MachineTheme
            source={reached.find(({ key }) => key === beside.machine)?.look}
            front={front === 1}
          >
            {opening === chose ? (
              <Task
                link={link}
                paired={place}
                second={beside}
                front={front === 1}
                machines={reached}
                waiting={waiting(
                  rows ?? [],
                  "row" in beside ? beside.row : undefined
                )}
                shown={shown}
                drafts={drafts}
                onBack={back}
                onStarted={started}
                sending={sending}
                onSending={sendingChanged}
                onStartsIn={choose}
              />
            ) : null}
          </MachineTheme>
        </View>
      ) : null}
    </ScrollView>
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
    borderWidth: size.line,
    color: look.foreground,
    lineHeight: undefined,
    minHeight: size.capsule,
    paddingHorizontal: size.s5,
  },
  main: {
    flexDirection: "row",
    gap: size.s2,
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
  joined: {
    alignItems: "center",
    alignSelf: "stretch",
    backgroundColor: look.block,
    borderRadius: size.control,
    flexDirection: "row",
    justifyContent: "space-between",
    minHeight: size.capsule,
    paddingHorizontal: size.s4,
  },
  quiet: {
    alignItems: "center",
    alignSelf: "stretch",
    justifyContent: "center",
    minHeight: size.touch,
  },
  quietText: {
    ...type.ui,
    color: look.muted,
    fontWeight: weight.medium,
  },
  off: { opacity: dim.off },
  pressed: { opacity: dim.pressed },
  calm: { ...type.ui, color: look.muted, textAlign: "center" },
  joinedName: {
    ...type.prose,
    color: look.foreground,
    flex: 1,
    fontWeight: weight.medium,
  },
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
