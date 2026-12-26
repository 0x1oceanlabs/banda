/**
 * A signal that ends a fetch after `ms`, or as `stop` does if that comes
 * first: `AbortSignal.timeout` and `AbortSignal.any`, which Safari has
 * from 16 and from 17.4 alone (#4118, #4182).
 */
export function within(ms: number, stop?: AbortSignal): AbortSignal {
  const ending = new AbortController()
  const stopped = () => {
    clearTimeout(timer)
    ending.abort(stop?.reason)
  }
  const timer = setTimeout(() => {
    // `stop` may live on, as a long copy's does over its every piece.
    stop?.removeEventListener("abort", stopped)
    ending.abort(new DOMException("signal timed out", "TimeoutError"))
  }, ms)
  if (stop?.aborted) stopped()
  else stop?.addEventListener("abort", stopped, { once: true })
  return ending.signal
}
