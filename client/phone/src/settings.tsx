/** The phone's Settings (#4996). The machine decides who may connect. */
import { bytesOf } from "@banda/contract"
import { useState } from "react"
import { Modal, Pressable, ScrollView, Text, View } from "react-native"
import { useSafeAreaInsets } from "react-native-safe-area-context"

import { Glass } from "./glass"
import { Dot, Icon } from "./icons"
import { dim, sheet, size, type, useLook, weight } from "./look"
import { joinedSaid, listSaid, settingsSaid as said } from "./words"

/** The relay's manual list takes a public key in hex (ADR 0177).
 * Only show it on request, including before the first pairing. */
export function PublicKey({ value }: { value: string }) {
  const [shown, show] = useState(false)
  const styles = useStyles()
  const look = useLook()
  return (
    <View style={styles.disclosure}>
      <Pressable
        accessibilityRole="button"
        accessibilityState={{ expanded: shown }}
        style={styles.center}
        onPress={() => show(!shown)}
      >
        <Text style={styles.muted}>{said.key}</Text>
        <View style={shown ? styles.up : undefined}>
          <Icon name="chevron-down" color={look.muted} />
        </View>
      </Pressable>
      {shown ? (
        <View style={styles.key}>
          <Text selectable style={styles.label}>
            {Array.from(bytesOf(value), (one) =>
              one.toString(16).padStart(2, "0")
            ).join("")}
          </Text>
          <Text style={styles.hint}>{said.select}</Text>
        </View>
      ) : null}
    </View>
  )
}

export function Settings({
  machines,
  publicKey,
  notices,
  onPair,
  onClose,
}: {
  machines: readonly { name: string; open: boolean }[]
  publicKey: string
  notices?: {
    stand: "ask" | "later" | "on" | "denied"
    turnOn: () => void
    asking: boolean
  }
  onPair: () => void
  onClose: () => void
}) {
  const styles = useStyles()
  const insets = useSafeAreaInsets()
  return (
    <Modal
      visible
      animationType="slide"
      statusBarTranslucent
      navigationBarTranslucent
      onRequestClose={onClose}
    >
      <View style={[styles.page, { paddingTop: insets.top }]}>
        <View style={styles.bar}>
          <View style={styles.side} />
          <Text style={styles.title} accessibilityRole="header">
            {said.title}
          </Text>
          <Pressable
            accessibilityRole="button"
            onPress={onClose}
            style={styles.side}
          >
            <Glass pressed style={styles.done}>
              <Text style={styles.action}>{said.done}</Text>
            </Glass>
          </Pressable>
        </View>
        <ScrollView
          contentContainerStyle={[
            styles.content,
            { paddingBottom: insets.bottom + size.s6 },
          ]}
        >
          {notices ? (
            <>
              <Text style={styles.section}>{said.tell}</Text>
              <View style={styles.group}>
                <Pressable
                  accessibilityRole="button"
                  disabled={notices.asking}
                  onPress={notices.turnOn}
                  style={({ pressed }) => [
                    styles.row,
                    pressed && styles.pressed,
                  ]}
                >
                  <Text style={styles.label}>
                    {notices.stand === "on" || notices.stand === "denied"
                      ? said.notifications
                      : joinedSaid.on}
                  </Text>
                </Pressable>
              </View>
            </>
          ) : null}
          <Text style={styles.section}>{said.machines}</Text>
          <View style={styles.group}>
            {machines.map(({ name, open }, index) => (
              <View key={index} style={styles.row}>
                <Text numberOfLines={1} style={styles.name}>
                  {name}
                </Text>
                <Dot open={open} />
                <Text style={styles.muted}>{open ? said.on : said.off}</Text>
              </View>
            ))}
          </View>
          <Text style={styles.section}>{said.phone}</Text>
          <View style={styles.group}>
            <Pressable
              accessibilityRole="button"
              onPress={onPair}
              style={({ pressed }) => [styles.row, pressed && styles.pressed]}
            >
              <Text style={styles.label}>{listSaid.pairAgain}</Text>
            </Pressable>
          </View>
          <Text style={styles.hint}>{said.change}</Text>
          <PublicKey value={publicKey} />
          <Text style={styles.rest}>{said.rest}</Text>
        </ScrollView>
      </View>
    </Modal>
  )
}

const useStyles = sheet((look) => ({
  page: { backgroundColor: look.background, flex: 1 },
  bar: {
    alignItems: "center",
    flexDirection: "row",
    paddingHorizontal: size.edge,
    paddingVertical: size.s2,
  },
  side: { width: size.side, minHeight: size.touch, justifyContent: "center" },
  title: {
    ...type.title,
    color: look.foreground,
    flex: 1,
    textAlign: "center",
  },
  done: {
    alignItems: "center",
    justifyContent: "center",
    borderRadius: size.full,
    minHeight: size.touch,
    paddingHorizontal: size.s2,
  },
  action: { ...type.ui, color: look.foreground, fontWeight: weight.medium },
  content: { paddingHorizontal: size.s4 },
  section: {
    ...type.meta,
    color: look.muted,
    marginTop: size.s6,
    marginBottom: size.s2,
    paddingHorizontal: size.s3,
  },
  group: { backgroundColor: look.block, borderRadius: size.control },
  row: {
    alignItems: "center",
    flexDirection: "row",
    gap: size.s2,
    minHeight: size.capsule,
    paddingVertical: size.s2,
    paddingHorizontal: size.s4,
  },
  center: {
    alignItems: "center",
    flexDirection: "row",
    gap: size.s1,
    justifyContent: "center",
    minHeight: size.touch,
  },
  disclosure: { alignSelf: "stretch" },
  up: { transform: [{ rotate: "180deg" }] },
  key: {
    padding: size.s3,
    gap: size.s1,
    borderRadius: size.control,
    backgroundColor: look.block,
  },
  pressed: { opacity: dim.pressed },
  name: { ...type.prose, color: look.foreground, flex: 1 },
  label: { ...type.prose, color: look.foreground },
  muted: { ...type.ui, color: look.muted },
  hint: {
    ...type.meta,
    color: look.muted,
    marginTop: size.s2,
    paddingHorizontal: size.s3,
  },
  rest: {
    ...type.meta,
    color: look.muted,
    textAlign: "center",
    marginTop: size.s6,
  },
}))
