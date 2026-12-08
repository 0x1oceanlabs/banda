// @vitest-environment happy-dom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, test } from "vitest"
import { Markdown } from "./markdown"
import { MarkdownLinks } from "./markdown-link"

const flags = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
let root: ReturnType<typeof createRoot> | undefined
beforeEach(() => {
  flags.IS_REACT_ACT_ENVIRONMENT = true
})
afterEach(() => {
  act(() => root?.unmount())
  document.body.replaceChildren()
})

const PR = "https://github.com/o/r/pull/12"
const TEXT = "Merged #12 at 4c69e82, see `#12` and [#12](https://a.test/)."

/** Draws `TEXT` with a host that answers `#12`, and says what it was
 * asked and where it drew. */
async function drawn(streaming: boolean) {
  const asked: string[] = []
  const named = async (word: string) => {
    asked.push(word)
    return word === "#12" ? PR : null
  }
  const host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
  await act(async () => {
    root!.render(
      <MarkdownLinks open={() => {}} named={named}>
        <Markdown streaming={streaming}>{TEXT}</Markdown>
      </MarkdownLinks>
    )
  })
  return { asked, host }
}

test("a bare number or SHA is a link once the host says its address, and its words where it names nothing", async () => {
  const { asked, host } = await drawn(false)
  // Code and a link's own words are not asked about.
  expect(asked).toEqual(["#12", "4c69e82"])
  const links = [...host.querySelectorAll("a")]
  expect(links.map((link) => link.getAttribute("href"))).toEqual([
    PR,
    "https://a.test/",
  ])
  // Its words say whose it is: no host beside them.
  expect(links[0]!.textContent).toBe("#12")
  expect(host.textContent).toContain("at 4c69e82, see")
})

test("while the words still stream, nothing is asked and it is its words", async () => {
  const { asked, host } = await drawn(true)
  expect(asked).toEqual([])
  expect(host.textContent).toContain("Merged #12 at 4c69e82")
  expect(host.innerHTML).not.toContain(PR)
})
