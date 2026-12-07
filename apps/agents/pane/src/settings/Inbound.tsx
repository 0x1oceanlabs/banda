/**
 * What a Project does with a message from an Agent of another Project
 * (ADR 0166, decision 3), as rows of its page in Settings: from a Project
 * its Person trusts it goes in; from any other it is accepted, held for
 * their yes or refused, as one row says. Under it, each Project it says
 * something of on its own, as "Let it in, and always from …" does, with
 * a way to take that back. The engine keeps both (`agents.inbound`,
 * `agents.set_inbound`).
 */
import { useCallback, useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { Inbound, Inbounds, SetInbound } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { Choice, RowFrame } from "@banda/ui/components/setting-row"
import { useAct } from "@banda/ui/hooks/use-act"
import { useRead } from "@banda/ui/hooks/use-read"
import type { ProjectRowsProps } from "@banda/ui/slots"

const TITLE = "Messages from Agents of other Projects"

/** The words, in the row's order. */
const WORDS: readonly { value: Inbound; words: string }[] = [
  { value: "accept", words: "Accept" },
  { value: "hold", words: "Hold" },
  { value: "refuse", words: "Refuse" },
]

/** What a word of one Project says, under its name. */
const OF_ONE: Readonly<Record<Inbound, string>> = {
  accept: "Always accepted",
  hold: "Always held",
  refuse: "Always refused",
}

const inboundOf = (engine: Engine, project: ProjectId) =>
  engine.call("agents.inbound", {}, { project })

export function InboundRows({ engine, project }: ProjectRowsProps) {
  const read = useCallback(() => inboundOf(engine, project), [engine, project])
  const first = useRead(read)
  // What it reads after each change of its own, drawn over the first
  // read: the engine tells of none, and the rows stay while it reads.
  const [since, setSince] = useState<{ read: typeof read; said: Inbounds }>()
  const { busy, problem, act } = useAct()
  const set = (how: SetInbound) =>
    void act(async () => {
      await engine.command("agents.set_inbound", how, project)
      setSince({ read, said: await inboundOf(engine, project) })
    })
  const said =
    since?.read === read
      ? since.said
      : first.state === "ready"
        ? first.value
        : undefined
  if (!said) return null
  return (
    <>
      <RowFrame
        dataKey="inbound"
        title={TITLE}
        about="From a Project you trust they go in. From any other:"
        {...(problem ? { wrong: [problem] } : {})}
      >
        <Choice
          label={TITLE}
          options={[...WORDS]}
          value={said.untrusted}
          onPick={(says) => !busy && set({ says: says as Inbound })}
        />
      </RowFrame>
      {said.projects.map((one) => (
        <RowFrame
          key={one.project}
          dataKey={`inbound-${one.project}`}
          title={one.name ?? one.project}
          about={OF_ONE[one.says]}
        >
          <Button
            size="sm"
            variant="ghost"
            disabled={busy}
            onClick={() => set({ project: one.project })}
          >
            Remove
          </Button>
        </RowFrame>
      ))}
    </>
  )
}

/** Its place on a Project's page in Settings. */
export const inboundRows = {
  id: "agents.inbound",
  slot: "project.settings" as const,
  Fill: InboundRows,
}
