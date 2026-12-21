/**
 * A machine's tab in the browser's Pane (ADR 0132, decision 6): its page
 * drawn from the frames of its watch, and the Person's acts over it sent
 * to the page on its machine.
 */
import { useEffect, useRef, useState } from "react"
import type { ProjectFile } from "@banda/core/react"
import type { Question } from "@banda/contract/browser"
import { Button } from "@banda/ui/components/button"
import { toast } from "@banda/ui/components/sonner"
import { Spinner } from "@banda/ui/components/spinner"
import { dropped as brought } from "@banda/ui/lib/file-drag"
import { isMac } from "@banda/ui/lib/keys"
import { cn } from "@banda/ui/lib/utils"
import { problem } from "@banda/ui/lib/words"
import {
  buttonOf,
  Clicks,
  inPage,
  keyOf,
  modsOf,
  pastes,
  pointsOf,
  textOf,
} from "./acting"
import type { Driver, SiteAnswer } from "./desktop"
import { HELD, draftOf, typed, writes } from "./keyboard"
import {
  AskSite,
  Cursor,
  DrivingPill,
  Glow,
  HandedOver,
  Pill,
  Stopped,
  Words,
} from "./Glass"
import { type ForPage, forPage, PageChooser, useDropping } from "./PageChooser"
import { PageDialog } from "./PageDialog"
import { useTitleOf } from "./threads"
import { Unopened } from "./Unopened"
import { type Watch } from "./use-watch"
import { gettingWords, overWords, placed, takesActs } from "./watching"

/**
 * A machine's tab, drawn from the frames of its watch (ADR 0132, decision
 * 6): the picture fitted whole into the Pane, never stretched, and over
 * it what the window draws over a page an Agent drives or that waits for
 * the Person, the same glow, cursor, pills and card. Before the first
 * frame, and once the tab is gone, words in its place. While its machine
 * is away the last picture stays, dimmed, under the pill every Pane of
 * that machine has.
 *
 * What the Person does over the picture goes to the page (slice 3): the
 * pointer, the wheel and fingers by where they are in the page, and the
 * keys while the picture has the focus, which a click gives it. The
 * focus is in a field nobody sees, `field`: a real key goes as it is
 * pressed, a paste as the clipboard's text, and what an input method or
 * a phone's keyboard writes there as text. A key the window takes never
 * comes here: its router hears it first (`window/keys.ts`), so Banda's
 * keys and the browser's work over the picture as over a page. Rows of
 * Files of the tab's machine dropped on the picture are dropped on the
 * page there (#3610); files of the Person's device, dropped or pasted,
 * are given the tab first, then dropped or pasted there (#3618).
 */
export function Watched({
  watch: { told, fit, picture, did, answer, give, picking },
  across,
  machine,
  focused,
  away,
  driving,
  keys,
  phone,
  onThread,
  onReload,
  onGone,
  onStop,
  onLet,
  onSite,
  onHandBack,
  inPlace,
}: {
  watch: Watch
  /** Why a file of Files cannot go to the page's machine; none when it
   * can. */
  across: (file: ProjectFile) => string | undefined
  /** The name of the machine the tab is open on. */
  machine: string
  /** Whether the Pane has the focus: the page's dialog takes it. */
  focused: boolean
  away: boolean
  /** The Agent that drives the tab now, while its turn runs. */
  driving: Driver | false
  /** Hears the field that takes the page's keys, which the Pane gives
   * the focus. */
  keys: (element: HTMLTextAreaElement | null) => void
  phone: boolean
  onThread: (agent: string) => void
  onReload: () => void
  /** Takes the tab, gone from its machine, out of the Pane. */
  onGone: () => void
  /** Stops the Agent that drives the tab there, and lets it again. */
  onStop: () => void
  onLet: () => void
  /** The Person's answer to the Question that asks for the page's site. */
  onSite: (question: Question, answer: SiteAnswer) => void
  /** The Person is done with what an Agent handed them in the tab. */
  onHandBack: () => void
  /** What the Pane says in the page's place: over the picture, under
   * the Agent's pill and its questions. */
  inPlace?: React.ReactNode
}) {
  const title = useTitleOf(told.driver?.agent ?? "")
  const place = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement | null>(null)
  const [clicks] = useState(() => new Clicks())
  /** The keys the page heard go down, each by where it is, with its
   * name: it hears each lift, as the focus leaves too. */
  const down = useRef(new Map<string, string>())
  /** What the field held as it was read last. */
  const held = useRef(HELD)
  /** Where in the field an input method's draft begins, while it
   * composes, and whether the page has it (#2023). */
  const draft = useRef<{ from: number; sent: boolean } | null>(null)
  const acts = takesActs(told, away, fit !== null)
  // Files are dropped on the page, but not while it waits for a
  // dialog's answer or a file: what waits takes them.
  const drops = acts && !told.dialog && !told.chooser
  const [dropping, dropped] = useDropping(drops)
  // A phone's keyboard comes up while the page's focus is where one
  // types, and goes as it leaves (slice 3, pick 3).
  const keyboard = phone && told.typing && acts
  useEffect(() => {
    if (!phone) return
    if (keyboard) field.current?.focus({ preventScroll: true })
    else field.current?.blur()
  }, [phone, keyboard])
  /** Whether the Person is there now: files given may take long. */
  const here = useRef(focused)
  useEffect(() => void (here.current = focused), [focused])
  /** Gives the page's keys the focus back once its dialog or chooser is
   * answered, while the Person is there still: a phone's keyboard comes
   * back only where it takes text. */
  const refocus = () => {
    if (here.current && (!phone || keyboard))
      field.current?.focus({ preventScroll: true })
  }

  const over = overWords(told, machine)
  if (over)
    return (
      <Words
        action={
          <Button variant="outline" size="sm" onClick={onGone}>
            Close tab
          </Button>
        }
      >
        {over}
      </Words>
    )

  /** Where a pointer or a finger is in the page; `kept`, the nearest
   * place in it. */
  const corner = () => {
    const box = place.current!.getBoundingClientRect()
    return { x: box.left, y: box.top }
  }
  const at = (event: { clientX: number; clientY: number }, kept: boolean) => {
    const from = corner()
    return inPage(
      { x: event.clientX - from.x, y: event.clientY - from.y },
      fit!,
      kept
    )
  }
  const pointer = (event: React.PointerEvent, what: "move" | "down" | "up") => {
    // A finger goes as a touch.
    if (!acts || event.pointerType === "touch") return
    const to = at(event, what === "up" || event.buttons !== 0)
    if (!to) return
    const button = what === "move" ? "none" : buttonOf(event.button)
    const count =
      what === "down"
        ? clicks.down(button, to, event.timeStamp)
        : what === "up"
          ? clicks.count
          : 0
    did({
      kind: "pointer",
      what,
      ...to,
      button,
      buttons: event.buttons,
      count,
      mods: modsOf(event),
    })
  }
  const touch = (
    event: React.TouchEvent,
    what: "start" | "move" | "end" | "cancel"
  ) => {
    if (!acts || !fit) return
    did({ kind: "touch", what, points: pointsOf(event.touches, corner(), fit) })
    // In the Person's own gesture, where a phone asks for one.
    if (what === "end" && keyboard)
      field.current?.focus({ preventScroll: true })
  }

  /** Gives the page files: the machine's by their paths, the Person's
   * device's by their jobs, given the tab first (#3618). */
  const send = async (
    to:
      | { kind: "files"; chooser: string }
      | { kind: "drop"; x: number; y: number }
      | { kind: "paste" },
    { files, mine }: ForPage,
    signal?: AbortSignal
  ) =>
    answer({
      ...to,
      ...(mine ? { given: await give(mine, signal) } : { files }),
    })

  /** Empties the field of what was typed and sent. */
  const fresh = () => {
    const input = field.current
    if (!input) return
    input.value = held.current = HELD
    input.setSelectionRange(HELD.length, HELD.length)
  }
  /** Sends what the field took since it was read; `composing`, an input
   * method still writes there, and the field keeps it. */
  const wrote = (composing: boolean) => {
    const now = field.current?.value ?? HELD
    did(...typed(held.current, now))
    held.current = now
    if (!composing) fresh()
  }
  /** Sends the input method's draft, `text`, with the field's selection
   * in it: the page draws it where its caret is. */
  const drafted = (text: string) => {
    const input = field.current
    const at = draft.current
    if (!input || !at) return
    did(draftOf(text, at.from, input))
    at.sent = text !== ""
  }
  /** The page hears every key it heard go down lift. */
  const lifted = () => {
    for (const [code, key] of down.current)
      did({ kind: "key", what: "up", key, code, mods: 0, repeat: false })
    down.current.clear()
  }
  return (
    <div
      ref={place}
      data-watched={told.phase}
      className="absolute inset-0 bg-tile"
    >
      {/* A tab shown again has its last picture already (#4696). */}
      {told.phase !== "live" && !fit && (
        <Words>
          <span className="flex items-center gap-2">
            <Spinner className="size-4" />
            {gettingWords(machine)}
          </span>
        </Words>
      )}
      <div
        ref={pageOnly}
        className={cn(
          "absolute touch-none data-over:ring-2 data-over:ring-primary",
          !fit && "invisible"
        )}
        style={
          fit
            ? {
                left: fit.left,
                top: fit.top,
                width: fit.width,
                height: fit.height,
                // The page's own, as any browser shows it (#2023).
                cursor: acts ? told.pointer : undefined,
              }
            : undefined
        }
        onPointerDown={(event) => {
          if (!acts) return
          if (event.pointerType !== "touch") {
            event.currentTarget.setPointerCapture(event.pointerId)
            // A click ends an input method's draft where it is, as the
            // page does with its own: what it composed goes first.
            if (draft.current) field.current?.blur()
            field.current?.focus({ preventScroll: true })
          }
          pointer(event, "down")
        }}
        onPointerMove={(event) => pointer(event, "move")}
        onPointerUp={(event) => pointer(event, "up")}
        // The focus stays in the field, and the picture is not dragged.
        onMouseDown={(event) => event.preventDefault()}
        // The right button is the page's.
        onContextMenu={(event) => event.preventDefault()}
        onWheel={(event) => {
          const to = acts && at(event, false)
          if (!to) return
          // A wheel that turns by lines says so.
          const by = (event.deltaMode === 1 ? LINE : 1) / fit!.scale
          did({
            kind: "wheel",
            ...to,
            dx: event.deltaX * by,
            dy: event.deltaY * by,
            mods: modsOf(event),
          })
        }}
        {...dropping}
        onDrop={(event) => {
          dropped(event)
          const to = drops && at(event, false)
          if (!to) return
          const files = forPage(brought(event.dataTransfer), machine, across)
          if ("why" in files) return void toast.warning(files.why)
          void said(send({ kind: "drop", ...to }, files))
        }}
        onTouchStart={(event) => touch(event, "start")}
        onTouchMove={(event) => touch(event, "move")}
        onTouchEnd={(event) => touch(event, "end")}
        onTouchCancel={(event) => touch(event, "cancel")}
      >
        <img
          ref={picture}
          alt={told.title || "The page"}
          draggable={false}
          className={cn(
            "size-full select-none",
            away && "opacity-50 grayscale"
          )}
        />
        {driving && <Glow />}
        {driving && driving.at && fit && (
          <Cursor
            at={placed(driving.at, { ...fit, left: 0, top: 0 })}
            title={title}
          />
        )}
        <textarea
          ref={(element) => {
            field.current = element
            keys(element)
          }}
          aria-label="Keys to the page"
          data-saves=""
          defaultValue={HELD}
          tabIndex={-1}
          autoCapitalize="off"
          autoComplete="off"
          autoCorrect="off"
          spellCheck={false}
          className="pointer-events-none absolute top-0 left-0 size-px resize-none opacity-0"
          onFocus={fresh}
          onBlur={lifted}
          onKeyDown={(event) => {
            // A paste's key is not the page's: its text comes.
            if (!acts || writes(event.nativeEvent) || pastes(event)) return
            event.preventDefault()
            const key = keyOf(event, "down", isMac)
            // An Apple device says no lift of a key held with ⌘.
            if (isMac && event.metaKey && event.key !== "Meta")
              return did(key, { ...key, what: "up", repeat: false })
            down.current.set(event.code, event.key)
            did(key)
          }}
          onKeyUp={(event) => {
            if (down.current.delete(event.code)) did(keyOf(event, "up", isMac))
          }}
          onPaste={(event) => {
            event.preventDefault()
            if (!acts) return
            // A file pasted, as a picture copied, is given the tab first
            // (#3618); what the page does with it is the page's. Text
            // comes as it is, though a sheet's cells bring their picture.
            const text = event.clipboardData.getData("text/plain")
            const files = [...event.clipboardData.files]
            if (text || !files.length) return did(...textOf(text))
            void said(send({ kind: "paste" }, { mine: files }))
          }}
          // An input method's draft goes as a draft, which the page
          // draws, until what it composed goes as text; a phone's
          // keyboard composes every word, so there the page has each
          // letter as it is typed.
          onCompositionStart={() => {
            const from = field.current?.selectionStart ?? 0
            draft.current = { from, sent: false }
          }}
          onInput={(event) => {
            const { isComposing, data } = event.nativeEvent as InputEvent
            if (!acts) return
            if (phone || !isComposing) wrote(isComposing)
            else drafted(data ?? "")
          }}
          onCompositionEnd={() => {
            const sent = draft.current?.sent
            draft.current = null
            // A draft that ended with nothing composed leaves the page,
            // as one does when the Person may act there no more.
            const none = (field.current?.value ?? HELD) === held.current
            if (sent && (none || !acts))
              did({ kind: "draft", text: "", start: 0, end: 0 })
            if (acts) wrote(false)
          }}
        />
      </div>
      {told.failed && (
        // Over the blank page Chromium has there, whose picture stays.
        <div className="absolute inset-0 bg-tile">
          <Unopened
            why={told.failed}
            url={told.url}
            on={machine}
            onReload={onReload}
          />
        </div>
      )}
      {inPlace}
      {told.dialog && !away && (
        // Over the picture and apart from it: its clicks and keys are
        // the dialog's, not the page's. Once answered, the page's keys
        // have the focus again.
        <PageDialog
          key={told.dialog.id}
          dialog={told.dialog}
          focused={focused}
          onAnswer={(accept, text) =>
            answer({ kind: "dialog", dialog: told.dialog!.id, accept, text })
          }
          onDone={refocus}
        />
      )}
      {told.chooser && !told.dialog && !away && (
        <PageChooser
          key={told.chooser.id}
          chooser={told.chooser}
          url={told.url}
          across={across}
          machine={machine}
          focused={focused}
          phone={phone}
          onPicking={picking}
          onFiles={(files, signal) =>
            send({ kind: "files", chooser: told.chooser!.id }, files, signal)
          }
          onDone={refocus}
        />
      )}
      {told.handed ? (
        // Under a phone's keyboard it would cover what the Person types.
        !keyboard && (
          <HandedOver
            agent={told.handed.agent}
            why={told.handed.why}
            onThread={onThread}
            onDone={onHandBack}
          />
        )
      ) : told.asks && told.driver ? (
        told.question ? (
          <AskSite
            agent={told.driver.agent}
            site={told.asks}
            onThread={onThread}
            onAnswer={(answer) => onSite(told.question!, answer)}
          />
        ) : (
          // A machine of before slice 3 names no Question to answer.
          <Pill
            label={`${title} asks to use ${told.asks}`}
            className="pl-3 ring-attention/60"
          >
            <span className="size-1.5 shrink-0 rounded-full bg-attention" />
            <span className="min-w-0 truncate">
              Asks to use <b>{told.asks}</b>
            </span>
            <Button
              variant="outline"
              size="xs"
              className="shrink-0 rounded-full"
              onClick={() => onThread(told.driver!.agent)}
            >
              Answer in the Task
            </Button>
          </Pill>
        )
      ) : driving ? (
        <DrivingPill driver={driving} onThread={onThread} onStop={onStop} />
      ) : (
        told.stopped && (
          <Stopped agent={told.stopped} onThread={onThread} onLet={onLet} />
        )
      )}
    </div>
  )
}

/** Keeps a wheel with Ctrl over the picture, as a touchpad's pinch is,
 * the page's alone: the client around it never zooms (#4682). React's
 * listener cannot stop it. */
function pageOnly(element: HTMLElement | null) {
  if (!element) return
  const wheel = (event: WheelEvent) => {
    if (event.ctrlKey) event.preventDefault()
  }
  element.addEventListener("wheel", wheel, { passive: false })
  return () => element.removeEventListener("wheel", wheel)
}

/** How many of the page's pixels a wheel that turns by lines turns a
 * line. */
const LINE = 16

/** Says in a toast why an act on a machine's tab was not done, in its
 * machine's words. */
export function said(act: Promise<unknown>): Promise<unknown> {
  return act.catch((error: unknown) => toast.warning(problem(error)))
}
