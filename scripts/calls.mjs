// Where a call starts in a Bash command, for the hooks that read one
// before Claude Code runs it (`polls.mjs`, `reviewed.mjs`): what is quoted
// or a heredoc's body is words, not calls, but for a `$(…)` in double
// quotes, which runs. It has no `--hook` of its own, so an importer's
// stdin stays its own (#3546).

/**
 * Where a command starts: after a separator, a newline or a keyword, past
 * `!`, variables set for it and the wrappers that run it; a backtick
 * starts one too.
 */
export const START = String.raw`(?:^|[;&|({\x60]|\n|\b(?:do|then|else|if|elif|while|until)\s)\s*(?:!\s+)?(?:\w+=\S*\s+)*(?:(?:env|command|time|nohup|timeout\s+\S+|xargs(?:\s+-\S+)*)\s+)*`
/** gh and the flags before its command, as `-R owner/repo`. */
export const GH = String.raw`gh\s+(?:-{1,2}[\w-]+(?:[= ]\S+)?\s+)*`

/**
 * `command` with its words blanked: what is in single quotes, a heredoc's
 * body, and what is in double quotes but a `$(…)` there, which runs. Each
 * line keeps its length, and a heredoc's its lines: a call found in it is
 * at the same place in `command`.
 */
export function calls(command) {
  const lines = command.split("\n")
  const out = []
  let quote = null
  // How deep in a `$(…)` inside double quotes; 0 outside one.
  let inner = 0
  for (let at = 0; at < lines.length; at++) {
    const line = lines[at]
    let kept = ""
    for (let i = 0; i < line.length; i++) {
      const c = line[i]
      if (quote === "'") {
        if (c === "'") {
          quote = null
          kept += c
        } else kept += " "
      } else if (quote === '"' && inner === 0) {
        if (c === "\\") {
          kept += i + 1 < line.length ? "  " : " "
          i++
        } else if (c === '"') {
          quote = null
          kept += c
        } else if (c === "$" && line[i + 1] === "(") {
          inner = 1
          kept += "$("
          i++
        } else kept += " "
      } else if (quote === null && c === "\\") {
        // An escaped character is itself, never a quote's start.
        kept += line.slice(i, i + 2)
        i++
      } else {
        if (quote === '"' && c === "(") inner++
        else if (quote === '"' && c === ")") inner--
        else if (quote === null && (c === "'" || c === '"')) quote = c
        kept += c
      }
    }
    out.push(kept)
    // A heredoc's body is words, to the line that ends it: its `<<` is
    // read where it is not quoted, its name as written. The line that
    // ends it is the name alone, past tabs for `<<-`; with none, as a
    // shift in `$((x<<y))`, it is no heredoc and its lines are read.
    const from = kept.indexOf("<<")
    const heredoc =
      from >= 0 && /^<<(-?)\s*\\?(['"]?)([A-Za-z_]\w*)\2/.exec(line.slice(from))
    let close = -1
    for (let n = at + 1; heredoc && n < lines.length && close < 0; n++) {
      const next = heredoc[1] ? lines[n].replace(/^\t+/, "") : lines[n]
      if (next === heredoc[3]) close = n
    }
    if (close >= 0) {
      for (at++; at < close; at++) out.push(" ".repeat(lines[at].length))
      out.push(lines[close])
    }
  }
  return out.join("\n")
}
