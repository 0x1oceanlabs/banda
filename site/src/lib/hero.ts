// The Thread in the painting's bubble: an Agent asks, the Person answers,
// it works, it is done; the lead of the gang takes each state as it
// goes. It plays only while the painting is in sight.
import { setState } from "./gang"
import { reduced, whileVisible } from "./mark"
import type { GangState } from "./paint"

const TONE: Record<GangState, string> = {
  calm: "var(--gang-calm)",
  working: "var(--gang-working)",
  asks: "var(--gang-asks)",
  failed: "var(--gang-failed)",
  done: "var(--gang-done)",
  woke: "var(--gang-woke)",
  later: "var(--gang-later)",
}

export function playBubble(canvas: HTMLElement) {
  const $ = (name: string) =>
    canvas.querySelector<HTMLElement>(`[data-say-${name}]`)!
  const lines = $("lines")
  const msg = $("msg")
  const dot = $("dot")
  const you = $("you")
  const answer = $("answer")
  const lead = canvas.querySelector<HTMLElement>(".lead > .ch")!

  // The painting already shows the first exchange without JavaScript.
  const steps: {
    state: GangState
    msg: string
    answer?: string
    ms: number
  }[] = [
    {
      state: "asks",
      msg: msg.textContent.trim(),
      answer: answer.textContent,
      ms: 4800,
    },
    {
      state: "asks",
      msg: "Separate Codex logins on that server?",
      answer: "Yes, one each.",
      ms: 5100,
    },
    { state: "working", msg: "Checking the team setup guide…", ms: 2200 },
    // docs/team-server.md, step 6. Revisit when members can sign in separately.
    {
      state: "done",
      msg: "I’d wait. Everyone on that server uses one login.",
      ms: 5100,
    },
  ]

  let step = 0
  let timers: number[] = []
  const later = (fn: () => void, ms: number) =>
    timers.push(window.setTimeout(fn, ms))

  function show(i: number) {
    const s = steps[i]
    lines.classList.add("fade")
    later(() => {
      msg.textContent = s.msg
      dot.style.background = TONE[s.state]
      dot.style.borderRadius = s.state === "working" ? "50%" : "2px"
      lines.classList.remove("fade")
      you.classList.remove("on")
      if (s.answer) {
        answer.textContent = s.answer
        later(() => you.classList.add("on"), 2600)
      }
      setState(lead, s.state)
    }, 280)
    later(() => show((step = (i + 1) % steps.length)), s.ms)
  }

  if (reduced) return
  whileVisible(
    canvas,
    () =>
      later(() => show((step = (step + 1) % steps.length)), steps[step]!.ms),
    () => {
      timers.forEach(clearTimeout)
      timers = []
    }
  )
}
