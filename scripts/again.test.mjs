import assert from "node:assert/strict"
import { createServer } from "node:http"
import { test } from "node:test"

import { bytesAt } from "./again.mjs"
import { caskIn, githubWith } from "./releases.mjs"

/** A stand-in for GitHub that gives `answers` in turn, the last one from
 * then on: a status with a body, `drop`, which ends the connection, `hang`,
 * which never answers, or `half`, which stops within its answer. */
async function standIn(t, ...answers) {
  const asked = []
  const server = createServer((request, response) => {
    const answer = answers[Math.min(asked.length, answers.length - 1)]
    asked.push(`${request.method} ${request.url}`)
    if (answer === "drop") return request.socket.destroy()
    if (answer === "hang") return
    if (answer === "half") return response.writeHead(200).write("te")
    const [status, body = ""] = answer
    response.writeHead(status).end(status === 204 ? undefined : body)
  })
  await new Promise((up) => server.listen(0, "127.0.0.1", up))
  t.after(() => {
    server.close()
    server.closeAllConnections()
  })
  return { url: `http://127.0.0.1:${server.address().port}`, asked }
}

const PAUSES = [1, 1, 1]

for (const failure of [[503], [429], "drop"])
  test(`a read that fails with ${failure} is asked again`, async (t) => {
    const { url, asked } = await standIn(t, failure, failure, [200, "text"])
    const bytes = await bytesAt(url, undefined, undefined, PAUSES)
    assert.equal(bytes.toString(), "text")
    assert.equal(asked.length, 3)
  })

test("a read that always fails ends, with its address and status", async (t) => {
  const { url, asked } = await standIn(t, [503, "no server"])
  await assert.rejects(bytesAt(url, undefined, undefined, PAUSES), {
    message: `${url}: 503 no server`,
    status: 503,
  })
  assert.equal(asked.length, 4)
})

test("a network that never answers is named by the address", async (t) => {
  const { url, asked } = await standIn(t, "drop")
  await assert.rejects(bytesAt(url, undefined, undefined, PAUSES), (error) =>
    error.message.startsWith(`${url}: `)
  )
  assert.equal(asked.length, 4)
})

test("an answer that will not change is asked for once", async (t) => {
  const { url, asked } = await standIn(t, [404], [200])
  await assert.rejects(bytesAt(url, undefined, undefined, PAUSES), {
    status: 404,
  })
  assert.equal(asked.length, 1)
})

test("a cask is read through GitHub's API, and again after a 503", async (t) => {
  const content = Buffer.from('cask "x" do\n  version "0.5.0"\n').toString(
    "base64"
  )
  const { url, asked } = await standIn(
    t,
    [503],
    [200, JSON.stringify({ content, sha: "abc" })],
    [404]
  )
  const github = githubWith("token", PAUSES)
  const at = (method, path) => github(method, path, undefined, url)
  assert.equal((await caskIn(at, "o/tap", "banda-dev")).version, "0.5.0")
  assert.deepEqual(asked, [
    "GET /repos/o/tap/contents/Casks/banda-dev.rb",
    "GET /repos/o/tap/contents/Casks/banda-dev.rb",
  ])
  assert.equal(await caskIn(at, "o/tap", "banda-dev"), undefined)
})

// What it finds, and a write with no `found`: releasing.test.ts.
test("a write that is not found goes again once, however long GitHub fails", async (t) => {
  const github = githubWith("token", PAUSES)
  const none = async () => undefined
  const lost = await standIn(t, [503], [201, '{"id":7}'])
  assert.deepEqual(await github("POST", "/x", {}, lost.url, none), { id: 7 })
  const down = await standIn(t, [503])
  await assert.rejects(github("POST", "/x", {}, down.url, none), {
    status: 503,
  })
  assert.equal(down.asked.length, 2)
})

for (const failure of ["hang", "half"])
  test(`a call to GitHub that stands still (${failure}) is asked again`, async (t) => {
    const { url, asked } = await standIn(t, failure, [200, '{"id":7}'])
    const github = githubWith("token", PAUSES, { call: 500 })
    assert.deepEqual(await github("GET", "/x", undefined, url), { id: 7 })
    assert.equal(asked.length, 2)
  })

test("an upload that stands still goes again once, and then fails by its name (#5575)", async (t) => {
  const github = githubWith("token", PAUSES, { file: 500 })
  const file = Buffer.alloc(2 ** 24)
  const none = async () => undefined
  const held = await standIn(t, "hang", [201, '{"id":7}'])
  assert.deepEqual(await github("POST", "/x", file, held.url, none), { id: 7 })
  const still = await standIn(t, "hang")
  await assert.rejects(github("POST", "/x", file, still.url, none), {
    message: /^POST \/x: .*timeout/,
  })
  assert.equal(still.asked.length, 2)
})

test("a tag's delete that went the first time is done", async (t) => {
  const { url } = await standIn(t, [503], [422])
  const github = githubWith("token", PAUSES)
  await github("DELETE", "/git/refs/tags/v1", undefined, url)
})
