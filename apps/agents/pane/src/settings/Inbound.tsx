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
import type { Inbound, SetInbound } from "@banda/contract/agents"
import { Button } from "@banda/ui/components/button"
import { RowFrame } from "@banda/ui/components/setting-row"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@banda/ui/components/select"
import { useAct } from "@banda/ui/hooks/use-act"
import { useRead } from "@banda/ui/hooks/use-read"
import type { ProjectRowsProps } from "@banda/ui/slots"

/** Each word, as the row says it. */
const SAID: Readonly<Record<Inbound, string>> = {
  accept: "Accept",
  hold: "Hold",
  refuse: "Refuse",
}

/** What a word of one Project says, in the list under the row. */
const OF_ONE: Readonly<Record<Inbound, string>> = {
  accept: "Always accepted",
  hold: "Always held",
  refuse: "Always refused",
}

export function InboundRows({ engine, project }: ProjectRowsProps) {
  // Read again after each change: the engine tells of none.
  const [round, setRound] = useState(0)
  const read = useCallback(
    () => engine.call("agents.inbound", {}, { project }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [engine, project, round]
  )
  const said = useRead(read)
  const { busy, problem, act } = useAct()
  const set = (how: SetInbound) =>
    void act(async () => {
      await engine.command("agents.set_inbound", how, project)
      setRound((n) => n + 1)
    })
  if (said.state !== "ready") return null
  const { untrusted, projects } = said.value
  return (
    <>
      <RowFrame
        dataKey="inbound"
        title="Messages from Agents of other Projects"
        about="From a Project you trust they go in. From any other:"
        {...(problem ? { wrong: [problem] } : {})}
      >
        <Select
          value={untrusted}
          disabled={busy}
          onValueChange={(says) => set({ says: says as Inbound })}
        >
          <SelectTrigger
            aria-label="Messages from Agents of other Projects"
            className="min-w-28"
          >
            <SelectValue>{(says: Inbound) => SAID[says]}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            {(["accept", "hold", "refuse"] as const).map((says) => (
              <SelectItem key={says} value={says}>
                {SAID[says]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </RowFrame>
      {projects.map((one) => (
        <RowFrame
          key={one.project}
          dataKey={`inbound-${one.project}`}
          title={OF_ONE[one.says]}
          about={one.name ?? one.project}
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
