/**
 * How a row of the Banda menu looks (ADR 0017): its icon, its words, and
 * where it is or its key; the question's rows over their quiet lines.
 */
import { useState } from "react"
import { MENU_KEY } from "@banda/ui/lib/menu-row"
import { cn } from "@banda/ui/lib/utils"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { Kbd } from "@banda/ui/components/kbd"
import { Switch } from "@banda/ui/components/switch"
import { type Key, keyCaps } from "@banda/ui/lib/keys"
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
  type LucideIcon,
  PlusIcon,
  XIcon,
} from "lucide-react"
import { branchName, type Choice } from "./menu"
import { restoreTitle, sourceWords } from "./add"
import { Soon } from "../trust/TrustCard"
import { ISOLATED, RESTORED, RESTORED_WITH_WORDS } from "../trust/trust"
import { bytes, monthDay } from "@banda/ui/lib/words"

/** One row's words: what it is, then where it is or its key. */
export function RowView({ row }: { row: Choice }) {
  switch (row.kind) {
    case "found": {
      const { icon, title, detail, aside, chosen, inside } = row.row
      return (
        <>
          {icon}
          <span
            className={cn("min-w-0 truncate", detail === undefined && "flex-1")}
          >
            {title}
          </span>
          {detail !== undefined && (
            <span className="min-w-0 flex-1 truncate text-meta text-muted-foreground">
              {detail}
            </span>
          )}
          {aside && <Detail>{aside}</Detail>}
          {chosen && <CheckIcon className="size-4 shrink-0" />}
          {inside && (
            <ChevronRightIcon className="size-4 shrink-0 text-muted-foreground" />
          )}
        </>
      )
    }
    case "add":
      // The first step's own row is a source's.
      if (!row.on) return null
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
      return <RestoreRow row={row} />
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
    case "inside":
    case "locate":
      return null
  }
}

/** A row of a restore's steps, by what it goes on to. */
function RestoreRow({ row }: { row: Extract<Choice, { kind: "restore" }> }) {
  const { how, create } = row
  if (!how)
    return (
      <>
        <XIcon className="size-4 shrink-0 text-muted-foreground" />
        <span className="min-w-0 flex-1 truncate">{restoreTitle(row)}</span>
      </>
    )
  if (how.trusted !== undefined)
    return (
      <TwoLines
        icon={how.trusted ? BadgeCheckIcon : ArchiveRestoreIcon}
        {...(!how.trusted
          ? RESTORED.notYet
          : how.peeked.instructions
            ? RESTORED_WITH_WORDS
            : RESTORED.trust)}
      />
    )
  const title = restoreTitle(row)
  const [Icon, detail] =
    row.id === "restore.copy"
      ? [CopyIcon, "A new Project with an id of its own"]
      : [create ? FolderPlusIcon : FolderIcon, how.folder]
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

/** A row of the question: its icon, then its title over what it gives,
 * said whole. */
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
        <span className="text-meta text-muted-foreground">{about}</span>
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

/** A key at a row's end, or an act's, as a menu's. */
export function RowKey({
  children,
  title,
  className,
}: {
  children: string
  title?: string
  className?: string
}) {
  return (
    <span
      data-slot="menu-key"
      title={title}
      className={cn(MENU_KEY, "shrink-0", className)}
    >
      {children}
    </span>
  )
}

/** An arrow key by its cap's name, as its sign. */
export const ARROWS: Record<string, string> = {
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
      className="field-sizing-content min-w-0 basis-full resize-none bg-transparent pb-3 text-ui outline-none placeholder:text-muted-foreground"
    />
  )
}
