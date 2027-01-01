import { renderToStaticMarkup } from "react-dom/server"
import { expect, test } from "vitest"
import { Markdown } from "./markdown"
import { MarkdownLinks, webLink } from "./markdown-link"

const draw = (text: string) =>
  renderToStaticMarkup(
    <MarkdownLinks open={() => {}}>
      <Markdown>{text}</Markdown>
    </MarkdownLinks>
  )

test("web links retain the full destination and explain both ways to open", () => {
  const url = "https://github.com/0x1oceanlabs/banda/issues/493?q=one#comment"
  const html = draw(`[Issue **493**](${url})`)
  expect(html).toContain(`href="${url}"`)
  expect(html).toContain('data-streamdown="strong">493</span>')
  expect(html).toContain("(github.com)")
  expect(html).toContain("Ctrl+click")
  expect(html).toContain("Click to open in Banda")
  const bare = draw(url)
  expect(bare).toContain(`href="${url}"`)
  expect(bare).toContain("truncate")
  expect(bare).not.toContain("(github.com)")
})

test("a link whose words name its pull request or issue says no site, and every other does (#5915)", () => {
  const site = (words: string, url: string) =>
    draw(`[${words}](${url})`).includes("select-none")
  const pull = "https://github.com/o/r/pull/63"
  for (const words of ["PR #63", "**#63**", "o/r#63", "r#63", "Fix it (#63)"])
    expect(site(words, pull), words).toBe(false)
  expect(site("Issue #7", "https://github.com/o/r/issues/7#note")).toBe(false)
  for (const words of [
    "PR 63",
    "PR #6",
    "PR #635",
    "#63 and #64",
    "other/r#63",
    "my.site #63",
  ])
    expect(site(words, pull), words).toBe(true)
  for (const url of [
    "https://github.com.evil.test/o/r/pull/63",
    "https://user@evil.test/o/r/pull/63",
    "http://github.com/o/r/pull/63",
    "https://github.com/o/r/pull/63/files",
    "https://github.com/o/r/discussions/63",
  ])
    expect(site("PR #63", url), url).toBe(true)
})

test("only absolute HTTP(S) links enter web navigation", () => {
  for (const url of [
    "https://example.com/a",
    "http://localhost:3000/a",
    "HTTPS://EXAMPLE.COM/",
  ])
    expect(webLink(url)).not.toBeNull()
  for (const url of [
    undefined,
    "https://",
    "/tmp/readme.md",
    "../file.md",
    "//example.com",
    "file:///tmp/file.md",
    "javascript:alert(1)",
    "mailto:a@example.com",
  ])
    expect(webLink(url)).toBeNull()
  const local = draw("[File](/tmp/readme.md)")
  expect(local).not.toContain("Ctrl+click")
  expect(draw("[bad](javascript:alert%281%29)")).not.toContain(
    'href="javascript:'
  )
})

test("a reply's notes are its own, under their label, and never open a window (ADR 0063)", () => {
  const note = "A claim[^one].\n\n[^one]: The note."
  const html = renderToStaticMarkup(
    <>
      <Markdown>{note}</Markdown>
      <Markdown>{note}</Markdown>
    </>
  )
  const scopes = [...html.matchAll(/href="#(\S+?)fn-one"/g)].map(
    ([, scope]) => {
      expect(html).toContain(`id="${scope}fnref-one"`)
      expect(html).toContain(`id="${scope}fn-one"`)
      expect(html).toContain(`href="#${scope}fnref-one"`)
      return scope
    }
  )
  expect(new Set(scopes).size).toBe(2)
  expect(html.match(/<h2[^>]*>Notes<\/h2>/g)).toHaveLength(2)
  expect(html).not.toContain("sr-only")
  expect(html).not.toMatch(/href="#[^"]*"[^>]*target=/)
})

test("a link the host has a card for leaves its hint to the card, and no other does (ADR 0154)", () => {
  const html = renderToStaticMarkup(
    <MarkdownLinks
      open={() => {}}
      card={(url) => (url.includes("/pull/") ? <b>a card</b> : null)}
    >
      <Markdown>
        {"https://github.com/o/r/pull/7 and https://a.test/page"}
      </Markdown>
    </MarkdownLinks>
  )
  const [pull, page] = html.split(" and ")
  expect(pull).toContain('href="https://github.com/o/r/pull/7"')
  expect(pull).not.toContain("title=")
  expect(page).toContain("Click to open in Banda")
})
