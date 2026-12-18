/**
 * How a row of the Banda menu looks (ADR 0017): its icon, its words, and
 * where it is or its key; the question's rows over their quiet lines.
 */
import { useState } from "react"
import { MENU_KEY } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import type { Bind } from "@banda/contract/look"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { MARK_WORDS, ThreadMark } from "@banda/ui/components/banda-mark"
import { calls, lookOf } from "@banda/ui/status"
import { MachineIcon, MachineMark } from "@banda/ui/components/machine-icon"
import { Kbd } from "@banda/ui/components/kbd"
import { Switch } from "@banda/ui/components/switch"
import { seenNamed } from "@banda/ui/hooks/use-status"
import {
  type Key,
  keyCaps,
  keyLabel,
  keyText,
  sameKey,
} from "@banda/ui/lib/keys"
import { namedIn, type Shown } from "@banda/core/react"
import type { Action } from "@banda/ui/module"
import {
  ArchiveIcon,
  ArchiveRestoreIcon,
  BadgeCheckIcon,
  BoxIcon,
  CheckIcon,
  ChevronRightIcon,
  CircleDashedIcon,
  CornerDownLeftIcon,
  CornerLeftUpIcon,
  CopyIcon,
  FolderIcon,
  FolderOpenIcon,
  FolderPlusIcon,
  FolderSearchIcon,
  ListFilterIcon,
  type LucideIcon,
  MoonIcon,
  PlusIcon,
  SunIcon,
  SunMoonIcon,
  SwatchBookIcon,
  XIcon,
} from "lucide-react"
import { KEYS_FILE } from "../actions/actions"
import type { Shell } from "../window/actions"
import { GROUP_WORDS } from "../sidebar"
import {
  type Branch,
  branchName,
  type Choice,
  type Sources,
  LOCATE,
} from "./menu"
import { sourceWords, type Restoring } from "./add"
import { type Shown as Scheme, themeDetail, THEMES_ROW } from "./theme"
import { Soon } from "../trust/TrustCard"
import { ISOLATED, RESTORED } from "../trust/trust"
import { bytes, monthDay } from "@banda/ui/lib/words"

/** One row's words: what it is, then where it is or its key. */
export function RowView({
  row,
  sources,
  hosts,
  inside,
  binds,
}: {
  row: Choice
  sources: Sources
  /** The other machines, which name another machine's Threads. */
  hosts: readonly Shown[]
  /** The Person's keys, which a row outlines. */
  binds: readonly Bind[]
  /** The branch the menu is in: a Project's rows leave out its name. */
  inside?: Branch
}) {
  switch (row.kind) {
    case "thread": {
      const { listed } = row
      // Another machine's names its Project and then that machine (ADR
      // 0095, decision 8): "banda ▭ arc · waits", as the Window marked
      // what that machine lists.
      const { host } = listed
      const there =
        host === undefined ? undefined : namedIn(hosts, host, seenNamed)
      const listing =
        host === undefined
          ? sources.projects
          : hosts.find((one) => one.name === host)?.projects
      const project =
        inside?.kind === "project"
          ? undefined
          : listing?.find((one) => one.id === row.project)
      const { look, doing } = lookOf(listed, sources.now)
      const waiting = (calls(look) || look === "woke") && MARK_WORDS[look]
      return (
        <>
          <ThreadMark listed={listed} look={look} doing={doing} />
          <span className="min-w-0 flex-1 truncate">{listed.title}</span>
          <Detail>
            {there ? (
              <span className="flex items-center gap-1">
                {project && <span>{project.name}</span>}
                <MachineMark named={there} form="compact" />
                {waiting && <span>· {waiting}</span>}
              </span>
            ) : (
              [project?.name, waiting].filter(Boolean).join(" · ")
            )}
          </Detail>
        </>
      )
    }
    case "project":
      return (
        <>
          <ProjectSign project={row.project} />
          <span className="min-w-0 flex-1 truncate">{row.project.name}</span>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "locate":
      return (
        <>
          <ProjectSign project={row.project} />
          <span className="min-w-0 flex-1 truncate">{row.project.name}</span>
          <Detail>Folder missing · {LOCATE}</Detail>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "views":
      return (
        <>
          <ListFilterIcon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{branchName(row)}</span>
          <Detail>Group by {GROUP_WORDS[sources.group]}</Detail>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "group":
      return (
        <>
          <span className="min-w-0 flex-1 truncate">
            {GROUP_WORDS[row.group]}
          </span>
          <Detail>Group by</Detail>
          {row.current && <CheckIcon className="size-4 shrink-0" />}
        </>
      )
    case "theme":
    case "themes": {
      const now = sources.theme?.now
      // Theme stands among the root's Actions, which have no icon, so it
      // has none; Themes… among the schemes, which each have one.
      const root = row.kind === "theme"
      return (
        <>
          {!root && (
            <SwatchBookIcon className="size-4 shrink-0 text-muted-foreground" />
          )}
          <span className="min-w-0 flex-1 truncate">
            {root ? branchName(row) : THEMES_ROW}
          </span>
          <Detail>{root ? now && themeDetail(now) : now?.label}</Detail>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    }
    case "look": {
      const Icon = row.key === "mode" ? SCHEME_ICONS[row.value] : null
      return (
        <>
          {Icon && <Icon className="size-4 shrink-0 text-muted-foreground" />}
          <span className="min-w-0 flex-1 truncate">{row.title}</span>
          {row.about && <Detail>{row.about}</Detail>}
          {row.current && <CheckIcon className="size-4 shrink-0" />}
        </>
      )
    }
    case "action":
      return (
        <>
          <span className="min-w-0 flex-1 truncate">{row.action.title}</span>
          {row.action.keys?.map((key) => (
            <RowKey
              key={keyText(key)}
              bind={binds.find((bind) => sameKey(bind, key))}
            >
              {keyLabel(key)}
            </RowKey>
          ))}
        </>
      )
    case "family":
      return (
        <>
          <span className="min-w-0 flex-1 truncate">{row.title}</span>
          <FamilyKeys actions={row.actions} />
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "found": {
      const { icon, title, detail } = row.row
      return (
        <>
          {icon}
          <span className="min-w-0 truncate">{title}</span>
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {detail}
          </span>
        </>
      )
    }
    case "add":
      if (row.on)
        return (
          <>
            <MachineIcon
              icon={row.on.icon}
              size={14}
              className="shrink-0 text-muted-foreground"
            />
            <span
              className={cn(
                "min-w-0 flex-1 truncate",
                row.on.away && "text-muted-foreground"
              )}
            >
              {row.on.name}
            </span>
            <span className="shrink-0 text-meta text-muted-foreground">
              {row.on.about}
            </span>
            {!row.on.away && (
              <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
            )}
          </>
        )
      return (
        <>
          <FolderPlusIcon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{branchName(row)}</span>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    case "source": {
      const Icon =
        row.source === "new"
          ? PlusIcon
          : row.source === "file"
            ? ArchiveRestoreIcon
            : FolderOpenIcon
      return (
        <>
          <Icon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 truncate">{branchName(row)}</span>
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {sourceWords(row).about}
          </span>
          <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
        </>
      )
    }
    case "answer":
      return (
        <TwoLines
          icon={row.how.trusted ? BadgeCheckIcon : CircleDashedIcon}
          {...row.answer}
        />
      )
    case "adding": {
      const { how } = row
      const [title, detail] =
        "name" in how
          ? ["Create Project", how.name]
          : "locate" in how
            ? ["Locate", how.folder]
            : [how.create ? "Create & Add" : "Add", how.folder]
      const Icon = "locate" in how ? FolderSearchIcon : FolderPlusIcon
      return (
        <>
          <Icon className="size-4 shrink-0 text-muted-foreground" />
          <span className="shrink-0">{title}</span>
          <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
            {detail}
          </span>
        </>
      )
    }
    case "backup":
      return (
        <>
          <ArchiveIcon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{row.name}</span>
          <Detail>
            {row.modified === undefined
              ? bytes(row.size)
              : `${bytes(row.size)} · ${monthDay(row.modified)}`}
          </Detail>
        </>
      )
    case "restore":
      return <RestoreRow how={row.how} id={row.id} create={row.create} />
    case "folder": {
      const Icon = row.up ? CornerLeftUpIcon : FolderIcon
      return (
        <>
          <Icon className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{row.name}</span>
          {row.up && <Detail>{row.path}</Detail>}
        </>
      )
    }
    case "ask":
    case "item":
    case "bind":
    case "free":
      return null
  }
}

/** A row of a restore's steps, by what it goes on to. */
function RestoreRow({
  how,
  id,
  create,
}: {
  how?: Restoring
  id: string
  create?: boolean
}) {
  if (!how)
    return (
      <>
        <XIcon className="size-4 shrink-0 text-muted-foreground" />
        <span className="min-w-0 flex-1 truncate">Cancel</span>
      </>
    )
  if (how.trusted !== undefined)
    return (
      <TwoLines
        icon={how.trusted ? BadgeCheckIcon : ArchiveRestoreIcon}
        {...(how.trusted ? RESTORED.trust : RESTORED.notYet)}
      />
    )
  const [Icon, title, detail] =
    id === "restore.copy"
      ? [CopyIcon, "Restore as a copy", "A new Project with an id of its own"]
      : [
          create ? FolderPlusIcon : FolderIcon,
          create ? "Create & Restore here" : "Restore here",
          how.folder,
        ]
  return (
    <>
      <Icon className="size-4 shrink-0 text-muted-foreground" />
      <span className="shrink-0">{title}</span>
      <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
        {detail}
      </span>
    </>
  )
}

/** Each scheme's icon, as its row in the theme's branch shows it. */
const SCHEME_ICONS: Record<Scheme, LucideIcon> = {
  light: SunIcon,
  dark: MoonIcon,
  system: SunMoonIcon,
}

/** A row of the question: its icon, then its title over a quiet line. */
function TwoLines({
  icon: Icon,
  title,
  about,
}: {
  icon: LucideIcon
  title: string
  about: string
}) {
  return (
    <>
      <Icon className="size-4 shrink-0 text-muted-foreground" />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate">{title}</span>
        <span className="truncate text-meta text-muted-foreground">
          {about}
        </span>
      </span>
    </>
  )
}

/** Running the Project isolated, under the question: greyed until it is
 * built, on for a clone from a URL as it will be (ADR 0084, decision
 * 13). It is no answer, so the keys pass it by. */
export function Isolated({ cloned }: { cloned: boolean }) {
  return (
    <div className="mx-1 mb-1 flex min-h-7.5 items-center gap-2 rounded-control px-2 py-1 text-ui text-muted-foreground">
      <TwoLines
        icon={BoxIcon}
        title={ISOLATED.title}
        about={cloned ? `${ISOLATED.about} ${ISOLATED.cloned}` : ISOLATED.about}
      />
      <Soon />
      <Switch label={ISOLATED.title} on={cloned} disabled />
    </div>
  )
}

function Detail({ children }: { children: React.ReactNode }) {
  return (
    <span className="shrink-0 text-meta text-muted-foreground">{children}</span>
  )
}

/** A key as its caps, in the legend at the menu's foot: Alt, Shift, ↵. */
export function Keys({ keyOf }: { keyOf: Key }) {
  return (
    <>
      {keyCaps(keyOf).map((part) => (
        <Kbd key={part}>
          {part === "Return" ? <CornerDownLeftIcon /> : (ARROWS[part] ?? part)}
        </Kbd>
      ))}
    </>
  )
}

/** A row's key, as a menu's. One the Person bound in keys.toml is in the
 * text's colour, and says its line. */
export function RowKey({
  children,
  bind,
}: {
  children: React.ReactNode
  bind?: Bind
}) {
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
function FamilyKeys({ actions }: { actions: readonly Action<Shell>[] }) {
  // Of the family's keys; an action with none, kept for keys.toml, adds
  // nothing.
  const keys = actions.flatMap((action) => action.keys?.[0] ?? [])
  const first = keys[0]
  if (!first || keys.some((key) => !sameKey(key, { ...first, code: key.code })))
    return null
  const names = keys.map((key) => keyCaps({ code: key.code }).join(""))
  const run =
    names.every((name, n) => name === String(Number(names[0]) + n)) &&
    names.length > 2
  // The family's mods, then its keys, joined as any key is; a family of
  // arrows shows them as arrows.
  const code = run
    ? `${names[0]}–${names.at(-1)}`
    : names.map((name) => ARROWS[name] ?? name).join(" ")
  return <RowKey>{keyLabel({ ...first, code })}</RowKey>
}

const ARROWS: Record<string, string> = {
  Left: "←",
  Right: "→",
  Up: "↑",
  Down: "↓",
}

/** The recovery phrase's field (ADR 0184): typed whole on its own lines,
 * its words in this field's state alone, so nothing keeps them past its
 * step, nor checks their spelling. Enter opens the file by them, ⌫ with no
 * words goes back; every other key is the field's own, and says it typed
 * (`onType`). */
export function PhraseField({
  onOpen,
  onBack,
  onType,
}: {
  onOpen: (phrase: string) => void
  onBack: () => void
  onType: () => void
}) {
  const [words, setWords] = useState("")
  return (
    <textarea
      autoFocus
      rows={1}
      value={words}
      onChange={(event) => {
        setWords(event.currentTarget.value)
        onType()
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault()
          if (words.trim()) onOpen(words.trim())
        } else if (event.key === "Backspace" && words === "") {
          event.preventDefault()
          onBack()
        }
      }}
      placeholder="The words of your recovery phrase"
      autoComplete="off"
      spellCheck={false}
      aria-label="Recovery phrase"
      className="field-sizing-content min-w-0 basis-full resize-none bg-transparent pb-3 text-title outline-none placeholder:text-muted-foreground"
    />
  )
}
