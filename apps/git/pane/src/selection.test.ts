import { expect, test } from "vitest"
import { filesOf } from "@banda/ui/components/code-diff"
import { selectionOf } from "./selection"

const patch = `diff --git a/story b/story
index 1111111..2222222 100644
--- a/story
+++ b/story
@@ -1 +1 @@
-old
+new
`
function side(text: string) {
  const files = text
    ? [{ path: "story", binary: false, added: 1, removed: 1 }]
    : []
  const byPath = new Map(filesOf(text, "test").map((file) => [file.name, file]))
  return { diff: { files, at: 1, patch: text, truncated: false }, byPath }
}

test("a line edited again keeps both versions in index order", () => {
  const { rows, left, selected } = selectionOf(
    side(patch),
    side(
      patch
        .replace("1111111..2222222", "2222222..3333333")
        .replace("-old\n+new", "-new\n+newer")
    )
  )
  expect(rows).toHaveLength(1)
  expect([selected, left]).toEqual([1, 1])
  expect(rows[0]).toMatchObject({
    mixed: true,
    staged: false,
    action: "stage",
    ask: {
      files: ["story"],
      ids: { story: { old_id: "2222222", new_id: "3333333" } },
    },
  })
  expect(rows[0]?.parts).toMatchObject([
    {
      staged: true,
      action: "unstage",
      ask: { hunk: { old_id: "1111111", new_id: "2222222" } },
    },
    {
      staged: false,
      action: "stage",
      ask: { hunk: { old_id: "2222222", new_id: "3333333" } },
    },
  ])
})

test("a cut patch or missing IDs gets one explicit whole-file choice", () => {
  for (const cut of [true, false]) {
    const work = side(patch)
    if (cut) work.diff.files[0]!.added++
    else work.byPath.get("story")!.prevObjectId = undefined
    const { rows } = selectionOf(side(""), work)
    expect(rows[0]!.parts).toMatchObject([
      {
        description: expect.stringMatching(/^Whole file/),
        ask: { files: ["story"] },
      },
    ])
    expect(rows[0]!.parts[0]?.ask.hunk).toBeUndefined()
    expect(rows[0]!.parts[0]?.preview).toBeUndefined()
  }
})

test("a whole file and its only hunk toggle the same side of the index", () => {
  const changed = side(patch)
  const file = changed.byPath.get("story")!
  for (const staged of [false, true]) {
    const { rows } = staged
      ? selectionOf(changed, side(""))
      : selectionOf(side(""), changed)
    const row = rows[0]!
    const action = staged ? "unstage" : "stage"
    expect(row).toMatchObject({ mixed: false, staged, action })
    expect(row.ask.hunk).toBeUndefined()
    const part = row.parts[0]!
    expect(part).toMatchObject({ staged, action })
    expect(part.preview?.file).toBe(file)
    expect(part.preview?.hunk).toBe(file.hunks[0])
  }
})
