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
import { MENU_KEY } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import type {
  Action,
  FindProps,
  MenuAct,
  MenuRow,
  Source,
} from "@banda/ui/module"
import { FolderPlusIcon } from "lucide-react"
import { addProject } from "../menu"
import { useThemeRow } from "../theme/source"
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

/** The rows of the menu's root: in the order the actions are declared for
 * a search, the usual ones first before a word is typed. */
export function actionRows(
  force: InForce,
  theme: MenuRow | undefined,
  typed: boolean
): MenuRow[] {
  const rows = [
    ...toList(force).map((action): MenuRow => {
      const row = rowOf(action, force)
      return action.usual ? { ...row, usual: true } : row
    }),
    ...among(theme),
  ].map((row): MenuRow =>
    OWN_USUAL.includes(row.id)
      ? { ...row, usual: KEPT.includes(row.id) ? "kept" : true }
      : row
  )
  if (typed) return rows
  // An App's is in no list here: -1, before the window's own.
  const place = ({ id, usual }: MenuRow) =>
    usual ? OWN_USUAL.indexOf(id) : OWN_USUAL.length
  return rows.toSorted((a, b) => place(a) - place(b))
}

/** The key sheet's rows: every action by section, a family as one row,
 * and Add Project and the theme with Banda's; each by itself for a
 * search. */
export function sheetRows(
  force: InForce,
  theme: MenuRow | undefined,
  typed: boolean
): MenuRow[] {
  const listed = toList(force)
  if (typed)
    return [
      ...listed.map((action) => rowOf(action, force)),
      ...among(theme),
    ].map((row) => ({ ...row, heading: ACTIONS }))
  const sections = new Map<string, MenuRow[]>(
    SECTIONS.map((section) => [section, []])
  )
  const families = new Set<string>()
  for (const action of listed) {
    const { section, family } = action
    if (!sections.has(section)) sections.set(section, [])
    if (family && families.has(family)) continue
    if (family) families.add(family)
    sections.get(section)?.push(
      family
        ? familyRow(
            family,
            listed.filter((one) => one.family === family)
          )
        : rowOf(action, force)
    )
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
    icon: <FolderPlusIcon className="size-4 shrink-0 text-muted-foreground" />,
    inside: addProject,
  },
  ...(theme ? [theme] : []),
]

function rowOf(action: Action<Shell>, force: InForce): MenuRow {
  const { keys = [] } = action
  return {
    id: `action:${action.id}`,
    title: action.title,
    words: [action.id],
    aside: keys.length > 0 && (
      <span className="flex items-center gap-2">
        {keys.map((key) => (
          <RowKey
            key={keyText(key)}
            bind={force.binds.find((bind) => sameKey(bind, key))}
          >
            {keyLabel(key)}
          </RowKey>
        ))}
      </span>
    ),
    ...(action.byHand && { byHand: true }),
    run: (window) => window.run(action.id),
    acts: () => actsOf(action, force),
  }
}

function actsOf(action: Action<Shell>, { actions }: InForce): MenuAct[] {
  return [
    {
      title: "Run",
      key: { code: "Enter" },
      run: (window) => window.run(action.id),
    },
    {
      title: "Add a key…",
      takes: {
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
      },
    },
    ...(action.keys ?? []).map((key): MenuAct => ({
      title: `Free ${keyLabel(key)}`,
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

function familyRow(family: string, actions: readonly Action<Shell>[]): MenuRow {
  const keys = familyKeys(actions)
  const ids = new Set(actions.map((action) => action.id))
  return {
    id: `family:${family}`,
    title: family,
    aside: keys && <RowKey>{keys}</RowKey>,
    inside: listing(`family:${family}`, family, (force) =>
      toList(force)
        .filter((action) => ids.has(action.id))
        .map((action) => rowOf(action, force))
    ),
  }
}

/** A row's key, as a menu's. One the Person bound in keys.toml is in the
 * text's colour, and says its line. */
function RowKey({ children, bind }: { children: string; bind?: Bind }) {
  return (
    <span
      data-slot="menu-key"
      title={bind && `${KEYS_FILE}, line ${bind.line}`}
      className={cn(MENU_KEY, "shrink-0", bind && "text-foreground")}
    >
      {children}
    </span>
  )
}

/** A family's keys at once: its mods, then each key, `1–9` for a run of
 * digits. None when they differ in their mods. */
function familyKeys(actions: readonly Action<Shell>[]): string | undefined {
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
  return keyLabel({ ...first, code })
}

const ARROWS: Record<string, string> = {
  Left: "←",
  Right: "→",
  Up: "↑",
  Down: "↓",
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

/** Among what the root finds, under "Actions". */
export const actionsSource: Source = {
  ...listing("window.actions", ACTIONS, actionRows),
  sift: 8,
  used: true,
}

/** The key sheet, which Alt+K opens the menu at. */
export const keySheet: Source = {
  ...listing("actions", ACTIONS, sheetRows),
  placeholder: "Search actions…",
}
