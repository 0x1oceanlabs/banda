/**
 * Which `$` opens a formula (#2409). remark-math takes any two in a
 * paragraph for one, so `$(whoami) $HOME` and "$5, not $10" were drawn as
 * math. Here one opens where it starts a word and ends where it closes
 * one, near to how pandoc reads it; any other is a `$`, and what follows
 * it is read as Markdown. `$$` is remark-math's as it was.
 */

/** What a tokenizer of micromark is called with, as far as it is used:
 * a character's code, under 0 for a line's end or a tab, null at the end. */
type Code = number | null
type State = (code: Code) => State | undefined
type Effects = {
  enter(type: string): void
  exit(type: string): void
  consume(code: Code): void
  check(construct: object, ok: State, nok: State): State
}

const DOLLAR = 36
const BACKTICK = 96
const is = (shape: RegExp, code: Code) =>
  code !== null && code > 0 && shape.test(String.fromCharCode(code))
const space = (code: Code) => code === null || !is(/\S/, code)

/** Whether the `$` between `before` and `after` ends a formula: `$n$th`
 * does, the second of `$HOME $PATH`, `$5,$10`, `$a/$b` does not. */
const ends = (before: Code, after: Code) =>
  !space(before) &&
  !is(/[A-Z0-9_({$]/, after) &&
  (!is(/[a-z]/, after) || is(/[\w)}]/, before))

/** Looks from after a `$` whether a formula stands there. */
const formula = {
  partial: true,
  tokenize(effects: Effects, ok: State, nok: State): State {
    let before: Code = null
    const next = (code: Code, then: State) => {
      const type = code !== null && code < -2 ? "lineEnding" : "data"
      effects.enter(type)
      effects.consume(code)
      effects.exit(type)
      return then
    }
    const within: State = (code) => {
      // Code in it is no formula's: the `$` before is the prose's own.
      if (code === null || code === BACKTICK) return nok(code)
      if (code === DOLLAR)
        return next(code, (after) =>
          ends(before, after) ? ok(after) : nok(after)
        )
      before = code
      return next(code, within)
    }
    return (code) => (space(code) ? nok(code) : within(code))
  },
}

/** A `$` that opens no formula, as a plain character. */
const plain = {
  name: "plainDollar",
  tokenize(
    this: { previous: Code },
    effects: Effects,
    ok: State,
    nok: State
  ): State {
    const { previous } = this
    return (code) => {
      // Of `$$`, which is remark-math's.
      if (previous === DOLLAR) return nok(code)
      effects.enter("data")
      effects.consume(code)
      effects.exit("data")
      return (after) => {
        if (after === DOLLAR) return nok(after)
        if (is(/\w/, previous)) return ok(after)
        return effects.check(formula, nok, ok)(after)
      }
    }
  },
}

/** A remark step, used after remark-math: the last to name a character
 * is asked about it first. */
export function plainDollars(this: unknown) {
  const { data } = this as { data(): { micromarkExtensions?: object[] } }
  const held = data.call(this)
  ;(held.micromarkExtensions ??= []).push({ text: { [DOLLAR]: plain } })
}
