import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { DetailsSection, SectionFold } from "./thread-details"

const drawn = (
  open: boolean | null,
  props: Partial<Parameters<typeof DetailsSection>[0]> = {}
) =>
  renderToStaticMarkup(
    <SectionFold value={open === null ? null : { open, turn: () => {} }}>
      <DetailsSection name="Plan" sum="2 of 5" {...props}>
        {"children" in props ? props.children : <p>steps</p>}
      </DetailsSection>
    </SectionFold>
  )

test("a section folds what it holds under its name and its sum, which show either way (#3822)", () => {
  const open = drawn(true)
  expect(open).toContain('aria-expanded="true"')
  expect(open).toContain("2 of 5")
  expect(open).toContain("<p>steps</p>")
  const folded = drawn(false)
  expect(folded).toContain('aria-expanded="false"')
  expect(folded).toContain("2 of 5")
  expect(folded).not.toContain("steps")
})

test("a key that asks for a row of it opens it though folded", () => {
  expect(drawn(false, { asked: true })).toContain("<p>steps</p>")
})

test("one that holds nothing says all in its sum, with nothing to fold", () => {
  const html = drawn(true, { children: undefined })
  expect(html).toContain("2 of 5")
  expect(html).not.toContain("<button")
  expect(html).not.toContain("<svg")
})

test("in the old window, which gives no fold, a section is what it holds alone", () => {
  expect(drawn(null)).toBe("<p>steps</p>")
})

test("the card's ⋯ is beside the fold, no part of it, and knows the section by its name (#3835)", () => {
  const html = renderToStaticMarkup(
    <SectionFold
      value={{
        open: true,
        turn: () => {},
        tools: (name) => <i>more of {name}</i>,
      }}
    >
      <DetailsSection name="Plan" sum="2 of 5">
        <p>steps</p>
      </DetailsSection>
    </SectionFold>
  )
  expect(html).toContain("<i>more of Plan</i>")
  expect(html.slice(0, html.indexOf("</button>"))).not.toContain("more of")
})

test("while the Person arranges them, a section is its head with what stands at its end", () => {
  const html = renderToStaticMarkup(
    <SectionFold
      value={{
        open: true,
        turn: () => {},
        tools: () => <i>Hide</i>,
        arranged: true,
      }}
    >
      <DetailsSection name="Plan" sum="2 of 5" asked>
        <p>steps</p>
      </DetailsSection>
    </SectionFold>
  )
  expect(html).toContain("2 of 5")
  expect(html).toContain("<i>Hide</i>")
  expect(html).not.toContain("<button")
  expect(html).not.toContain("steps")
})
