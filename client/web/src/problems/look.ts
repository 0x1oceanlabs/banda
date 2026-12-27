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
import type { Report } from "@banda/contract/problems"
import { toast } from "@banda/ui/components/sonner"
import { openProjects } from "@banda/ui/lib/projects"
import { problem } from "@banda/ui/lib/words"

/** What `new.task@1` is given to look into a Problem: its Project, and
 * what it asks. */
export type LookInto = { project: ProjectId; ask: string }

/** How a Thread looks into Problem `fingerprint`, which the engine says
 * runs from `checkout`, if it does: in the Project that is that checkout,
 * and says so, as an Agent is not told the checkout (ADR 0234); else in
 * `machine`, the No Project of the machine that keeps it. */
export function lookInto(
  fingerprint: string,
  checkout: string | null,
  projects: readonly ProjectSummary[],
  machine: ProjectId
): LookInto {
  const look = `Look into Banda's Problem ${fingerprint}: read it with the \`problem\` tool, and follow the Banda skill's \`problems\` topic.`
  const source = openProjects(projects).find((one) => one.folder === checkout)
  if (!source) return { project: machine, ask: look }
  const here = "This Banda runs from the source in this Project's folder."
  return { project: source.id, ask: `${look} ${here}` }
}

/** What "Copy report" copies: the report's text, which holds no line of a
 * log (ADR 0234). An engine from before that ends it with the lines it
 * gives beside it, in these very words: that end is left out. Where the
 * end is not quite it, yet a log given beside begins in the text, all from
 * there on is left out, as it may be the log. */
export function reportToCopy({ text, logs }: Report): string {
  const begins = logs.map(
    ({ name }) => `\n## The last lines of ${name}\n\n\`\`\`text\n`
  )
  const end = logs
    .map(({ lines }, n) => `${begins[n]}${lines.join("\n")}\n\`\`\`\n`)
    .join("")
  if (text.endsWith(end)) return text.slice(0, text.length - end.length)
  const at = begins.map((begin) => text.indexOf(begin)).filter((n) => n >= 0)
  return at.length > 0 ? text.slice(0, Math.min(...at)) : text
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
