import { Fragment, useEffect, useId, useMemo, useState } from "react"
import { GitForkIcon, PencilIcon } from "lucide-react"
import type {
  FromTask,
  Image,
  ListedThread,
  Subagent,
} from "@banda/contract/agents"
import { Bubble, BubbleContent } from "@banda/ui/components/bubble"
import { Button } from "@banda/ui/components/button"
import { Checkbox } from "@banda/ui/components/checkbox"
import { CopyButton } from "@banda/ui/components/copy-button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { Emblem, emblemOf } from "@banda/ui/components/emblem"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldLabel,
} from "@banda/ui/components/field"
import { Markdown } from "@banda/ui/components/markdown"
import { MarkdownTables } from "@banda/ui/components/markdown-table"
import { Message, MessageContent } from "@banda/ui/components/message"
import { Satellite } from "@banda/ui/components/satellite"
import { cn } from "@banda/ui/lib/utils"
import { fullDate, problem } from "@banda/ui/lib/words"
import { clock } from "@banda/core/react"
import { useThreadAround } from "../../thread/context"
import { useLookTable } from "../../image/look"
import { type ImageReader, MessageImages } from "./MessageImages"
import { clamped, piecesOf } from "./messageText"
import { lookOf } from "../../thread/subagents"
import { useMessageMenu } from "../../thread/ThreadMenu"
import type { Listing } from "../../thread/state"

/** What the Thread's text size sizes: a reply, the Person's message, a
 * plan, with their code (ADR 0063, decision 5). The header, the work
 * lines and the composer keep theirs. */
export const THREAD_ZOOM = "[zoom:var(--thread-zoom,1)]"

/**
 * The Person's message: a bubble on the right, its long text clamped until
 * they open it (ADR 0010, decision 1).
 */
export function PersonMessage({
  text,
  images,
  about,
  at,
  reader,
  onEdit,
  files,
}: {
  text: string
  images: Image[]
  /** The Thread's sub-agents by their labels, each a chip where the
   * message is about it (ADR 0103, decision 25). */
  about?: ReadonlyMap<string, Subagent>
  at: number
  reader: ImageReader
  /** Takes the Thread back to before it, its text and images back in the
   * composer, as T3 Code's "Edit from here" (ADR 0027, decision 1); null
   * while it cannot. With `files`, its Copy's files go back too. */
  onEdit?: ((files: boolean) => void) | null
  /** For a Thread in a Copy: how many of the Copy's files would go back
   * with it, none where Banda kept no checkpoint (ADR 0153). */
  files?: (() => Promise<number | null>) | undefined
}) {
  const { card } = useThreadAround()
  const clamp = useClamp(text, "max-h-44", "Show full message")
  // The pencil and the Thread's menu ask the same question.
  const [asking, setAsking] = useState(false)
  const menu = useMessageMenu({
    kind: "message",
    text,
    edit: onEdit && (() => setAsking(true)),
  })
  return (
    <Message align="end" ref={menu}>
      <MessageContent>
        <MessageImages images={images} reader={reader} />
        {text && (
          <Bubble
            variant="muted"
            align="end"
            className={cn(
              THREAD_ZOOM,
              card && "max-w-[82%] @max-lg/thread:max-w-[92%]"
            )}
          >
            <BubbleContent
              className={cn(
                "whitespace-pre-wrap",
                card && "border-0 px-4 py-2.5 text-pretty wrap-anywhere",
                clamp.className
              )}
            >
              {about ? <Chipped text={text} about={about} /> : text}
            </BubbleContent>
          </Bubble>
        )}
        <Meta
          at={at}
          text={text}
          align="end"
          actions={
            onEdit !== undefined && (
              <EditFromHere
                onEdit={onEdit}
                files={files}
                asking={asking}
                onAsking={setAsking}
              />
            )
          }
        >
          {clamp.toggle}
        </Meta>
      </MessageContent>
    </Message>
  )
}

/** A Person's message's text with a chip for each sub-agent it is about,
 * as the composer showed it: its satellite, as it stands now, then its
 * label. The bubble stays text, not an editor. */
function Chipped({
  text,
  about,
}: {
  text: string
  about: ReadonlyMap<string, Subagent>
}) {
  return piecesOf(text, about).map((piece, at) => {
    if ("text" in piece) return <Fragment key={at}>{piece.text}</Fragment>
    const lane = about.get(piece.about)!
    return (
      <span
        key={at}
        data-slot="subagent-chip"
        title={piece.about}
        className="mx-px inline-flex items-baseline gap-1 rounded-small bg-foreground/9 px-1 align-baseline"
      >
        <Satellite state={lookOf(lane)} size={8} className="self-center" />
        {piece.about}
      </span>
    )
  })
}

/** What a rewind of the Copy's files would do, as the dialog reads it:
 * how many differ, none with no checkpoint, or why it could not be read. */
type Back = { files: number | null } | { problem: string }

/** The pencil of a Person's message, which asks first, as T3 Code's. For
 * a Thread in a Copy the question has one more line, off as it opens:
 * the Copy's files go back too (ADR 0153). */
function EditFromHere({
  onEdit,
  files,
  asking,
  onAsking: setAsking,
}: {
  onEdit: ((files: boolean) => void) | null
  files?: (() => Promise<number | null>) | undefined
  asking: boolean
  onAsking: (asking: boolean) => void
}) {
  return (
    <>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label="Edit from here"
        title="Edit from here"
        disabled={onEdit === null}
        onClick={() => setAsking(true)}
      >
        <PencilIcon />
      </Button>
      <Dialog open={asking} onOpenChange={setAsking}>
        <DialogContent>
          <EditQuestion
            files={files}
            onEdit={(too) => {
              setAsking(false)
              onEdit?.(too)
            }}
          />
        </DialogContent>
      </Dialog>
    </>
  )
}

/** The question itself, there while the dialog is open: it reads what
 * the Copy's files would do each time it opens, as they change between
 * two looks. */
function EditQuestion({
  files,
  onEdit,
}: {
  files: (() => Promise<number | null>) | undefined
  onEdit: (files: boolean) => void
}) {
  const id = useId()
  const [too, setToo] = useState(false)
  const [back, setBack] = useState<Back>()
  // Asked once, as it opens.
  const [ask] = useState(() => files)
  const asked = ask !== undefined
  useEffect(() => {
    let gone = false
    ask?.().then(
      (files) => !gone && setBack({ files }),
      (error: unknown) => !gone && setBack({ problem: problem(error) })
    )
    return () => {
      gone = true
    }
  }, [ask])
  const count = back && "files" in back ? back.files : null
  const can = count !== null && count > 0
  return (
    <>
      <DialogHeader>
        <DialogTitle>Edit from here?</DialogTitle>
        <DialogDescription>
          The Task goes back to before this message, and its text and images
          return to the composer.
          {!asked && " Files the Agent changed stay as they are."}
        </DialogDescription>
      </DialogHeader>
      {asked && (
        <Field
          orientation="horizontal"
          className="rounded-control border px-3 py-2.5"
          data-disabled={!can || undefined}
        >
          <Checkbox
            id={id}
            aria-describedby={`${id}-about`}
            checked={too && can}
            disabled={!can}
            onCheckedChange={(on) => setToo(on === true)}
          />
          <FieldContent>
            <FieldLabel htmlFor={id}>Revert files too</FieldLabel>
            <FieldDescription id={`${id}-about`}>
              {filesWords(back)}
            </FieldDescription>
          </FieldContent>
        </Field>
      )}
      <DialogFooter>
        <DialogClose render={<Button variant="outline" />}>Cancel</DialogClose>
        <Button onClick={() => onEdit(too && can)}>Edit from here</Button>
      </DialogFooter>
    </>
  )
}

/** What the line of the Copy's files says under its name. */
export function filesWords(back: Back | undefined): string {
  if (back === undefined) return "Looking at its copy…"
  if ("problem" in back) return back.problem
  if (back.files === null)
    return "Banda kept no picture of the files before this message, so they stay as they are."
  if (back.files === 0) return "Its copy is as it was before this message."
  const many = back.files === 1 ? "1 file" : `${back.files} files`
  return `Its copy goes back to how it was before this message: ${many} changed since.`
}

/** Long text clamped to `height` until its Person opens it, as in T3
 * Code: the class that clamps it, and the button that opens it, which says
 * `more`. Neither, for short text. */
export function useClamp(text: string, height: string, more: string) {
  const long = clamped(text)
  const [open, setOpen] = useState(false)
  return {
    className:
      long && !open
        ? cn(height, "overflow-hidden mask-b-from-60% mask-b-to-100%")
        : undefined,
    toggle: long && (
      <Button
        variant="ghost"
        size="xs"
        className="self-start"
        onClick={() => setOpen(!open)}
      >
        {open ? "Show less" : more}
      </Button>
    ),
  }
}

/** The Agent's reply: markdown as prose, without a bubble; another
 * Task's Agent's, under its {@link Writer}, in a bubble on the left. */
export function AgentMessage({
  entry,
  text,
  at,
  live,
  from,
  onFork,
}: {
  /** The message's id, by which its tables are looked at whole. */
  entry?: string
  text: string
  at: number
  /** Whether the Agent is still writing it. */
  live: boolean
  /** Another Thread's Agent wrote it: the {@link Writer} over it. */
  from?: React.ReactNode
  /** Forks the Thread at the end of the reply's turn, as T3 Code's "Fork
   * from this response" (ADR 0027, decision 3); null while it cannot. */
  onFork?: (() => void) | null
}) {
  const { card, thread } = useThreadAround()
  const menu = useMessageMenu({ kind: "reply", text, fork: onFork })
  const lookTable = useLookTable()
  const tables = useMemo(
    () =>
      lookTable &&
      entry && {
        look: (nth: number) => lookTable({ thread, entry, nth }),
        keep: (nth: number) => lookTable({ thread, entry, nth }, true),
      },
    [lookTable, thread, entry]
  )
  const markdown = <Markdown streaming={live}>{text}</Markdown>
  // In a card the writer is inside the bubble. Zoom only the words
  // there so the writer's button keeps the same size as other controls.
  const reply = (
    <div
      data-quotable
      ref={menu}
      className={cn(
        (!from || card) && THREAD_ZOOM,
        card && "min-w-0 text-pretty"
      )}
    >
      {tables ? (
        <MarkdownTables {...tables}>{markdown}</MarkdownTables>
      ) : (
        markdown
      )}
    </div>
  )
  return (
    <Message>
      <MessageContent>
        {!card && from}
        {from ? (
          // Another Task's, in a bubble on the left: the Person writes on
          // the right, this Thread's own Agent with no bubble.
          <Bubble
            variant="block"
            className={
              card ? "max-w-[86%] @max-lg/thread:max-w-[92%]" : THREAD_ZOOM
            }
          >
            <BubbleContent
              className={card ? "flex flex-col gap-3 py-2.5" : undefined}
            >
              {card && from}
              {reply}
            </BubbleContent>
          </Bubble>
        ) : (
          reply
        )}
        {!live && (
          <Meta
            at={at}
            text={text}
            align="start"
            actions={
              onFork !== undefined && (
                <Button
                  variant="ghost"
                  size="icon-xs"
                  aria-label="Fork from this response"
                  title="Fork from this response"
                  disabled={onFork === null}
                  onClick={onFork ?? undefined}
                >
                  <GitForkIcon />
                </Button>
              )
            }
          />
        )}
      </MessageContent>
    </Message>
  )
}

/** The Project's other Threads by their Agents' IDs, and how one opens: what
 * a {@link Writer} needs. */
export type Writers = {
  writers: Listing
  onOpenThread: (thread: ListedThread) => void
}

/** How `task`, a Task of another Project, opens: there, by `openFrom`;
 * one of another machine opens on that machine, not here. */
export function openElsewhere(
  openFrom: (from: FromTask) => void,
  task?: FromTask
) {
  return task && !task.machine ? () => openFrom(task) : undefined
}

/**
 * The other Thread whose Agent wrote a message, over it: whether it asks,
 * answers or tells, and that Thread's Harness and title, which opens it (ADR
 * 0019). One the Project's list lacks is a Task of another Project where
 * the message says so, `from`: named by its title and its Project as they
 * were, it opens there (ADR 0166); one of another machine says that
 * machine too, and opens nothing here. Any other is "another Task", and
 * opens nothing.
 */
export function Writer({
  thread,
  answers = false,
  tells = false,
  says = answers ? "Answered by" : tells ? "Told by" : "Asked by",
  align = "start",
  from,
  onOpen,
}: {
  thread: ListedThread | "gone"
  /** It answers what this Thread's Agent asked; else it asks. */
  answers?: boolean
  /** It tells, and waits for no reply (ADR 0166, decision 5). */
  tells?: boolean
  /** What the line says of `thread`, if not that it asks, answers or tells. */
  says?: string
  align?: "start" | "end"
  /** The Task of another Project that wrote it, as the message says. */
  from?: FromTask
  onOpen: (thread: ListedThread) => void
}) {
  const { acts } = useThreadAround()
  const gone = thread === "gone"
  const elsewhere = gone ? from : undefined
  const name = gone
    ? elsewhere
      ? elsewhere.title
      : "another Task"
    : thread.title
  const opens = gone
    ? openElsewhere(acts.openFrom, elsewhere)
    : () => onOpen(thread)
  return (
    <Button
      variant="ghost"
      size="xs"
      disabled={!opens}
      className={cn(
        "-mb-1.5 max-w-full font-normal text-muted-foreground",
        align === "end" ? "-mr-2 self-end" : "-ml-2 self-start"
      )}
      onClick={opens}
    >
      {!gone && <Emblem of={emblemOf([], thread.harness)} />}
      {says}
      <span className="truncate text-foreground">{name || "New Task"}</span>
      {/* A Task of No Project names none. */}
      {elsewhere?.project_name && (
        <span className="max-w-1/3 shrink-0 truncate">
          in {elsewhere.project_name}
        </span>
      )}
      {elsewhere?.machine && (
        <span className="max-w-1/3 shrink-0 truncate">
          on {elsewhere.machine}
        </span>
      )}
    </Button>
  )
}

/**
 * Copy, the message's `actions` and the time, shown on hover or focus, and
 * always on a touch screen. In a Task card the actions take the space
 * between messages, and the latest reply keeps its buttons visible.
 * In the old window they float unless the message has its own controls
 * like Show full message (ADR 0058).
 */
function Meta({
  at,
  text,
  align,
  actions,
  children,
}: {
  at: number
  text: string
  align: "start" | "end"
  actions?: React.ReactNode
  children?: React.ReactNode
}) {
  const { card } = useThreadAround()
  const floats = !card && !children
  return (
    <div
      data-slot="message-meta"
      className={cn(
        "flex h-6 items-center gap-1 text-meta text-muted-foreground [&_button_svg:not([class*='size-'])]:size-3.5",
        floats
          ? "absolute top-full z-10 -mt-0.5 pointer-coarse:relative pointer-coarse:top-auto pointer-coarse:-mt-1.5"
          : "-mt-1.5",
        card && "h-auto min-h-6 max-w-full flex-wrap",
        card && (align === "end" ? "-mt-2.5 -mr-1" : "-ml-1"),
        align === "end"
          ? "end-0 flex-row-reverse self-end"
          : "start-0 self-start"
      )}
    >
      {children}
      <div
        className={cn(
          "pointer-events-none flex items-center gap-1 opacity-0 transition-opacity group-focus-within/message:pointer-events-auto group-focus-within/message:opacity-100 pointer-coarse:pointer-events-auto pointer-coarse:opacity-100",
          card
            ? "group-[:hover]/message:pointer-events-auto group-[:hover]/message:opacity-100 in-[[data-latest-reply]]:pointer-events-auto in-[[data-latest-reply]]:opacity-100 motion-reduce:transition-none"
            : "group-hover/message:pointer-events-auto group-hover/message:opacity-100"
        )}
      >
        {text && <CopyButton text={text} label="Copy the message" />}
        {actions}
        <time
          className={
            card
              ? "tabular-nums opacity-0 group-focus-within/message:opacity-100 group-[:hover]/message:opacity-100 pointer-coarse:opacity-100"
              : undefined
          }
          dateTime={new Date(at).toISOString()}
          title={fullDate(at)}
        >
          {clock(at)}
        </time>
      </div>
    </div>
  )
}
