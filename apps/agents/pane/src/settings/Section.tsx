/**
 * The Agents section of Settings (ADR 0016, decision 7), as the agents App
 * declares it: its Harnesses' accounts on cards, which it draws itself,
 * then `agents.toml`'s rows. Settings gives it the engine of the machine
 * it shows, that machine's files through its engine (ADR 0108, decision
 * 1), and a place over the settings for the Pane a sign-in opens, a
 * terminal. The Harnesses are the machine's (ADR 0040): they show before
 * any Project.
 */
import { useMemo } from "react"
import { rowsOf } from "@banda/contract/settings"
import { Spinner } from "@banda/ui/components/spinner"
import { useProjects } from "@banda/ui/hooks/use-projects"
import { shownProjects } from "@banda/ui/lib/projects"
import type { Section, SectionProps } from "@banda/ui/settings"
import { BotIcon } from "lucide-react"
import { AgentsSettings, type SettingsFile } from "./AgentsSettings"
import { FENCE_LINK } from "./fence"

/** Where the Person's words are, as a link to the settings: Agents, the
 * row lit (ADR 0165, decision 4). */
export const WORDS_LINK = "agents/instructions"

function Agents({
  engine,
  there,
  others,
  lit,
  run,
  writer,
  reveal,
  open,
}: SectionProps) {
  // A machine's settings file, which keeps the mode the Person chooses
  // for a Harness's new Threads: only Full access chosen here counts
  // where the fence does not hold (ADR 0083).
  const files = useMemo(() => {
    const fileOf = (name: string): SettingsFile => ({
      set: (key, value) => writer.set(name, key, value),
      reset: (key) => writer.reset(name, key),
      reveal: reveal && (() => reveal(name)),
    })
    return {
      agents: fileOf("agents.toml"),
      harnesses: fileOf("harnesses.toml"),
    }
  }, [writer, reveal])
  // Any Project offers what a new Thread starts with, and runs a terminal:
  // the first, as the window's home, once there is one.
  const { listed } = useProjects(engine)
  if (listed.state === "loading") return <Spinner />
  const project =
    listed.state === "ready"
      ? shownProjects(listed.value).find((s) => !s.missing)?.id
      : undefined
  return (
    <AgentsSettings
      engine={engine}
      there={there}
      others={others}
      project={project}
      open={(pane) => project && open(pane, project)}
      harnesses={files.harnesses}
      agents={files.agents}
      lit={lit}
      onFence={() => run?.("settings.open", { link: FENCE_LINK })}
    />
  )
}

export const agentsSection: Section = {
  id: "agents",
  title: "Agents",
  icon: BotIcon,
  work: true,
  across: true,
  files: [
    {
      name: "harnesses.toml",
      drawn: true,
      found: [
        {
          ...rowsOf("harnesses.toml").find((row) => row.key === "harness")!,
          title: "Install an Agent or sign in",
          about:
            "Claude Code, Codex, Google Antigravity CLI (agy), Gemini, Grok Build, subscriptions and ACP accounts.",
        },
      ],
    },
    // The Harnesses are the cards; how limits and usage are read, and
    // Omarchy's menu, are the file's (ADR 0149).
    { name: "harnesses.toml", tables: ["limits", "usage", "omarchy"] },
    { name: "agents.toml", tables: ["start"], drawn: true },
    { name: "agents.toml", title: "Writing to an Agent" },
    // The Person's words every Agent reads (ADR 0165, decision 4).
    {
      name: "agents.toml",
      tables: ["instructions"],
      title: "What your Agents read",
    },
    // What Banda's Agents sign of what they publish: the pull requests
    // and issues they open, and their commits.
    {
      name: "agents.toml",
      tables: ["signature", "co-author"],
      title: "What your Agents publish",
    },
    // Whether Agents look at the machine's screen (ADR 0155, decision 5).
    { name: "screen.toml", title: "The screen" },
    // What opens an Arc's turn by itself, read where the Arc runs (ADR 0207).
    { name: "agents.toml", tables: ["arc"], title: "Your Arc" },
  ],
  about:
    "Set up Claude Code, Codex, Antigravity CLI (Gemini), Grok Build and other Agents across your machines.",
  Body: Agents,
}
