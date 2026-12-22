export const repo = "https://github.com/0x1oceanlabs/banda"
export const latest = repo + "/releases/latest"
// Link to the snapshot we checked. The latest release can move independently.
export const stable = "v0.5693.0"
export const guide = (path: string) => repo + "/blob/" + stable + "/" + path
export const pages = {
  "/": {
    title: "Banda — Open-source workspace for AI agents",
    description:
      "Use Claude Code, Codex or any ACP agent on your computers. Try a handoff, check the data path and decide whether to install Banda.",
  },
  "/workspace/": {
    title: "Banda workspace tour — Tasks, Panes and Inbox",
    description:
      "See how to follow multiple agents, respond to a waiting Task and open files, a browser or a terminal beside a conversation.",
  },
  "/agents/": {
    title: "Switch between Claude Code, Codex and ACP agents in Banda",
    description:
      "Learn which parts of a Task follow you when you change agents and which provider may receive the next request.",
  },
  "/machines/": {
    title: "Run AI agents on a remote computer with Banda",
    description:
      "Choose a Project on another machine and keep work there while you disconnect your laptop. Review connection and availability requirements.",
  },
  "/teams/": {
    title: "Banda for teams — Shared Linux server setup and limits",
    description:
      "Check whether a shared server fits your team. Review member access, shared provider sign-ins, operating systems and a sample pilot.",
  },
  "/data/": {
    title: "Banda data flow — Project files, agents and sharing",
    description:
      "Trace local files, Task history, requests to AI providers and optional usage reports from the Banda desktop app.",
  },
  "/docs/": {
    title: "Banda documentation — Setup and guides",
    description:
      "Install Banda, create a first Task, connect an ACP agent or evaluate a team server. Find the architecture and App development guides.",
  },
  "/docs/first-task/": {
    title: "Your first Banda Task — Make a personal homepage",
    description:
      "Build an offline HTML page in a new Project. Check the result and try a second agent in the same Task.",
  },
  "/docs/acp/": {
    title: "Add an ACP agent to Banda",
    description:
      "Connect an Agent Client Protocol integration and verify the first reply in an empty Project.",
  },
  "/install/": {
    title: "Install Banda on macOS, Linux or Windows",
    description:
      "Check desktop compatibility, installation caveats and the separate setup for a Linux server.",
  },
  "/why/": {
    title: "Why Banda — Let’s keep computers personal",
    description:
      "A short note on why choosing your agents, machines and collaborators matters.",
  },
  "/for-agents/": {
    title: "Evaluate Banda with your AI agent",
    description:
      "Get evaluation prompts for an individual or team. Check compatibility, privacy, access and provider requirements against public sources.",
  },
} as const
