/** The one grey line of an Arc's talk (#5698): all that is no one's words
 * says itself so, *what · when · detail*, small and muted at the talk's
 * left edge, with no sign and no name in another colour. One that opens
 * has a small chevron after its words; shut, it is one line and no more. */
import { Fragment, type ReactNode, type Ref } from "react"
import {
  Collapsible,
  CollapsibleTrigger,
} from "@banda/ui/components/collapsible"
import { stopFollowing } from "@banda/ui/components/message-scroller"
import { Trace, TraceCollapsibleContent } from "@banda/ui/components/trace"
import { cn } from "@banda/ui/lib/utils"
import { ChevronRightIcon } from "lucide-react"

/** The full stop a sentence ends with, after a letter, a digit or what
 * closes a quote: not the dot a path or a command ends with, as in
 * "git add ." or "cd ..". */
const STOP = /(?<=[\p{L}\p{N}"')\]”’»])\.$/u

/** In colour only what is its Person's to settle, or came to nothing. */
export const TONES = {
  attention: "text-attention",
  destructive: "text-destructive",
}

export function Quiet({
  ref,
  parts,
  tone,
  cut,
  short,
  one,
  of,
  act,
  opens,
  children,
  open,
  onOpenChange,
}: {
  ref?: Ref<HTMLDivElement>
  /** What, when and the rest, in that order: one that says nothing is
   * left out, and words lose the full stop they end with ({@link STOP}),
   * but a `cut` line's, which are a call's own. */
  parts: readonly ReactNode[]
  tone?: keyof typeof TONES
  /** Its first words are cut to what one line holds, the rest whole
   * after them: a call's, whose command may be many lines long. */
  cut?: boolean
  /** Shut, its words are cut at three lines: a Person's own, which may be
   * a page of them. */
  short?: boolean
  /** Its words are one line, cut at its end: what it opens to says them
   * whole. */
  one?: boolean
  /** What its words are of, as a Task's title: it goes on in the same
   * text after them, with a dot of its own, or says nothing. */
  of?: ReactNode
  /** What its Person may do from the line, after its words: the chevron
   * alone opens it then. */
  act?: ReactNode
  /** What the chevron says it opens, where the words are no button. */
  opens?: string
  /** What it opens to: none, and it is words alone. */
  children?: ReactNode
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  const said = parts.filter(
    (part) =>
      part !== undefined && part !== null && part !== false && part !== ""
  )
  const words = (
    <span
      data-quiet-words=""
      className={cn(
        "min-w-0",
        cut ? "flex" : one ? "truncate" : "text-pretty wrap-anywhere",
        short && !open && "line-clamp-3"
      )}
    >
      {said.map((part, at) => {
        const words = (
          <>
            {at > 0 && " · "}
            {typeof part === "string" && !cut ? part.replace(STOP, "") : part}
          </>
        )
        if (!cut) return <Fragment key={at}>{words}</Fragment>
        return (
          <span
            key={at}
            className={at === 0 ? "truncate" : "shrink-0 whitespace-pre"}
          >
            {words}
          </span>
        )
      })}
      {of}
    </span>
  )
  const line = cn(
    "flex w-fit max-w-full min-w-0 items-start gap-1 text-left text-meta text-muted-foreground",
    tone && TONES[tone]
  )
  if (!children)
    return (
      <Trace ref={ref} data-quiet="">
        <div className={line}>
          {words}
          {act}
        </div>
      </Trace>
    )
  const chevron = (
    <ChevronRightIcon
      aria-hidden
      className="mt-0.5 size-3 shrink-0 transition-transform group-aria-expanded/quiet:rotate-90 motion-reduce:transition-none"
    />
  )
  const trigger =
    "group/quiet rounded-control outline-none transition-colors hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
  // What it opens to is below the chat's end: opening it stops following.
  const stops = (event: { currentTarget: HTMLElement }) => {
    if (!open) stopFollowing(event.currentTarget)
  }
  return (
    <Trace ref={ref} data-quiet="" className="scroll-my-16">
      <Collapsible
        open={open}
        onOpenChange={onOpenChange}
        className="flex w-full min-w-0 flex-col"
      >
        {act ? (
          <div className={line}>
            {words}
            {act}
            <CollapsibleTrigger
              aria-label={opens}
              // As wide a target as a button, drawn no larger.
              className={cn(trigger, "-m-1.5 flex p-1.5")}
              onClick={stops}
            >
              {chevron}
            </CollapsibleTrigger>
          </div>
        ) : (
          <CollapsibleTrigger
            className={cn(line, trigger, "cursor-pointer")}
            onClick={stops}
          >
            {words}
            {chevron}
          </CollapsibleTrigger>
        )}
        <TraceCollapsibleContent>{children}</TraceCollapsibleContent>
      </Collapsible>
    </Trace>
  )
}
