// What a release asks of the network is asked again when the failure is one
// that passes: GitHub's own fail now and then, and a Dev waited for the next
// push (#2915) or for a hand (#5480).

/** How long before each further try, in ms. They end within two minutes, as
 * a job has five to fifteen (release.yml's `which`, due.yml). */
export const PAUSES = [10_000, 30_000, 60_000]

/** How long one request has, its answer's body too, in ms: a release's
 * largest file goes up in half a minute, and a connection that stands still
 * once held a Dev until its job was stopped (#5575). Two of these and a
 * pause fit in the ten minutes a job that publishes has. */
export const WITHIN = 180_000

/** What `ask` answers. A 5xx, a 429, a network error (fetch's TypeError) or
 * a request that ran out of time is asked again after each of `pauses`, and
 * the last is thrown; any other failure is thrown at once. `ask` is told how
 * many tries went before. */
export async function again(ask, pauses = PAUSES) {
  for (const [tries, pause] of pauses.entries()) {
    try {
      return await ask(tries)
    } catch (error) {
      const passes =
        error.status >= 500 ||
        error.status === 429 ||
        error instanceof TypeError ||
        error.name === "TimeoutError"
      if (!passes) throw error
      console.log(`::warning::${error.message}; again in ${pause} ms`)
      await new Promise((done) => setTimeout(done, pause))
    }
  }
  return ask(pauses.length)
}

/** The answer to a request for `url`, or an error which names the request by
 * `name`: with its `status` when it is not ok, a TypeError when none came
 * `within` its time. */
export async function answered(url, init, name = url, within = WITHIN) {
  const signal = AbortSignal.timeout(within)
  const response = await fetch(url, { ...init, signal }).catch((error) => {
    throw new TypeError(`${name}: ${error.cause?.message ?? error.message}`, {
      cause: error,
    })
  })
  if (response.ok) return response
  const text = await response.text()
  throw Object.assign(new Error(`${name}: ${response.status} ${text}`), {
    status: response.status,
  })
}

/** The bytes at `url`, asked for again as `again` does. */
export const bytesAt = (url, init, name, pauses, within) =>
  again(async () => {
    const answer = await answered(url, init, name, within)
    return Buffer.from(await answer.arrayBuffer())
  }, pauses)
