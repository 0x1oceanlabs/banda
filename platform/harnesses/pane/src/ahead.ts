/**
 * The word ahead of a sign-in's end (ADR 0158, decision 3): five days
 * before the day an Account's sign-in ends, and on it, the Person is told
 * once, by the notifications module (ADR 0056). Each machine's engine
 * keeps which words it gave (`harnesses.word_ahead`), so a word is given
 * once whichever windows ask; the window only asks, now and then, and
 * tells what it is given.
 */
import type { Ending } from "@banda/contract/harnesses"
import { HOUR } from "@banda/ui/lib/words"
import type { Args, WindowApi } from "@banda/ui/module"

/** How long after the window is up it first asks: it settles first. */
const FIRST = 30_000

/** The day `ends` falls on, as the toast says it. */
const dayOf = (ends: number) =>
  new Date(ends).toLocaleDateString("en-US", { month: "long", day: "numeric" })

/** What the notifications module tells of `ending`, of the machine
 * `named` names when it is another than this one. Its button opens that
 * `machine`'s Accounts in Settings, where the Person signs in again. */
export function aheadTold(
  ending: Ending,
  now: number,
  machine: string,
  named?: string
): Args {
  const on = named ? ` on ${named}` : ""
  const title =
    ending.word === "ahead"
      ? `${ending.name}'s sign-in${on} ends on ${dayOf(ending.ends)}`
      : ending.ends <= now
        ? `${ending.name}'s sign-in${on} has ended`
        : `${ending.name}'s sign-in${on} ends today`
  return {
    key: `ahead:${named ?? ""}:${ending.account}`,
    kind: "asking",
    title,
    body: "Sign in again, or its new Tasks cannot start.",
    // Five days ahead there is time: it does not sound.
    ...(ending.word === "ahead" && { silent: true }),
    buttons: [
      {
        label: "Accounts",
        action: "settings.open",
        args: { link: "agents", machine },
      },
    ],
  }
}

/** Asks each machine the window reaches for the words its sign-ins are
 * due, and tells them; one that does not answer, as an engine from
 * before the word, is asked again next time. */
async function ask(window: WindowApi) {
  for (const machine of window.machines()) {
    if (machine.state !== "live" || !machine.machine) continue
    const engine = window.sessionOf(machine.machine)
    const due = await engine
      .command("harnesses.word_ahead", {})
      .catch(() => [] as Ending[])
    for (const ending of due)
      window.run(
        "notifications.tell",
        aheadTold(
          ending,
          Date.now(),
          machine.machine,
          machine.host && machine.named?.name
        )
      )
  }
}

/** Starts asking: soon after the window is up, then every hour. */
export function startWordAhead(window: WindowApi): () => void {
  const asking = () => void ask(window)
  const first = setTimeout(asking, FIRST)
  const every = setInterval(asking, HOUR)
  return () => {
    clearTimeout(first)
    clearInterval(every)
  }
}
