// Run after Astro. HTML is the source for both readers and agents.
// Fail the build on a broken internal link or unreachable page.
import { readFile, readdir, writeFile } from "node:fs/promises"
import { sep } from "node:path"
import { parse } from "parse5"

const root = new URL("./dist/", import.meta.url)
const files = new Set(
  (await readdir(root, { recursive: true })).map((file) =>
    file.split(sep).join("/")
  )
)
const pages = new Map()
const attr = (node, key) => node.attrs?.find((a) => a.name === key)?.value
function* elements(node) {
  if (node.tagName) yield node
  for (const child of node.childNodes ?? []) yield* elements(child)
}

for (const file of [...files].sort()) {
  if (!file.endsWith("index.html")) continue
  const html = await readFile(new URL(file, root), "utf8")
  if (!html.trimEnd().endsWith("</html>"))
    throw Error("Content after closing html in " + file)
  const doc = parse(html)
  const nodes = [...elements(doc)]
  const canonical = new URL(
    attr(
      nodes.find((n) => attr(n, "rel") === "canonical"),
      "href"
    )
  )
  if (
    canonical.pathname.slice(1) + "index.html" !== file ||
    nodes.filter((n) => n.tagName === "h1").length !== 1
  )
    throw Error("Check canonical or heading on " + file)
  const title = nodes.find((n) => n.tagName === "title").childNodes[0].value
  const description = attr(
    nodes.find((n) => attr(n, "name") === "description"),
    "content"
  )
  const ids = new Set(nodes.map((n) => attr(n, "id")).filter(Boolean))
  const links = nodes
    .filter((n) => n.tagName === "a")
    .map((n) => new URL(attr(n, "href"), canonical))
  pages.set(canonical.pathname, {
    canonical,
    title,
    description,
    ids,
    links,
    main: nodes.find((n) => n.tagName === "main"),
  })
}

function markdown(node, base) {
  const tag = node.tagName
  if (node.nodeName === "#text") return node.value.replace(/\s+/gu, " ")
  if (
    attr(node, "data-no-md") !== undefined ||
    attr(node, "hidden") !== undefined ||
    attr(node, "aria-hidden") === "true" ||
    ["button", "svg", "style", "script", "figure"].includes(tag)
  )
    return ""
  if (["kicker", "eyebrow", "num", "wsno"].includes(attr(node, "class")))
    return ""
  if (tag === "pre")
    return "\n\n```\n" + node.childNodes[0].value.trim() + "\n```\n\n"
  const heading = /^h[1-3]$/.test(tag)
  const text = (node.childNodes ?? [])
    .map((child) => markdown(child, base))
    .join(heading ? " " : "")
  const line = text.trim().replace(/ +/g, " ")
  if (tag === "a")
    return (
      " [" +
      line.replace(/\s+/gu, " ") +
      "](" +
      new URL(attr(node, "href"), base).href +
      ") "
    )
  if (heading) return "\n\n" + "#".repeat(Number(tag[1])) + " " + line + "\n\n"
  if (tag === "label") return "- " + line + "\n"
  if (tag === "br") return " "
  if (tag === "b") return " " + line + " "
  if (tag === "p" || tag === "small") return "\n\n" + line + "\n\n"
  if (tag === "div" || tag === "section") return "\n\n" + text.trim() + "\n\n"
  return text
}

const home = pages.get("/").canonical
const urls = []
const index = [
  "# Banda",
  "> Open-source workspace for people and AI agents on their own machines.",
  "[Evaluation prompts](" + new URL("ask.md", home) + ")",
  "## Pages",
]
// Adding a new destination extends the walk until we have followed all links.
const reachable = new Set(["/"])
for (const path of reachable) {
  const { canonical, links } = pages.get(path)
  for (const link of links) {
    if (
      link.origin !== canonical.origin ||
      link.pathname === "/llms.txt" ||
      files.has(link.pathname.slice(1))
    )
      continue
    const target = pages.get(link.pathname)
    if (!target || (link.hash && !target.ids.has(link.hash.slice(1))))
      throw Error("Broken link on " + path + " to " + link.href)
    reachable.add(link.pathname)
  }
}
for (const [path, { canonical, title, description, main }] of pages) {
  if (!reachable.has(path)) throw Error("Unlinked page " + path)
  urls.push("<url><loc>" + canonical.href + "</loc></url>")
  const md = new URL("index.md", canonical)
  const body = markdown(main, canonical)
    .replace(/^ +| +$/gm, "")
    .replace(/\n(?: *\n)+/g, "\n\n")
    .trim()
  if (!body.startsWith("# ") || /^#{1,3} .*?[.!?][A-Z]/m.test(body))
    throw Error("Check Markdown headings on " + path)
  await writeFile(new URL(md.pathname.slice(1), root), body + "\n")
  index.push("- [" + title + "](" + md.href + ") — " + description)
}
await writeFile(new URL("llms.txt", root), index.join("\n") + "\n")
await writeFile(
  new URL("robots.txt", root),
  "User-agent: *\nAllow: /\nSitemap: " + new URL("sitemap.xml", home) + "\n"
)
await writeFile(
  new URL("sitemap.xml", root),
  '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' +
    urls.join("\n") +
    "\n</urlset>\n"
)
