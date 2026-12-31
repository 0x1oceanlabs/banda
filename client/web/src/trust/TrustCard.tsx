/**
 * What the window draws of a Project's trust (ADR 0083, decision 5): the
 * list of what waits for it, the card that trusts a Project later, from
 * the line over its Tasks' composer, the mode's menu or its settings
 * (#4008), and the "soon" of what is not built yet.
 */
import { useCallback, useEffect, useMemo, useState } from "react"
import type {
  Engine,
  Foreign,
  ProjectId,
  ProjectSummary,
} from "@banda/contract"
import { Badge } from "@banda/ui/components/badge"
import { Button } from "@banda/ui/components/button"
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverTitle,
} from "@banda/ui/components/popover"
import { ProjectSign } from "@banda/ui/components/project-sign"
import { useAct } from "@banda/ui/hooks/use-act"
import { type Read, useRead } from "@banda/ui/hooks/use-read"
import { ScrollArea } from "@banda/ui/components/scroll-area"
import { useFence } from "@banda/ui/hooks/use-status"
import { notNow, PROJECT_CARD } from "@banda/ui/lib/not-now"
import { trustProject } from "@banda/ui/lib/projects"
import {
  FileTextIcon,
  FolderIcon,
  GitBranchIcon,
  ListChecksIcon,
  PlugIcon,
  SettingsIcon,
} from "lucide-react"
import {
  askedOf,
  givenBySaying,
  givesOf,
  NOTHING_YET,
  READS_WORDS,
  UNSEEN,
  type Waiting,
  WITHOUT,
} from "./trust"

/** What is not built yet, beside its greyed control (ADR 0084). */
export function Soon({ className }: { className?: string }) {
  return (
    <Badge variant="tag" className={`bg-foreground/8 ${className ?? ""}`}>
      soon
    </Badge>
  )
}

/** What a folder holds that its Harnesses load only once it is trusted,
 * a row each, quietly; or that nothing does yet. */
export function Waits({ waits }: { waits: readonly Waiting[] }) {
  if (waits.length === 0)
    return <p className="text-meta text-muted-foreground">{NOTHING_YET}</p>
  return (
    <ul
      aria-label="What waits"
      className="flex flex-col rounded-control py-1 ring-1 ring-border ring-inset"
    >
      {waits.map(({ name, holds, kind }) => {
        const Icon = kind === "file" ? PlugIcon : FolderIcon
        return (
          <li
            key={name}
            className="flex min-w-0 items-center gap-2 px-2.5 py-0.5 text-meta"
          >
            <Icon className="size-3.5 shrink-0 text-muted-foreground" />
            <code className="shrink-0 font-mono">{name}</code>
            <span className="ml-auto min-w-0 truncate text-muted-foreground">
              {holds}
            </span>
          </li>
        )
      })}
    </ul>
  )
}

/** The instructions a Project came with, to be read before its Agents do.
 * Long ones scroll, and fade where more is below. */
export function Came({ words }: { words: string }) {
  return (
    <ScrollArea className="flex max-h-32 flex-col rounded-control ring-1 ring-border ring-inset *:data-[slot=scroll-area-viewport]:min-h-0">
      <pre
        aria-label="Instructions it came with"
        className="px-2.5 py-2 font-mono text-meta break-words whitespace-pre-wrap text-foreground"
      >
        {words}
      </pre>
    </ScrollArea>
  )
}

/** The icon of each line of what trust gives. */
const GIVES_ICON = {
  settings: SettingsIcon,
  github: GitBranchIcon,
  manage: ListChecksIcon,
}

/** A Project to trust, and what the card stands by. */
export type Trusting = { project: ProjectId; anchor: Element }

/** What `askTrust` sends a Project's card, for the sidebar's trust card
 * to hear: a Window's own, as its page is. */
const ASKED = "banda:trust"

/**
 * Asks on a card whether to trust `project` (ADR 0083, decision 5), by
 * what carries `PROJECT_CARD` for it: the one that holds the focus, as the
 * line whose Trust… was clicked, or else the first drawn; whether one is
 * and its sidebar heard, or asks nothing.
 */
export function askTrust(project: ProjectId): boolean {
  const carriers = [
    ...document.querySelectorAll(`[${PROJECT_CARD}="${CSS.escape(project)}"]`),
  ]
  const card =
    carriers.find((one) => one.contains(document.activeElement)) ?? carriers[0]
  const asked = new Event(ASKED, { bubbles: true, cancelable: true })
  card?.dispatchEvent(asked)
  return asked.defaultPrevented
}

/** The card `askTrust` opened, by the sidebar's Projects: it closes as
 * it trusts, or as the Person cancels. */
export function AskedTrust({
  engine,
  projects,
}: {
  engine: Engine
  projects: readonly ProjectSummary[]
}) {
  const [target, setTarget] = useState<Trusting>()
  useEffect(() => {
    const ask = (event: Event) => {
      const anchor = event.target
      const project =
        anchor instanceof Element ? anchor.getAttribute(PROJECT_CARD) : null
      if (!(anchor instanceof Element) || !project) return
      event.preventDefault()
      setTarget({ project: project as ProjectId, anchor })
    }
    document.addEventListener(ASKED, ask)
    return () => document.removeEventListener(ASKED, ask)
  }, [])
  return (
    <TrustCard
      engine={engine}
      projects={projects}
      target={target}
      putsOff
      onClose={() => setTarget(undefined)}
    />
  )
}

/**
 * The card that trusts a Project after it was added (#4008): what trust
 * gives its Agents, a line each, what works without it, and Trust. A
 * Project trusted only as nothing marked it foreign is said to be trusted
 * here, and the card names it by what that does: it gives its Agents the
 * Person's GitHub token and ssh-agent, or the ssh-agent alone where the
 * fence does not hold. Only this click trusts it; Not now, where a Task's
 * line or mode asked, puts that line off on this device; Cancel, Esc or a
 * click elsewhere leaves it as it is.
 */
export function TrustCard({
  engine,
  projects,
  target,
  align = "start",
  putsOff = false,
  onClose,
}: {
  engine: Engine
  projects: readonly ProjectSummary[]
  target: Trusting | undefined
  /** It was asked by what Not now puts off, a Task's line or its mode:
   * Not now, not Cancel. */
  putsOff?: boolean
  /** Which of the anchor's edges it lines up with: a row's start, or a
   * button's end at the right of a Pane. */
  align?: "start" | "end"
  onClose: () => void
}) {
  const project = projects.find((one) => one.id === target?.project)
  const shown = target !== undefined && project !== undefined
  return (
    <Popover open={shown} onOpenChange={(open) => !open && onClose()}>
      {target && project && (
        <PopoverContent anchor={target.anchor} align={align} sideOffset={6}>
          <Card
            key={project.id}
            engine={engine}
            project={project}
            putsOff={putsOff}
            onClose={onClose}
          />
        </PopoverContent>
      )}
    </Popover>
  )
}

function Card({
  engine,
  project,
  putsOff,
  onClose,
}: {
  engine: Engine
  project: ProjectSummary
  putsOff: boolean
  onClose: () => void
}) {
  // What it names now, as Add Project would find it.
  const read = useRead(
    useCallback(
      () => engine.call("projects.foreign", { folder: project.folder }),
      [engine, project.folder]
    )
  )
  // The instructions it came with, which trust gives its Agents only once
  // they were shown here.
  const waits = project.instructions_wait === true
  const came = useRead(
    useMemo(
      () =>
        waits
          ? () => engine.call("projects.instructions", { project: project.id })
          : null,
      [engine, project.id, waits]
    )
  )
  const shown = came.state === "ready" ? came.value : undefined
  const { busy, problem, act } = useAct()
  const given = givenBySaying(useFence(engine)?.fence === "holds")
  const trust = async () => {
    if (await act(() => trustProject(engine, project.id, true, shown)))
      onClose()
  }
  return (
    <>
      <div className="flex items-center gap-2">
        <ProjectSign project={project} />
        <PopoverTitle className="min-w-0 break-words">
          {project.trusted
            ? `Give ${project.name}'s Agents ${given}?`
            : `Trust ${project.name}?`}
        </PopoverTitle>
      </div>
      {project.trusted ? (
        <>
          <PopoverDescription>
            Say you trust it, and its Agents get {given} from their next turn
            {waits ? ", and:" : "."}
          </PopoverDescription>
          {waits && <CameLine came={came} />}
        </>
      ) : (
        <>
          <PopoverDescription className="text-foreground">
            Trust it if you know its code. Then its Agents, from their next
            turn:
          </PopoverDescription>
          {waits && <CameLine came={came} />}
          <ul aria-label="What trust gives" className="flex flex-col gap-2">
            {givesOf(loadsOf(read), given).map(({ icon, title, about }) => {
              const Icon = GIVES_ICON[icon]
              return (
                <li key={icon} className="flex items-start gap-2">
                  <Icon className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
                  <span className="flex min-w-0 flex-col">
                    <span className="text-meta font-medium">{title}</span>
                    <span className="text-meta text-muted-foreground">
                      {about}
                    </span>
                  </span>
                </li>
              )
            })}
          </ul>
          {WITHOUT.map((line) => (
            <p key={line} className="text-meta text-muted-foreground">
              {line}
            </p>
          ))}
        </>
      )}
      {problem && (
        <p role="alert" className="text-meta text-destructive">
          {problem}
        </p>
      )}
      <div className="mt-1 flex justify-end gap-2">
        {project.trusted || !putsOff ? (
          <Button size="sm" variant="outline" onClick={onClose}>
            Cancel
          </Button>
        ) : (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => {
              notNow(project.id)
              onClose()
            }}
          >
            Not now
          </Button>
        )}
        <Button
          size="sm"
          disabled={busy || (waits && came.state === "loading")}
          onClick={() => void trust()}
        >
          {project.trusted ? "Trust" : `Trust ${project.name}`}
        </Button>
      </div>
    </>
  )
}

/** The card's line of the instructions it came with, and the words; or why
 * they could not be read, and then trust leaves them waiting. */
function CameLine({ came }: { came: Read<string> }) {
  return (
    <div className="flex items-start gap-2">
      <FileTextIcon className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <span className="text-meta font-medium">{READS_WORDS}</span>
        {came.state === "refused" ? (
          <span className="text-meta text-destructive">
            {came.refusal.message}
          </span>
        ) : (
          came.state === "ready" && <Came words={came.value} />
        )}
      </div>
    </div>
  )
}

/** What waits to load, as the trust card's first line says it: the names
 * the engine found, that it has none yet, or why it could not look. */
function loadsOf(read: Read<Foreign>): string {
  if (read.state === "refused") return `${UNSEEN} ${read.refusal.message}`
  if (read.state !== "ready") return "Looking in its folder…"
  const waits = askedOf(read.value).waits
  return waits.length > 0
    ? waits.map((one) => one.name).join(" · ")
    : NOTHING_YET
}
