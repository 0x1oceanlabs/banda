import { expect, test } from "vitest"
import { readIcon } from "./icons"

/** A `get` that answers every address with `body`, as `type`, with
 * `status`, and says which addresses it was asked. */
function answering(
  body: Uint8Array<ArrayBuffer>,
  type = "image/png",
  status = 200
) {
  const asked: string[] = []
  const get = (url: string) => {
    asked.push(url)
    return Promise.resolve(
      new Response(body, { status, headers: { "content-type": type } })
    )
  }
  return { asked, get }
}

const png = new Uint8Array([137, 80, 78, 71])

test("an icon a page writes in itself is taken as it is, as long as one fetched at the cap, and none past it", async () => {
  const { asked, get } = answering(png)
  const small = "data:image/png;base64,aWNvbg=="
  expect(await readIcon(small, get, 1024)).toBe(small)
  const long = `data:image/png;base64,${"A".repeat(2000)}`
  expect(await readIcon(long, get, 1024)).toBeNull()
  expect(await readIcon("data:text/html,<b>", get, 1024)).toBeNull()
  expect(asked).toEqual([])
})

test("an address not over http(s) is asked of none", async () => {
  const { asked, get } = answering(png)
  expect(await readIcon("file:///etc/passwd", get, 1024)).toBeNull()
  expect(await readIcon("chrome://favicon/x", get, 1024)).toBeNull()
  expect(asked).toEqual([])
})

test("a fetched image is a data address of its type, without its parameters", async () => {
  const { get } = answering(png, "image/png; charset=binary")
  expect(await readIcon("https://a.test/favicon.png", get, 1024)).toBe(
    `data:image/png;base64,${Buffer.from(png).toString("base64")}`
  )
})

test("an image past the cap is none, and an answer that is no image is none", async () => {
  const big = answering(new Uint8Array(2048))
  expect(await readIcon("https://a.test/big.png", big.get, 1024)).toBeNull()
  const page = answering(new TextEncoder().encode("<html>"), "text/html")
  expect(await readIcon("https://a.test/", page.get, 1024)).toBeNull()
  const gone = answering(png, "image/png", 404)
  expect(await readIcon("https://a.test/gone.png", gone.get, 1024)).toBeNull()
})

test("a server's failure, or no answer, is not known yet: asked again later", async () => {
  const failing = answering(png, "image/png", 503)
  expect(
    await readIcon("https://a.test/favicon.ico", failing.get, 1024)
  ).toBeUndefined()
  const silent = () => Promise.reject(new Error("timed out"))
  expect(
    await readIcon("https://a.test/favicon.ico", silent, 1024)
  ).toBeUndefined()
})
