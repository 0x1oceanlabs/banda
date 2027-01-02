import { useState } from "react"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import { openOutside, outsideHint } from "@banda/ui/lib/links"
import { ExternalLinkIcon } from "lucide-react"
import type { devicePrompt, loginOutput } from "./login-output"

/** A code the provider asks for in a browser. Never send it to the CLI.
 * Mount once per login so a retry has its own visibility choice. */
export function DeviceLogin({
  output,
  prompt,
  machine,
}: {
  output: ReturnType<typeof loginOutput>
  prompt: ReturnType<typeof devicePrompt>
  machine?: string
}) {
  const [hidden, setHidden] = useState(false)
  const toggle = (
    <Button
      size="xs"
      variant="outline"
      aria-label={hidden ? "Show sign-in code" : "Hide sign-in code"}
      onClick={() => setHidden(!hidden)}
    >
      {hidden ? "Show" : "Hide"}
    </Button>
  )
  if (!output.text.trim())
    return (
      <p role="status" className="text-ui text-muted-foreground">
        Waiting for the sign-in instructions…
      </p>
    )
  if (!prompt)
    return (
      <div className="flex min-w-0 flex-col gap-2">
        <div className="flex items-center justify-between gap-2 text-ui">
          Sign-in instructions{toggle}
        </div>
        {!hidden && (
          <pre
            aria-label="Sign-in output"
            className="max-h-48 overflow-auto rounded-control border p-3 text-meta [overflow-wrap:anywhere] whitespace-pre-wrap select-text"
          >
            {output.text}
          </pre>
        )}
      </div>
    )
  const { code, link, host } = prompt
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <div className="flex items-center justify-between gap-2 text-meta text-muted-foreground">
        <span>Device code</span>
        <span>Don’t share this code</span>
      </div>
      <div className="flex items-center gap-2 rounded-control bg-foreground/5 p-3">
        <code className="min-w-0 flex-1 font-mono text-ui font-medium tracking-wide break-all select-text">
          {hidden ? "••••-••••" : code}
        </code>
        {!hidden && <CopyButton text={code} label="Copy device code" />}
        {toggle}
      </div>
      <Button
        className="h-auto min-h-8 whitespace-normal"
        title={outsideHint(hidden ? link.replaceAll(code, "••••-••••") : link)}
        onClick={() => openOutside(link)}
      >
        <span className="min-w-0 [overflow-wrap:anywhere]">
          Open sign-in page · {host}
        </span>
        <ExternalLinkIcon />
      </Button>
      <p role="status" className="text-meta text-muted-foreground">
        Waiting for confirmation{machine && ` on ${machine}`}…
      </p>
    </div>
  )
}
