/**
 * How a row of the Banda menu looks (ADR 0233): 44 high, its sign of 20,
 * its words, and at its end how it stands, its keys or what it is; the
 * question's rows over their quiet lines.
 */
import { type ComponentProps, memo, useState } from "react"
import { cn } from "@banda/ui/lib/utils"
import { KeyCaps } from "@banda/ui/components/kbd"
import { MachineIcon } from "@banda/ui/components/machine-icon"
import { Switch } from "@banda/ui/components/switch"
import {
  ArchiveIcon,
  ArchiveRestoreIcon,
  BadgeCheckIcon,
  BoxIcon,
  CheckIcon,
  CircleDashedIcon,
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
import { restoreTitle } from "./add"
import { Soon, Waits } from "../trust/TrustCard"
import {
  ASK,
  ASK_ABOUT,
  ISOLATED,
  RESTORED,
  RESTORED_WITH_WORDS,
} from "../trust/trust"
import { bytes, monthDay } from "@banda/ui/lib/words"

/** One row: its sign, its title, then dimmer where it is or what it is on,
 * and at its end how it stands, its keys or what it is. */
export const RowView = memo(function RowView({ row }: { row: Choice }) {
  switch (row.kind) {
    case "found": {
      const { number, title, detail, aside, keys, chosen, on, whole } = row.row
      return (
        <Parts
          icon={
            row.row.icon ??
            (number && <KeyCaps keyOf={{ code: `Digit${number}` }} />)
          }
          title={title}
          detail={detail}
          whole={whole}
          end={
            <>
              {aside}
              {on !== undefined ? (
                <Turned on={on} />
              ) : row.of ? (
                !aside && <span className="max-sm:hidden">{row.of}</span>
              ) : (
                keys && <span className="flex max-sm:hidden">{keys}</span>
              )}
              {chosen && <CheckIcon className="size-4 text-foreground" />}
            </>
          }
        />
      )
    }
    case "add":
      // The first step's own row is a source's.
      if (!row.on) return null
      return (
        <Parts
          icon={<MachineIcon icon={row.on.icon} size={20} />}
          title={row.on.name}
          detail={row.on.about}
          quiet={row.on.away}
        />
      )
    case "source": {
      const Icon =
        row.source === "new"
          ? PlusIcon
          : row.source === "file"
            ? ArchiveRestoreIcon
            : FolderOpenIcon
      return <Parts icon={<Icon />} title={branchName(row)} />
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
      return <Parts icon={<Icon />} title={title} detail={detail} />
    }
    case "backup":
      return (
        <Parts
          icon={<ArchiveIcon />}
          title={row.name}
          end={
            row.modified === undefined
              ? bytes(row.size)
              : `${bytes(row.size)} · ${monthDay(row.modified)}`
          }
        />
      )
    case "restore":
      return <RestoreRow row={row} />
    case "folder": {
      const Icon = row.up ? CornerLeftUpIcon : FolderIcon
      return (
        <Parts
          icon={<Icon />}
          title={row.name}
          detail={row.up ? row.path : undefined}
        />
      )
    }
    case "ask":
    case "inside":
    case "locate":
      return null
  }
})

/** A row's switch. The row is what is pressed, so it only shows. */
function Turned({ on }: { on: boolean }) {
  return (
    <>
      <span className="sr-only">{on ? "On" : "Off"}</span>
      <span inert className="flex">
        <Switch label="" on={on} onChange={() => {}} />
      </span>
    </>
  )
}

/** A row of a restore's steps, by what it goes on to. */
function RestoreRow({ row }: { row: Extract<Choice, { kind: "restore" }> }) {
  const { how, create } = row
  if (!how) return <Parts icon={<XIcon />} title={restoreTitle(row)} />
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
  const [Icon, detail] =
    row.id === "restore.copy"
      ? [CopyIcon]
      : [create ? FolderPlusIcon : FolderIcon, how.folder]
  return <Parts icon={<Icon />} title={restoreTitle(row)} detail={detail} />
}

/** A row's parts on one line. A title beside a detail takes 3/4 at most, and
 * the detail what is left; how it stands is whole. */
function Parts({
  icon,
  title,
  detail,
  end,
  quiet,
  whole,
}: {
  icon: React.ReactNode
  title: string
  detail?: React.ReactNode
  end?: React.ReactNode
  /** It is there, but not now. */
  quiet?: boolean
  /** On the lines it needs (`MenuRow.whole`). */
  whole?: boolean
}) {
  return (
    <>
      <Sign>{icon}</Sign>
      {whole ? (
        <span className="min-w-0 flex-1 py-2 wrap-anywhere">
          {title}
          {detail && (
            <span className="ml-3 text-muted-foreground">{detail}</span>
          )}
        </span>
      ) : (
        <>
          <span
            className={cn(
              "min-w-0 truncate",
              detail && "max-w-3/4",
              quiet && "text-muted-foreground"
            )}
          >
            {title}
          </span>
          <span className="min-w-0 flex-1 truncate text-muted-foreground">
            {detail}
          </span>
        </>
      )}
      <span className="flex shrink-0 items-center gap-2 text-meta text-muted-foreground">
        {end}
      </span>
    </>
  )
}

/** A row's sign in its place of 20, or an act's of 16 (`small`). An icon
 * takes that size; what draws itself, as a Project's sign, is given it. */
export function Sign({
  small,
  children,
}: {
  small?: boolean
  children: React.ReactNode
}) {
  return (
    <span
      className={cn(
        "grid shrink-0 place-items-center text-muted-foreground group-aria-selected/row:text-foreground",
        small
          ? "size-4 *:[svg]:size-4"
          : "size-5 *:[svg]:size-5 [&>svg.lucide]:stroke-[1.6]"
      )}
    >
      {children}
    </span>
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
      <Sign>
        <Icon />
      </Sign>
      <span className="flex min-w-0 flex-1 flex-col py-1">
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
    <div className="mx-2 mb-2 flex min-h-11 items-center gap-3 rounded-control px-3 text-ui text-muted-foreground">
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

/** The phrase's form, which the menu's foot sends too. */
export const PHRASE_FORM = "banda-menu-phrase"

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
    <form
      id={PHRASE_FORM}
      className="flex min-w-0 basis-full"
      onSubmit={(event) => {
        event.preventDefault()
        if (words.trim()) onOpen(words.trim())
      }}
    >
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
            event.currentTarget.form?.requestSubmit()
          } else if (event.key === "Backspace" && words === "") {
            event.preventDefault()
            onBack()
          }
        }}
        placeholder="The words of your recovery phrase"
        autoComplete="off"
        spellCheck={false}
        aria-label="Recovery phrase"
        className="field-sizing-content min-w-0 flex-1 resize-none bg-transparent pb-4 text-ui outline-none placeholder:text-muted-foreground"
      />
    </form>
  )
}

/** Whether a folder is trusted, over its answers, and what waits for one. */
export const Asked = ({ waits }: ComponentProps<typeof Waits>) => (
  <div className="flex flex-col gap-1 px-5 pt-4">
    <h3 className="text-ui font-medium">{ASK}</h3>
    <p className="mb-1 text-meta text-muted-foreground">{ASK_ABOUT}</p>
    <Waits waits={waits} />
  </div>
)
