/**
 * Git's rows in a Thread's details card (ADR 0034, decision 4), as T3
 * Code's: the branch with how far it is ahead and behind, the git button,
 * and Changes `· N files +N −M`, what a commit would take, new files too,
 * which opens the Diff on Uncommitted; none when nothing is uncommitted.
 * One Initialize Git row instead when the Project's folder is no
 * repository, and why git will not read it when it is one git refuses.
 * They follow `git.watch`. In the new window they are the section Changes
 * (`DetailsSection`), whose sum is what is not committed, or how a run of
 * git's goes while it is folded (#3822).
 */
import {
  type DetailsProps,
  DetailsRow,
  DetailsSection,
  SectionFold,
} from "@banda/ui/components/thread-details"
import type { Filler } from "@banda/ui/slots"
import { DiffCounts } from "@banda/ui/components/diff"
import type { ProjectId } from "@banda/contract"
import { useAct } from "@banda/ui/hooks/use-act"
import {
  type ReactNode,
  useContext,
  useEffect,
  useSyncExternalStore,
} from "react"
import { paneOf } from "@banda/ui/pane"
import { FileDiffIcon, GitBranchPlusIcon } from "lucide-react"
import { Spinner } from "@banda/ui/components/spinner"
import { BranchPicker, PICKER } from "./BranchPicker"
import { hearRun, runOf } from "./chain"
import { diffPane } from "./DiffPane"
import { GitButton } from "./GitButton"
import { CHANGES, type Scope } from "./scope"
import { filesOf, useGitStatus } from "./status"
import { GitAlert } from "./GitAlert"
import { showDetails } from "./ended"

function GitRows({
  engine,
  project,
  thread,
  copy,
  harness,
  open: openPane,
  opening,
  opened,
}: DetailsProps) {
  const status = useGitStatus(engine, project)
  const init = useAct()
  const fold = useContext(SectionFold)
  const asked = opening === PICKER
  const open = !fold || fold.open || asked
  // Drawn while the card shows them: how a run ends, the card says itself.
  useEffect(
    () => (open ? showDetails(project, thread) : undefined),
    [project, thread, open]
  )
  if (!status) return null
  // A repository git will not read, as another user's: why, and no
  // Initialize Git, which would make another inside it.
  if (status.problem)
    return (
      <DetailsSection name="Changes">
        <GitAlert quiet className="px-2 py-1">
          {status.problem}
        </GitAlert>
      </DetailsSection>
    )
  if (!status.repo)
    return (
      <DetailsSection name="Changes" sum="not in Git">
        <DetailsRow
          icon={<GitBranchPlusIcon />}
          disabled={init.busy}
          onClick={() =>
            void init.act(
              () => engine.call("git.init", {}, { project }),
              "Initialize Git"
            )
          }
        >
          {init.busy ? "Initializing…" : "Initialize Git"}
        </DetailsRow>
        {init.problem && (
          <GitAlert className="px-2 pb-1">{init.problem}</GitAlert>
        )}
      </DetailsSection>
    )
  const changed = status.files.length > 0
  const files = filesOf(status.files.length)
  const branch = status.branch ?? "Detached HEAD"
  // None for a new picture or a rename, which change no line.
  const counts = (status.added > 0 || status.removed > 0) && (
    <DiffCounts added={status.added} removed={status.removed} />
  )
  return (
    <DetailsSection
      name="Changes"
      asked={asked}
      sum={
        <Sum project={project} open={open}>
          {changed ? (
            counts || files
          ) : (
            <>
              {/* Open, its first row names the branch. */}
              {!open && (
                <span className="truncate" title={branch}>
                  {branch}
                </span>
              )}
              <span className="shrink-0">{!open && " · "}no changes</span>
            </>
          )}
        </Sum>
      }
    >
      <BranchPicker
        engine={engine}
        project={project}
        thread={thread}
        status={status}
        asked={asked}
        onOpened={opened}
      />
      <GitButton
        engine={engine}
        project={project}
        thread={thread}
        harness={harness}
        status={status}
      />
      {changed && (
        <DetailsRow
          icon={<FileDiffIcon />}
          className="group/row"
          title="Open the Diff on what is not committed yet"
          end={fold ? DIFF : counts}
          onClick={() => openPane(diffOn({ kind: "uncommitted" }, copy))}
        >
          {fold ? (
            files
          ) : (
            <>
              Changes
              <span className="text-muted-foreground">
                {" · "}
                {files}
              </span>
            </>
          )}
        </DetailsRow>
      )}
    </DetailsSection>
  )
}

/** What the row of changes leads to, said under the pointer. */
const DIFF = (
  <span className="text-meta text-muted-foreground opacity-0 transition-opacity duration-(--dur-fast) group-hover/row:opacity-100 group-focus-visible/row:opacity-100 motion-reduce:transition-none">
    Diff
  </span>
)

/** The section's sum: `children`, or while it is folded over a run of
 * git's, that it runs or failed. */
function Sum({
  project,
  open,
  children,
}: {
  project: ProjectId
  open: boolean
  children: ReactNode
}) {
  const now = useSyncExternalStore(
    (hear) => hearRun(project, hear),
    () => runOf(project)
  )
  if (!open && now.is === "running")
    return (
      <>
        <Spinner className="size-3" />
        <span className="truncate" title={now.label}>
          {now.label}
        </span>
      </>
    )
  if (!open && now.is === "failed")
    return (
      <span className="truncate text-destructive" title={now.message}>
        {now.message}
      </span>
    )
  return children
}

/** The Diff on `scope`: the branch's changes for Alt+D, what a commit
 * would take for the Changes row. */
export const diffOn = (scope: Scope = CHANGES, copy?: string) =>
  paneOf(diffPane, { scope, file: null, ...(copy !== undefined && { copy }) })

/** Git's rows in Threads' Slot `thread.details`. */
export const gitDetails: Filler<"thread.details"> = {
  id: "git.branch",
  slot: "thread.details",
  Fill: GitRows,
}
