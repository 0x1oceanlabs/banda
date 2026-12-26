import { beforeAll, expect, test, vi } from "vitest"

type Fills = {
  withResolvers: () => {
    promise: Promise<unknown>
    resolve: (value: unknown) => void
    reject: (why: unknown) => void
  }
}

type Cuts = { transferToFixedLength: (length: number) => ArrayBuffer }

// As a Safari before 17.4: none is there until PDF.js's fills are.
beforeAll(async () => {
  Reflect.deleteProperty(Promise, "withResolvers")
  Reflect.deleteProperty(ReadableStream.prototype, Symbol.asyncIterator)
  Reflect.deleteProperty(ArrayBuffer.prototype, "transferToFixedLength")
  await import("./pdf-fills")
})

test("a promise is given with what settles it", async () => {
  const { withResolvers } = Promise as unknown as Fills
  const kept = withResolvers()
  kept.resolve(7)
  expect(await kept.promise).toBe(7)
  const broken = withResolvers()
  broken.reject(new Error("no"))
  await expect(broken.promise).rejects.toThrow("no")
})

/** A stream of three words, and what hears that it was ended early. */
function words() {
  const cancel = vi.fn()
  const stream = new ReadableStream<string>({
    start: (to) => {
      for (const word of ["a", "b", "c"]) to.enqueue(word)
      to.close()
    },
    cancel,
  })
  return { stream, cancel }
}

test("a stream is walked to its end, and one left early is ended", async () => {
  const whole = words()
  const read: string[] = []
  for await (const word of whole.stream) read.push(word)
  expect(read).toEqual(["a", "b", "c"])
  expect(whole.cancel).not.toHaveBeenCalled()
  expect(whole.stream.locked).toBe(false)

  const early = words()
  for await (const word of early.stream) if (word === "a") break
  expect(early.cancel).toHaveBeenCalledTimes(1)
  expect(early.stream.locked).toBe(false)
})

test("a stream that breaks says so to who walks it", async () => {
  const stream = new ReadableStream({
    pull: (to) => to.error(new Error("broke")),
  })
  const read: unknown[] = []
  const walk = async () => {
    for await (const word of stream) read.push(word)
  }
  await expect(walk()).rejects.toThrow("broke")
  expect(read).toEqual([])
})

test("a buffer is cut to a length", () => {
  const { buffer } = new Uint8Array([1, 2, 3])
  const cut = (buffer as unknown as Cuts).transferToFixedLength(2)
  expect([...new Uint8Array(cut)]).toEqual([1, 2])
})
