import { prompts } from "../lib/prompts"

export function GET() {
  const sections = prompts.map(({ label, text }) => `## ${label}\n\n${text}`)
  return new Response(
    [
      "# Ask your agent",
      "Copy one prompt into the agent you use.",
      ...sections,
    ].join("\n\n") + "\n",
    { headers: { "Content-Type": "text/markdown; charset=utf-8" } }
  )
}
