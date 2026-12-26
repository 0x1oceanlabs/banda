/** The limits tests' Codex. Each entry has a private journal root in
 * the throwaway machine, even if its subscription also appears on another. */
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"

export function codexEntry(
  dir: string,
  email: string,
  used: number,
  other?: { id: string; name: string }
): string {
  const id = other?.id ?? "codex"
  const cli = join(dir, `limits-${id}`)
  writeFileSync(
    cli,
    `#!/usr/bin/env node
const lines = require("readline").createInterface({ input: process.stdin })
lines.on("line", line => {
  const { id, method } = JSON.parse(line)
  if (id === undefined) return
  const result = method === "initialize" ? {} : method === "account/read" ? {
    account: { type: "chatgpt", email: process.env.TEST_EMAIL, planType: "pro" }
  } : {
    rateLimits: { planType: "pro", primary: { usedPercent: Number(process.env.TEST_LIMIT_USED), windowDurationMins: 10080, resetsAt: Math.floor(Date.now() / 1000) + 3 * 86400 } }
  }
  process.stdout.write(JSON.stringify({ id, result }) + "\\n")
})
`,
    { mode: 0o755 }
  )
  const home = join(dir, `home-${id}`)
  // The sign-in names its subscription, as Codex's does: the same address
  // on two machines is one.
  mkdirSync(home, { recursive: true })
  const claims = Buffer.from(JSON.stringify({ email })).toString("base64url")
  const tokens = { account_id: `space-${email}`, id_token: `h.${claims}.s` }
  writeFileSync(join(home, "auth.json"), JSON.stringify({ tokens }))
  return `
[[harness]]
id = "${id}"
${other ? `name = ${JSON.stringify(other.name)}\nof = "codex"\n` : ""}cli = { program = ${JSON.stringify(cli)}, variable = "CODEX_PATH" }
env = { CODEX_HOME = ${JSON.stringify(home)}, TEST_EMAIL = "${email}", TEST_LIMIT_USED = "${used}" }
`
}
