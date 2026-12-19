import type { ChangeAsk, Diff, FileDiff } from "@banda/contract/git"
import { countsOf, type FileDiffMetadata } from "@banda/ui/components/code-diff"
import { allOf, hunkAsk } from "./stage"

type Side = { diff: Diff; byPath: ReadonlyMap<string, FileDiffMetadata> }
type Toggle =
  { staged: true; action: "unstage" } | { staged: false; action: "stage" }
type Choice = Toggle & { ask: ChangeAsk }
export type HunkPreview = {
  file: FileDiffMetadata
  hunk: FileDiffMetadata["hunks"][number]
}
type Part = Choice & {
  line: number
  preview?: HunkPreview
  description?: string
  load?: boolean
}
type Selection = Choice & {
  path: string
  parts: Part[]
  mixed: boolean
}

/** Both patches meet at the index. Keep Git's own boundaries and object
 * IDs on each side, even when a line has changed again since git add. */
export function selectionOf(index: Side, work: Side) {
  const files = new Map<string, Selection>()
  let selected = 0,
    left = 0
  function add({ diff, byPath }: Side, toggle: Toggle) {
    for (const entry of diff.files) {
      const { path } = entry
      const whole: Choice = {
        ...toggle,
        ask: allOf([entry], byPath),
      }
      const parts = partsOf(entry, byPath.get(path), whole)
      // The work tree comes last. For a partially staged file its
      // request stages the remainder, leaving earlier selections intact.
      const prior = files.get(path)
      files.set(path, {
        ...whole,
        path,
        mixed: !!prior && (prior.mixed || prior.staged !== toggle.staged),
        parts: prior ? prior.parts.concat(parts) : parts,
      })
      if (toggle.staged) selected += parts.length
      else left += parts.length
    }
  }
  add(index, { staged: true, action: "unstage" })
  add(work, { staged: false, action: "stage" })
  const rows = [...files.values()].sort((a, b) => a.path.localeCompare(b.path))
  for (const row of rows) row.parts.sort((a, b) => a.line - b.line)
  return { rows, selected, left }
}

function partsOf(
  entry: FileDiff,
  file: FileDiffMetadata | undefined,
  whole: Choice
): Part[] {
  if (file?.hunks.length) {
    const { added, removed } = countsOf(file)
    // A patch loaded by name can itself be cut. Never offer an
    // incomplete hunk or substitute a whole file for a hunk.
    if (added !== entry.added || removed !== entry.removed)
      return [
        {
          ...whole,
          line: 0,
          description: "Whole file · incomplete preview",
        },
      ]
    const parts: Part[] = []
    for (const [i, hunk] of file.hunks.entries()) {
      const ask = hunkAsk(file, i)
      if (!ask) return [{ ...whole, line: 0, description: "Whole file only" }]
      parts.push({
        ...whole,
        preview: { file, hunk },
        line: whole.staged ? hunk.additionStart : hunk.deletionStart,
        ask,
      })
    }
    return parts
  }
  return [
    {
      ...whole,
      line: 0,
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
