/**
 * An answered Question, once, as its line (#3439; Roma's A of 2026-12-17):
 * two tiers held by a rule at the left. What was asked is quiet, cut at
 * two lines; what the Person decided is the brightest thing in it, in the
 * text's own colour, their own words in quotes at three lines. A click
 * opens it in place: the Agent's note, every choice with the one taken,
 * a form's answers, and when it was asked and answered. No message says
 * the answer again under it (the timeline leaves that one out).
 *
 *   draws  `answered`, as `answeredOf` reads the Question; `about`, the
 *          note it asked with; `askedAt` and `answeredAt`, when, and
 *          `answeredBy`, who; `agent`, who asked, "Claude"; `task`,
 *          the Task that asked, in another's chat
 *   holds  whether it is open, as a click left it
 */
import type { Participant } from "@banda/contract"
import { clock } from "@banda/core/react"
import { cn } from "@banda/ui/lib/utils"
import {
  ArrowRightLeftIcon,
  CheckIcon,
  ChevronRightIcon,
  CircleXIcon,
  type LucideIcon,
  MessageCircleQuestionMarkIcon,
  MinusIcon,
  PenLineIcon,
  Undo2Icon,
  XIcon,
} from "lucide-react"
import { Fragment, useState } from "react"
import type { Answered } from "./asking"
import { Preview } from "./QuestionForm"

const MARKS: Record<Answered["kind"], LucideIcon> = {
  chose: CheckIcon,
  allowed: CheckIcon,
  moved: CheckIcon,
  own: PenLineIcon,
  declined: XIcon,
  refused: CircleXIcon,
  skipped: MinusIcon,
  closed: Undo2Icon,
}

export function AnsweredLine({
  answered,
  about,
  askedAt,
  answeredAt,
  answeredBy,
  agent,
  task,
}: {
  answered: Answered
  about?: string
  askedAt?: number
  answeredAt?: number
  answeredBy?: Participant
  agent?: string
  /** The Task that asked, where the line stands in another's chat: its
   * name goes first (#3493). */
  task?: string
}) {
  const [open, setOpen] = useState(false)
  const { kind, asked, decided, sub, move } = answered
  const Asked = move ? ArrowRightLeftIcon : MessageCircleQuestionMarkIcon
  const Mark = MARKS[kind]
  // Skipped, or no longer asked, is no decision of theirs: it is quiet.
  const quiet = kind === "skipped" || kind === "closed"
  const when = kind === "closed" ? undefined : answeredAt
  return (
    <div
      data-answered={kind}
      data-open={open || undefined}
      className={cn(
        "group/answered flex min-w-0 flex-col gap-0.5 border-l-2 pl-3 text-ui",
        open ? "border-foreground/30" : "border-border"
      )}
    >
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex min-w-0 flex-col gap-0.5 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <span className="flex w-full min-w-0 items-start gap-2 text-muted-foreground">
          <Asked aria-hidden className="mt-0.5 size-3.5 shrink-0" />
          <span title={asked} className="line-clamp-2 min-w-0 flex-1">
            {task && <span className="font-medium">{`${task} · `}</span>}
            <span
              className={cn(
                kind === "closed" &&
                  "line-through decoration-muted-foreground/50"
              )}
            >
              {asked}
            </span>
          </span>
        </span>
        <span
          className={cn(
            "flex w-full min-w-0 flex-wrap items-start gap-x-2",
            quiet ? "text-muted-foreground" : "font-medium text-foreground"
          )}
        >
          <Mark
            aria-hidden
            className={cn(
              "mt-0.5 size-4 shrink-0",
              kind === "refused" && "text-destructive"
            )}
          />
          <span
            className={cn(
              "min-w-0 flex-1",
              kind === "own" && "line-clamp-3 font-normal"
            )}
          >
            {decided}
            {sub && (
              <span className="font-normal text-muted-foreground">
                {` · ${sub}`}
              </span>
            )}
          </span>
          {when !== undefined && (
            <time
              dateTime={new Date(when).toISOString()}
              className="ml-auto text-meta font-normal whitespace-nowrap text-muted-foreground"
            >
              {clock(when)}
            </time>
          )}
          <ChevronRightIcon
            aria-hidden
            className={cn(
              "mt-0.5 size-4 shrink-0 text-muted-foreground opacity-0 transition group-focus-within/answered:opacity-100 group-hover/answered:opacity-100",
              open && "rotate-90 opacity-100"
            )}
          />
        </span>
      </button>
      {open && (
        <Opened
          answered={answered}
          about={about}
          askedAt={askedAt}
          answeredAt={when}
          answeredBy={answeredBy}
          agent={agent}
        />
      )}
    </div>
  )
}

/** What a click opens: the note it asked with, the choices with the one
 * taken, a form's answers, and when. */
function Opened({
  answered,
  about,
  askedAt,
  answeredAt,
  answeredBy,
  agent,
}: {
  answered: Answered
  about?: string
  askedAt?: number
  answeredAt?: number
  answeredBy?: Participant
  agent?: string
}) {
  const { choices, values, chosen } = answered
  const foot = [
    askedAt !== undefined &&
      `${agent ? `${agent} asked` : "Asked"} at ${clock(askedAt)}`,
    answeredAt !== undefined &&
      `${by(answeredBy)}${answered.kind === "skipped" ? "skipped" : "answered"} at ${clock(answeredAt)}, and ${agent ?? "it"} was told`,
  ].filter(Boolean)
  return (
    <div className="mt-2 ml-6 flex flex-col gap-2">
      {about && <p className="text-muted-foreground">{about}</p>}
      {choices && choices.length > 0 && (
        <ul className="flex flex-col gap-1">
          {choices.map((choice, at) => (
            <li
              key={at}
              data-taken={choice.taken || undefined}
              className={cn(
                "flex items-start gap-2",
                !choice.taken && "opacity-60"
              )}
            >
              <span
                aria-hidden
                className={cn(
                  "mt-1 size-3 shrink-0 rounded-full border",
                  choice.taken ? "border-4 border-foreground" : "border-border"
                )}
              />
              <span className="min-w-0 flex-1">
                {choice.name}
                {choice.pick && (
                  <span className="ml-1.5 text-meta text-muted-foreground">
                    {agent ? `${agent}'s pick` : "its pick"}
                  </span>
                )}
                {choice.sub && (
                  <span className="block text-meta text-muted-foreground">
                    {choice.sub}
                  </span>
                )}
              </span>
              {choice.taken && (
                <span className="flex items-center gap-1 text-meta whitespace-nowrap">
                  <CheckIcon aria-hidden className="size-3.5" />
                  taken
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
      {values && (
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-meta">
          {values.map(({ id, title, value, own }) => (
            <Fragment key={id}>
              <dt className="text-muted-foreground">{title}</dt>
              <dd className="min-w-0 wrap-break-word">
                {value}
                {own !== undefined && (
                  <>
                    {value && " · "}
                    <span className="text-muted-foreground">own: </span>
                    {own}
                  </>
                )}
              </dd>
            </Fragment>
          ))}
        </dl>
      )}
      {chosen && (
        <div className="max-w-md">
          <Preview choice={chosen} />
        </div>
      )}
      {foot.length > 0 && (
        <p className="text-meta text-muted-foreground">{`${foot.join("; ")}.`}</p>
      )}
    </div>
  )
}

/** Who answered, as the foot says it: the Person, or no one it names. */
const by = (who?: Participant) =>
  who === undefined || who.kind === "person" ? "you " : ""
