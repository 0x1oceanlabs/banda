/**
 * The message box of a Task's screen (#4422): the app's own, under the
 * page. What it holds is `box.ts`'s rule; what is sent goes to the page,
 * which sends it as its composer would (`Bridge.written`).
 */
import { useCallback, useEffect, useRef, useState } from "react"
import {
  AppState,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native"

import { type Box, boxed, type Does, sends, under } from "./box"
import type { Drafts } from "./drafts"
import { behind, goes } from "./losses"
import { look } from "./look"
import type { Told, Went } from "./page"
import { boxSaid } from "./words"

/** What the page would put in the box (`PageTells`' `writes`). */
export type Writes = Extract<Told, { says: "writes" }>

/** What is on its way, by the box's name, and the box that hears its
 * word: a box that opens meanwhile holds it as going and hears it; with
 * none open, what did not go is the Task's draft. */
const onWay = new Map<string, { text: string; hears?: (went: Went) => void }>()

export function MessageBox({
  task,
  drafts,
  asks = boxSaid.asks,
  away,
  written,
  takes,
}: {
  /** The Task it writes to, by its box's name (`boxOf`). */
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
    (went: Went) => {
      does({ does: "went", went })
      // What was kept behind held what was on its way: it has its word.
      drafts.keep(task, now.current.text)
    },
    [does, drafts, task]
  )
  useEffect(() => {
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
  }, [task, drafts, hears])
  useEffect(
    () =>
      takes(({ text, quote }) =>
        does({ does: "writes", text, ...(quote && { quote }) })
      ),
    [takes, does]
  )

  const send = () => {
    if (!sends(now.current)) return
    const text = now.current.text.trim()
    does({ does: "sent" })
    // With no link the page cannot send either: it is not asked.
    const went: Promise<Went> = away
      ? Promise.resolve({ unsent: boxSaid.noLink(away) })
      : written(text)
    goes(went)
    const way: { text: string; hears?: (went: Went) => void } = { text, hears }
    onWay.set(task, way)
    void went.then((went) => {
      onWay.delete(task)
      if (way.hears) way.hears(went)
      // No box of the Task is open: what did not go is before its draft,
      // as it would be in the box.
      else if ("unsent" in went) drafts.keep(task, under(text, drafts.of(task)))
    })
  }
  const able = sends(box)
  const lost = away ? boxSaid.away(away) : undefined

  return (
    <View style={styles.under}>
      {box.unsent ? (
        <View style={styles.unsent}>
          <Text style={styles.quiet}>{box.unsent} ·</Text>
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
