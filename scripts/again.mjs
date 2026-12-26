// What a release asks of the network is asked again when the failure is one
// that passes: GitHub's own fail now and then, and a Dev waited for the next
// push (#2915) or for a hand (#5480).

/** How long before each further try, in ms. They end within two minutes, as
 * a job has five to fifteen (release.yml's `which`, due.yml). */
export const PAUSES = [10_000, 30_000, 60_000]

/** What `ask` answers. A 5xx, a 429, a network error (fetch's TypeError) or
 * a signal's time that ran out is asked again after each of `pauses`, and the
 * last is thrown; any other failure is thrown at once. `ask` is told how many
 * tries went before. */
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
 * `name`: with its `status` when it is not ok, a TypeError when none came, or
 * none in the time `init`'s signal gives. */
export async function answered(url, init, name = url) {
  const response = await fetch(url, init).catch((error) => {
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
export const bytesAt = (url, init, name, pauses) =>
  again(
    async () =>
      Buffer.from(await (await answered(url, init, name)).arrayBuffer()),
    pauses
  )
