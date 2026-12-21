/** The Inbox shows the Tasks of every machine as one list (#4532).
 * A row opens on its own machine, even if another has the same Task ID. */
import { memo, useCallback, useMemo } from "react"
import { Pressable, SectionList, Text, View } from "react-native"
import { useSafeAreaInsets } from "react-native-safe-area-context"

import { Dot, Icon, Mark, Sign } from "./icons"
import { sheet, size, tone, type, useLook, weight } from "./look"
import { type Group, grouped, shows } from "./screens"
import type { Listed, Row } from "./tasks"
import { agoSaid, listSaid, machineLines, rowSaid, titleSaid } from "./words"

/** A group of the list, with its rows. */
type Section = { group: Group; data: Row[] }

export function Inbox({
  listed: { machines, rows },
  now,
  foot,
  onOpen,
}: {
  listed: Listed
  now: number
  /** Height of the controls floating over the last row. */
  foot: number
  onOpen: (row: Row) => void
}) {
  const styles = useStyles()
  const insets = useSafeAreaInsets()
  // A machine is named on a row only where the list is of several.
  const several = machines.length > 1
  const called = useMemo(
    () => new Map(machines.map(({ key, name }) => [key, name])),
    [machines]
  )
  const links = useMemo(() => machineLines(machines), [machines])
  const sections = useMemo(() => grouped(rows ?? []), [rows])
  const renderRow = useCallback(
    ({ item, section }: { item: Row; section: Section }) => (
      <TaskRow
        row={item}
        group={section.group}
        on={several ? called.get(item.machine) : undefined}
        now={now}
        onOpen={onOpen}
      />
    ),
    [onOpen, now, several, called]
  )
  return (
    <SectionList<Row, Section>
      sections={sections}
      keyExtractor={(row) => `${row.machine}:${row.task.id}`}
      stickySectionHeadersEnabled={false}
      showsVerticalScrollIndicator={false}
      contentContainerStyle={[
        styles.list,
        {
          paddingTop: insets.top + size.s2,
          paddingBottom: insets.bottom + Math.max(foot, size.capsule) + size.s6,
        },
      ]}
      ListHeaderComponent={
        <View style={styles.head}>
          <Text accessibilityRole="header" style={styles.big}>
            {listSaid.title}
          </Text>
          <View style={styles.under}>
            {links.map(({ name, open }) => (
              <View key={open ? "up" : "down"} style={styles.machine}>
                <Dot open={open} />
                <Text style={styles.meta}>{name}</Text>
              </View>
            ))}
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
    was.row.project === now.row.project &&
    was.row.machine === now.row.machine &&
    was.onOpen === now.onOpen &&
    was.row.in === now.row.in &&
    was.group === now.group &&
    was.on === now.on &&
    agoOf(was.row.task, was.now) === agoOf(now.row.task, now.now)
)

function TaskLine({
  row,
  group,
  on,
  now,
  onOpen,
}: {
  row: Row
  group: Group
  /** The machine it is on, by its name, where the list is of several. */
  on: string | undefined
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
        {calls && (row.in || on) ? (
          <View style={styles.rowIn}>
            {row.in ? (
              <>
                <Sign name={row.in} />
                <Text numberOfLines={1} style={styles.meta}>
                  {row.in}
                </Text>
              </>
            ) : null}
            {on ? (
              <>
                <Icon name="monitor" at={size.s3} color={look.muted} />
                <Text numberOfLines={1} style={styles.meta}>
                  {on}
                </Text>
              </>
            ) : null}
          </View>
        ) : null}
      </View>
    </Pressable>
  )
}

const useStyles = sheet((look) => ({
  // The list.
  list: { paddingHorizontal: size.s2 },
  head: { paddingHorizontal: size.s3, paddingTop: size.s3 },
  big: { ...type.figure, color: look.foreground },
  under: {
    alignItems: "center",
    columnGap: size.s3,
    flexDirection: "row",
    flexWrap: "wrap",
    rowGap: size.s1,
    paddingBottom: size.s2,
    paddingTop: size.s1,
  },
  machine: {
    flexShrink: 1,
    alignItems: "center",
    flexDirection: "row",
    gap: size.s2,
  },
  meta: { ...type.meta, color: look.muted, flexShrink: 1 },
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
}))
