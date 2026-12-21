// Lucide's icons as Banda UI's icon picker reads them (#4878): every
// icon's name, words, groups and drawing in one file, loaded only as a
// picker opens.
//
//   node scripts/lucide-icons.mjs
//
// The drawings are those of the `lucide-react` installed; the groups and
// the words are only in Lucide's repository, read at that version's tag.
// Run it after an update of `lucide-react`: `client/ui`'s test of the file
// is red until then.
import { execFileSync } from "node:child_process"
import {
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import { pathToFileURL } from "node:url"

const UI = join(import.meta.dirname, "../client/ui")
const LUCIDE = join(UI, "node_modules/lucide-react")
const OUT = join(UI, "src/lib/lucide-icons.json")

const json = (path) => JSON.parse(readFileSync(path, "utf8"))
const names = (folder) =>
  readdirSync(folder)
    .filter((file) => file.endsWith(".json"))
    .map((file) => basename(file, ".json"))
    .sort()

const { version } = json(join(LUCIDE, "package.json"))
const work = mkdtempSync(join(tmpdir(), "banda-lucide-"))
try {
  const url = `https://codeload.github.com/lucide-icons/lucide/tar.gz/refs/tags/${version}`
  const answer = await fetch(url)
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`)
  const tar = join(work, "lucide.tar.gz")
  writeFileSync(tar, Buffer.from(await answer.arrayBuffer()))
  execFileSync("tar", ["xzf", tar, "-C", work, "--strip-components=1"])

  const groups = Object.fromEntries(
    names(join(work, "categories")).map((name) => [
      name,
      json(join(work, "categories", `${name}.json`)).title,
    ])
  )
  const said = Object.fromEntries(
    names(join(work, "icons")).map((name) => [
      name,
      json(join(work, "icons", `${name}.json`)),
    ])
  )
  // A variant says its base in place of its groups: `$extends:bell`.
  const groupsOf = (name) => [
    ...new Set(
      said[name].categories.flatMap((group) =>
        group.startsWith("$extends:") ? groupsOf(group.slice(9)) : [group]
      )
    ),
  ]
  const lines = []
  for (const [name, { tags, deprecated }] of Object.entries(said)) {
    if (deprecated) continue
    const { __iconData: icon } = await import(
      pathToFileURL(join(LUCIDE, "dist/esm/icons", `${name}.mjs`)).href
    )
    lines.push(
      JSON.stringify([
        name,
        groupsOf(name),
        // `$group:letter` is a word of Lucide's site, not one to search.
        tags.filter((tag) => !tag.startsWith("$")),
        icon.aliases ?? [],
        icon.node,
      ])
    )
  }
  writeFileSync(
    OUT,
    `{"version":${JSON.stringify(version)},\n"groups":${JSON.stringify(groups)},\n"icons":[\n${lines.join(",\n")}\n]}\n`
  )
  console.log(`${lines.length} icons of Lucide ${version} in ${OUT}`)
} finally {
  rmSync(work, { recursive: true })
}
