/**
 * Looking into a Problem (ADR 0039, decision 3): a new Thread with the
 * Person's default Harness, asked to read the Problem and follow the
 * Banda skill's `problems` topic. Nothing starts by itself: it costs the
 * Person's model. When the engine runs from a checkout of Banda's source
 * and a Project is that checkout, the Thread opens there, where the topic
 * has the Agent fix it; else in that machine's No Project. A Problem is
 * read by an Agent on the machine that keeps it, the only one whose
 * `problem` tool has it, so it never starts where a New Thread would: the
 * Project in front may be another machine's.
 */
import type { Engine, ProjectId, ProjectSummary } from "@banda/contract"
import { toast } from "@banda/ui/components/sonner"
import { openProjects } from "@banda/ui/lib/projects"
import { problem } from "@banda/ui/lib/words"

/** What `new.task@1` is given to look into a Problem: its Project, and
 * what it asks. */
export type LookInto = { project: ProjectId; ask: string }

/** How a Thread looks into Problem `fingerprint`, which the engine says
 * runs from `checkout`, if it does: in the Project that is that checkout,
 * else in `machine`, the No Project of the machine that keeps it. */
export function lookInto(
  fingerprint: string,
  checkout: string | null,
  projects: readonly ProjectSummary[],
  machine: ProjectId
): LookInto {
  const ask = `Look into Banda's Problem ${fingerprint}: read it with the \`problem\` tool, and follow the Banda skill's \`problems\` topic.`
  const project =
    openProjects(projects).find((one) => one.folder === checkout)?.id ?? machine
  return { project, ask }
}

/** Looks into a Problem as it is clicked, by asking `run` for a new
 * Task: nothing is read before. `engine` is the machine's that keeps it,
 * and `machine` its No Project. What stops it, as a Problem that machine
 * does not keep, the Person reads in a toast, the engine's words. */
export function lookingInto(
  engine: Engine,
  machine: ProjectId,
  run: (verb: "new.task@1", thread: LookInto) => unknown
): (fingerprint: string) => void {
  return (fingerprint) =>
    void Promise.all([
      engine.call("problems.problem", { fingerprint }),
      engine.call("projects.list", {}),
    ]).then(
      ([report, projects]) =>
        run(
          "new.task@1",
          lookInto(fingerprint, report.checkout, projects, machine)
        ),
      (error: unknown) => toast.error(problem(error, "Look into it"))
    )
}
