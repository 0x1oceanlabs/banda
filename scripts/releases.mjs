// Banda's releases at GitHub, for the scripts that publish, promote and
// withdraw them (scripts/release.mjs, promote.mjs, withdraw.mjs): one
// place that calls GitHub's API, reads every release, names the PRs
// between two commits, and says whether a release holds all of Banda's
// files.
import { execFile, execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { parseArgs, promisify } from "node:util"

import {
  above,
  isVersion,
  numbersIn,
  versionSaid,
} from "../sdk/contract/src/version.ts"

/** Where Banda's releases are, and the tap its casks are in. */
export const REPO = "0x1oceanlabs/banda"
export const TAP = "0x1oceanlabs/homebrew-banda"

/** How long a Dev is out before the morning's run promotes it
 * (scripts/due.mjs, ADR 0194): the day's merges until the evening are in
 * the next morning's Stable. */
export const HELD = 12 * 3600 * 1000

/** The first version whose Banda tells a Stable by its tag and by not
 * being a prerelease (#2003). A Banda built before it takes a Stable only
 * when its release is titled `Banda <version>`, which no promotion
 * writes: installed from an older Dev, it would never update. */
export const FIRST_STABLE = "0.1781.0"

const API = "https://api.github.com"
const VERSION = "2022-11-28"

/** The token to call GitHub with: the workflow's, or on a Person's
 * machine the one `gh` holds. */
export function tokenOf() {
  const said = process.env.GITHUB_TOKEN || process.env.GH_TOKEN
  if (said) return said
  try {
    return execFileSync("gh", ["auth", "token"], { encoding: "utf8" }).trim()
  } catch {
    throw new Error("no token: set GH_TOKEN, or sign in with `gh auth login`")
  }
}

/** GitHub's REST API with `token`: `github(method, path, body, base,
 * found)` answers the JSON, sends `body` as JSON, or as a file when it is
 * a Buffer, and throws with the answer's `status` when it is not ok.
 *
 * A 5xx or a network error (fetch's TypeError) is tried once more, `pause`
 * ms later: GitHub's own fail now and then, and a Dev waited for the next
 * push (#2915). A POST or a PUT writes what GitHub may have written though
 * it answered 5xx: it goes again only with `found`, which is asked first,
 * and what it finds is the answer. A DELETE that went the first time is a
 * 404 the second, or a 422 for a tag: that is done. */
export function githubWith(token, pause = 10_000) {
  async function once(method, path, body, base) {
    const response = await fetch(`${base}${path}`, {
      method,
      headers: {
        authorization: `Bearer ${token}`,
        accept: "application/vnd.github+json",
        "x-github-api-version": VERSION,
        ...(body instanceof Buffer
          ? { "content-type": "application/octet-stream" }
          : body && { "content-type": "application/json" }),
      },
      body:
        body instanceof Buffer || body === undefined
          ? body
          : JSON.stringify(body),
    })
    if (!response.ok) {
      const text = await response.text()
      throw Object.assign(
        new Error(`${method} ${path}: ${response.status} ${text}`),
        { status: response.status }
      )
    }
    return response.status === 204 ? undefined : response.json()
  }
  return async function github(method, path, body, base = API, found) {
    try {
      return await once(method, path, body, base)
    } catch (error) {
      const writes = method === "POST" || method === "PUT"
      const failed = error.status >= 500 || error instanceof TypeError
      if (!failed || (writes && !found)) throw error
      console.log(`::warning::${error.message}; once more in ${pause} ms`)
      await new Promise((done) => setTimeout(done, pause))
      const made = writes && (await found())
      if (made) return made
      return once(method, path, body, base).catch((again) => {
        // A tag that went answers 422, not 404.
        const gone =
          again.status === 404 ||
          (again.status === 422 && path.includes("/git/refs/"))
        if (method !== "DELETE" || !gone) throw again
      })
    }
  }
}

/** What `call` answers, or nothing where GitHub has none (404). */
export async function orNone(call) {
  try {
    return await call
  } catch (error) {
    if (error.status === 404) return undefined
    throw error
  }
}

/** The `banda` cask in `tap`, Banda's: its text, the version it is at
 * and its `sha`, or nothing where there is none yet. */
export async function caskIn(github, tap) {
  const kept = await orNone(
    github("GET", `/repos/${tap}/contents/Casks/banda.rb`)
  )
  if (!kept) return undefined
  const text = Buffer.from(kept.content, "base64").toString()
  return {
    text,
    version: /^\s*version "(.+)"$/m.exec(text)?.[1],
    sha: kept.sha,
  }
}

/** The bytes of `asset`, a release's file, read through the API, so a
 * private repository's is read too. */
export async function bytesOf(token, repo, asset) {
  const response = await fetch(
    `${API}/repos/${repo}/releases/assets/${asset.id}`,
    {
      headers: {
        authorization: `Bearer ${token}`,
        accept: "application/octet-stream",
        "x-github-api-version": VERSION,
      },
    }
  )
  if (!response.ok) throw new Error(`${asset.name}: ${response.status}`)
  return Buffer.from(await response.arrayBuffer())
}

/** The files that `file`'s attestations by release.yml on main name, as gh
 * verifies them: none where GitHub holds no attestation of it. gh that
 * fails otherwise is run once more, and then throws: a GitHub that does
 * not answer is not a file nobody attested. */
export async function attestedBeside(
  token,
  file,
  pause = 10_000,
  run = promisify(execFile)
) {
  const ask = async () => {
    const { stdout } = await run(
      "gh",
      [
        "attestation",
        "verify",
        file,
        "--repo",
        REPO,
        "--cert-identity",
        `https://github.com/${REPO}/.github/workflows/release.yml@refs/heads/main`,
        "--deny-self-hosted-runners",
        "--format",
        "json",
      ],
      { env: { ...process.env, GH_TOKEN: token }, maxBuffer: 2 ** 26 }
    )
    return JSON.parse(stdout).flatMap(
      (one) => one.verificationResult.statement.subject
    )
  }
  const orNoFile = (error) => {
    if (error.message.includes("HTTP 404")) return []
    throw error
  }
  try {
    return await ask().catch(orNoFile)
  } catch {
    await new Promise((done) => setTimeout(done, pause))
    return ask().catch(orNoFile)
  }
}

/** Every release of `repo`, drafts too, past the hundred a page holds. */
export async function everyRelease(github, repo) {
  const all = []
  for (let page = 1; ; page++) {
    const some = await github(
      "GET",
      `/repos/${repo}/releases?per_page=100&page=${page}`
    )
    all.push(...some)
    if (some.length < 100) return all
  }
}

/** The PRs main took after `base` up to `head`, lowest first, as GitHub
 * knows them: the commits between the two, and the PRs that brought
 * each, with their descriptions and the names of their labels. No git is
 * asked, so a shallow checkout does. */
export async function prsBetween(github, repo, base, head) {
  const commits = []
  for (let page = 1; ; page++) {
    const some = await github(
      "GET",
      `/repos/${repo}/compare/${base}...${head}?per_page=100&page=${page}`
    )
    commits.push(...some.commits)
    if (some.commits.length < 100) break
  }
  const prs = new Map()
  // A few at a time: a Stable's commits are hundreds.
  for (let at = 0; at < commits.length; at += 16) {
    const found = await Promise.all(
      commits
        .slice(at, at + 16)
        .map(({ sha }) => github("GET", `/repos/${repo}/commits/${sha}/pulls`))
    )
    for (const pr of found.flat()) {
      if (pr.merged_at) {
        const { number, title, body } = pr
        const labels = pr.labels.map(({ name }) => name)
        prs.set(number, { number, title, body, labels })
      }
    }
  }
  return [...prs.values()].sort((a, b) => a.number - b.number)
}

/** The version a published release is at: its tag `v<version>`, when it
 * is a version of Banda's. */
export function versionOf(release) {
  const version = release.tag_name.replace(/^v/, "")
  return !release.draft &&
    release.tag_name.startsWith("v") &&
    isVersion(version)
    ? version
    : undefined
}

/** Those of `releases` that are out, highest first. */
export const outIn = (releases) =>
  releases
    .filter(versionOf)
    .sort((a, b) => (above(versionOf(a), versionOf(b)) ? -1 : 1))

/** The Stables among `releases`, highest first: out, and no prerelease,
 * as Banda's engine tells one (`feed::Which::takes`). */
export const stablesIn = (releases) =>
  outIn(releases).filter((release) => !release.prerelease)

/** The update files a release holds for Banda, each naming Banda's files
 * for one system (ADR 0092, decision 12, and step 5b). */
export const STABLE_FEEDS = [
  "latest-linux.yml",
  "latest-engine-linux.yml",
  "latest-mac.yml",
  "latest-engine-mac.yml",
  "latest.yml",
]

/** What an update file says, as electron-builder and scripts/engine.mjs
 * write one: its `version`, and each file's `url`, `sha512` and `size`. */
export function feedIn(text) {
  const version = /^version: *['"]?([^'"\s]+)/m.exec(text)?.[1]
  const files = []
  let inFiles = false
  for (const line of text.split("\n")) {
    if (/^\S/.test(line)) inFiles = line.trim() === "files:"
    if (!inFiles) continue
    const [, dash, key, value] =
      /^\s+(- )?(\w+): *['"]?([^'"\s]+)/.exec(line) ?? []
    if (dash) files.push({})
    if (key && files.length > 0) files.at(-1)[key] = value
  }
  return { version, files }
}

/** `release`'s file `name`, once it is all there. */
export const fileOf = (release, name) =>
  release.assets.find(
    (asset) => asset.name === name && asset.state === "uploaded"
  )

/** What `release` lacks of Banda's files at `version`, in words, none
 * when the set is whole (#1998): every update file of `STABLE_FEEDS`,
 * saying that version, and each file one names, Banda's own, uploaded
 * and of the size it says, with the `.blockmap` electron-builder packs
 * beside Windows' installer, which an update takes the difference by.
 * `feeds` holds each update file's text by its name, as far as the
 * release has them. */
export function lacks(release, version, feeds) {
  const lacking = []
  for (const name of STABLE_FEEDS) {
    if (!fileOf(release, name) || feeds[name] === undefined) {
      lacking.push(`${name} is not there`)
      continue
    }
    const feed = feedIn(feeds[name])
    if (feed.version !== version) {
      lacking.push(`${name} says ${feed.version}, not ${version}`)
    }
    if (feed.files.length === 0) lacking.push(`${name} names no file`)
    for (const { url, size } of feed.files) {
      const asset = url && fileOf(release, url)
      if (!url?.startsWith(`banda-${version}-`)) {
        lacking.push(`${name} names ${url}, which is not Banda's`)
      } else if (!asset) {
        lacking.push(`${url}, which ${name} names, is not there`)
      } else if (size !== undefined && Number(size) !== asset.size) {
        lacking.push(`${url} is ${asset.size} bytes, and ${name} says ${size}`)
      } else if (url.endsWith(".exe") && !fileOf(release, `${url}.blockmap`)) {
        lacking.push(`${url}.blockmap is not there`)
      }
    }
  }
  return lacking
}

/** The files of `release` that no attestation of its update files names, by
 * name and by the sha256 GitHub counts for each: none when a build of main
 * made them all (ADR 0092, step 5d). `said` holds, for each update file,
 * its `text` and the `files` its attestations name (scripts/promote.mjs
 * asks gh). An update file of another version, so of another release,
 * attests nothing here. */
export function unattested(release, version, said) {
  const named = new Set(
    said
      .filter(({ text }) => feedIn(text).version === version)
      .flatMap(({ files }) => files)
      .map(({ name, digest }) => `${name} sha256:${digest.sha256}`)
  )
  return release.assets
    .filter(({ name, digest }) => !named.has(`${name} ${digest}`))
    .map(({ name }) => name)
}

/** What `workflow` said on main at `commit`, its `sha` and its `date`,
 * in words, with the run's address. Where its run there was cancelled by
 * a newer push, the first that finished on a later commit, within a day
 * of it; where none ran there, as `macos.yml` runs only when its paths
 * change, the newest that finished on an earlier one, which tested the
 * same code. Each named as such. It throws nothing: what it cannot read,
 * it says (#2663). Its `conclusion` is that run's, none where no run
 * finished. */
export async function saidAt(github, repo, commit, workflow) {
  try {
    return await runAt(github, repo, commit, workflow)
  } catch (error) {
    return { said: `could not be read: ${error.message}` }
  }
}

async function runAt(github, repo, { sha, date }, workflow) {
  const runs = `/repos/${repo}/actions/workflows/${workflow}/runs`
  // A scratch repository's trial may have no such workflow.
  const asked = await orNone(
    github("GET", `${runs}?head_sha=${sha}&per_page=100`)
  )
  if (!asked) return { said: `${repo} has no such workflow` }
  // A push's run at the commit, or one by hand there, as for a Dev from
  // before its workflow: `gh workflow run <workflow> --ref <tag>`.
  const here = asked.workflow_runs.filter((run) =>
    ["push", "workflow_dispatch"].includes(run.event)
  )
  const ended = (run) =>
    run.status === "completed" &&
    !["cancelled", "skipped"].includes(run.conclusion)
  const at = here.find(ended)
  if (at)
    return {
      conclusion: at.conclusion,
      said: `${at.conclusion} at it, ${at.html_url}`,
    }
  const running = here.find((run) => run.status !== "completed")
  if (running) return { said: `still running at it, ${running.html_url}` }
  // GitHub reads a time with no fraction of a second.
  const stamp = (time) => new Date(time).toISOString().replace(/\.\d+Z$/, "Z")
  const cancelled = here[0] && Date.parse(here[0].created_at)
  const look = cancelled
    ? {
        created: `${stamp(cancelled)}..${stamp(cancelled + 24 * 3600 * 1000)}`,
        way: "ahead",
        words: "later, as a newer push cancelled its run at it",
        none: "its run at it was cancelled, and none finished within a day after",
      }
    : {
        created: `<=${stamp(date)}`,
        way: "behind",
        words: "before, as it did not run at it",
        none: "no run at it, nor before it",
      }
  // Newest first, as GitHub lists them: forward, the oldest are wanted.
  const near = []
  for (let page = 1; page <= 3; page++) {
    const { workflow_runs: some } = await github(
      "GET",
      `${runs}?branch=main&event=push&status=completed&per_page=100&page=${page}&created=${look.created}`
    )
    near.push(...some.filter(ended))
    if (some.length < 100 || !cancelled) break
  }
  if (cancelled) near.reverse()
  for (const run of near.slice(0, 10)) {
    const { status, ahead_by, behind_by } = await github(
      "GET",
      `/repos/${repo}/compare/${sha}...${run.head_sha}?per_page=1`
    )
    if (status !== look.way) continue
    const count = ahead_by + behind_by
    return {
      conclusion: run.conclusion,
      said: `${run.conclusion} at ${run.head_sha.slice(0, 9)}, ${count} commit${count === 1 ? "" : "s"} ${look.words}: ${run.html_url}`,
    }
  }
  return { said: look.none }
}

/** What a script is told, of the `options` it has, as `parseArgs` reads
 * them, with the `words` that are none; it throws for an option the
 * script has not. `--repo`, and `--tap`, name a scratch repository's in
 * place of Banda's, to try a script. */
export function told(argv, options) {
  const { values, positionals } = parseArgs({
    args: argv,
    options,
    allowPositionals: true,
  })
  return { ...values, words: positionals }
}

/** The version a Person means by `said`, `1780` or `0.1780.0`, while
 * MAJOR is what this checkout's `.github/release.toml` says. */
export function versionMeant(said) {
  const toml = resolve(import.meta.dirname, "../.github/release.toml")
  return versionSaid(said, numbersIn(readFileSync(toml, "utf8")).major)
}
