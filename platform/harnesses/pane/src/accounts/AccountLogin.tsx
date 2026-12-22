/** The engine owns sign-in, including when Settings has no Project (ADR 0103). */
import { useCallback, useEffect, useEffectEvent, useState } from "react"
import type { Engine } from "@banda/contract"
import type { AccountWay, LoginStatus } from "@banda/contract/harnesses"
import { Button } from "@banda/ui/components/button"
import { CopyButton } from "@banda/ui/components/copy-button"
import { DeviceLogin } from "./DeviceLogin"
import { loginOutput, deviceInstructions, devicePrompt } from "./login-output"
import { Input } from "@banda/ui/components/input"
import { Spinner } from "@banda/ui/components/spinner"
import { useRead } from "@banda/ui/hooks/use-read"
import { problem } from "@banda/ui/lib/words"
import { Problem } from "./SignIn"
import { ReadBy } from "./ReadBy"

export function AccountLogin({
  engine,
  harness,
  needed,
  on,
  onRunning,
  onSignedIn,
}: {
  engine: Engine
  harness: string
  /** A turn failed for want of it: its ways show even where the Harness
   * says it is signed in, as with a token it no longer takes. */
  needed?: boolean
  /** The machine it runs on, when this window is another's: only its
   * ways that work from this computer show (ADR 0186, decision 1). */
  on?: string
  onRunning?: (running: boolean) => void
  /** Once a sign-in here ended well: a Task's turn goes again. */
  onSignedIn?: () => void
}) {
  // The latest, so a Thread drawn again does not open the watch again.
  const signedIn = useEffectEvent(() => onSignedIn?.())
  const [round, setRound] = useState(0)
  const [job, setJob] = useState<LoginStatus>()
  const [busy, setBusy] = useState(false)
  const [reply, setReply] = useState("")
  const [refused, setRefused] = useState<string>()
  const [notice, setNotice] = useState<string>()
  const read = useRead(
    useCallback(
      () => engine.call("harnesses.account_status", { harness }),
      // eslint-disable-next-line react-hooks/exhaustive-deps -- Check again starts a fresh read
      [engine, harness, round]
    )
  )
  // The one this card started, or one that ran before it came, as
  // after a reload: it is watched on, and a Task's turn goes again. On
  // another machine, one by a way that works only there stays its own.
  const status = read.state === "ready" ? read.value : undefined
  // An older engine does not say which work from another computer.
  const worksHere = (way: AccountWay) =>
    on === undefined || way.anywhere !== false
  const running = status?.login
  const runningBy = status?.ways.find((way) => way.id === running?.way)
  const theirs = runningBy !== undefined && !worksHere(runningBy)
  const login = job?.login ?? (theirs ? undefined : running?.login)
  // What it says comes by its watch, the first of it at once.
  const output = loginOutput(job?.output ?? "")
  useEffect(
    () => onRunning?.(busy || login !== undefined),
    [busy, login, onRunning]
  )
  // The engine runs the sign-in to its end and finishes it; the window
  // only watches it (ADR 0108, decision 5).
  useEffect(() => {
    if (!login) return
    let first = true
    return engine.stream(
      undefined,
      "harnesses.login_watch",
      { login },
      (next) => {
        // Watched again after a broken watch: its problem is gone.
        if (first) setRefused(undefined)
        first = false
        if (!next.done) return setJob(next)
        setJob(undefined)
        if (next.succeeded) signedIn()
        setNotice(
          next.succeeded
            ? "Sign-in finished. Checking the account…"
            : "Sign-in ended without completing. You can try again."
        )
        setRound((n) => n + 1)
      },
      (refusal, error) => {
        if (!refusal && !error) return
        // The engine runs on with it: Check again says how it ended.
        setRefused(refusal?.message ?? problem(error))
        setJob(undefined)
        setRound((n) => n + 1)
      }
    )
  }, [engine, login])
  const act = async (run: () => Promise<void>) => {
    setBusy(true)
    setRefused(undefined)
    try {
      await run()
    } catch (error) {
      setRefused(problem(error))
    } finally {
      setBusy(false)
    }
  }
  const start = (way: string) =>
    void act(async () => {
      setNotice(undefined)
      setJob(await engine.call("harnesses.login_account", { harness, way }))
    })
  const who = status?.signed_in_as
  // Its ways, where a sign-in is wanted: not signed in, or a turn needs it.
  const offer = needed || !who?.signed_in
  const ways = offer ? status?.ways.filter(worksHere) : undefined
  const none = status?.ways.length === 0
  return (
    <div className="flex min-w-0 flex-col gap-3">
      {read.state === "loading" && (
        <span className="flex items-center gap-2">
          <Spinner /> Checking account…
        </span>
      )}
      {read.state === "refused" && <Problem>{read.refusal.message}</Problem>}
      {who?.signed_in && (
        <p role="status">
          Signed in · {[who.label, who.email].filter(Boolean).join(" · ")}
        </p>
      )}
      {notice && offer && (
        <p role="status" className="text-ui text-muted-foreground">
          {notice}
        </p>
      )}
      {(login || !!ways?.length) && <ReadBy engine={engine} what="sign-in" />}
      {login ? (
        <>
          {job?.device_login ? (
            <>
              <p className="text-ui text-muted-foreground">
                {deviceInstructions}
              </p>
              <DeviceLogin
                key={login}
                output={output}
                prompt={devicePrompt(output)}
                machine={on}
              />
            </>
          ) : !job ? (
            <p role="status">Waiting for the sign-in instructions…</p>
          ) : (
            <>
              <p className="text-ui text-muted-foreground">
                Complete the provider’s sign-in below. You can open its
                verification link on another computer.
              </p>
              <pre
                aria-label="Sign-in output"
                className="max-h-48 overflow-auto rounded-control border p-3 text-meta [overflow-wrap:anywhere] whitespace-pre-wrap select-text"
              >
                {output.text || "Waiting for the sign-in instructions…"}
              </pre>
              {output.links.map((link) => (
                <div key={link} className="flex items-center gap-2 text-ui">
                  <span>Sign-in link · {new URL(link).hostname}</span>
                  <CopyButton text={link} label="Copy sign-in link" />
                </div>
              ))}
              <form
                className="flex gap-2"
                onSubmit={(event) => {
                  event.preventDefault()
                  if (!reply || busy) return
                  void act(async () => {
                    await engine.call("harnesses.login_input", {
                      login,
                      text: `${reply}\n`,
                    })
                    setReply("")
                  })
                }}
              >
                <Input
                  aria-label="Reply to sign-in"
                  placeholder="Confirmation code or reply"
                  value={reply}
                  autoComplete="off"
                  onChange={(event) => setReply(event.target.value)}
                />
                <Button type="submit" disabled={busy || !reply}>
                  Send
                </Button>
              </form>
            </>
          )}
          <Button
            variant="outline"
            disabled={busy}
            onClick={() =>
              void act(async () => {
                await engine.call("harnesses.login_cancel", { login })
              })
            }
          >
            Cancel sign-in
          </Button>
        </>
      ) : (
        <>
          {theirs ? (
            <p className="text-ui text-muted-foreground">
              A sign-in runs on {on}: finish it there, then check again.
            </p>
          ) : ways?.length === 0 ? (
            <p className="text-ui text-muted-foreground">
              {none || on === undefined
                ? "It has no sign-in to run here: its key is changed in Settings."
                : `Its sign-in works on ${on} alone: sign in there.`}
            </p>
          ) : (
            ways && (
              <div className="flex flex-wrap gap-2">
                {ways.map((way) => (
                  <Button
                    key={way.id}
                    disabled={busy}
                    onClick={() => start(way.id)}
                  >
                    {way.name}
                  </Button>
                ))}
              </div>
            )
          )}
          <Button
            variant="ghost"
            disabled={busy || read.state === "loading"}
            onClick={() => {
              setNotice(undefined)
              setRound((n) => n + 1)
            }}
          >
            Check sign-in again
          </Button>
        </>
      )}
      {refused && <Problem>{refused}</Problem>}
    </div>
  )
}
