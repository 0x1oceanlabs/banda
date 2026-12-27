/**
 * The message box of a Task's screen (#4422): the app's own, under the
 * page. What it holds is `box.ts`'s rule; what is sent goes to the page,
 * which sends it as its composer would (`Bridge.written`).
 */
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import {
  AppState,
  Keyboard,
  Platform,
  Pressable,
  Text,
  TextInput,
  View,
} from "react-native"
import { selectionAsync } from "expo-haptics"
import { useSafeAreaInsets } from "react-native-safe-area-context"

import {
  type Box,
  boxed,
  type Does,
  editable,
  retry,
  sends,
  under,
} from "./box"
import type { Drafts } from "./drafts"
import { behind, goes } from "./losses"
import { Glass, Notice } from "./glass"
import { Icon } from "./icons"
import { dim, sheet, size, type, useLook, weight } from "./look"
import type { Told, Went } from "./page"
import { boxSaid } from "./words"

/** What the page would put in the box (`PageTells`' `writes`). */
export type Writes = Extract<Told, { says: "writes" }>

/** What is on its way, by the box's name, and the box that hears its
 * word: a box that opens meanwhile holds it as going and hears it; with
 * none open, what did not go is the Task's draft. */
type Sending = { text: string; hears?: (went: Went, to?: string) => void }
const sending = new WeakMap<Drafts, Map<string, Sending>>()

function pending(drafts: Drafts) {
  let onWay = sending.get(drafts)
  if (!onWay) {
    onWay = new Map()
    sending.set(drafts, onWay)
  }
  return onWay
}

export function MessageBox({
  task,
  to,
  drafts,
  asks = boxSaid.asks,
  away,
  written,
  takes,
}: {
  /** The Task it writes to, by its box's name (`boxOf`). */
  task: string
  /** Where a new Task starts, even if the picker moves before a reply. */
  to?: string
  /** What was written and not sent, by the Task (`drafts.ts`): there
   * again when its screen opens, and after the app was ended. */
  drafts: Drafts
  /** What the empty box asks for, where it is not a message. */
  asks?: string
  /** The machine there is no link to now, by its name; none while the
   * link is open. */
  away: string | undefined
  /** Tells the page what was written (`Bridge.written`). None if the
   * chosen Project disappeared while the Person was writing. */
  written: ((text: string) => Promise<Went>) | undefined
  /** Takes the box's way to put in it what the page would write, and
   * answers how to give it back. */
  takes: (put: (tells: Writes) => void) => () => void
}) {
  const onWay = pending(drafts)
  const [box, set] = useState<Box>(() => {
    const going = onWay.get(task)?.text
    return { text: drafts.of(task), ...(going !== undefined && { going }) }
  })
  // The box as it is now, ahead of its drawing: a press, or the page's
  // `writes`, before the box is drawn again goes by this one, so what is
  // told to the page is what the box takes as going, once.
  const now = useRef(box)
  const does = useCallback((did: Does) => {
    now.current = boxed(now.current, did)
    set(now.current)
  }, [])
  const hears = useCallback(
    (went: Went, to?: string) => {
      does({ does: "went", went, to })
      // What was kept behind held what was on its way: it has its word.
      drafts.keep(task, now.current.text)
    },
    [does, drafts, task]
  )
  // Change both receivers in the same commit as the page's route.
  // A draft or a receipt can arrive as soon as the box reappears.
  useLayoutEffect(() => {
    const way = onWay.get(task)
    if (way) way.hears = hears
    // Kept as the app goes behind, where the system ends an app with no
    // word: with what is on its way, whose word may never come.
    const state = AppState.addEventListener("change", (state) => {
      const { going, text } = now.current
      if (behind(state)) drafts.keep(task, under(going ?? "", text))
    })
    return () => {
      state.remove()
      const way = onWay.get(task)
      if (way?.hears === hears) way.hears = undefined
      // As the box closes what is on its way is not kept: the page was
      // told, and its word comes below.
      drafts.keep(task, now.current.text)
    }
  }, [task, drafts, hears, onWay])
  useLayoutEffect(
    () =>
      takes(({ text, quote }) =>
        does({ does: "writes", text, ...(quote && { quote }) })
      ),
    [takes, does]
  )

  const send = () => {
    if (!written || !sends(now.current)) return
    const text = now.current.text.trim()
    does({ does: "sent" })
    // The system's own tick under the finger, where the phone has one.
    void selectionAsync().catch(() => {})
    // With no link the page cannot send either: it is not asked.
    const went: Promise<Went> = away
      ? Promise.resolve({ unsent: boxSaid.noLink(away) })
      : written(text)
    goes(went)
    const way: Sending = { text, hears }
    onWay.set(task, way)
    void went.then((went) => {
      onWay.delete(task)
      if (way.hears) way.hears(went, to)
      // No box of the Task is open: what did not go is before its draft,
      // as it would be in the box.
      else if ("unsent" in went) drafts.keep(task, under(text, drafts.of(task)))
    })
  }
  const able = !!written && sends(box)
  const unsent = written && retry(box, to)
  const lost = away ? boxSaid.away(away) : undefined
  const styles = useStyles()
  const look = useLook()
  const insets = useSafeAreaInsets()
  const typing = useKeyboard()

  return (
    <View
      style={[
        styles.under,
        // Over the keyboard the box sits close; else clear of the
        // screen's own edge.
        { paddingBottom: typing ? size.s2 : Math.max(insets.bottom, size.s3) },
      ]}
    >
      {/* With no link the notice under it says why already. */}
      {unsent && !lost ? (
        <View style={styles.unsent}>
          <Text style={styles.quiet}>{unsent} ·</Text>
          <Pressable
            accessibilityRole="button"
            hitSlop={size.s3}
            onPress={send}
          >
            <Text style={styles.again}>{boxSaid.again}</Text>
          </Pressable>
        </View>
      ) : null}
      {lost ? (
        <Notice>
          <Text style={styles.quiet}>
            <Text style={styles.loud}>{lost.what}</Text> {lost.then}
          </Text>
        </Notice>
      ) : null}
      <Glass style={styles.box}>
        <TextInput
          accessibilityLabel={asks}
          keyboardAppearance={look.scheme}
          editable={editable(box, to)}
          multiline
          placeholder={asks}
          placeholderTextColor={look.muted}
          selectionColor={look.foreground}
          style={styles.input}
          value={box.text}
          onChangeText={(text) => {
            if (editable(now.current, to)) does({ does: "typed", text })
          }}
        />
        <Pressable
          accessibilityLabel={boxSaid.send}
          accessibilityRole="button"
          accessibilityState={{ disabled: !able }}
          disabled={!able}
          hitSlop={size.s1}
          onPress={send}
          style={({ pressed }) => [
            styles.send,
            able && styles.sends,
            pressed && styles.pressed,
          ]}
        >
          <Icon
            name="arrow-up"
            color={able ? look.background : look.muted}
            at={size.glyph}
          />
        </Pressable>
      </Glass>
    </View>
  )
}

/** Whether the keyboard is up, as the system says it. */
function useKeyboard(): boolean {
  const [up, setUp] = useState(false)
  useEffect(() => {
    // iOS says it as the keyboard begins to move, Android once it has.
    const [shows, hides] =
      Platform.OS === "ios"
        ? (["keyboardWillShow", "keyboardWillHide"] as const)
        : (["keyboardDidShow", "keyboardDidHide"] as const)
    const shown = Keyboard.addListener(shows, () => setUp(true))
    const hidden = Keyboard.addListener(hides, () => setUp(false))
    return () => {
      shown.remove()
      hidden.remove()
    }
  }, [])
  return up
}

const useStyles = sheet((look) => ({
  under: { gap: size.s2, paddingHorizontal: size.edge, paddingTop: size.s2 },
  box: {
    alignItems: "flex-end",
    borderRadius: size.box,
    flexDirection: "row",
    gap: size.s1,
    minHeight: size.capsule,
    padding: size.s1 + size.s1 / 2,
    paddingLeft: size.s5,
  },
  input: {
    ...type.prose,
    color: look.foreground,
    flex: 1,
    lineHeight: undefined,
    // A few lines, then the box scrolls what is written.
    maxHeight: type.prose.lineHeight * size.lines,
    minHeight: size.round,
    paddingBottom: size.s2 + size.s1 / 2,
    paddingTop: size.s2 + size.s1 / 2,
    textAlignVertical: "center",
  },
  send: {
    alignItems: "center",
    backgroundColor: look.raised,
    borderRadius: size.full,
    height: size.round,
    justifyContent: "center",
    width: size.round,
  },
  sends: { backgroundColor: look.foreground },
  pressed: { opacity: dim.pressed },
  unsent: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: size.s1,
    justifyContent: "flex-end",
    paddingHorizontal: size.s2,
  },
  quiet: { ...type.ui, color: look.muted },
  loud: { color: look.foreground, fontWeight: weight.medium },
  again: { ...type.ui, color: look.foreground, fontWeight: weight.medium },
}))
