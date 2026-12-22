import { linkOf } from "@banda/core/react"

/** The provider's terminal text and HTTPS links, without ANSI formatting. */
export function loginOutput(output: string): { text: string; links: string[] } {
  const text = output
    // eslint-disable-next-line no-control-regex -- OSC hyperlinks and terminal titles
    .replace(/\u001b\][^\u0007\u001b]*(?:\u0007|\u001b\\)/g, "")
    // eslint-disable-next-line no-control-regex -- terminal colour and cursor controls
    .replace(/\u001b\[[0-?]*[ -/]*[@-~]/g, "")
  const links = [...new Set(text.match(/https:\/\/[^\s<>]+/g) ?? [])].filter(
    (link) => {
      try {
        return new URL(link).protocol === "https:"
      } catch {
        return false
      }
    }
  )
  return { text, links }
}

/** Only a complete, labelled device prompt gets a shortcut. A partial
 * line (even one that looks like a code) can still grow on the next read.
 * Leave ambiguous prompts as the CLI printed them. */
export function devicePrompt({ text, links }: ReturnType<typeof loginOutput>) {
  const [link] = links
  if (!link || links.length !== 1) return
  // Device codes work from any computer, without a local callback.
  const page = linkOf(link, "provider")
  if (!page || page.of || page.back) return
  const url = new URL(link)
  if (url.username || url.password || link.includes("\\")) return
  const lines = text
    .split(/\r?\n/)
    .slice(0, -1)
    .map((line) => line.trim())
  const codes: string[] = []
  let afterLabel = false
  for (const line of lines) {
    if (!line) continue
    const label =
      /^(?:\d+[.)]\s*)?(?:enter (?:this |the )?)?(?:one[- ]time|device|verification|user) code\b(?:\s*\([^)]*\))?\s*:?\s*/i.exec(
        line
      )
    const value = label ? line.slice(label[0].length) : line
    if (
      (label || afterLabel) &&
      /^(?=.{6,16}$)(?=.*[0-9-])[A-Z0-9]+(?:-[A-Z0-9]+)?$/.test(value)
    )
      codes.push(value)
    afterLabel = !!label && !value
  }
  const [code] = codes
  if (
    codes.length !== 1 ||
    !code ||
    link.includes(code) ||
    !lines.some((line) => line.endsWith(link))
  )
    return
  return { code, link, host: url.host }
}

export const deviceInstructions =
  "Open the link on this computer and enter the code on the sign-in page."
