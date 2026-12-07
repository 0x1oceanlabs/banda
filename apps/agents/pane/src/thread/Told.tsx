/**
 * What a Task's session read of Banda as it last opened (ADR 0165,
 * decision 6), a section of the Task's details: folded, one row; open,
 * Banda's facts to show whole, the Person's words and the Project's, each
 * with the settings that change them, and how and when its Harness took
 * them.
 */
import { useCallback, useState } from "react"
import type { Engine, JsonValue, ProjectId } from "@banda/contract"
import type { SessionTold } from "@banda/contract/agents"
import { clock } from "@banda/core/react"
import { Button } from "@banda/ui/components/button"
import { Console, ConsoleCopy, ConsoleText } from "@banda/ui/components/console"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@banda/ui/components/dialog"
import { DetailsRow } from "@banda/ui/components/thread-details"
import { Spinner } from "@banda/ui/components/spinner"
import { useRead } from "@banda/ui/hooks/use-read"
import { fullDate } from "@banda/ui/lib/words"
import { ChevronDownIcon, ChevronUpIcon, FileTextIcon } from "lucide-react"
import { WORDS_LINK } from "../settings/Section"

const TITLE = "Read as it started"

export function Told({
  engine,
  project,
  thread,
  told,
  run,
}: {
  engine: Engine
  project: ProjectId
  thread: string
  told: SessionTold
  /** Runs one of the window's actions, as the Thread does. */
  run?: (action: string, args?: { [key: string]: JsonValue }) => void
}) {
  const [open, setOpen] = useState(false)
  const [showing, setShowing] = useState(false)
  const Chevron = open ? ChevronUpIcon : ChevronDownIcon
  const how = told.prompted
    ? "As its system prompt"
    : "After the brief of its banda mcp"
  return (
    <>
      <DetailsRow
        icon={<FileTextIcon />}
        aria-expanded={open}
        end={<Chevron className="size-4 text-muted-foreground" />}
        onClick={() => setOpen(!open)}
      >
        {TITLE}
      </DetailsRow>
      {open && (
        <div className="flex flex-col pb-1 pl-6">
          <Line
            name="Banda's facts"
            act="Show"
            onAct={() => setShowing(true)}
          />
          <Line
            name="Your words"
            chars={told.words}
            act={told.words ? "Edit" : "Add"}
            onAct={run && (() => run("settings.open", { link: WORDS_LINK }))}
          />
          {told.project !== undefined && (
            <Line
              name="Project's words"
              chars={told.project}
              act={told.project ? "Edit" : "Add"}
              onAct={run && (() => run("projects.settings", { project }))}
            />
          )}
          <p
            className="px-2 pt-0.5 text-meta text-muted-foreground"
            title={fullDate(told.at)}
          >
            {how}, {clock(told.at, undefined, { hours: 24 })}
          </p>
        </div>
      )}
      {showing && (
        <Facts
          engine={engine}
          project={project}
          thread={thread}
          onClose={() => setShowing(false)}
        />
      )}
    </>
  )
}

/** A row of what it read: its name, how many characters, and what to do
 * with it. */
function Line({
  name,
  chars,
  act,
  onAct,
}: {
  name: string
  chars?: number
  act: string
  onAct?: () => void
}) {
  return (
    <DetailsRow
      className="h-7 font-normal"
      end={
        <>
          {chars !== undefined && (
            <span className="text-meta text-muted-foreground tabular-nums">
              {chars ? `${chars.toLocaleString("en")} chars` : "none"}
            </span>
          )}
          {onAct && (
            <Button
              variant="link"
              size="xs"
              aria-label={`${act} ${name}`}
              className="h-auto p-0 text-meta text-muted-foreground"
              onClick={onAct}
            >
              {act}
            </Button>
          )}
        </>
      }
    >
      {name}
    </DetailsRow>
  )
}

/** The whole of what it read, as the engine kept it. */
function Facts({
  engine,
  project,
  thread,
  onClose,
}: {
  engine: Engine
  project: ProjectId
  thread: string
  onClose: () => void
}) {
  const read = useCallback(
    () => engine.call("agents.told", { thread }, { project }),
    [engine, project, thread]
  )
  const text = useRead(read)
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>{TITLE}</DialogTitle>
          <DialogDescription>
            What Banda told the Task's Agent as its session last opened.
          </DialogDescription>
        </DialogHeader>
        {text.state === "loading" && <Spinner />}
        {text.state === "refused" && (
          <p className="text-meta text-destructive">{text.refusal.message}</p>
        )}
        {text.state === "ready" && (
          <Console>
            <ConsoleText className="max-h-[60vh]">{text.value}</ConsoleText>
            <ConsoleCopy text={text.value} label="Copy what it read" />
          </Console>
        )}
      </DialogContent>
    </Dialog>
  )
}
