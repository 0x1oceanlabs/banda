import {
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react"
import {
  AGENTS_FILE,
  type Image,
  type Skill,
  type TurnView,
  type Usage,
} from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@banda/ui/components/popover"
import {
  ContextMenu,
  ContextMenuTrigger,
} from "@banda/ui/components/context-menu"
import {
  PromptEditor,
  type PromptEditorHandle,
} from "@banda/ui/components/prompt-editor"
import { useKeyLabel } from "@banda/ui/hooks/use-key-of"
import { useWiderThan } from "@banda/ui/hooks/use-wider-than"
import { useScope } from "@banda/ui/hooks/use-scope"
import { useFile } from "@banda/ui/lib/look"
import { quoted } from "@banda/ui/lib/prompt"
import { cn } from "@banda/ui/lib/utils"
import {
  CircleAlertIcon,
  ClockIcon,
  CornerDownRightIcon,
  EllipsisIcon,
  PlusIcon,
} from "lucide-react"
import { COMPOSER } from "../scopes"
import { AttachmentList, type Attachments } from "./Attachments"
import { CommentList } from "./CommentList"
import type { Comment } from "./comments"
import { ComposerMenu } from "./ComposerMenu"
import { ContextUsed } from "./ContextUsed"
import { useDraft, useDraftComments } from "./drafts"
import { steers, useEnterKey } from "./enter-key"
import type { FindFiles } from "./FileMenu"
import { FOOTER_CONTROL, FOOTER_ICON, Folded } from "./footer"
import { recall } from "./history"
import { useIntake } from "./intake"
import { LONGEST, measure, sendable } from "./message"
import { placeholder as says } from "./placeholder"
import { SendButton } from "./SendButton"
import { toast } from "@banda/ui/components/sonner"
import { knownOf, ownCommand, sideWords, type Suggested } from "./slash"
import { tookFocus, useStray } from "./stray"
import { useSuggestions } from "./suggestions"

/** What the ⋯ of a foot that folds holds. */
const FOLDED = "Mode, account and model"

/**
 * Where a Person writes to the Agent: the text, with the slash commands
 * it can start with; the images it carries, added with the button or by
 * pasting them; and Send, or Stop while the Agent works and nothing is
 * written. Esc stops it too, and what is written stays: while something
 * is, the row says so. While the Agent works, a message goes into its
 * turn or waits for the turn to end: Enter and the button do what
 * agents.toml says, into the turn as T3 Code's default, and Ctrl+Enter
 * or Ctrl+click the other. As in T3 Code, ↑ and ↓ in an empty box walk
 * the earlier messages, after the last one that waits, which ↑ opens to
 * edit; and what is written waits as the Thread's draft. Comments on
 * files' lines an App puts in it wait above the text, each to take out,
 * and go after the text as the Agent reads them (ADR 0034, decision 9).
 * On another machine's Thread it names that machine, and while it
 * cannot reach it, Send waits and says why; what is written stays (ADR
 * 0095, decision 7). In a started Thread, Send then reads "Send when
 * back" instead, and the message waits for that machine (ADR 0105, Q2).
 * To an Arc it is one row (#5597): +, the text, ⋯ with all it runs with
 * and its `facts`, and the button; it grows with the text as any.
 * In the new window the row says none of it (#2742, row 60): the button is
 * ↑ or ■, the empty field says why a message waits, and the chat's last
 * line that Esc stops.
 */
export function Composer({
  name,
  thread,
  history,
  placeholder,
  machine,
  arc,
  facts,
  held,
  discussion,
  whenBack,
  ownHeld,
  plan,
  focused,
  busy,
  working,
  steering,
  takesOver,
  usage,
  commands,
  skills,
  about,
  images,
  dropping,
  onPlanMode,
  onSide,
  findFiles,
  keep,
  onEditLast,
  onSend,
  onStop,
  escStops,
  paste,
  children,
  ref,
}: {
  name: string
  /** The key its draft is kept under: its Thread's, or a new Thread's own
   * (`useDraftKey`); with none, only while its Pane is open. */
  thread: string | null
  /** What the Person sent the Thread before, oldest first, read when ↑
   * or ↓ asks. */
  history: () => readonly string[]

  /** What the empty box says, instead of asking to write to `name` or,
   * while a turn runs, to steer it. */
  placeholder?: string
  /** The machine it writes to, by its name, when it is another machine's
   * Thread; none for this machine's. */
  machine?: string
  /** The Arc it writes to, by its name, which the new window's empty box
   * says in place of its Agent's. Its box is one row, with all it runs
   * with under its ⋯. */
  arc?: string
  /** What an Arc's ⋯ says of it, after what it runs with. */
  facts?: React.ReactNode
  /** Why Send waits, while the machine cannot be reached: Enter and the
   * button send nothing, and what is written stays. */
  held?: string
  /** The Question a side chat opened for, including before its first read. */
  discussion?: { id: string; loading: boolean }
  /** While the message would wait for the machine instead, Send's
   * tooltip at a time: the button reads "Send when back", and it and Enter
   * send it to wait. */
  whenBack?: (now: number) => string
  /** While a message would wait for the machine: says that one of the
   * window's own commands, by its word, does not, and it stays written. */
  ownHeld?: (word: string) => void
  /** Whether plan mode is on, where the Harness has one: Shift+Tab
   * switches it. */
  plan?: boolean
  focused: boolean
  busy: boolean
  /** The turn Stop stops: the one that runs, or the next. */
  working: TurnView | undefined
  /** A turn runs, so a message can go into it. */
  steering: boolean
  /** A message takes over what the Agent does by itself, now or queued. */
  takesOver?: boolean
  /** How full the Agent's context is, once its Harness has said. */
  usage?: Usage
  /** The slash commands a message can start with, suggested as it is
   * typed. */
  commands: Suggested[]
  /** The skills a message can name anywhere with `$`, suggested as their
   * names are typed. */
  skills: Skill[]
  /** The labels of the Thread's sub-agents a message may be about, each a
   * chip in it (ADR 0103, decision 25). */
  about?: ReadonlySet<string>
  /** The images the message carries. */
  images: Attachments
  /** Images are dragged over the Pane, to drop them here. */
  dropping: boolean
  /** Switches the Thread's plan mode, for `/plan` and `/default`. */
  onPlanMode: (on: boolean) => void
  /** Asks the Task's side chat the words after `/side`, or only opens it
   * with none; none where no side chat opens. */
  onSide?: (words: string) => void
  /** Finds files in the Project's folder, for `@`. */
  findFiles?: FindFiles
  /** Keeps a file in the Project for the message to name; resolves its
   * path, or nothing if it could not be kept. */
  keep: (file: File) => Promise<string | undefined>
  /** Opens the last message that waits. Up gives the editor a way back. */
  onEditLast?: (back: () => void) => void
  /** Sends the text and the images, into the turn that runs if `steer`;
   * resolves whether it went. */
  onSend: (
    text: string,
    images: Image[],
    steer: boolean,
    told: undefined,
    /** Takes what went out of the draft. A new Task's calls it itself,
     * before the rest joins what the Task's own draft holds by then, as
     * from another Pane, and what went could no longer be told (#4066). */
    went: () => void
  ) => Promise<boolean>
  /** Says whether the Stop went through. */
  onStop: (turn: TurnView) => Promise<boolean>
  /** Escape stops the running turn unless a suggestion list takes it. */
  escStops: boolean
  /** Pastes what the clipboard holds into the focused field, or its text
   * alone; none where no window does. */
  paste?: (plain: boolean) => void
  /** What the Thread runs with, beside the send button. */
  children?: React.ReactNode
  ref?: React.Ref<ComposerHandle>
}) {
  const [text, setText] = useDraft(thread)
  const [comments, setComments] = useDraftComments(thread)
  // How far back ↑ has walked the history; 0 for not at all.
  const [back, setBack] = useState(0)
  // The ⋯ of a narrow foot, open; what its picks call to shut it.
  const [more, setMore] = useState(false)
  const shut = useCallback(() => setMore(false), [])
  const enter = useEnterKey()
  const field = useRef<PromptEditorHandle>(null)
  const example = useRef<string>(undefined)
  const files = useRef<HTMLInputElement>(null)
  const form = useRef<HTMLFormElement>(null)
  // Under 14rem of the Task, as the foot's other widths, a probe shows
  // and the foot folds what the Task runs with into one ⋯ (#4538).
  const under = useRef<HTMLSpanElement>(null)
  const narrow = useWiderThan(under, 1)
  // Where what it runs with stands, as the Person set it (#5707): in the
  // box, or in a line under it, the box one row.
  const below = useFile(AGENTS_FILE).message_box === "under"
  // An Arc's is one row at every width, and in the box it always folds.
  const row = arc !== undefined || below
  const folds = narrow || (row && !below)
  useEffect(() => {
    if (focused && !tookFocus(form.current)) field.current?.focus()
  }, [focused])

  const intake = useIntake({ field, images, keep, text })
  // While its Pane is the one in use, what is typed or pasted in it
  // outside a field comes here.
  useStray(form, focused, {
    add: (typed) => field.current?.add(typed),
    onKey: intake.heardKey,
    onPaste: (event) => intake.takePaste(event, "end"),
  })
  const suggestions = useSuggestions({
    field,
    text,
    name,
    commands,
    skills,
    findFiles,
    onPlanMode,
    onSide,
    ownHeld,
  })
  const known = useMemo(
    () => ({ ...knownOf(commands, skills), subagents: about }),
    [commands, skills, about]
  )

  useImperativeHandle(ref, () => ({
    take: (given) => void intake.take(given, "end"),
    // A line apart from what is written after it, which would else run on
    // in it.
    quote: (quote) => field.current?.putLines(`${quoted(quote)}\n\n`),
    point: (path) => field.current?.point(path, "caret"),
    focus: () => field.current?.focus(),
    about: (label) => field.current?.about(label),
    comment: (added) => setComments((all) => [...all, ...added]),
    putBack: (back, carried) => {
      images.putBack(carried)
      field.current?.add(text && back ? `\n${back}` : back)
    },
    example: (words) => {
      if (text && text !== example.current) field.current?.add(`\n${words}`)
      else {
        setText(words)
        field.current?.focus()
      }
      example.current = words
    },
  }))

  const { message, written, over } = measure(
    text,
    comments,
    images.adding.length
  )
  const ready = sendable({ written, over, busy: busy || images.busy, held })
  const keyFor = useKeyLabel()
  const sendKey = keyFor("agents.composer.send")
  // Remember a missed press, never a request to send on load (#5402).
  const [early, setEarly] = useState<{ question: string; message: string }>()
  if (
    early &&
    (early.question !== discussion?.id || early.message !== message || !written)
  )
    setEarly(undefined)
  const runs = escStops ? working : undefined
  // The turn Esc stopped, so a held or second Esc asks no more.
  const stopped = useRef<string>(undefined)
  // The new window has one button and no sign beside it: the chat's last
  // line says what Esc does (#2742, row 60).
  const stopKey = keyFor("agents.composer.stop")
  const send = async (steer: boolean, pressed?: KeyboardEvent) => {
    // A repeat is still the same press, even if an edit or a change
    // of Question cleared the hint while the key was down.
    if (pressed?.repeat) return
    if (!ready) {
      if (held && discussion && written && over <= 0)
        setEarly({ question: discussion.id, message })
      return
    }
    if (early) setEarly(undefined)
    const aside = sideWords(text, commands)
    if (aside !== undefined && onSide) {
      if (ownHeld) return ownHeld("/side")
      // Never into the Task's own chat: what goes along is put there.
      if (images.adding.length > 0 || comments.length > 0)
        return void toast("Open the side chat first, then attach it there")
      onSide(aside)
      setText("")
      return
    }
    // A message that is only `/plan` or `/default` switches plan mode.
    const mode =
      images.adding.length === 0 && comments.length === 0
        ? ownCommand(text, commands)
        : undefined
    if (mode !== undefined) {
      if (ownHeld) return ownHeld(text.trim())
      onPlanMode(mode)
      setText("")
      return
    }
    const sending = images.attached
    let cleared = false
    const went = () => {
      // Once: a new Task's draft is by then the Task's own (#4066).
      if (cleared) return
      cleared = true
      // What the Person wrote while it went stays.
      setText((now) => (now === text ? "" : now))
      setBack(0)
      images.sent(sending)
      const gone = new Set(comments.map((one) => one.id))
      setComments((all) => all.filter((one) => !gone.has(one.id)))
    }
    if (await onSend(message, sending, steer && steering, undefined, went))
      went()
  }

  const recalled = (up: boolean) => {
    // Within a message of more lines, the caret moves first.
    if (!(field.current?.atEdge(up) ?? true)) return false
    const step = recall(history(), back, text, up, onEditLast !== undefined)
    if (!step) return false
    if (step === "edit") onEditLast?.(() => field.current?.focus())
    else {
      setText(step.text)
      setBack(step.back)
    }
    return true
  }
  // The composer's keys (ADR 0071, decision 1). A key its suggestions or
  // its text take, as Enter in code, stays theirs.
  const scope = useScope(
    COMPOSER,
    {
      "agents.composer.send": (_, pressed) => {
        void send(steers(enter, false), pressed)
        return true
      },
      "agents.composer.send-other": (_, pressed) => {
        void send(steers(enter, true), pressed)
        return true
      },
      "agents.composer.newline": () => {
        field.current?.newLine()
        return true
      },
      "agents.composer.back": () => recalled(true),
      "agents.composer.forward": () => recalled(false),
      "agents.composer.plan": () => {
        if (plan === undefined) return false
        onPlanMode(!plan)
        return true
      },
      // Its own, after an open menu's: not the drawer's, nor the
      // Pane's, which would close it.
      "agents.composer.stop": (_, pressed) => {
        if (!runs) return false
        pressed?.stopPropagation()
        if (!pressed?.repeat && stopped.current !== runs.id) {
          stopped.current = runs.id
          // One that failed may be asked again.
          void onStop(runs).then((done) => {
            if (!done && stopped.current === runs.id)
              stopped.current = undefined
          })
        }
        return true
      },
    },
    {
      owns: (event) => {
        // A slash command can empty the box before the Thread sees the
        // key. Only Enter in an already empty box may answer a Question.
        if (event.key === "Enter" && written) event.stopPropagation()
        return (
          suggestions.onKeyDown(event) ||
          (field.current?.textKey(event) ?? false)
        )
      },
    }
  )

  const planOn = plan && (
    <Button
      variant="ghost"
      size="sm"
      className={FOOTER_CONTROL}
      aria-label="Plan"
      title="Plan mode is on. Click, Shift+Tab or /default turns it off."
      onClick={() => onPlanMode(false)}
    >
      Plan
    </Button>
  )
  const add = (
    <Button
      variant="ghost"
      size="icon-sm"
      className={FOOTER_ICON}
      aria-label="Add files"
      title="Add images and files"
      onClick={() => files.current?.click()}
    >
      <PlusIcon />
    </Button>
  )
  // In a narrow Task the controls fold into one ⋯ beside + (#4538): its
  // rows are the same controls, each drawn as a row, kept while it is shut,
  // so what one opened outlives it.
  // An Arc's facts are known while its machine is away, before its controls.
  // Under the box an Arc's ⋯ holds its facts alone, at the line's end.
  // Before an Arc is listed it has none, and no ⋯ for them.
  const folded = ((folds && children) || (arc && (!below || facts))) && (
    <Popover open={more} onOpenChange={setMore}>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            className={FOOTER_ICON}
            aria-label={FOLDED}
            title={FOLDED}
          />
        }
      >
        <EllipsisIcon />
      </PopoverTrigger>
      <PopoverContent
        variant="menu"
        side="top"
        align={row && !(below && folds) ? "end" : "start"}
        keepMounted
      >
        {folds && <Folded.Provider value={shut}>{children}</Folded.Provider>}
        {facts}
      </PopoverContent>
    </Popover>
  )

  return (
    <form
      ref={form}
      data-box={below ? "under" : "in"}
      className="relative flex flex-col gap-1.5"
      onSubmit={(event) => {
        event.preventDefault()
        void send(steers(enter, false))
      }}
    >
      <span
        ref={under}
        aria-hidden
        className="pointer-events-none absolute inset-x-0 top-0 h-0 @min-[14rem]/thread:hidden"
      />
      {early && (
        <p
          role="status"
          className="flex items-center gap-1.5 px-1 text-meta text-muted-foreground"
        >
          {whenBack || (!ready && !discussion?.loading) ? (
            <>
              <CircleAlertIcon className="size-3.5 shrink-0" /> Not sent. Your
              draft is still here.
            </>
          ) : !ready ? (
            <>
              <ClockIcon className="size-3.5 shrink-0" /> Not sent. Side chat is
              loading…
            </>
          ) : (
            <>
              <CornerDownRightIcon className="size-3.5 shrink-0" />
              {sendKey
                ? `Ready. Press ${sendKey} to send.`
                : "Ready. Use the send button."}
            </>
          )}
        </p>
      )}
      {images.problem && (
        <p role="alert" className="px-1 text-meta text-destructive">
          {images.problem}
        </p>
      )}
      {suggestions.menu}
      <input
        ref={files}
        type="file"
        multiple
        hidden
        aria-label="Files to add"
        onChange={(event) => {
          // As when dropped: images as images, any other file named.
          void intake.take([...(event.target.files ?? [])], "caret")
          event.target.value = ""
        }}
      />
      {/* The shape of what docks on it (ADR 0058, decision 8): the
          bubble's corner, a block's fill and a line, one recipe in light
          and dark; the line firms up while it is in use. Files dragged
          over tint it (ADR 0031). The pictures and the text start at one
          inset. */}
      <div
        data-slot="composer-box"
        data-dropping={dropping || undefined}
        className="flex flex-col rounded-card border bg-block transition-colors focus-within:border-foreground/15 in-data-[dock=tile]:rounded-tile data-dropping:border-primary data-dropping:bg-accent/45"
      >
        {images.adding.length > 0 && (
          <div className="px-3.5 pt-3">
            <AttachmentList images={images} />
          </div>
        )}
        {comments.length > 0 && (
          <CommentList
            comments={comments}
            onRemove={(id) =>
              setComments((all) => all.filter((one) => one.id !== id))
            }
          />
        )}
        {/* As one row, the text stands between the foot's + and the rest,
            which stay at its last line as it grows. */}
        <div className={row ? "flex items-end gap-1 p-2.5" : "contents"}>
          {row && add}
          <ContextMenu>
            <ContextMenuTrigger render={<div className="contents" />}>
              <div ref={scope} className="contents">
                <PromptEditor
                  ref={field}
                  value={text}
                  placeholder={
                    placeholder ??
                    says(
                      name,
                      steering && !takesOver,
                      skills.length > 0,
                      machine,
                      enter === "queue",
                      arc
                    )
                  }
                  known={known}
                  attributes={{
                    "aria-label": `Message to ${name}`,
                    "data-esc-stops":
                      runs && !suggestions.open ? "" : undefined,
                    ...suggestions.field,
                  }}
                  className={
                    row
                      ? "my-auto max-h-48 min-w-0 flex-1 py-0.5"
                      : "max-h-48 px-3.5 pt-3 pb-1.5"
                  }
                  onTyping={suggestions.onTyping}
                  onChange={(value) => {
                    setText(value)
                    setBack(0)
                  }}
                  onPaste={(event) => intake.takePaste(event, "caret")}
                  // Its suggestions' own keys; the rest are the composer's
                  // actions, which its scope runs (`keys`).
                  onKeyDown={suggestions.onKeyDown}
                />
              </div>
            </ContextMenuTrigger>
            <ComposerMenu
              field={field}
              paste={
                paste &&
                ((plain) => {
                  // As Ctrl+Shift+V: long text stays text, not a file.
                  intake.pasteAsText(plain)
                  paste(plain)
                })
              }
            />
          </ContextMenu>
          {/* One row: + on the left, what is on beside it; what the Thread
            runs with and the button on the right (ADR 0031), every one
            28px (ADR 0058, decision 8). */}
          <div
            className={cn(
              "flex items-center gap-0.5",
              !row &&
                "px-2 pt-1 pb-2 in-data-[dock=tile]:px-1.5 in-data-[dock=tile]:pb-1.5"
            )}
          >
            {!row && add}
            {!below && planOn}
            {!below && folded}
            {!row && (
              <div className="flex min-w-0 flex-1 items-center justify-end gap-0.5">
                {!folds && children}
              </div>
            )}
            {!row && usage && <ContextUsed usage={usage} />}
            <SendButton
              name={name}
              enter={enter}
              steering={steering}
              takesOver={takesOver}
              working={working}
              written={written}
              ready={ready}
              busy={busy}
              held={held}
              whenBack={whenBack}
              onStop={onStop}
              stopTitle={keyFor("agents.composer.stop", "Stop")}
              plain={{
                stop: runs && stopKey,
                send: sendKey,
                other: keyFor("agents.composer.send-other"),
              }}
              onSend={(steer) => void send(steer)}
            />
          </div>
        </div>
      </div>
      {/* Under the box (#5707): what it runs with in a quiet line, the
          same controls and menus, and at its end how full the context
          is. In a narrow column they fold into the one ⋯, as in the box. */}
      {below && (
        <div data-slot="composer-under" className={UNDER}>
          {planOn}
          {folds && folded}
          <div className="flex min-w-0 flex-1 items-center gap-0.5">
            {!folds && children}
          </div>
          {usage && <ContextUsed usage={usage} />}
          {!folds && folded}
        </div>
      )}
      {over > 0 && (
        <p role="alert" className="px-1 text-meta text-destructive">
          The message is {over.toLocaleString("en-US")}{" "}
          {over === 1 ? "character" : "characters"} over the{" "}
          {LONGEST.toLocaleString("en-US")}-character limit. Shorten or split it
          before sending.
        </p>
      )}
    </form>
  )
}

/** The line under the box (#5707): 4 px under it and 24 high, its
 * controls 24 with the small corner, and 6 px over the dock's edge, of
 * the dock's 16. Access stands after the model. The Agent's sign stands
 * under the box's + and the model's name under the box's words, so the
 * sign is given the room of the + up to the words: a pixel after the
 * Agent's own control, or after the sign a draft's model carries. */
const UNDER =
  "-mt-0.5 -mb-2.5 flex h-6 min-w-0 items-center gap-0.5 pr-2 pl-2.25 [&_[data-pick=mode]]:order-1 [&_button]:h-6 [&_button]:rounded-small [&>span]:h-6 [&_[aria-label^=Account]]:mr-px [&_[aria-label^=Model]>:first-child:not(span,[data-model-icon])]:mr-3.75"

/** What the window may do to a composer: give it files dropped on the
 * Pane. */
export type ComposerHandle = {
  take: (files: File[]) => void
  /** Quotes `text` in the message, on lines of its own. */
  quote: (text: string) => void
  /** Names the file at `path` in the message, as `@` does, at the caret. */
  point: (path: string) => void
  /** Takes the focus, as a reply starts (#2742, row 68). */
  focus: () => void
  /** Starts the message about the sub-agent `label`, with its chip, and
   * takes the focus (ADR 0103, decision 25). */
  about: (label: string) => void
  /** Puts comments on files' lines in the message, after those there. */
  comment: (comments: Comment[]) => void
  /** Puts a message back, after what is written, the caret at its end:
   * its text, and the images it carried (ADR 0027, decision 1). */
  putBack: (text: string, images: Image[]) => void
  /** Puts an example of a message there, in place of another that stands as
   * it was put, else after what is written. */
  example: (text: string) => void
}
