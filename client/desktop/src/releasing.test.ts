/**
 * The old way to a Stable is closed (ADR 0092, step 2): no workflow here
 * starts on a tag, devbox fails a tag's jobs, which an older commit's
 * release.yml still starts, and no tag changes a Dev's number. The release
 * workflow packs and publishes only Banda Dev. Banda is a Dev promoted
 * each morning, or on Roma's word (ADR 0194): `scripts/promote.mjs` changes the release and pushes no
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
import { dirname, join, resolve } from "node:path"
import { afterEach, expect, test, vi } from "vitest"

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

const workflows = readdirSync(resolve(root, ".github/workflows")).filter(
  (name) => /\.ya?ml$/.test(name)
)

/** The text of each job of `workflow`, a workflow's text. */
const jobsOf = (workflow: string) =>
  workflow
    .slice(workflow.indexOf("\njobs:\n"))
    .split(/^ {2}(?=[\w-]+:\n)/m)
    .slice(1)

test("no workflow starts on a tag", () => {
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

test("no checkout keeps the run's token where a later step reads it (#5699)", () => {
  const checkouts = workflows.flatMap((name) =>
    text(`.github/workflows/${name}`)
      .split(/^ +- (?=\w+:)/m)
      .filter((step) => step.includes("uses: actions/checkout@"))
      .map((step) => ({ name, step }))
  )
  expect(checkouts.map(({ name }) => name)).toContain("release.yml")
  const keeping = checkouts.filter(
    ({ step }) => !/^ +persist-credentials: false$/m.test(step)
  )
  expect(keeping).toEqual([])
})

test("a workflow that checks out scripts by name names all they import (#5480)", () => {
  const list = /^( +)sparse-checkout: \|\n((?:\1 +.+\n)+)/gm
  const from = /^(?:import|export|\})(?:.* from)? "(\.[^"]+)"/gm
  const lists = workflows.flatMap((name) =>
    [...text(`.github/workflows/${name}`).matchAll(list)].map(
      ([, , paths]) => ({ name, paths: paths!.trim().split(/\s+/) })
    )
  )
  expect(lists.map(({ name }) => name)).toContain("due.yml")
  const lacking = lists.flatMap(({ name, paths }) =>
    paths
      .filter((path) => /\.(mjs|ts)$/.test(path))
      .flatMap((path) =>
        [...text(path).matchAll(from)].map(([, to]) => join(dirname(path), to!))
      )
      .filter((path) => !paths.includes(path))
      .map((path) => `${name}: ${path}`)
  )
  expect(lacking).toEqual([])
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
  const jobs = jobsOf(workflow)
  for (const job of jobs.filter((job) => /scripts\/release\.mjs/.test(job))) {
    expect(job).toMatch(/^[\w-]+-publish:/)
  }
  for (const job of jobs.filter((job) => /^ {6}[\w-]+: write/m.test(job))) {
    expect(job).toMatch(/^[\w-]+-publish:/)
  }
  expect(workflow).not.toMatch(
    /\bgit (tag|describe)\b|GITHUB_REF_NAME|github\.ref_name|refs\/tags|fetch-tags/
  )
})

test("each job that publishes attests its files first, and no other workflow may attest one (ADR 0092, step 5d)", () => {
  const publishing = jobsOf(text(".github/workflows/release.yml")).filter(
    (job) => job.includes("node scripts/release.mjs")
  )
  expect(publishing).toHaveLength(4)
  for (const job of publishing) {
    const [files] = /(?<=^ {10}path: ).+$/m.exec(job) ?? []
    const attest = job.slice(
      job.indexOf("uses: actions/attest@"),
      job.indexOf("node scripts/release.mjs")
    )
    expect(attest).toContain(`${files}/*\n`)
  }
  // What another workflow signed on main would read as Banda's too (#5193).
  expect(
    workflows.filter((name) =>
      /(id-token|attestations): write|write-all/.test(
        text(`.github/workflows/${name}`)
      )
    )
  ).toEqual(["release.yml"])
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

test("a Dev is promoted only when a build of main attested every file it holds (ADR 0092, step 5d)", async () => {
  const { unattested } = (await import(
    resolve(root, "scripts/releases.mjs")
  )) as {
    unattested: (release: unknown, version: string, said: unknown) => string[]
  }
  const asset = (name: string, sum: string) => ({
    name,
    digest: `sha256:${sum}`,
  })
  const release = {
    assets: [
      asset("latest.yml", "a1"),
      asset("banda-0.5779.0-x64.exe", "b2"),
      asset("install.sh", "c3"),
    ],
  }
  const file = (name: string, sum: string) => ({
    name,
    digest: { sha256: sum },
  })
  const said = (version: string, files: unknown[]) => ({
    text: `version: ${version}\nfiles:\n`,
    files,
  })
  const feed = file("latest.yml", "a1")
  const exe = file("banda-0.5779.0-x64.exe", "b2")
  const script = file("install.sh", "c3")
  // Each file by an attestation of one of its update files.
  expect(
    unattested(release, "0.5779.0", [
      said("0.5779.0", [feed, exe]),
      said("0.5779.0", [script]),
    ])
  ).toEqual([])
  // One changed after it was attested, and one no attestation names.
  expect(
    unattested(release, "0.5779.0", [
      said("0.5779.0", [feed, { ...exe, digest: { sha256: "ff" } }]),
    ])
  ).toEqual(["banda-0.5779.0-x64.exe", "install.sh"])
  // What an older release's update file names, truly attested, is not this
  // one's.
  expect(
    unattested(release, "0.5779.0", [said("0.5768.0", [feed, exe, script])])
  ).toHaveLength(3)
  expect(unattested(release, "0.5779.0", [])).toHaveLength(3)
})

test("a file nobody attested is told from a GitHub that does not answer", async () => {
  const { attestedBeside } = (await import(
    resolve(root, "scripts/releases.mjs")
  )) as {
    attestedBeside: (
      token: string,
      file: string,
      pause: number,
      run: () => Promise<{ stdout: string }>
    ) => Promise<unknown[]>
  }
  const subject = [{ name: "latest.yml", digest: { sha256: "a1" } }]
  const stdout = JSON.stringify([
    { verificationResult: { statement: { subject } } },
  ])
  // What gh does, call by call: it fails with a message, or verifies.
  const asked = async (...fails: string[]) => {
    let calls = 0
    const said = await attestedBeside("t", "latest.yml", 0, async () => {
      const why = fails[calls++]
      if (why) throw new Error(`Command failed: gh\n${why}`)
      return { stdout }
    }).catch((error: Error) => error.message)
    return { said, calls }
  }
  expect(await asked()).toEqual({ said: subject, calls: 1 })
  expect(await asked("Error: HTTP 404: Not Found")).toEqual({
    said: [],
    calls: 1,
  })
  const down = "Error: HTTP 502: Bad Gateway"
  expect(await asked(down)).toEqual({ said: subject, calls: 2 })
  expect(await asked(down, down)).toEqual({
    said: expect.stringContaining(down),
    calls: 2,
  })
})

test("a call GitHub answers 5xx or the network drops goes again, and a release made though it answered 5xx is not made twice (#2915)", async () => {
  const { githubWith } = (await import(
    resolve(root, "scripts/releases.mjs")
  )) as {
    githubWith: (
      token: string,
      pauses: number[]
    ) => (
      method: string,
      path: string,
      body?: unknown,
      base?: string,
      found?: () => Promise<unknown>
    ) => Promise<unknown>
  }
  // GitHub, as it failed on 2026-12-10: a POST that makes the draft and
  // answers 500, a GET the network drops, a DELETE it did and answers 502.
  const releases: { id: number; tag_name: string; draft: boolean }[] = []
  const fails = new Set(["POST", "GET", "DELETE"])
  const calls: string[] = []
  const answer = (status: number, body?: unknown) =>
    new Response(body === undefined ? null : JSON.stringify(body), { status })
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    const method = init.method!
    calls.push(`${method} ${new URL(url).pathname}`)
    const failing = fails.delete(method)
    if (method === "GET") {
      if (failing) throw new TypeError("fetch failed")
      return answer(200, releases)
    }
    if (method === "POST") {
      const body = JSON.parse(init.body as string) as { tag_name: string }
      releases.push({
        id: releases.length + 1,
        tag_name: body.tag_name,
        draft: true,
      })
      return failing
        ? answer(500, { message: "Server Error" })
        : answer(201, releases.at(-1))
    }
    if (method === "DELETE") {
      const at = releases.findIndex((r) => url.endsWith(`/${r.id}`))
      if (at < 0) return answer(404, { message: "Not Found" })
      releases.splice(at, 1)
      return failing ? answer(502) : answer(204)
    }
    return answer(404)
  })
  try {
    const github = githubWith("token", [0])
    const path = "/repos/o/r/releases"
    const draft = (await github(
      "POST",
      path,
      { tag_name: "v0.1.0", draft: true },
      undefined,
      async () =>
        ((await github("GET", path)) as typeof releases).find(
          (r) => r.tag_name === "v0.1.0" && r.draft
        )
    )) as { id: number }
    expect(releases).toEqual([{ id: 1, tag_name: "v0.1.0", draft: true }])
    expect(draft.id).toBe(1)
    // The GET in `found` dropped once and went again; no second POST.
    expect(calls).toEqual([
      "POST /repos/o/r/releases",
      "GET /repos/o/r/releases",
      "GET /repos/o/r/releases",
    ])
    // A DELETE GitHub did though it answered 502 is a 404 the second time:
    // done, not a failure.
    await expect(github("DELETE", `${path}/1`)).resolves.toBeUndefined()
    expect(releases).toEqual([])
    // A POST with no `found`, or a 4xx, is not tried again.
    fails.add("POST")
    await expect(github("POST", path, { tag_name: "v0.2.0" })).rejects.toThrow(
      /500/
    )
    calls.length = 0
    await expect(github("DELETE", `${path}/9`)).rejects.toThrow(/404/)
    expect(calls).toEqual(["DELETE /repos/o/r/releases/9"])
  } finally {
    vi.unstubAllGlobals()
  }
})

test("promote says what a workflow said at the Dev: at it, after a cancelled run, or before where none ran (#2663)", async () => {
  const { saidAt } = (await import(resolve(root, "scripts/releases.mjs"))) as {
    saidAt: (
      github: (method: string, path: string) => Promise<unknown>,
      repo: string,
      commit: { sha: string; date: string },
      workflow: string
    ) => Promise<{ conclusion?: string; said: string }>
  }
  type Run = {
    head_sha: string
    status: string
    conclusion: string | null
    event: string
  }
  const run = (
    head_sha: string,
    conclusion: string | null,
    at: string,
    event = "push"
  ) => ({
    head_sha,
    event,
    status: conclusion ? "completed" : "in_progress",
    conclusion,
    created_at: at,
    html_url: `https://runs/${head_sha}`,
  })
  // main: a ← dev ← b ← c, each a push; GitHub lists runs newest first.
  const order = ["a", "dev", "b", "c"]
  const said = (runs: Run[]) => {
    const asked: string[] = []
    const github = async (_: string, path: string) => {
      asked.push(path)
      const url = new URL(path, "https://api")
      if (url.pathname.endsWith("/nope.yml/runs")) throw new Error("403")
      const sha = url.searchParams.get("head_sha")
      if (sha) return { workflow_runs: runs.filter((r) => r.head_sha === sha) }
      if (url.pathname.endsWith("/runs")) {
        return {
          workflow_runs: runs
            .filter((r) => r.status === "completed")
            .toReversed(),
        }
      }
      if (url.pathname.includes("/compare/")) {
        const [from, to] = url.pathname.split("/compare/")[1]!.split("...")
        const by = order.indexOf(to!) - order.indexOf(from!)
        return {
          status: by > 0 ? "ahead" : by < 0 ? "behind" : "identical",
          ahead_by: Math.max(by, 0),
          behind_by: Math.max(-by, 0),
        }
      }
      throw new Error(`no ${path}`)
    }
    return { github, asked }
  }
  const dev = { sha: "dev", date: "2026-12-12T10:00:00.123Z" }
  const at = (...runs: Run[]) => {
    const { github } = said(runs)
    return saidAt(github, "o/r", dev, "windows.yml").then((it) => it.said)
  }

  expect(await at(run("a", "success", "1"), run("dev", "failure", "2"))).toBe(
    "failure at it, https://runs/dev"
  )
  expect(await at(run("dev", null, "2"))).toBe(
    "still running at it, https://runs/dev"
  )
  expect(
    await at(
      run("dev", "cancelled", "2"),
      run("b", "cancelled", "3"),
      run("c", "success", "4")
    )
  ).toBe(
    "success at c, 2 commits later, as a newer push cancelled its run at it: https://runs/c"
  )
  const { github, asked } = said([run("a", "failure", "1")])
  expect(await saidAt(github, "o/r", dev, "macos.yml")).toEqual({
    conclusion: "failure",
    said: "failure at a, 1 commit before, as it did not run at it: https://runs/a",
  })
  // GitHub reads a date with no fraction of a second.
  expect(asked).toContainEqual(
    expect.stringContaining("created=<=2026-12-12T10:00:00Z")
  )
  expect(await saidAt(github, "o/r", dev, "nope.yml")).toEqual({
    said: "could not be read: 403",
  })
  // A run by hand at it counts, as a push's does; a PR's never.
  expect(
    await at(
      run("a", "failure", "1"),
      run("dev", "success", "2", "workflow_dispatch")
    )
  ).toBe("success at it, https://runs/dev")
  expect(
    await at(
      run("a", "failure", "1"),
      run("dev", "success", "2", "pull_request")
    )
  ).toBe(
    "failure at a, 1 commit before, as it did not run at it: https://runs/a"
  )
})

test("each morning the newest Dev that held is promoted by itself, unless a hold-stable holds it (ADR 0194)", async () => {
  type Did = { ok: boolean; text?: string }
  const { due } = (await import(resolve(root, "scripts/due.mjs"))) as {
    due: (
      github: (
        method: string,
        path: string,
        body?: unknown
      ) => Promise<unknown>,
      repo: string,
      now: number,
      promote: (number: string) => Did
    ) => Promise<string>
  }
  const now = Date.parse("2026-12-13T07:00:00Z")
  const hours = (ago: number) => new Date(now - ago * 3600_000).toISOString()
  const release = (n: number, ago: number, prerelease = true) => ({
    tag_name: `v0.${n}.0`,
    name: `Banda Dev ${n}`,
    draft: false,
    prerelease,
    published_at: hours(ago),
  })
  // 2697 is the Stable; 2777 is not 12 hours out; 2760 is red on
  // Windows; 2740's tag does not read.
  const releases = [
    release(2777, 3),
    release(2760, 14),
    release(2752, 20),
    release(2740, 45),
    release(2730, 50),
    release(2697, 60, false),
  ]
  const world = (holds: { number: number }[], cask: string) => {
    const wrote: string[] = []
    const github = async (method: string, path: string, body?: unknown) => {
      const url = new URL(path, "https://api")
      if (method !== "GET") {
        wrote.push(`${method} ${url.pathname} ${JSON.stringify(body)}`)
        return {}
      }
      if (url.pathname.endsWith("/releases")) {
        return url.searchParams.get("page") === "1" ? releases : []
      }
      if (url.pathname.endsWith("/issues")) {
        expect(url.searchParams.get("labels")).toBe("hold-stable")
        return holds
      }
      if (url.pathname.endsWith("/contents/Casks/banda.rb")) {
        const text = `cask "banda" do\n  version "${cask}"\nend\n`
        return { content: Buffer.from(text).toString("base64") }
      }
      const tag = /\/commits\/(v[\d.]+)$/.exec(url.pathname)?.[1]
      if (tag === "v0.2740.0") throw new Error("502")
      if (tag) return { sha: tag, commit: { committer: { date: hours(1) } } }
      const sha = url.searchParams.get("head_sha")!
      const red = sha === "v0.2760.0" && path.includes("windows.yml")
      return {
        workflow_runs: [
          {
            head_sha: sha,
            event: "push",
            status: "completed",
            conclusion: red ? "failure" : "success",
            html_url: `https://runs/${sha}`,
          },
        ],
      }
    }
    return { github, wrote }
  }
  // What promote says of each Dev: it took it, or refused it.
  const took = (number: string): Did => ({ ok: true, text: `took ${number}` })
  const run = async (
    holds: { number: number }[] = [],
    promote = took,
    cask = "0.2697.0"
  ) => {
    const { github, wrote } = world(holds, cask)
    const promoted: string[] = []
    const did = await due(github, "o/r", now, (number) => {
      promoted.push(number)
      return promote(number)
    })
    return { did, promoted, wrote }
  }

  // 2752, the newest that held, is promoted, and nothing else is written.
  const one = await run()
  expect(one.promoted).toEqual(["2752"])
  expect(one.wrote).toEqual([])
  expect(one.did).toContain("Banda Dev 2752 held:")
  expect(one.did).toContain(
    "windows.yml: success at it, https://runs/v0.2752.0"
  )
  expect(one.did).toContain("took 2752")
  // A hold-stable holds it: nothing is promoted.
  const held = await run([{ number: 5 }, { number: 7 }])
  expect(held).toEqual({
    did: "held by #5, #7: no Stable today",
    promoted: [],
    wrote: [],
  })
  // One promote refuses is passed over: then 2740 does not read, and 2730
  // is the one.
  const refused = await run([], (number) =>
    number === "2752" ? { ok: false } : took(number)
  )
  expect(refused.promoted).toEqual(["2752", "2730"])
  // None held: none is promoted.
  const none = await run([], () => ({ ok: false }))
  expect(none.did).toBe("no Dev held: no Stable today")
  expect(none.wrote).toEqual([])
  // A cask a run left below the Stable: the Stable is promoted again
  // first, which writes it, and no Dev that morning.
  const behind = await run([], took, "0.2680.0")
  expect(behind.promoted).toEqual(["2697"])
  expect(behind.did).toBe("Banda Dev 2697's cask was at 0.2680.0:\ntook 2697")
  await expect(run([], () => ({ ok: false }), "0.2680.0")).rejects.toThrow(
    "Banda Dev 2697's cask was not written"
  )
})
