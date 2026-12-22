// The dialog and its plain Markdown link offer the same prompts.
export const prompts = [
  {
    label: "Just me",
    text: `Should I install Banda? Start with the strongest reason I might want to skip it.

Ask me what I want to do, which computers and agents I use, and what must stay private. Check https://banda.so and the current stable release at https://github.com/0x1oceanlabs/banda/releases/latest. Read the README and relevant docs at that release tag.

Explain what runs where, what my AI provider might receive, and what I keep if I switch agents. Cite sources, give the version and flag anything you can’t verify. If it fits, suggest one small experiment with sample files.

Use only public sources and my answers. Don’t inspect my computer, request secrets, install anything or change settings.`,
  },
  {
    label: "My team",
    text: `Should our team use Banda on a shared server? Start with the strongest reason we might want to skip it.

Ask about team size, operating systems, provider sign-ins and data rules. Check https://banda.so and https://github.com/0x1oceanlabs/banda/releases/latest. Read the README and docs/team-server.md at that release tag.

Explain who can connect, whose AI account runs each task and what could leave the server. Cite the release and sources. Separate blockers from unknowns. If it fits, propose a small pilot with test data, success checks and a way to undo it.

Use only public sources and our answers. Don’t inspect systems, request secrets, install anything or change settings.`,
  },
]

export const promptFile =
  [
    "# Ask your agent",
    "Copy one prompt into the agent you use.",
    ...prompts.map(({ label, text }) => "## " + label + "\n\n" + text),
  ].join("\n\n") + "\n"
