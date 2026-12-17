/**
 * Which `$` opens a formula (#2409). remark-math takes any two in a
 * paragraph for one, so `$(whoami) $HOME` and "$5, not $10" were drawn as
 * math. Here the two of shell text and of prices are plain characters,
 * and what follows them is read as Markdown; every other pair, and `$$`,
 * is remark-math's as it was.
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
type Context = { events: [string, { type: string }][] }

const DOLLAR = 36
const charOf = (code: Code) =>
  code === null ? "" : code < 0 ? " " : String.fromCharCode(code)

/** Whether the `$` around `within` are no formula's, with `after` the
 * character that follows the second. What TeX may be stays a formula:
 * `$n$th`, `$k$NN`, `$f$(x)`. */
function isProse(within: string, after: string): boolean {
  // `$HOME $PATH`, `a $ b`.
  if (/^\s|\s$/.test(within)) return true
  // `$5,$10`, `$5 and 10$`, `$5 a day, 10$`.
  if (/^\d/.test(within) && /\d/.test(after)) return true
  if (/^[\d.,]+\s+([a-z]{2}|a\s)/i.test(within)) return true
  // `$HOME/a:$PATH`, `"$a" "$b"`, `$dir/$1`: the second opens a name after
  // what joins two.
  if (/[/:=,.;|"'-]$/.test(within) && /[\w({?@#!*]/.test(after)) return true
  // `$foo$bar`, `$(pwd)$b`, `${a}$b`.
  return (
    /[a-z_({]/i.test(after) &&
    /^([a-z_]{3}|[A-Z]{2})|^\([a-z]{2}.*\)$|^\{.*\}$/.test(within)
  )
}

/** Looks from after a `$` whether a formula stands there. */
const formula = {
  partial: true,
  tokenize(effects: Effects, ok: State, nok: State): State {
    let within = ""
    const next = (code: Code, then: State) => {
      const type = code !== null && code < -2 ? "lineEnding" : "data"
      effects.enter(type)
      effects.consume(code)
      effects.exit(type)
      return then
    }
    const read: State = (code) => {
      if (code === null) return nok(code)
      if (code === DOLLAR)
        return next(code, (after) =>
          isProse(within, charOf(after)) ? nok(after) : ok(after)
        )
      within += charOf(code)
      return next(code, read)
    }
    return read
  },
}

/** A `$` that opens no formula, as a plain character. */
const plainDollar = {
  name: "plainDollar",
  // Not the second of `$$`, as remark-math's own; one after `\$` may be.
  previous(this: Context, code: Code) {
    return code !== DOLLAR || this.events.at(-1)?.[1].type === "characterEscape"
  },
  tokenize(effects: Effects, ok: State, nok: State): State {
    return (code) => {
      effects.enter("data")
      effects.consume(code)
      effects.exit("data")
      return (after) =>
        after === DOLLAR ? nok(after) : effects.check(formula, nok, ok)(after)
    }
  },
}

/** A remark step, used after remark-math: the last to name a character
 * is asked about it first. */
export function plainDollars(this: unknown) {
  const { data } = this as { data(): { micromarkExtensions?: object[] } }
  const held = data.call(this)
  ;(held.micromarkExtensions ??= []).push({ text: { [DOLLAR]: plainDollar } })
}
