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
import { DeviceLogin } from "../DeviceLogin"
import { loginOutput, devicePrompt } from "../login-output"
import { HISTORY, headOf, rowOf } from "./setup"

export function SetupSheet({
  engine,
  account,
  setup,
  open,
  onOpenChange,
  done,
  onTry,
  note,
}: {
  engine: Engine
  /** The entry it sets up, for its emblem. */
  account: EmblemOf
  setup: Setup
  open: boolean
  onOpenChange: (open: boolean) => void
  note?: string
  onTry?: () => void
  /** What the button says once it is ready. */
  done?: string
}) {
  const output = loginOutput(setup.output)
  const device = setup.login && setup.device_login
  const prompt = device ? devicePrompt(output) : undefined
  const details = device
    ? prompt
      ? output.text.replaceAll(prompt.code, "••••-••••")
      : ""
    : output.text
  const harness = setup.harness
  return (
    <Sheet
      icon={<Emblem of={account} className="size-6" />}
      head={headOf(setup)}
      setup={setup}
      output={details}
      open={open}
      onOpenChange={onOpenChange}
      start={rowOf(setup).button ?? "Set up"}
      onStart={() =>
        setup.sign_in_unknown
          ? engine.call("harnesses.setup", { harness })
          : engine.call("harnesses.setup_start", { harness })
      }
      onStop={() => engine.call("harnesses.setup_cancel", { harness })}
      done={done}
      alone={HISTORY}
      foot={setup.login ? "Banda never sees your password." : note}
    >
      {(act, busy) =>
        setup.sign_in_unknown && !setup.running && onTry ? (
          <Button variant="outline" disabled={busy} onClick={onTry}>
            Try this Agent anyway
          </Button>
        ) : device ? (
          <DeviceLogin key={setup.login} output={output} prompt={prompt} />
        ) : (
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
