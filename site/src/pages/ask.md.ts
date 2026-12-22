import { promptFile } from "../lib/prompts"
export function GET() {
  return new Response(promptFile, {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  })
}
