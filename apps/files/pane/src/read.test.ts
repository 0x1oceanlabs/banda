import { type Engine, type ProjectId, Refused } from "@banda/contract"
import { expect, test } from "vitest"
import { draftKey, draftOf, holdDraft } from "./draft"
import { followed, statNow } from "./read"

const project = "p1" as ProjectId
const old = "/scratch/x/a.md"

/** An engine whose `files.stat` answers `stat`, or is refused, and that
 * locates `old` at `now`. */
function engineOf(stat: () => unknown, now?: string) {
  const call = async (method: string) => {
    if (method === "files.stat") return stat()
    if (method === "files.locate")
      return now
        ? [
            {
              asked: old,
              file: now,
              relative: "a.md",
              inside: true,
              moved: true,
            },
          ]
        : []
    return []
  }
  const engine = { call, in: () => engine }
  return engine as unknown as Engine
}
const outside = () => {
  throw new Refused({ code: "forbidden", message: "outside" })
}

test("a file gone from where its Project's folder was says where it is now, to who is refused there too (#5466)", async () => {
  const now = "/Shop/a.md"
  for (const stat of [() => [null, null], outside])
    expect(
      await statNow(engineOf(stat, now), project, old, undefined)
    ).toMatchObject({ state: "gone", now })
})

test("a file that moved nowhere is gone, and one refused stays refused", async () => {
  const gone = await statNow(
    engineOf(() => [null, null]),
    project,
    old,
    undefined
  )
  expect(gone).toMatchObject({ state: "gone", now: undefined })
  await expect(
    statNow(engineOf(outside), project, old, undefined)
  ).rejects.toBeInstanceOf(Refused)
})

test("a file named from the folder is gone where it is not, and moved nowhere", async () => {
  const gone = () => [null, null]
  expect(
    await statNow(engineOf(gone, "/Shop/a.md"), project, "a.md", undefined)
  ).toMatchObject({ state: "gone", now: undefined })
})

test("a file's draft goes with it where it moved, and with no other file (#5466)", async () => {
  const [was, now] = [draftKey(project, old), draftKey(project, "/Shop/a.md")]
  const [draft, release] = holdDraft(was, () => new Promise(() => {}))
  const engine = (now?: string) => engineOf(() => [null, null], now)
  await followed(engine("/Shop/a.md"), project, "/Shop/b.md")
  await followed(engine(), project, "/Shop/a.md")
  // One in the folder as it is has not moved: the engine is not asked.
  await followed(engine("/Shop/a.md"), project, "/Shop/a.md", "/scratch")
  expect([draftOf(was), draftOf(now)]).toEqual([draft, undefined])
  await followed(engine("/Shop/a.md"), project, "/Shop/a.md")
  expect(draftOf(now)).toBe(draft)
  release()
})
