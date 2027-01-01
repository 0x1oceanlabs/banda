/**
 * The actions as the Banda menu finds them (ADR 0017; ADR 0022, decision
 * 4), Add Project and the theme among them, and the key sheet: all of them
 * by section, a family as one row. Tab binds one a key or frees one of its
 * keys, in keys.toml.
 */
import { useContext, useLayoutEffect, useMemo } from "react"
import { Refused } from "@banda/contract"
import type { Bind } from "@banda/contract/look"
import {
  type Key,
  keyCaps,
  keyLabel,
  keyText,
  sameKey,
} from "@banda/ui/lib/keys"
import type {
  Action,
  FindProps,
  MenuAct,
  MenuDoes,
  MenuRow,
  Source,
} from "@banda/ui/module"
import {
  BellIcon,
  Columns3Icon,
  FolderPlusIcon,
  KeyboardIcon,
  KeyboardOffIcon,
  LayoutGridIcon,
  type LucideIcon,
  MessageSquareIcon,
  PanelLeftIcon,
  PanelsTopLeftIcon,
  PlayIcon,
  SettingsIcon,
} from "lucide-react"
import { ARROWS, KeyCaps } from "@banda/ui/components/kbd"
import { addProject } from "../menu"
import { useInbox } from "../sidebar"
import { useThemeRow } from "../theme/source"
import { useEveryProject, useMenuProjects } from "../titles/ThreadMenu"
import type { Shell } from "../window/actions"
import { KEYS_FILE, writeBind } from "./actions"
import { ActionsInForce, type InForce } from "./in-force"

const ACTIONS = "Actions"

/** What the bar's logo does, and what the sidebar's foot held (ADR 0098,
 * decision 21): the sidebar shown or hidden, the key sheet and the theme.
 * The last two have no button left, so the empty menu always offers them
 * all: what is chosen often pushes out T3 Code's rows, never these. */
const KEPT = ["action:sidebar.toggle", "action:menu.keys", "theme"]

/** The window's own rows an empty menu offers, as T3 Code's palette offers
 * its own, after those the Apps say are usual (`Action.usual`), whom no
 * file of the Window names (the window's rule 4). */
const OWN_USUAL = [
  "action:pane.new",
  "action:calls.answer",
  "action:overview.toggle",
  ...KEPT,
]

/** The key sheet's sections first, in this order; a module's own section
 * (`Action.section`) after them. */
const SECTIONS = ["Tasks", "Panes", "Columns", "Workspaces", "Banda"]

/** The rows of the menu's root. */
export function actionRows(
  force: InForce,
  theme: MenuRow | undefined,
  typed: boolean
): MenuRow[] {
  const usualOf = (id: string, action?: Action<Shell>) =>
    KEPT.includes(id)
      ? "kept"
      : action?.usual || OWN_USUAL.includes(id) || undefined
  // What has nowhere to run here is no row of the menu: words for it are
  // only known to be (`MenuRow.elsewhere`).
  const rows = [
    ...toList(force).flatMap((action): MenuRow[] => {
      const row = rowOf(action, force)
      if (!row.run) return typed ? [{ ...row, elsewhere: true }] : []
      return [{ ...row, usual: usualOf(row.id, action) }]
    }),
    ...among(theme).map((row): MenuRow => ({ ...row, usual: usualOf(row.id) })),
  ]
  // The usual ones first: an App's, in no list here, at -1, before the
  // window's own. For words, of those that fit as well, the shortest title
  // is then the nearest: "Search" before "Send the message, as …" for "se".
  // Tasks that fit as well stand as their lists have them, by time.
  const place = ({ id, usual }: MenuRow) =>
    usual ? OWN_USUAL.indexOf(id) : OWN_USUAL.length
  return rows.toSorted(
    (a, b) =>
      place(a) - place(b) || (typed ? a.title.length - b.title.length : 0)
  )
}

/** What the empty menu offers of them: Add Project first while there is no
 * Project on any machine (`none`), and no way to what calls while nothing does. */
export function suggestedRows(
  force: InForce,
  theme: MenuRow | undefined,
  { calls, none }: { calls: boolean; none: boolean }
): MenuRow[] {
  const rows = actionRows(force, theme, false).filter(
    ({ id }) => calls || id !== "action:calls.answer"
  )
  return none
    ? rows.map((row) =>
        row.id === addProject.id ? { ...row, usual: "first" as const } : row
      )
    : rows
}

/** The key sheet's rows: every action by section, a family as one row,
 * and Add Project and the theme with Banda's; each by itself for a
 * search. */
export function sheetRows(
  force: InForce,
  theme: MenuRow | undefined,
  typed: boolean
): MenuRow[] {
  if (typed)
    return actionRows(force, theme, typed).map((row) => ({
      ...row,
      elsewhere: undefined,
      heading: ACTIONS,
    }))
  const listed = toList(force)
  const sections = new Map<string, MenuRow[]>(
    SECTIONS.map((section) => [section, []])
  )
  const families = new Set<string>()
  for (const action of listed) {
    const { section, family } = action
    if (!sections.has(section)) sections.set(section, [])
    if (family && families.has(family)) continue
    if (family) families.add(family)
    sections
      .get(section)
      ?.push(family ? familyRow(family, force) : rowOf(action, force))
  }
  sections.get("Banda")?.push(...among(theme))
  return [...sections].flatMap(([heading, rows]) =>
    rows.map((row) => ({ ...row, heading }))
  )
}

const toList = ({ actions }: InForce) =>
  actions.filter((action) => !action.unlisted)

/** The rows among the actions that are none. */
const among = (theme: MenuRow | undefined): MenuRow[] => [
  {
    id: addProject.id,
    title: addProject.label,
    icon: <FolderPlusIcon />,
    inside: addProject,
  },
  ...(theme ? [theme] : []),
]

/** Whether the menu runs `action` from where the focus was: the window's
 * own it does, a scope's only in it or as it does from outside it. */
const runsIn = (
  { scope, outside, sheetOnly }: Action<Shell>,
  { scopes }: InForce
) =>
  !sheetOnly &&
  (scope === undefined || outside !== undefined || !!scopes?.includes(scope))

/** One that has nowhere to run here is in the key sheet for its key: Enter
 * takes one for it. */
function rowOf(action: Action<Shell>, force: InForce): MenuRow {
  const { keys = [] } = action
  const does: MenuDoes = runsIn(action, force)
    ? { run: (window) => window.run(action.id) }
    : { takes: keyFor(action, force) }
  return {
    id: `action:${action.id}`,
    title: action.title,
    ids: [action.id],
    icon: <SignOf action={action} />,
    keys: keys.length > 0 && <ActionKeys keys={keys} binds={force.binds} />,
    ...(action.byHand && { byHand: true }),
    ...does,
    acts: () => actsOf(action, force, does),
  }
}

/** The signs of the window's own actions an empty menu offers, and of
 * Settings; an App says its action's (`Action.icon`). */
const OWN_ICONS: Readonly<Record<string, LucideIcon>> = {
  "calls.answer": BellIcon,
  "menu.keys": KeyboardIcon,
  "overview.toggle": LayoutGridIcon,
  "settings.open": SettingsIcon,
  "sidebar.toggle": PanelLeftIcon,
}

/** Each section's sign, for an action with none of its own; an App's own
 * section takes the sign of Run, which is what Enter does with it. */
const ICONS: Readonly<Record<string, LucideIcon>> = {
  Tasks: MessageSquareIcon,
  Panes: PanelsTopLeftIcon,
  Columns: Columns3Icon,
  Workspaces: LayoutGridIcon,
}

function SignOf({ action }: { action: Action<Shell> }) {
  const { id, section = "", icon } = action
  const Icon = icon ?? OWN_ICONS[id] ?? ICONS[section] ?? PlayIcon
  return <Icon />
}

/** An action's keys. One the Person bound in keys.toml is in the text's
 * colour, and says its line. */
function ActionKeys({
  keys,
  binds,
}: {
  keys: readonly Key[]
  binds: readonly Bind[]
}) {
  return (
    <span className="flex items-center gap-2">
      {keys.map((key) => {
        const bind = binds.find((bind) => sameKey(bind, key))
        return (
          <KeyCaps
            keyOf={key}
            key={keyText(key)}
            title={bind && `${KEYS_FILE}, line ${bind.line}`}
            className={bind && "text-foreground"}
          />
        )
      })}
    </span>
  )
}

/** A key for `action`, as the next one pressed. */
const keyFor = (
  action: Action<Shell>,
  { actions }: InForce
): NonNullable<MenuDoes["takes"]> => ({
  asks: `Press the keys for “${action.title}”…`,
  take: (key) => {
    const had = actions.find(
      (one) =>
        one.id !== action.id &&
        one.scope === action.scope &&
        one.keys?.some((mine) => sameKey(mine, key))
    )
    return written(
      action,
      key,
      action.id,
      `${keyLabel(key)} runs “${action.title}” now` +
        (had ? `, not “${had.title}”` : "")
    )
  },
})

function actsOf(
  action: Action<Shell>,
  force: InForce,
  does: MenuDoes
): MenuAct[] {
  const enter = { code: "Enter" }
  return [
    ...(does.run
      ? [{ title: "Run", key: enter, icon: <PlayIcon />, run: does.run }]
      : []),
    {
      title: "Add a key…",
      ...(!does.run && { key: enter }),
      icon: <KeyboardIcon />,
      takes: keyFor(action, force),
    },
    ...(action.keys ?? []).map((key): MenuAct => ({
      title: `Free ${keyLabel(key)}`,
      icon: <KeyboardOffIcon />,
      here: () =>
        written(action, key, "none", `${keyLabel(key)} goes to the Pane now`),
    })),
  ]
}

/** Writes `key` to keys.toml, running `to` where `action` works, and says
 * what it `did`; the look brings the change back. */
async function written(
  { scope }: Action<Shell>,
  key: Key,
  to: string,
  did: string
): Promise<string> {
  const refused = await writeBind({ ...key, scope }, to)
  if (refused.length > 0)
    throw new Refused({ code: "invalid", message: refused.join("; ") })
  return did
}

function familyRow(family: string, force: InForce): MenuRow {
  const members = (force: InForce) =>
    toList(force).filter((action) => action.family === family)
  const all = members(force)
  const keys = familyKeys(all)
  return {
    id: `family:${family}`,
    title: family,
    icon: all[0] && <SignOf action={all[0]} />,
    keys: keys && <KeyCaps keyOf={keys} />,
    inside: listing(`family:${family}`, family, (force) =>
      members(force).map((action) => rowOf(action, force))
    ),
  }
}

/** A family's keys at once: its mods, then each key, `1–9` for a run of
 * digits. None when they differ in their mods. */
function familyKeys(actions: readonly Action<Shell>[]): Key | undefined {
  // Of the family's keys; an action with none, kept for keys.toml, adds
  // nothing.
  const keys = actions.flatMap((action) => action.keys?.[0] ?? [])
  const first = keys[0]
  if (!first || keys.some((key) => !sameKey(key, { ...first, code: key.code })))
    return undefined
  const names = keys.map((key) => keyCaps({ code: key.code }).join(""))
  const run =
    names.every((name, n) => name === String(Number(names[0]) + n)) &&
    names.length > 2
  // The family's mods, then its keys, joined as any key is; a family of
  // arrows shows them as arrows.
  const code = run
    ? `${names[0]}–${names.at(-1)}`
    : names.map((name) => ARROWS[name] ?? name).join(" ")
  return { ...first, code }
}

/** A source of the actions that says the rows `rowsOf` makes. */
const listing = (
  id: string,
  label: string,
  rowsOf: (
    force: InForce,
    theme: MenuRow | undefined,
    typed: boolean
  ) => readonly MenuRow[]
): Source => ({
  id,
  label,
  sift: Infinity,
  Find: function FindActions({ words, at, found }: FindProps) {
    const force = useContext(ActionsInForce)
    const theme = useThemeRow()
    const typed = words !== ""
    const rows = useMemo(
      () => (at.entered ? NONE : rowsOf(force, theme, typed)),
      [force, theme, typed, at.entered]
    )
    useLayoutEffect(() => found(rows), [found, rows])
    return null
  },
})

const NONE: readonly MenuRow[] = []

const everyAction = listing("window.actions", ACTIONS, actionRows)

/** The empty menu's, apart from the search, which so asks at no letter
 * what calls. */
function FindSuggested({ found }: Pick<FindProps, "found">) {
  const force = useContext(ActionsInForce)
  const theme = useThemeRow()
  const projects = useMenuProjects()
  const every = useEveryProject()
  // The Tasks alone, which it walks: a Project's card it does not go to.
  const calls = useInbox(projects).turn.length > 0
  const none = every.every((project) => project.scratch)
  const rows = useMemo(
    () => suggestedRows(force, theme, { calls, none }),
    [force, theme, calls, none]
  )
  useLayoutEffect(() => found(rows), [found, rows])
  return null
}

/** Among what the root finds, under "Actions". */
export const actionsSource: Source = {
  ...everyAction,
  Find: (props: FindProps) =>
    props.words === "" && !props.at.entered ? (
      <FindSuggested found={props.found} />
    ) : (
      <everyAction.Find {...props} />
    ),
  kind: "Action",
  usualLabel: "Suggested",
  sift: 8,
  used: true,
}

/** The key sheet, which Alt+K opens the menu at. */
export const keySheet: Source = {
  ...listing("actions", ACTIONS, sheetRows),
  placeholder: "Search actions…",
}
