import type { ChangeAsk, Diff, FileDiff } from "@banda/contract/git"
import { countsOf, type FileDiffMetadata } from "@banda/ui/components/code-diff"
import { allOf, hunkAsk } from "./stage"

type Side = { diff: Diff; byPath: ReadonlyMap<string, FileDiffMetadata> }
export type Part = {
  staged: boolean
  line: number
  ask: ChangeAsk
  file?: FileDiffMetadata
  hunk?: number
  description?: string
  load?: boolean
}
type Selection = {
  path: string
  parts: Part[]
  stage?: ChangeAsk
  unstage?: ChangeAsk
}

/** Both patches meet at the index. Keep Git's own boundaries and object
 * IDs on each side, even when a line has changed again since git add. */
export function selectionOf(index: Side, work: Side) {
  const files = new Map<string, Selection>()
  let selected = 0,
    left = 0
  function add({ diff, byPath }: Side, staged: boolean) {
    for (const entry of diff.files) {
      const { path } = entry
      const row: Selection = files.get(path) ?? { path, parts: [] }
      files.set(path, row)
      const whole = allOf([entry], byPath)
      if (staged) row.unstage = whole
      else row.stage = whole
      const parts = partsOf(entry, byPath.get(path), staged, whole)
      row.parts.push(...parts)
      if (staged) selected += parts.length
      else left += parts.length
    }
  }
  add(index, true)
  add(work, false)
  const rows = [...files.values()].sort((a, b) => a.path.localeCompare(b.path))
  for (const row of rows) row.parts.sort((a, b) => a.line - b.line)
  return { rows, selected, left }
}

function partsOf(
  entry: FileDiff,
  file: FileDiffMetadata | undefined,
  staged: boolean,
  whole: ChangeAsk
): Part[] {
  if (file?.hunks.length) {
    const { added, removed } = countsOf(file)
    // A patch loaded by name can itself be cut. Never offer an
    // incomplete hunk or substitute a whole file for a hunk.
    if (added !== entry.added || removed !== entry.removed)
      return [
        {
          staged,
          line: 0,
          ask: whole,
          description: "Whole file · incomplete preview",
        },
      ]
    const parts: Part[] = []
    for (const [i, hunk] of file.hunks.entries()) {
      const ask = hunkAsk(file, i)
      if (!ask)
        return [{ staged, line: 0, ask: whole, description: "Whole file only" }]
      parts.push({
        staged,
        file,
        hunk: i,
        line: staged ? hunk.additionStart : hunk.deletionStart,
        ask,
      })
    }
    return parts
  }
  return [
    {
      staged,
      line: 0,
      ask: whole,
      load: !file && !entry.binary && entry.added + entry.removed > 0,
      description: entry.binary
        ? "Binary file"
        : entry.old_path
          ? `Renamed from ${entry.old_path}`
          : entry.added + entry.removed
            ? "Whole file"
            : "File change",
    },
  ]
}
