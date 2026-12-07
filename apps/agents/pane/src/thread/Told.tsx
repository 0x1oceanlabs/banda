/**
 * What a Task's session read of Banda as it last opened (ADR 0165,
 * decision 6), a section of the Task's details: folded, one row; open,
 * Banda's facts to show whole, the Person's words and the Project's, each
 * with the setting that changes them, and how and when its Harness took
 * them.
 */
import { useState } from "react"
import type { Engine, ProjectId } from "@banda/contract"
import type { SessionTold } from "@banda/contract/agents"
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
import { clock } from "@banda/core/react"
import { fullDate } from "@banda/ui/lib/words"
import { ChevronDownIcon, ChevronUpIcon, FileTextIcon } from "lucide-react"

const TITLE = "Read as it started"

export function Told({
  engine,
  project,
  thread,
  told,
  onSettings,
}: {
  engine: Engine
  project: ProjectId
  thread: string
  told: SessionTold
  /** Opens the settings at `link`, as `settings.open` does. */
  onSettings?: (link: string) => void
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
            onAct={onSettings && (() => onSettings("agents/instructions"))}
          />
          {told.project !== undefined && (
            <Line
              name="Project's words"
              chars={told.project}
              act={told.project ? "Edit" : "Add"}
              onAct={onSettings && (() => onSettings(`projects/${project}`))}
            />
          )}
          <p
            className="px-2 pt-0.5 text-meta text-muted-foreground"
            title={fullDate(told.at)}
          >
            {how}, {clock(told.at, Date.now(), { hours: 24 })}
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
    <div className="flex h-7 items-center gap-2 px-2 text-ui text-foreground/80">
      <span className="min-w-0 flex-1 truncate">{name}</span>
      {chars !== undefined && (
        <span className="text-meta text-muted-foreground tabular-nums">
          {chars ? `${chars.toLocaleString("en")} chars` : "none"}
        </span>
      )}
      {onAct && (
        <button
          type="button"
          aria-label={`${act} ${name}`}
          className="text-meta text-muted-foreground underline-offset-2 outline-none hover:text-foreground hover:underline focus-visible:underline"
          onClick={onAct}
        >
          {act}
        </button>
      )}
    </div>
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
  // Read once as it opens: the dialog goes before the Task's next session.
  const [read] = useState(
    () => () => engine.call("agents.told", { thread }, { project })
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
          <pre className="max-h-[60vh] overflow-auto rounded-control bg-muted p-3 font-mono text-meta whitespace-pre-wrap">
            {text.value ?? "Nothing yet."}
          </pre>
        )}
      </DialogContent>
    </Dialog>
  )
}
