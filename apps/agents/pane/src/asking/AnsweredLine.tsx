/**
 * An answered Question, once, as one grey line of the talk (#3439;
 * #5716): what was asked, what its Person decided and when, with no
 * rule at its left and no sign, since a sign says "asks". A click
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
import { useThreadAround } from "../thread/context"
import { cn } from "@banda/ui/lib/utils"
import { CheckIcon } from "lucide-react"
import { Fragment, useState } from "react"
import { Quiet, TONES } from "../lines/quiet"
import type { Answered } from "./asking"
import { ChoiceName, Preview } from "./QuestionForm"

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
  const { clock } = useThreadAround()
  const { kind, asked, decided, sub } = answered
  // Skipped, or no longer asked, is no decision of theirs.
  const when = kind === "closed" ? undefined : answeredAt
  return (
    <div data-answered={kind} data-open={open || undefined}>
      <Quiet
        parts={[
          <span key="asked" title={asked}>
            {task && `${task} · `}
            <span
              className={cn(
                kind === "closed" &&
                  "line-through decoration-muted-foreground/50"
              )}
            >
              {asked}
            </span>
          </span>,
          <span
            key="decided"
            className={cn(kind === "refused" && TONES.destructive)}
          >
            {decided}
          </span>,
          sub,
          when !== undefined && (
            <time dateTime={new Date(when).toISOString()}>{clock(when)}</time>
          ),
        ]}
        short
        open={open}
        onOpenChange={setOpen}
      >
        <Opened
          answered={answered}
          about={about}
          askedAt={askedAt}
          answeredAt={when}
          answeredBy={answeredBy}
          agent={agent}
        />
      </Quiet>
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
  const { clock } = useThreadAround()
  const foot = [
    askedAt !== undefined &&
      `${agent ? `${agent} asked` : "Asked"} at ${clock(askedAt)}`,
    answeredAt !== undefined &&
      `${by(answeredBy)}${answered.kind === "skipped" ? "skipped" : "answered"} at ${clock(answeredAt)}, and ${agent ?? "it"} was told`,
  ].filter(Boolean)
  return (
    <div className="mt-2 flex flex-col gap-2 text-ui">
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
              <span className="min-w-0 flex-1 wrap-anywhere">
                <ChoiceName name={choice.name} recommended={choice.pick} />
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
