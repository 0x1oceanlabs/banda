/**
 * The Projects section (ADR 0026, decision 5), in T3 Code's words: a
 * Project's name, whether it comes first, whether the Person trusts it
 * (ADR 0083, decision 5), whether it is hidden, and its removal. They are
 * the engine's, not a file's, so the section calls the engine, and tells
 * the window a Project changed: the engine of the machine picked under
 * "Settings for", whose Projects these are. Archived Projects show only
 * here, where they can come back.
 */
import { useCallback, useState } from "react"
import {
  WORDS_MOST,
  type Engine,
  type ProjectSummary,
  type UpdateProject,
} from "@banda/contract"
import { Button } from "@banda/ui/components/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@banda/ui/components/select"
import { Empty, EmptyTitle } from "@banda/ui/components/empty"
import { Spinner } from "@banda/ui/components/spinner"
import { Switch } from "@banda/ui/components/switch"
import { useAct } from "@banda/ui/hooks/use-act"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { useRead } from "@banda/ui/hooks/use-read"
import { useFence } from "@banda/ui/hooks/use-status"
import { ProjectSign } from "@banda/ui/components/project-sign"
import {
  folderGone,
  findSign,
  removeProject,
  trustProject,
  updateProject,
} from "@banda/ui/lib/projects"
import { cn } from "@banda/ui/lib/utils"
import { useSlot } from "@banda/ui/slots"
import type { Runs } from "@banda/ui/pane"
import {
  BadgeCheckIcon,
  BoxIcon,
  CircleDashedIcon,
  FolderOpenIcon,
  FolderSearchIcon,
  PauseIcon,
  Trash2Icon,
} from "lucide-react"
import { LOCATE } from "../menu/menu"
import { AsideRow } from "../safe/AsideRow"
import { BackUpGroup } from "./BackUp"
import { RemoveProjectDialog, type Removing, removingOf } from "./RemoveProject"
import type { SectionProps } from "@banda/ui/settings"
import { Group, RowFrame, Rows } from "@banda/ui/components/setting-row"
import { Field, Lines } from "./SettingRow"
import { SignField, signAbout } from "./SignField"
import { notNow } from "@banda/ui/lib/not-now"
import { TRUST } from "./names"
import { Soon, TrustCard, type Trusting } from "../trust/TrustCard"
import { ISOLATED, offersSaying, trustAbout, wordsWait } from "../trust/trust"

/** `engine`: of the machine whose Projects it shows; `lit`: the Project a
 * link names, `projects/<id>`, or a row of it, `projects/<id>.trust`. */
type Props = Pick<SectionProps, "engine" | "there" | "lit" | "run" | "runs">

/** The Projects, and the workspaces set aside while some are (ADR 0039):
 * those are this window's, so they show with this machine's Projects. */
export function ProjectsSettings(props: Props) {
  return (
    <>
      {props.there === undefined && <AsideRow engine={props.engine} />}
      <Project {...props} />
    </>
  )
}

function Project({ engine, lit, run, runs }: Props) {
  // Every Project, the archived too, as the window's other lists read them.
  const { listed } = useProjects(engine)
  // The Project picked here, until a link names another.
  const [pick, setPick] = useState<{ lit?: string; id: string }>()
  const picked = pick && pick.lit === lit ? pick.id : lit?.split(".")[0]
  const { busy, problem, act } = useAct()
  const [removing, setRemoving] = useState<Removing>()
  // The Project whose trust a card by its button asks about.
  const [trusting, setTrusting] = useState<Trusting>()
  // Only trust the Person said gives a Project's Agents their ssh-agent,
  // and where the fence holds their GitHub token (ADR 0083).
  const fenced = useFence(engine)?.fence === "holds"
  // The Apps' rows of a Project, after its trust and isolation.
  const rows = useSlot("project.settings")

  if (listed.state === "loading") return <Spinner />
  if (listed.state === "refused")
    return <p className="text-ui text-destructive">{listed.refusal.message}</p>
  const projects = listed.value
  const project = projects.find((one) => one.id === picked) ?? projects[0]
  if (!project)
    return (
      <Empty>
        <EmptyTitle>No Projects yet</EmptyTitle>
      </Empty>
    )

  // Trusted only as nothing marked it foreign, as a Project of the
  // Person's own folder is: saying so here gives its Agents the ssh-agent,
  // and the GitHub token where the fence holds (ADR 0083).
  const saying = offersSaying(project)
  const change = (how: Omit<UpdateProject, "project">) =>
    act(() => updateProject(engine, { project: project.id, ...how }))
  // The Threads that go with it are the agents module's.
  const ask = async () => setRemoving(await removingOf(engine, project))
  // Locate picks the folder with this device's picker, which sees no
  // other machine's disk: the router says so, in its words.
  // One that did not open shows its folder, there, as its card does.
  const gone = folderGone(project)
  const reach: { action: string; args: Record<string, string> } = gone
    ? { action: "projects.locate", args: { project: project.id } }
    : { action: "file.outside", args: { file: project.folder } }
  const reaches: Runs = (project.missing &&
    runs?.(reach.action, reach.args)) || { runs: true }

  return (
    <>
      <div className="flex items-center gap-3 px-3">
        <span className="text-ui font-medium">Project</span>
        <Select
          value={project.id}
          onValueChange={(id) => setPick({ lit, id: id as string })}
        >
          <SelectTrigger aria-label="Project" className="min-w-48">
            <SelectValue>
              {(id: string) => nameOf(projects.find((one) => one.id === id))}
            </SelectValue>
          </SelectTrigger>
          <SelectContent>
            {projects.map((one) => (
              <SelectItem key={one.id} value={one.id}>
                <ProjectSign project={one} size={14} />
                {nameOf(one)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <span
          className={cn(
            "min-w-0 truncate font-mono text-meta text-muted-foreground",
            gone && "text-attention line-through"
          )}
          title={project.folder}
        >
          {project.folder}
        </span>
      </div>
      {problem && (
        <p role="alert" className="text-meta text-destructive">
          {problem}
        </p>
      )}
      <Rows>
        {project.missing && (
          <RowFrame
            dataKey="folder"
            title={gone ? "Folder is missing" : "Did not open"}
            about={
              project.closed ??
              "Its Tasks open again once you locate the folder its work is in now."
            }
          >
            {reaches.runs ? (
              <Button
                size="sm"
                variant="outline"
                onClick={() => run?.(reach.action, reach.args)}
              >
                {gone ? <FolderSearchIcon /> : <FolderOpenIcon />}
                {gone ? LOCATE : "Open folder"}
              </Button>
            ) : (
              <span className="text-meta text-muted-foreground">
                {reaches.why}
              </span>
            )}
          </RowFrame>
        )}
        <RowFrame
          dataKey="name"
          title="Name"
          about="The Project's name in the sidebar and the Project pickers."
        >
          <Field
            label="Project name"
            value={project.name}
            onCommit={(name) => change({ name: name.trim() })}
          />
        </RowFrame>
        <RowFrame dataKey="sign" title="Sign" about={signAbout(project)}>
          <SignField
            key={project.id}
            project={project}
            busy={busy}
            onPick={(sign) => change({ sign })}
            onFindAgain={() => void act(() => findSign(engine, project.id))}
          />
        </RowFrame>
        <RowFrame
          dataKey="pin"
          title="Pin"
          about="Pinned Projects come first in Project pickers."
        >
          <Switch
            label="Pin Project"
            on={project.pinned}
            onChange={(pinned) => change({ pinned })}
          />
        </RowFrame>
        {!project.scratch && (
          <>
            <RowFrame
              dataKey="starts-in-copy"
              title="New Tasks"
              about="Each starts in a copy of the folder and works apart: you look at its changes, then take them or drop them. Needs git here, for now; you can still choose for one Task as you start it."
            >
              <Switch
                label="Start new Tasks in a copy"
                on={project.starts_in_copy === true}
                onChange={(starts_in_copy) => change({ starts_in_copy })}
              />
            </RowFrame>
            <RowFrame
              dataKey={TRUST.key(project.id)}
              title={
                <span className="flex items-center gap-2">
                  {project.trusted ? (
                    <BadgeCheckIcon className="size-4 text-muted-foreground" />
                  ) : (
                    <CircleDashedIcon className="size-4 text-muted-foreground" />
                  )}
                  {TRUST.title}
                </span>
              }
              about={trustAbout(project, fenced)}
            >
              <span className="flex items-center gap-2">
                {(!project.trusted || saying) && (
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={(event) =>
                      setTrusting({
                        project: project.id,
                        anchor: event.currentTarget,
                      })
                    }
                  >
                    {project.trusted ? "Say you trust it…" : "Trust…"}
                  </Button>
                )}
                {project.trusted && (
                  <Button
                    size="sm"
                    variant={saying ? "ghost" : "outline"}
                    // Its word ends where the switches do.
                    className={cn(saying && "-mr-3")}
                    disabled={busy}
                    // Taken back here, it asks nothing in the sidebar.
                    onClick={() => {
                      notNow(project.id)
                      void act(() => trustProject(engine, project.id, false))
                    }}
                  >
                    Stop trusting
                  </Button>
                )}
              </span>
            </RowFrame>
            <RowFrame
              dataKey="isolated"
              title={
                <span className="flex items-center gap-2 text-muted-foreground">
                  <BoxIcon className="size-4" />
                  {ISOLATED.setting}
                  <Soon />
                </span>
              }
              about={ISOLATED.settingAbout}
            >
              <Switch label={ISOLATED.setting} on={false} disabled />
            </RowFrame>
            {rows.map(({ id, Fill }) => (
              // One of its own per Project: what it said of another goes.
              <Fill
                key={`${id}:${project.id}`}
                engine={engine}
                project={project.id}
              />
            ))}
            <RowFrame
              dataKey="instructions"
              title={WORDS}
              about="Its Agents read them after yours. For what you say of this Project without writing into its folder; its own CLAUDE.md or AGENTS.md still counts."
              wide
            >
              <Words
                key={project.id}
                engine={engine}
                project={project}
                busy={busy}
                onCommit={(instructions) => change({ instructions })}
              />
            </RowFrame>
          </>
        )}
        <RowFrame
          dataKey="archive"
          title="Archive"
          about={
            project.archived
              ? "Hidden from Project pickers. Tasks and files are kept."
              : "Hides the Project from Project pickers. Tasks and files are kept."
          }
        >
          <Button
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() => change({ archived: !project.archived })}
          >
            {project.archived ? "Unarchive" : "Archive"}
          </Button>
        </RowFrame>
      </Rows>
      {!project.scratch && (
        // One of its own per Project: what it said of another goes.
        <BackUpGroup key={project.id} engine={engine} project={project} />
      )}
      <Group title="Danger">
        <RowFrame
          dataKey="remove"
          title="Remove Project"
          about="Deletes the Project entry and its Tasks. Files on disk are not touched."
        >
          <Button
            size="sm"
            variant="destructive"
            disabled={busy}
            onClick={() => void ask()}
          >
            <Trash2Icon />
            Remove Project
          </Button>
        </RowFrame>
      </Group>
      <TrustCard
        engine={engine}
        projects={projects}
        target={trusting}
        align="end"
        onClose={() => setTrusting(undefined)}
      />
      <RemoveProjectDialog
        removing={removing}
        onClose={() => setRemoving(undefined)}
        onRemove={(removed) => {
          setRemoving(undefined)
          void act(() => removeProject(engine, removed))
        }}
      />
    </>
  )
}

/** The row of a Project's words, and their field's name. */
const WORDS = "Instructions"

/** A Project's words to its Agents (ADR 0165, decision 5), read apart:
 * its summary, which every list carries, has them not. */
function Words({
  engine,
  project,
  busy,
  onCommit,
}: {
  engine: Engine
  project: ProjectSummary
  busy: boolean
  onCommit: (instructions: string) => void
}) {
  const read = useCallback(
    () => engine.call("projects.instructions", { project: project.id }),
    [engine, project.id]
  )
  const words = useRead(read)
  if (words.state === "loading") return <Spinner />
  if (words.state === "refused")
    return <p className="text-meta text-destructive">{words.refusal.message}</p>
  return (
    // A Project picked anew reads its words again, and the field goes
    // while it does.
    <Lines
      label={WORDS}
      shown={words.value}
      most={WORDS_MOST}
      placeholder="Nothing yet. As: “The client's repo: never push to main, open a PR to their fork.”"
      onCommit={onCommit}
      under={(text, over) =>
        project.instructions_wait && (
          <div className="flex items-center gap-2">
            <PauseIcon className="size-3.5 shrink-0 text-muted-foreground" />
            <span className="min-w-0 flex-1 text-meta text-muted-foreground">
              <span className="font-medium text-foreground">
                Its Agents don't read these yet.
              </span>{" "}
              {wordsWait(project.trusted)}
            </span>
            <Button
              size="sm"
              variant="outline"
              disabled={busy || over}
              onClick={() => onCommit(text)}
            >
              Use them
            </Button>
          </div>
        )
      }
    />
  )
}

/** A Project's name in the picker; an archived one says so. */
function nameOf(project: ProjectSummary | undefined): string {
  if (!project) return ""
  return project.archived ? `${project.name} (archived)` : project.name
}
