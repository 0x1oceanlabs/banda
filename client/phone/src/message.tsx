/**
 * The message box of a Task's screen (#4422): the app's own, under the
 * page. What it holds is `box.ts`'s rule; what is sent goes to the page,
 * which sends it as its composer would (`Bridge.written`).
 */
import { useEffect, useReducer, useRef } from "react"
import {
  AppState,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native"

import { type Box, boxed, EMPTY, sends } from "./box"
import type { Drafts } from "./drafts"
import { behind } from "./losses"
import { look } from "./look"
import type { Told, Went } from "./page"
import { boxSaid } from "./words"

/** What the page would put in the box (`PageTells`' `writes`). */
export type Writes = Extract<Told, { says: "writes" }>

/** What a box leaves behind: what is written, after what was on its way
 * and has no word. */
const left = ({ going, text }: Box) => [going, text].filter(Boolean).join("\n")

export function MessageBox({
  task,
  drafts,
  asks = boxSaid.asks,
  away,
  written,
  takes,
}: {
  /** The Task it writes to, by a name of its own: its page's route. */
  task: string
  /** What was written and not sent, by the Task (`drafts.ts`): there
   * again when its screen opens, and after the app was ended. */
  drafts: Drafts
  /** What the empty box asks for, where it is not a message. */
  asks?: string
  /** The machine there is no link to now, by its name; none while the
   * link is open. */
  away: string | undefined
  /** Tells the page what was written (`Bridge.written`). */
  written: (text: string) => Promise<Went>
  /** Takes the box's way to put in it what the page would write, and
   * answers how to give it back. */
  takes: (put: (tells: Writes) => void) => () => void
}) {
  const [box, does] = useReducer(boxed, task, (task): Box => {
    const text = drafts.of(task)
    return text ? { text } : EMPTY
  })
  const last = useRef(box)
  useEffect(() => {
    last.current = box
  })
  // Kept as the box closes, and as the app goes behind: the system ends
  // an app there with no word.
  useEffect(() => {
    const keep = () => drafts.keep(task, left(last.current))
    const state = AppState.addEventListener("change", (now) => {
      if (behind(now)) keep()
    })
    return () => {
      state.remove()
      keep()
    }
  }, [task, drafts])
  useEffect(
    () =>
      takes(({ text, quote }) =>
        does({ does: "writes", text, ...(quote && { quote }) })
      ),
    [takes]
  )

  // One goes at a time: a second press before the box is drawn again
  // still sees the old box, and would send the same words twice.
  const going = useRef(false)
  const send = () => {
    if (going.current || !sends(box)) return
    going.current = true
    const text = box.text.trim()
    does({ does: "sent" })
    // With no link the page cannot send either: it is not asked.
    const went: Promise<Went> = away
      ? Promise.resolve({ unsent: boxSaid.noLink(away) })
      : written(text)
    void went.then((went) => {
      going.current = false
      does({ does: "went", went })
    })
  }
  const able = sends(box)
  const lost = away ? boxSaid.away(away) : undefined

  return (
    <View style={styles.under}>
      {box.unsent ? (
        <View style={styles.unsent}>
          <Text style={styles.quiet}>{boxSaid.unsent(box.unsent)}</Text>
          <Pressable
            accessibilityRole="button"
            hitSlop={look.gap}
            onPress={send}
          >
            <Text style={styles.again}>{boxSaid.again}</Text>
          </Pressable>
        </View>
      ) : null}
      {lost ? (
        <View style={styles.card}>
          <Text style={styles.quiet}>
            <Text style={styles.loud}>{lost.what}</Text> {lost.then}
          </Text>
        </View>
      ) : null}
      <View style={styles.card}>
        <TextInput
          accessibilityLabel={asks}
          multiline
          placeholder={asks}
          placeholderTextColor={look.muted}
          style={styles.input}
          value={box.text}
          onChangeText={(text) => does({ does: "typed", text })}
        />
        <Pressable
          accessibilityLabel="Send"
          accessibilityRole="button"
          accessibilityState={{ disabled: !able }}
          disabled={!able}
          hitSlop={look.gap}
          onPress={send}
          style={[styles.send, able && styles.sends]}
        >
          <Text style={[styles.arrow, able && styles.arrowSends]}>↑</Text>
        </Pressable>
      </View>
    </View>
  )
}

const styles = StyleSheet.create({
  under: { gap: look.gap, padding: look.gap },
  card: {
    backgroundColor: look.card,
    borderColor: look.border,
    borderRadius: look.radius * 2,
    borderWidth: StyleSheet.hairlineWidth,
    padding: look.gap,
  },
  input: {
    color: look.foreground,
    fontSize: look.text,
    // A few lines, then the box scrolls what is written.
    maxHeight: look.text * 8,
    minHeight: look.text * 2,
    padding: 0,
    textAlignVertical: "top",
  },
  send: {
    alignItems: "center",
    alignSelf: "flex-end",
    backgroundColor: look.border,
    borderRadius: look.send / 2,
    height: look.send,
    justifyContent: "center",
    width: look.send,
  },
  sends: { backgroundColor: look.primary },
  arrow: {
    color: look.muted,
    fontSize: look.title,
    lineHeight: look.title + 2,
  },
  arrowSends: { color: look.primaryForeground },
  unsent: {
    flexDirection: "row",
    flexWrap: "wrap",
    gap: look.gap / 3,
    justifyContent: "flex-end",
  },
  quiet: { color: look.muted, fontSize: look.small },
  loud: { color: look.foreground, fontWeight: "600" },
  again: { color: look.foreground, fontSize: look.small, fontWeight: "600" },
})
