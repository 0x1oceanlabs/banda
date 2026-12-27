/**
 * A Project's trust in the window's words (ADR 0083, decision 5; ADR
 * 0084, decision 13): why a folder looks foreign, as Add Project asks
 * about it, and what of it waits until the Person trusts it. Plain data,
 * so the menu, the sidebar and the settings only draw it.
 */
import type { Foreign } from "@banda/contract"

/** What the engine finds that is a folder, which a path shows with its
 * slash. */
const FOLDERS = [".claude", ".codex", ".devcontainer"]

/** What a Harness loads from a folder, by the name the engine finds, and
 * what it holds for it. */
const LOADED: Record<string, string> = {
  ".claude": "Claude Code's settings and hooks",
  ".codex": "Codex's settings",
  ".mcp.json": "MCP servers",
}

/** What a folder holds that waits for trust, a row of the list: a folder
 * of settings, or a file of MCP servers. */
export type Waiting = { name: string; holds: string; kind: "folder" | "file" }

/** Why a folder looks foreign, as the question shows it. */
export type Asked = {
  /** The quiet line over the question: where the code comes from, and
   * what it has; none when the folder does not look foreign. */
  line?: string
  /** Whether the line says where the code comes from, or only what the
   * folder has. */
  from: boolean
  /** What its Harnesses load only once it is trusted. */
  waits: Waiting[]
  /** It was cloned from a URL: running it isolated will be on (ADR 0084,
   * decision 13). */
  cloned: boolean
}

/** Why `foreign` says a folder looks foreign, in the question's words. */
export function askedOf(foreign: Foreign): Asked {
  const from: string[] = []
  const has: string[] = []
  const waits: Waiting[] = []
  let cloned = false
  for (const why of foreign.why)
    switch (why.kind) {
      case "cloned":
        cloned = true
        from.push(`Cloned from ${why.from}`)
        break
      case "remote":
        from.push(
          `its remote ${why.remote} is ${why.at}, whose owner is not you`
        )
        break
      case "holds": {
        const folder = FOLDERS.includes(why.name)
        const name = folder ? `${why.name}/` : why.name
        has.push(name)
        const holds = LOADED[why.name]
        if (holds) waits.push({ name, holds, kind: folder ? "folder" : "file" })
      }
    }
  const said = from.length > 0
  if (has.length > 0) from.push(`it has ${spoken(has)}`)
  const line = from.join(" · ")
  return {
    ...(line && { line: line[0].toUpperCase() + line.slice(1) }),
    from: said,
    waits,
    cloned,
  }
}

/** Names as a sentence says them: "a, b and c". */
function spoken(names: readonly string[]): string {
  return names.length < 2
    ? names.join("")
    : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`
}

/** What Add Project asks of a folder that looks foreign. */
export const ASK = "Code you didn't write?"

/** What the question says waits, over the list of it. */
export const ASK_ABOUT =
  "Until you trust it, Claude Code and Codex here read only your own settings. These wait:"

/** What the card says when the engine could not look in the folder, so
 * it lists nothing; why follows. */
export const UNSEEN = "Banda couldn't look in its folder."

/** What waits in a Project that holds none of it yet. */
export const NOTHING_YET =
  "Its own .claude/, .codex/ and .mcp.json, once it has them."

/** What the trust card says trust gives a Project's Agents, from their
 * next turn, a line each (#4008): what its Harnesses load (`loads`, the
 * names that wait), that they reach GitHub as the Person does (ADR 0083),
 * and that they manage as the Person does (ADR 0162). */
export function givesOf(
  loads: string,
  given: string
): { icon: "settings" | "github" | "manage"; title: string; about: string }[] {
  return [
    {
      icon: "settings",
      title: "Load its own settings, hooks and MCP servers",
      about: loads,
    },
    {
      icon: "github",
      title: "Push and open pull requests",
      about: `with ${given}`,
    },
    {
      icon: "manage",
      title: "Manage Tasks and Projects, as you do",
      about: "archive, move and rename Tasks; change their settings",
    },
  ]
}

/** What the trust card says works without trust, and where it is taken
 * back (#4008). */
export const WITHOUT = [
  "Without it they still read and change its files, with your own settings.",
  "Stop trusting it any time, in Project settings.",
] as const

/** What trusting a Project also gives its Agents (ADR 0083): only a
 * Project the Person said they trust does, as they add it or later. */
export const GITHUB_AND_SSH =
  "Its Agents also get your GitHub token and ssh-agent."

/** The question's two answers, Not yet first, as Enter takes it. */
export const ANSWERS = {
  notYet: {
    title: "Not yet",
    about: "Add it now. Trust it later in Project settings.",
  },
  trust: {
    title: "Trust",
    about: `Its settings, hooks and MCP servers load. ${GITHUB_AND_SSH}`,
  },
} as const

/** One of the question's answers. */
export type Answer = { readonly title: string; readonly about: string }

/** The same answers, as a Project restored from its file asks them. */
export const RESTORED: Record<keyof typeof ANSWERS, Answer> = {
  notYet: {
    title: "Not yet",
    about: "Restore it now. Trust it later in Project settings.",
  },
  trust: {
    title: "Trust",
    about: `Restore it, and its settings, hooks and MCP servers load. ${GITHUB_AND_SSH}`,
  },
}

/** The same answer of one restored with instructions, which its Agents
 * read once it is trusted (ADR 0165, decision 5). */
export const RESTORED_WITH_WORDS: Answer = {
  title: RESTORED.trust.title,
  about: `Restore it, and its instructions, settings, hooks and MCP servers load. ${GITHUB_AND_SSH}`,
}

/** What a restore's last step says over the instructions it comes with. */
export const CAME_WITH_WORDS =
  "It came with instructions for its Agents. Until you trust it, they don't read them:"

/** What the trust card says of them, over the words. */
export const READS_WORDS = "Read the instructions it came with"

/** What a Project's settings say under the instructions it came with,
 * while they wait: what trust would give is said where it is not given. */
export function wordsWait(trusted: boolean): string {
  return trusted
    ? "They came with the Project. Change them, or use them as they are."
    : "They came with the Project. Trust it, change them, or use them as they are."
}

/** Running a Project isolated, which is not built yet (ADR 0084). */
export const ISOLATED = {
  title: "Run it isolated",
  about: "Agents, terminals and its scripts run in a container.",
  cloned: "On for a clone from a URL.",
  /** As the Project's settings say it. */
  setting: "Isolated",
  settingAbout:
    "Agents, terminals and this Project's scripts run in a container. Your files stay where they are.",
}

/** What saying they trust a Project gives its Agents (ADR 0083): where
 * the fence holds, the Person's GitHub token and ssh-agent; elsewhere the
 * ssh-agent, as `gh` reaches the token there itself. */
export function givenBySaying(fenced: boolean): string {
  return fenced ? "your GitHub token and ssh-agent" : "your ssh-agent"
}

/** What the Project's settings say of its trust: whether it is trusted,
 * and whether the Person said so, which gives its Agents what
 * `givenBySaying` says, fence or none (`fenced`). */
export function trustAbout(
  project: { trusted: boolean; trust_said?: boolean },
  fenced: boolean
): string {
  if (!project.trusted)
    return "Not trusted. Claude Code and Codex read only your own settings here; its .claude/, .codex/ and .mcp.json wait."
  const loads =
    "Trusted. Claude Code and Codex load its own settings, hooks and MCP servers, from their next turn."
  const given = givenBySaying(fenced)
  return project.trust_said
    ? `${loads} Its Agents also get ${given}.`
    : `Trusted, as nothing marked it foreign: its settings, hooks and MCP servers load. Its Agents get ${given} once you say you trust it.`
}

/** Whether a trusted Project's settings offer to say it is trusted: until
 * the Person said so, fence or none, as an Agent gets their ssh-agent only
 * then. */
export function offersSaying(project: {
  trusted: boolean
  trust_said?: boolean
}): boolean {
  return project.trusted && !project.trust_said
}
