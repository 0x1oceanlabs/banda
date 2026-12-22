import { agentPrompt } from "../lib/prompts"
export function GET() {
  return new Response(agentPrompt, {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  })
}
