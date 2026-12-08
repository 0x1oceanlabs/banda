/**
 * Asks about one thing at a time for whoever draws it, the things asked
 * about together sent in one call: all of a reply's paths at once (ADR
 * 0063, decision 2), and all of its bare references (ADR 0154, decision
 * 1).
 */

/** How long a thing with no answer is taken at its word, in ms, where
 * asking again is cheap. */
const AGAIN = 10_000

/** At most this many go in one call. */
const BATCH = 200

/** `ask` for one key: each key's answer where `ask` gives them in the
 * keys' order, null for one with none. An answer is kept, a key with none
 * is asked about again after `again` ms, and a call that fails answers
 * none of its keys. */
export function together<Answer>(
  ask: (keys: string[]) => Promise<Array<Answer | null>>,
  again = AGAIN
): (key: string) => Promise<Answer | null> {
  const known = new Map<string, Promise<Answer | null>>()
  let waiting: Array<{ key: string; settle: (answer: Answer | null) => void }> =
    []
  const send = () => {
    const keys = waiting
    waiting = []
    for (let from = 0; from < keys.length; from += BATCH) {
      const batch = keys.slice(from, from + BATCH)
      ask(batch.map((one) => one.key)).then(
        (answers) =>
          batch.forEach((one, at) => one.settle(answers[at] ?? null)),
        () => batch.forEach((one) => one.settle(null))
      )
    }
  }
  return (key) => {
    const was = known.get(key)
    if (was) return was
    const answer = new Promise<Answer | null>((settle) => {
      if (waiting.length === 0) setTimeout(send)
      waiting.push({ key, settle })
    })
    known.set(key, answer)
    void answer.then((found) => {
      if (found === null) setTimeout(() => known.delete(key), again)
    })
    return answer
  }
}
