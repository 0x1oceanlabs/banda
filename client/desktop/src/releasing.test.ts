/**
 * The old way to a Stable is closed (ADR 0092, step 2): no workflow here
 * starts on a tag, devbox fails a tag's jobs, which an older commit's
 * release.yml still starts, and no tag changes a Dev's number. The release
 * workflow packs and publishes only Banda Dev. Banda is a Dev promoted on
 * Roma's word: `scripts/promote.mjs` changes the release and pushes no
 * tag, and refuses a Dev whose set of Banda's files is not whole (ADR
 * 0141, decision 2; ADR 0092, step 6).
 */
import { spawnSync } from "node:child_process"
import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { afterEach, expect, test } from "vitest"

const root = resolve(import.meta.dirname, "../../..")
const text = (path: string) => readFileSync(resolve(root, path), "utf8")

const made: string[] = []
afterEach(() => {
  for (const dir of made.splice(0))
    rmSync(dir, { recursive: true, force: true })
})
/** A folder of the test's own, gone after it. */
function scratch(name: string): string {
  const dir = mkdtempSync(join(tmpdir(), `banda-${name}-`))
  made.push(dir)
  return dir
}

/** A workflow's triggers, each with the lines just under it: as much of
 * YAML as the `on:` blocks of these workflows need. */
function triggers(name: string): Map<string, string[]> {
  const lines = text(`.github/workflows/${name}`).split("\n")
  const start = lines.indexOf("on:")
  if (start < 0) throw new Error(`${name}: its triggers are no \`on:\` block`)
  const found = new Map<string, string[]>()
  let under: string[] = []
  for (const line of lines.slice(start + 1)) {
    if (/^[^\s#]/.test(line)) break
    const trigger = /^ {2}([\w-]+):/.exec(line)?.[1]
    if (trigger) found.set(trigger, (under = []))
    else if (/^ {4}[^\s#]/.test(line)) under.push(line.trim())
  }
  return found
}

test("no workflow starts on a tag", () => {
  const workflows = readdirSync(resolve(root, ".github/workflows")).filter(
    (name) => /\.ya?ml$/.test(name)
  )
  expect(workflows).toContain("release.yml")
  for (const name of workflows) {
    const on = triggers(name)
    expect([...on.keys()], name).not.toContain("create")
    // A push with no branches named starts on every tag too.
    const push = on.get("push") ?? []
    expect(
      push.filter((line) => /^tags(-ignore)?:/.test(line)),
      `${name}: tags its push starts on`
    ).toEqual([])
    expect(
      !on.has("push") || push.some((line) => /^branches(-ignore)?:/.test(line)),
      `${name}: its push names its branches`
    ).toBe(true)
  }
})

test("the release workflow publishes only a Dev, which Banda Dev's pack alone makes, numbered with no tag read", () => {
  const workflow = text(".github/workflows/release.yml")
  expect(workflow.match(/\bchannel=\w+/g)).toEqual(["channel=dev"])
  // Both apps are packed (ADR 0092, step 5b), and Banda's files are only
  // added to the release Banda Dev's Linux pack made.
  expect(workflow.match(/node scripts\/release\.mjs (?!add )/g)).toHaveLength(1)
  expect(workflow).toContain("name: banda-linux-dev-${{ github.run_number }}\n")
  // The packs run the packed commit's own scripts, a PR's too, so only
  // the publish jobs may write (#348).
  const jobs = workflow
    .slice(workflow.indexOf("\njobs:\n"))
    .split(/^ {2}(?=[\w-]+:\n)/m)
    .slice(1)
  for (const job of jobs.filter((job) => /scripts\/release\.mjs/.test(job))) {
    expect(job).toMatch(/^[\w-]+-publish:/)
  }
  for (const job of jobs.filter((job) => /contents: write/.test(job))) {
    expect(job).toMatch(/^[\w-]+-publish:/)
  }
  expect(workflow).not.toMatch(
    /\bgit (tag|describe)\b|GITHUB_REF_NAME|github\.ref_name|refs\/tags|fetch-tags/
  )
})

test("devbox fails a tag's jobs, and still runs a branch's", () => {
  const event = join(scratch("job-started"), "event.json")
  writeFileSync(event, "{}")
  const run = (ref: string) =>
    spawnSync("bash", [resolve(root, "ci/job-started.sh")], {
      encoding: "utf8",
      env: {
        ...process.env,
        GITHUB_EVENT_NAME: "push",
        GITHUB_REF: ref,
        GITHUB_EVENT_PATH: event,
        GITHUB_REPOSITORY: "0x1oceanlabs/banda",
      },
    })
  const tag = run("refs/tags/v0.1.0")
  expect(tag.status).toBe(1)
  expect(tag.stdout).toContain("ADR 0092, step 2")
  expect(run("refs/heads/main").status).toBe(0)
})

test("release.mjs publishes no Stable", () => {
  const ran = spawnSync(
    process.execPath,
    [
      resolve(root, "scripts/release.mjs"),
      "stable",
      "0.2.0",
      "0".repeat(40),
      "banda-0.2.0-x86_64.AppImage",
    ],
    {
      encoding: "utf8",
      env: { ...process.env, GITHUB_REPOSITORY: "", GITHUB_TOKEN: "" },
    }
  )
  expect(ran.status).toBe(1)
  expect(ran.stderr).toContain("release.mjs dev <version> <commit> <files…>")
})

test("promote.mjs and withdraw.mjs refuse what names no release, before they ask gh, git or GitHub", () => {
  const bin = scratch("promote")
  const used = join(bin, "used")
  for (const tool of ["gh", "git"]) {
    writeFileSync(join(bin, tool), `#!/bin/sh\necho ${tool} >> '${used}'\n`, {
      mode: 0o755,
    })
  }
  for (const [script, ...args] of [
    ["promote.mjs", "dev"],
    ["promote.mjs", "1780", "1781"],
    ["promote.mjs", "--now", "1780"],
    ["withdraw.mjs"],
    ["withdraw.mjs", "1780"],
    ["withdraw.mjs", "newest", "it broke"],
  ]) {
    const ran = spawnSync(
      process.execPath,
      [resolve(root, "scripts", script!), ...args],
      {
        encoding: "utf8",
        env: {
          ...process.env,
          GITHUB_TOKEN: "",
          GH_TOKEN: "",
          PATH: `${bin}:${process.env.PATH}`,
        },
      }
    )
    expect(ran.status, `${script} ${args.join(" ")}`).toBe(1)
    expect(ran.stdout).toBe("")
    expect(ran.stderr).toContain(`${script}: `)
  }
  expect(existsSync(used)).toBe(false)
  // A promotion changes a release and writes the cask through GitHub's
  // API: neither script runs git, so neither pushes a tag.
  for (const script of ["promote.mjs", "withdraw.mjs"]) {
    expect(text(`scripts/${script}`)).not.toMatch(/["'`]git["'`]/)
  }
})

test("a Dev is promoted only when it holds every file of Banda's", async () => {
  const { STABLE_FEEDS, feedIn, lacks } = (await import(
    resolve(root, "scripts/releases.mjs")
  )) as {
    STABLE_FEEDS: string[]
    feedIn: (text: string) => { version?: string; files: { url?: string }[] }
    lacks: (
      release: { assets: { name: string; state: string; size: number }[] },
      version: string,
      feeds: Record<string, string>
    ) => string[]
  }
  const version = "0.1780.0"
  // As electron-builder and scripts/engine.mjs write an update file.
  const feed = (file: string, size = 7) =>
    `version: ${version}\nfiles:\n  - url: ${file}\n    sha512: sEem12==\n    size: ${size}\n    blockMapSize: 228749\npath: ${file}\nsha512: sEem12==\nreleaseDate: '2026-12-02T10:05:49.956Z'\n`
  const files: Record<string, string> = {
    "latest-linux.yml": `banda-${version}-x86_64.AppImage`,
    "latest-engine-linux.yml": `banda-${version}-engine-linux-x86_64.tar.gz`,
    "latest-mac.yml": `banda-${version}-arm64.zip`,
    "latest-engine-mac.yml": `banda-${version}-engine-mac-arm64.tar.gz`,
    "latest.yml": `banda-${version}-x64.exe`,
  }
  expect(Object.keys(files)).toEqual(STABLE_FEEDS)
  expect(feedIn(feed(files["latest.yml"]!))).toEqual({
    version,
    files: [
      {
        url: files["latest.yml"],
        sha512: "sEem12==",
        size: "7",
        blockMapSize: "228749",
      },
    ],
  })
  const feeds = Object.fromEntries(
    Object.entries(files).map(([name, file]) => [name, feed(file)])
  )
  const asset = (name: string, size = 7) => ({ name, state: "uploaded", size })
  const whole = {
    assets: [
      ...Object.keys(files).map((name) => asset(name, 300)),
      ...Object.values(files).map((file) => asset(file)),
      asset(`${files["latest.yml"]}.blockmap`),
      // Banda Dev's own, which no file of Banda's is.
      asset(`banda-dev-${version}-x86_64.AppImage`),
      asset("dev-linux.yml", 300),
    ],
  }
  expect(lacks(whole, version, feeds)).toEqual([])

  const without = (name: string) => ({
    assets: whole.assets.filter((one) => one.name !== name),
  })
  // An update file that did not go up, as when Banda's pack failed.
  expect(lacks(without("latest.yml"), version, feeds)).toEqual([
    "latest.yml is not there",
  ])
  // A file one names that did not, or not whole.
  expect(lacks(without(files["latest-mac.yml"]!), version, feeds)).toEqual([
    `${files["latest-mac.yml"]}, which latest-mac.yml names, is not there`,
  ])
  // The installer's blockmap, which no update file names.
  expect(
    lacks(without(`${files["latest.yml"]}.blockmap`), version, feeds)
  ).toEqual([`${files["latest.yml"]}.blockmap is not there`])
  const half = {
    assets: whole.assets.map((one) =>
      one.name === files["latest.yml"] ? { ...one, state: "starter" } : one
    ),
  }
  expect(lacks(half, version, feeds)).toHaveLength(1)
  expect(
    lacks(whole, version, {
      ...feeds,
      "latest.yml": feed(files["latest.yml"]!, 8),
    })
  ).toEqual([`${files["latest.yml"]} is 7 bytes, and latest.yml says 8`])
  // Another version's update file, and one that names Banda Dev's file.
  expect(lacks(whole, "0.1781.0", feeds)).toHaveLength(10)
  expect(
    lacks(whole, version, {
      ...feeds,
      "latest-linux.yml": feed(`banda-dev-${version}-x86_64.AppImage`),
    })
  ).toEqual([
    `latest-linux.yml names banda-dev-${version}-x86_64.AppImage, which is not Banda's`,
  ])
})
