import type { Engine, ProjectId } from "@banda/contract"
import type { Image } from "@banda/contract/agents"
import { expect, test, vi } from "vitest"
import { asBrought, carry, isBrought, keptIn } from "./carry"

// A data URL as the page makes one, with no FileReader in Node.
vi.mock("@banda/ui/lib/files", () => ({
  base64Of: (url: string) => url.slice(url.indexOf(",") + 1),
  dataUrl: async (file: Blob) =>
    `data:${file.type};base64,${Buffer.from(await file.arrayBuffer()).toString("base64")}`,
}))

const from = "p1" as ProjectId
const to = "p2" as ProjectId

test("the files of a message that are its Project's own are those kept in its data", () => {
  const own = "/d/projects/p1/files/F1/notes.md"
  const windows = "C:\\d\\projects\\p1\\files\\F2\\a.txt"
  const text = `Read @${own}, @src/a.ts and @/d/projects/p9/files/F3/b.md\n@${windows} @${own}`
  expect(keptIn(text, from)).toEqual([own, windows])
  expect(keptIn("nothing here", from)).toEqual([])
})

test("a picture is read where it is and attached where it goes; one that cannot be read is named, and nothing is told of the rest", async () => {
  const image = { id: "i1", mime: "image/png", size: 3, name: "shot.png" }
  const call = vi.fn((method: string) =>
    method === "agents.image"
      ? Promise.resolve({ mime: "image/png", data: btoa("png") })
      : Promise.reject(new Error("no"))
  )
  const command = vi.fn(() => Promise.resolve({ ...image, id: "i2" }))
  const engine = {
    call,
    command,
    in: () => engine,
  } as unknown as Engine
  const images = [image as unknown as Image]
  const go = () =>
    carry(
      { text: "Look", images },
      { engine, project: from },
      { engine, project: to }
    )
  expect(await go()).toEqual({
    files: {},
    images: { i1: { ...image, id: "i2" } },
  })
  expect(command).toHaveBeenCalledWith(
    "agents.attach",
    { mime: "image/png", name: "shot.png", data: btoa("png") },
    to
  )
  call.mockImplementation(() => Promise.reject(new Error("gone")))
  vi.spyOn(console, "warn").mockImplementation(() => {})
  await expect(go()).rejects.toMatchObject({ named: "shot.png" })
})

test("what a draft had is named as it is there, in the words as they are by then; a file that joined since is not brought yet", () => {
  const own = (name: string) => `/d/projects/p1/files/F1/${name}`
  const image = (id: string) => ({ id, mime: "image/png", size: 3 }) as Image
  const brought = {
    files: { [own("a.md")]: "/d/projects/p2/files/F2/a.md" },
    images: { i1: image("i2") },
  }
  const has = {
    text: `Read @${own("a.md")}, then go on`,
    images: [image("i1")],
  }
  expect(isBrought(has, from, brought)).toBe(true)
  expect(asBrought(has, brought)).toEqual({
    text: "Read @/d/projects/p2/files/F2/a.md, then go on",
    images: [image("i2")],
  })
  const more = { ...has, images: [image("i1"), image("i3")] }
  expect(isBrought(more, from, brought)).toBe(false)
  const file = { ...has, text: `${has.text} @${own("b.md")}` }
  expect(isBrought(file, from, brought)).toBe(false)
})
