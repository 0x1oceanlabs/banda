import {
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { GitForkIcon, PencilIcon, ReplyIcon } from "lucide-react"
import { ReactButton, Reactions, type Reacts } from "./Reactions"
import type {
  FromTask,
  Image,
  Reaction,
  ListedThread,
  Subagent,
} from "@banda/contract/agents"
import { Bubble, BubbleContent } from "@banda/ui/components/bubble"
import { Button } from "@banda/ui/components/button"
import { Checkbox } from "@banda/ui/components/checkbox"
import {
  Collapsible,
  CollapsibleContent,
} from "@banda/ui/components/collapsible"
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
import { NoHistory, type NoHistoryOf } from "@banda/ui/components/no-history"
import { MarkdownTables } from "@banda/ui/components/markdown-table"
import { Message, MessageContent } from "@banda/ui/components/message"
import { type DrawChip, PromptView } from "@banda/ui/components/prompt-view"
import type { Known } from "@banda/ui/lib/prompt"
import { Satellite } from "@banda/ui/components/satellite"
import { cn } from "@banda/ui/lib/utils"
import { fullDate, problem } from "@banda/ui/lib/words"
import { clock } from "@banda/core/react"
import { useThreadAround } from "../../thread/context"
import { useLookTable } from "../../table/look"
import { type ImageReader, MessageImages } from "./MessageImages"
import { firstLine } from "./messageText"
import { FADES, RowTrigger } from "./RowTrigger"
import { MESSAGE, useClamp } from "./clamp"
import { lookOf } from "../../thread/subagents"
import { useMessageMenu } from "../../thread/ThreadMenu"
import type { Listing } from "../../thread/state"

/** What the Thread's text size sizes: a reply, the Person's message, a
 * plan, with their code (ADR 0063, decision 5). The header, the work
 * lines and the composer keep theirs. */
export const THREAD_ZOOM = "[zoom:var(--thread-zoom,1)]"

/**
 * The Person's message: a bubble on the right, its text as the composer
 * showed it, its long text clamped until they open it (ADR 0010, decision
 * 1).
 */
export function PersonMessage({
  text,
  images,
  about,
  known,
  at,
  reader,
  onEdit,
  files,
  noHistory,
  quote,
  onReply,
  reactions,
  onReact,
}: {
  text: string
  images: Image[]
  /** The Thread's sub-agents by their labels, each a chip where the
   * message is about it (ADR 0103, decision 25). */
  about?: ReadonlyMap<string, Subagent>
  /** What its words are chips of: the Harness's commands and skills, and
   * the Thread's sub-agents. */
  known?: Known
  at: number
  reader: ImageReader
  /** Takes the Thread back to before it, its text and images back in the
   * composer, as T3 Code's "Edit from here" (ADR 0027, decision 1); null
   * while it cannot. With `files`, its Copy's files go back too. */
  onEdit?: ((files: boolean) => void) | null
  /** For a Thread in a Copy: how many of the Copy's files would go back
   * with it, none where Banda kept no checkpoint (ADR 0153). */
  files?: (() => Promise<number | null>) | undefined
  /** For a Thread in its Project's folder: where its machine has no Git,
   * what the question says of it (#3361). */
  noHistory?: () => Promise<NoHistoryOf | undefined>
  /** What it answers, over its words (#2742, row 68). */
  quote?: React.ReactNode
  /** Makes the next message answer it; none where none may. */
  onReply?: () => void
  /** The reactions set on it, and how the Person sets theirs; none where
   * they may not (#2742, rows 68 and 81). */
  reactions?: Reaction[]
  onReact?: Reacts
}) {
  const { card } = useThreadAround()
  const clamp = useClamp(MESSAGE)
  const chip = useMemo(() => about && chipOf(about), [about])
  // The pencil and the Thread's menu ask the same question.
  const [asking, setAsking] = useState(false)
  const menu = useMessageMenu({
    kind: "message",
    text,
    edit: onEdit && (() => setAsking(true)),
  })
  return (
    <Message align="end" ref={menu}>
      <MessageContent {...clamp.scope}>
        {!text && quote}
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
              {...clamp.box(
                cn(card && "border-0 px-4 py-2.5 text-pretty wrap-anywhere")
              )}
            >
              {quote}
              {/* A chip on the bubble's fill stands out from it. */}
              <PromptView
                text={text}
                className="**:data-chip:bg-foreground/9"
                known={known}
                chip={chip}
              />
            </BubbleContent>
          </Bubble>
        )}
        {reactions && (
          <Reactions reactions={reactions} align="end" onReact={onReact} />
        )}
        <Meta
          at={at}
          text={text}
          align="end"
          actions={
            <>
              {onEdit !== undefined && (
                <EditFromHere
                  onEdit={onEdit}
                  files={files}
                  noHistory={noHistory}
                  asking={asking}
                  onAsking={setAsking}
                />
              )}
              {onReply && <ReplyButton onReply={onReply} />}
              {onReact && <ReactButton onReact={onReact} />}
            </>
          }
        >
          {text && clamp.toggle}
        </Meta>
      </MessageContent>
    </Message>
  )
}

/** A sub-agent's chip, as the composer drew it, with its satellite as it
 * stands now (ADR 0103, decision 25). */
function chipOf(about: ReadonlyMap<string, Subagent>): DrawChip {
  return (kind, label) => {
    const lane = kind === "subagent" ? about.get(label) : undefined
    return (
      lane && (
        <Satellite state={lookOf(lane)} size={8} className="self-center" />
      )
    )
  }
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
  noHistory,
  asking,
  onAsking: setAsking,
}: {
  onEdit: ((files: boolean) => void) | null
  files?: (() => Promise<number | null>) | undefined
  noHistory?: () => Promise<NoHistoryOf | undefined>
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
            noHistory={noHistory}
            onLeave={() => setAsking(false)}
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
  noHistory,
  onLeave,
  onEdit,
}: {
  files: (() => Promise<number | null>) | undefined
  noHistory?: () => Promise<NoHistoryOf | undefined>
  /** Takes the question away, as its Set up does first. */
  onLeave: () => void
  onEdit: (files: boolean) => void
}) {
  const id = useId()
  const [too, setToo] = useState(false)
  const [back, setBack] = useState<Back>()
  const [none, setNone] = useState<NoHistoryOf>()
  // Asked once, as it opens.
  const [ask] = useState(() => files)
  const [askNone] = useState(() => noHistory)
  const asked = ask !== undefined
  useEffect(() => {
    let gone = false
    askNone?.().then((said) => !gone && setNone(said))
    return () => {
      gone = true
    }
  }, [askNone])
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
      {none && (
        <NoHistory
          says={none.says}
          onSetUp={
            none.onSetUp &&
            (() => {
              onLeave()
              none.onSetUp?.()
            })
          }
          className="rounded-control border py-1.5 pr-1.5 pl-3"
        />
      )}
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

/** The Agent's reply: markdown as prose, without a bubble, but an Arc's
 * in one (#3881); another Task's Agent's, under its {@link Writer}, in a
 * bubble on the left. */
export function AgentMessage({
  entry,
  text,
  at,
  live,
  from,
  found,
  onFork,
  onReply,
  reactions,
  onReact,
}: {
  /** The message's id, by which its tables are looked at whole. */
  entry?: string
  text: string
  at: number
  /** Whether the Agent is still writing it. */
  live: boolean
  /** Another Thread's Agent wrote it: the {@link Writer} over it. */
  from?: React.ReactNode
  found?: boolean
  /** Forks the Thread at the end of the reply's turn, as T3 Code's "Fork
   * from this response" (ADR 0027, decision 3); null while it cannot. */
  onFork?: (() => void) | null
  /** Makes the next message answer it; none where none may. */
  onReply?: () => void
  /** The reactions set on it, and how the Person sets theirs. */
  reactions?: Reaction[]
  onReact?: Reacts
}) {
  const { card, arc, thread } = useThreadAround()
  const menu = useMessageMenu({ kind: "reply", text, fork: onFork })
  const lookTable = useLookTable()
  const show = useMemo(
    () =>
      lookTable &&
      entry &&
      ((nth: number, keep?: boolean) =>
        lookTable({ thread, entry, nth }, keep)),
    [lookTable, thread, entry]
  )
  const markdown = (
    <Markdown streaming={live} message={!!from}>
      {text}
    </Markdown>
  )
  // In a card the writer is inside the bubble. Zoom only the words
  // there so the writer's button keeps the same size as other controls.
  const reply = (
    <div
      data-quotable
      ref={menu}
      className={cn(
        (!from || card) && THREAD_ZOOM,
        card && "min-w-0 text-pretty",
        card && !from && "[&_[data-streamdown=inline-code]]:bg-block"
      )}
    >
      {show ? (
        <MarkdownTables show={show}>{markdown}</MarkdownTables>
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
              className={
                card ? "flex flex-col gap-1 overflow-visible" : undefined
              }
            >
              {card ? (
                <>
                  {from}
                  <TaskMessage text={text} found={found}>
                    {reply}
                  </TaskMessage>
                </>
              ) : (
                reply
              )}
            </BubbleContent>
          </Bubble>
        ) : arc && text ? (
          // An Arc's: a short one hugs its words, a long one is as wide as
          // the chat (#2742, rows 68 and 71).
          <Bubble variant="block" className="max-w-full">
            <BubbleContent className="border-0 px-4 py-2.5">
              {reply}
            </BubbleContent>
          </Bubble>
        ) : (
          reply
        )}
        {reactions && (
          <Reactions reactions={reactions} align="start" onReact={onReact} />
        )}
        {!live && (
          <Meta
            at={at}
            text={text}
            align="start"
            actions={
              <>
                {onReply && <ReplyButton onReply={onReply} />}
                {onReact && <ReactButton onReact={onReact} />}
                {onFork !== undefined && (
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
                )}
              </>
            }
          />
        )}
      </MessageContent>
    </Message>
  )
}

/** Reply: the next message answers this one (#2742, row 68). */
function ReplyButton({ onReply }: { onReply: () => void }) {
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      aria-label="Reply"
      title="Reply"
      onClick={onReply}
    >
      <ReplyIcon />
    </Button>
  )
}

/** Both directions of a Task-to-Task exchange. Its destination or writer
 * and delivery state stay outside the disclosure. Find shows the original
 * in place of its first line, leaving the Person's choice intact. */
export function TaskMessage({
  text,
  found = false,
  children,
}: {
  text: string
  found?: boolean
  children: React.ReactNode
}) {
  const [open, setOpen] = useState(false)
  const row = useRef<HTMLDivElement>(null)
  // Reveal the expanded text above the jump button. Leave Find in charge
  // of scrolling to its match, and keep the writer in view on tall replies.
  useLayoutEffect(() => {
    if (!open) return
    const nearest = {
      block: "nearest",
      inline: "nearest",
      container: "nearest",
    } as const
    row.current?.scrollIntoView(nearest)
  }, [open])
  return (
    <Collapsible
      ref={row}
      open={open || found}
      onOpenChange={setOpen}
      className="flex min-w-0 scroll-my-16 flex-col"
    >
      {!found && (
        <RowTrigger className="text-muted-foreground hover:text-foreground">
          <span className={cn("min-w-0 flex-1", FADES, open && "text-meta")}>
            {open ? "Collapse message" : (firstLine(text) ?? text.trim())}
          </span>
        </RowTrigger>
      )}
      <CollapsibleContent className="min-w-0 pt-1">
        {children}
      </CollapsibleContent>
    </Collapsible>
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
  says,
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
  const { acts, card } = useThreadAround()
  const inBubble = card && align === "start" && !says
  const locationClass = inBubble
    ? "max-w-full whitespace-normal wrap-anywhere"
    : "max-w-1/3 shrink-0 truncate"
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
      title={inBubble ? name : undefined}
      className={cn(
        "max-w-full font-normal text-muted-foreground",
        inBubble ? "disabled:opacity-100" : "-mb-1.5",
        inBubble &&
          elsewhere &&
          "h-auto min-h-6 flex-wrap justify-start gap-y-0.5",
        align === "end" ? "-mr-2 self-end" : "-ml-2 self-start"
      )}
      onClick={opens}
    >
      {!gone && <Emblem of={emblemOf([], thread.harness)} />}
      {says ?? (answers ? "Answered by" : tells ? "Told by" : "Asked by")}
      <span
        className={cn(
          "min-w-0 text-foreground",
          inBubble ? [FADES, "font-medium"] : "truncate"
        )}
      >
        {name || "New Task"}
      </span>
      {/* A Task of No Project names none. */}
      {elsewhere?.project_name && (
        <span className={locationClass}>in {elsewhere.project_name}</span>
      )}
      {elsewhere?.machine && (
        <span className={locationClass}>on {elsewhere.machine}</span>
      )}
    </Button>
  )
}

/**
 * Copy, the message's `actions` and the time, shown on hover or focus, and
 * always on a touch screen. In a Task card the actions take the space
 * between messages.
 * In the old window they float, and its own controls, as Show more, sit
 * over them (ADR 0058).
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
  const floats = !card
  return (
    <>
      {floats && children}
      <div
        data-slot="message-meta"
        className={cn(
          "flex h-6 items-center gap-1 text-meta text-muted-foreground [&_button_svg:not([class*='size-'])]:size-3.5",
          floats
            ? "absolute top-full z-10 -mt-0.5 pointer-coarse:relative pointer-coarse:top-auto pointer-coarse:-mt-1.5"
            : "-mt-2.5 h-auto min-h-6 max-w-full flex-wrap",
          card && (align === "end" ? "-mr-1" : "-ml-1"),
          align === "end"
            ? "end-0 flex-row-reverse self-end"
            : "start-0 self-start"
        )}
      >
        {!floats && children}
        <div
          className={cn(
            "pointer-events-none flex items-center gap-1 opacity-0 transition-opacity group-focus-within/message:pointer-events-auto group-focus-within/message:opacity-100 pointer-coarse:pointer-events-auto pointer-coarse:opacity-100",
            card
              ? "group-[:hover]/message:pointer-events-auto group-[:hover]/message:opacity-100 motion-reduce:transition-none"
              : "group-hover/message:pointer-events-auto group-hover/message:opacity-100"
          )}
        >
          {text && <CopyButton text={text} label="Copy the message" />}
          {actions}
          <time
            className={card ? "tabular-nums" : undefined}
            dateTime={new Date(at).toISOString()}
            title={fullDate(at)}
          >
            {clock(at)}
          </time>
        </div>
      </div>
    </>
  )
}
