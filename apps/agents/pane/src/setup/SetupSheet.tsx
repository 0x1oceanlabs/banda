/**
 * A Harness's setup in the setups' one sheet (ADR 0140, decisions 6 to
 * 8; `@banda/ui/components/setup-sheet`): the Harness's own of it are its
 * emblem, its words, its calls, and the reply its sign-in may ask for.
 */
import { useState } from "react"
import type { Engine } from "@banda/contract"
import type { Setup } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import { Emblem, type EmblemOf } from "@banda/ui/components/emblem"
import { Input } from "@banda/ui/components/input"
import { SetupSheet as Sheet } from "@banda/ui/components/setup-sheet"
import { loginOutput } from "../settings/login-output"
import { headOf, rowOf } from "./setup"

export function SetupSheet({
  engine,
  account,
  setup,
  open,
  onOpenChange,
  done,
}: {
  engine: Engine
  /** The entry it sets up, for its emblem. */
  account: EmblemOf
  setup: Setup
  open: boolean
  onOpenChange: (open: boolean) => void
  /** What the button says once it is ready. */
  done?: string
}) {
  const output = loginOutput(setup.output)
  const harness = setup.harness
  const gitLeft = setup.steps[0]?.state !== "done" && !setup.running
  return (
    <Sheet
      icon={<Emblem of={account} className="size-6" />}
      head={headOf(setup)}
      setup={setup}
      output={output.text}
      open={open}
      onOpenChange={onOpenChange}
      start={rowOf(setup).button ?? "Set up"}
      onStart={() => engine.call("harnesses.setup_start", { harness })}
      onStop={() => engine.call("harnesses.setup_cancel", { harness })}
      done={done}
      foot={
        setup.login
          ? "Banda never sees your password."
          : gitLeft && !setup.ready
            ? "Your system asks once to allow Git’s installer."
            : undefined
      }
    >
      {(act, busy) =>
        setup.login && (
          <SignInReply
            links={output.links}
            busy={busy}
            onReply={(text) =>
              act(() =>
                engine.call("harnesses.login_input", {
                  login: setup.login!,
                  text: `${text}\n`,
                })
              )
            }
          />
        )
      }
    </Sheet>
  )
}

/** What a sign-in may ask of the Person besides their browser: its link,
 * to open on another computer, and the code its page shows. */
function SignInReply({
  links,
  busy,
  onReply,
}: {
  links: readonly string[]
  busy: boolean
  onReply: (text: string) => Promise<boolean>
}) {
  const [reply, setReply] = useState("")
  return (
    <div className="flex flex-col gap-2">
      {links.map((link) => (
        <div key={link} className="flex items-center gap-2 text-meta">
          <span className="text-muted-foreground">
            Sign-in link · {new URL(link).hostname}
          </span>
          <CopyButton text={link} label="Copy sign-in link" />
        </div>
      ))}
      <form
        className="flex gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          if (!reply || busy) return
          void onReply(reply).then((sent) => sent && setReply(""))
        }}
      >
        <Input
          aria-label="Reply to sign-in"
          placeholder="A code, if its page shows one"
          value={reply}
          autoComplete="off"
          onChange={(event) => setReply(event.target.value)}
        />
        <Button type="submit" variant="outline" disabled={busy || !reply}>
          Send
        </Button>
      </form>
    </div>
  )
}
