/**
 * What PDF.js calls that its build for older browsers does not bring
 * (#5545). It goes before PDF.js, in the page and in its worker.
 */

/** `Promise.withResolvers`, which Safari has from 17.4 alone. */
const promises: PromiseConstructor & { withResolvers?: unknown } = Promise
promises.withResolvers ??= () => {
  let resolve, reject
  const promise = new Promise((resolved, rejected) => {
    resolve = resolved
    reject = rejected
  })
  return { promise, resolve, reject }
}

/** `for await` over a stream, as Find reads a page's words. */
const streams: { [Symbol.asyncIterator]?: unknown } = ReadableStream.prototype
streams[Symbol.asyncIterator] ??= async function* (this: ReadableStream) {
  const reader = this.getReader()
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return
      yield value
    }
  } finally {
    // Left early, it ends the stream, as the browser's own does; at its
    // end this does nothing.
    await reader.cancel()
    reader.releaseLock()
  }
}

/** A buffer cut to `length`, as the worker sends a page's fonts, which
 * Safari has from 17.4 alone. This one copies, and the old stays; it only
 * cuts, as that is all PDF.js asks. */
const buffers: ArrayBuffer & { transferToFixedLength?: unknown } =
  ArrayBuffer.prototype
buffers.transferToFixedLength ??= function (
  this: ArrayBuffer,
  length?: number
) {
  return this.slice(0, length)
}
