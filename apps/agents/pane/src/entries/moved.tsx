/**
 * The Thread's divider before a turn's reply: one thin line of only what
 * changed of who runs it since the turn before (#3529), as the mockup
 * draws it. Its account, with both emblems (ADR 0078, decisions 4 and
 * 5); its model, its machine, its mode and its session, each as it is
 * now. Orange is only what runs against the Person's choice: a model its
 * Harness does not offer here. A handoff unfolds what went, what was
 * left out and what did not go. A Thread that came from another machine,
 * where its Harness's session stayed, is handed its history by the same
 * account (ADR 0116, decision 5).
 */
import { Fragment, type ReactNode, useState } from "react"
import { ArrowRightIcon } from "lucide-react"
import { Emblem, emblemOf } from "@banda/ui/components/emblem"
import { useHarnesses } from "@banda/ui/hooks/use-harnesses"
import { modeName } from "../settings/ThreadSettings"
import { useThreadAround } from "../thread/context"
import type { SessionWent, Was } from "@banda/contract/agents"
import type { EntryProps } from "./types"

export function MovedEntry({ item }: EntryProps<"moved">) {
  const { engine } = useThreadAround()
  const harnesses = useHarnesses(engine)
  const [open, setOpen] = useState(false)
  // One an engine before #3529 wrote has none.
  const { from, to, how, changed = {} } = item.body
  const was = emblemOf(harnesses, from)
  const now = emblemOf(harnesses, to)
  const handed = how.kind === "same" ? undefined : how
  // The same account on another machine: a session of its own there.
  const there = from === to && how.kind === "handoff"
  const account = from !== to
  // A Thread with nothing before its move hands nothing: a new session.
  const unfolds = how.kind === "handoff" && how.messages + how.tools > 0
  const arrow = <ArrowRightIcon className="size-3 text-muted-foreground/70" />
  const change = (w: Was, warns?: boolean) => (
    <>
      {w.from}
      {arrow}
      <span className={warns ? "text-attention" : "text-foreground"}>
        {w.to}
      </span>
    </>
  )
  const parts: ReactNode[] = []
  if (account) {
    parts.push(
      <>
        <Emblem of={was} named />
        {arrow}
        <Emblem of={now} named />
      </>
    )
  } else if (there && !changed.machine) {
    // One written before #3529 says a machine move by no name: its account.
    parts.push(<Emblem of={now} named />)
  }
  if (changed.machine) parts.push(change(changed.machine))
  if (changed.model) parts.push(change(changed.model, !!changed.missing))
  if (changed.missing) {
    parts.push(
      <span className="text-attention">
        {changed.missing} is not offered here
      </span>
    )
  }
  if (changed.instead) {
    parts.push(
      <span className="text-foreground">runs on {changed.instead}</span>
    )
  }
  if (changed.mode) {
    parts.push(
      <span className="text-foreground">{modeName(changed.mode)}</span>
    )
  }
  if (changed.cleared) parts.push(CLEARED)
  else if (changed.session) parts.push(SESSION[changed.session])
  if (how.kind === "back") {
    parts.push(
      `back to its session · ${plural(how.messages + how.tools, "new entry", "new entries")}`
    )
  } else if (unfolds) {
    parts.push(
      `${there && !changed.machine ? "a new session here · " : ""}handed ${plural(how.messages, "message", "messages")}`
    )
  } else if (how.kind === "handoff") {
    parts.push("a new session")
  } else if (account) {
    parts.push("same session")
  }
  const line = (
    <>
      {parts.map((part, at) => (
        <Fragment key={at}>
          {at > 0 && <span className="text-muted-foreground/50">·</span>}
          {part}
        </Fragment>
      ))}
      {unfolds && (
        <span className="text-muted-foreground/70">{open ? "▾" : "▸"}</span>
      )}
    </>
  )
  return (
    <div className="my-1">
      <div className="flex items-center gap-2.5 text-meta text-muted-foreground before:h-px before:flex-1 before:bg-border after:h-px after:flex-1 after:bg-border">
        {unfolds ? (
          <button
            type="button"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
            className="inline-flex items-center gap-1.5 rounded-control px-2 py-0.5 whitespace-nowrap hover:bg-accent hover:text-foreground"
          >
            {line}
          </button>
        ) : (
          <span
            title={
              !account && how.kind === "same"
                ? undefined
                : how.kind === "same"
                  ? "Its first turn here reads the Task without the cache."
                  : how.kind === "handoff"
                    ? `${now.name} started a session of its own: there was nothing before to hand it.`
                    : `${was.name} went on with its own session, and read only what it missed.`
            }
            className="inline-flex items-center gap-1.5 px-2 py-0.5 whitespace-nowrap"
          >
            {line}
          </span>
        )}
      </div>
      {open && handed && (
        <dl className="mx-auto mt-2 grid max-w-xl grid-cols-[6rem_1fr] gap-x-2 gap-y-0.5 rounded-control border px-3 py-2 text-meta text-muted-foreground">
          <dt className="text-muted-foreground/70">Went</dt>
          <dd>
            {plural(handed.messages, "message", "messages")},{" "}
            {plural(handed.tools, "tool call", "tool calls")} as text · ≈
            {thousands(handed.tokens)} tokens
          </dd>
          <dt className="text-muted-foreground/70">Left out</dt>
          <dd>
            {handed.left_out === 0
              ? "nothing"
              : `${plural(handed.left_out, "earlier entry", "earlier entries")}: the Agent reads them with read when it needs them`}
          </dd>
          <dt className="text-muted-foreground/70">Did not go</dt>
          <dd>{was.name}'s hidden reasoning, its cache, its tools' state</dd>
          {!there && (
            <>
              <dt className="text-muted-foreground/70">Back</dt>
              <dd>
                on {was.name} its session goes on, and gets only what is new
              </dd>
            </>
          )}
        </dl>
      )}
    </div>
  )
}

/** What the divider says of its session. */
const SESSION: Record<SessionWent, string> = {
  afresh: "a new session · it remembers nothing said before",
  compacted: "context compacted · details before this are summarised",
}

/** And where its Person cleared the conversation (#4733). */
const CLEARED = "conversation cleared · the Agent remembers nothing from before"

function plural(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`
}

/** 14200 as "14k", 800 as "800". */
function thousands(n: number): string {
  return n < 1000 ? String(n) : `${Math.round(n / 1000)}k`
}
