/**
 * The Agents section of Settings (ADR 0016, decision 7), as the agents App
 * declares it: its Harnesses' accounts on cards, which the harnesses
 * module draws in the slot `settings.accounts` (P5-4, #4702), then
 * `agents.toml`'s rows. Settings gives it the engine of the machine
 * it shows, that machine's files through its engine (ADR 0108, decision
 * 1), and a place over the settings for the Pane a sign-in opens, a
 * terminal. The Harnesses are the machine's (ADR 0040): they show before
 * any Project.
 */
import { rowsOf } from "@banda/contract/settings"
import type { Section, SectionProps } from "@banda/ui/settings"
import { useSlot } from "@banda/ui/slots"
import { BotIcon } from "lucide-react"
import { useUses } from "./uses"

/** Where the Person's words are, as a link to the settings: Agents, the
 * row lit (ADR 0165, decision 4). */
export const WORDS_LINK = "agents/instructions"

/** The Harnesses' accounts, which the harnesses module draws in the
 * slot `settings.accounts` (P5-4, #4702), with how much this App's
 * Threads use each. */
function Agents(props: SectionProps) {
  const uses = useUses(props.engine)
  return useSlot("settings.accounts").map(({ id, Fill }) => (
    <Fill key={id} {...props} uses={uses} />
  ))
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
