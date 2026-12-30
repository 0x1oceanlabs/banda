/**
 * Where the window's app finds its next version: a source of its own,
 * electron-updater's `custom` provider (ADR 0092, decision 12; ADR 0119,
 * decision 2). Which version that is, the engine decides: its updates
 * module reads the channel's releases by its rules (`feed.rs`), and says
 * the newest on `updates.state`. This source only reads that release:
 * its update file for this app (`dev-linux.yml`, `dev-mac.yml`,
 * `latest-linux.yml`), which must name only this app's own files,
 * `<folder>-<version>-…`, all there; and the notes of the releases since
 * the running version. While that release has no files for this system
 * yet, Banda Dev reads the highest below it that has them (#5831).
 *
 * electron-updater's GitHub provider would read another release: it takes
 * only a tag with the running version's word, `dev`, and falls back from
 * `dev-linux.yml` to `latest-linux.yml`, which would install Banda over
 * Banda Dev once a release holds both apps' files.
 */
import type { OutgoingHttpHeaders } from "node:http"
import { above as isAbove, isVersion } from "@banda/contract/version"
import { Schema } from "effect"
import {
  Provider,
  type ResolvedUpdateFileInfo,
  type UpdateInfo,
} from "electron-updater"
import {
  type ProviderRuntimeOptions,
  parseUpdateInfo,
} from "electron-updater/out/providers/Provider"

/** Which Banda looks: Banda Dev, whose notes are every Dev's since its
 * own, or Banda, whose are the Stable's. */
export type Which = "dev" | "stable"

/** What the source reads: for which app, at which repository, and the
 * version the engine found newest, when it has looked. */
export type Source = {
  which: Which
  /** The app's folder, which its files' names start with. */
  folder: string
  repository: { owner: string; repo: string }
  newest: () => string | undefined
}

/** What `autoUpdater.setFeedURL` takes for `source`. */
export function sourceOf(source: Source) {
  return { provider: "custom", updateProvider: Releases, ...source } as const
}

/** Whether `a` is above `b`, as SemVer orders them, and so
 * electron-updater: the one order every part of the window reads. */
export { isAbove }

/** The version in an AppImage's name as electron-builder gives it
 * (`banda-dev-0.1.0-dev.420-x86_64.AppImage`), for `folder`'s app; none
 * for a file the Person renamed. */
export function versionInName(
  name: string,
  folder: string
): string | undefined {
  if (!name.startsWith(`${folder}-`)) return undefined
  const version = /^(.+)-[^-]+\.AppImage$/.exec(name.slice(folder.length + 1))
  return version && isVersion(version[1]!) ? version[1] : undefined
}

const Asset = Schema.Struct({
  name: Schema.String,
  /** `uploaded` once it is all there. */
  state: Schema.String,
  browser_download_url: Schema.String,
})

/** A release as GitHub's REST API gives it, its notes as text. */
const Release = Schema.Struct({
  tag_name: Schema.String,
  name: Schema.NullOr(Schema.String),
  draft: Schema.Boolean,
  prerelease: Schema.Boolean,
  body_text: Schema.optional(Schema.NullOr(Schema.String)),
  assets: Schema.Array(Asset),
})
export type Release = typeof Release.Type
type Asset = typeof Asset.Type

const readRelease = Schema.decodeUnknownSync(Schema.fromJsonString(Release))
const readReleases = Schema.decodeUnknownSync(
  Schema.fromJsonString(Schema.Array(Release))
)

/** What an update file must hold for electron-updater to download from
 * it: each file's name and sha512. The rest it reads as it is. */
const UpdateFiles = Schema.Struct({
  version: Schema.String,
  files: Schema.NonEmptyArray(
    Schema.Struct({ url: Schema.String, sha512: Schema.String })
  ),
})
const isUpdateFiles = Schema.is(UpdateFiles)

/** The releases above `have`, highest first: published, at a tag
 * `v<version>` of a version Banda publishes. */
export function releasesAbove(
  releases: readonly Release[],
  have: string
): { release: Release; version: string }[] {
  return releases
    .filter((release) => !release.draft && release.tag_name.startsWith("v"))
    .map((release) => ({ release, version: release.tag_name.slice(1) }))
    .filter(({ version }) => isAbove(version, have))
    .sort((a, b) =>
      isAbove(a.version, b.version) ? -1 : isAbove(b.version, a.version) ? 1 : 0
    )
}

/** `release`'s file `name`, once it is all there. */
function fileOf(release: Release, name: string): Asset | undefined {
  return release.assets.find(
    (asset) => asset.name === name && asset.state === "uploaded"
  )
}

/** Where each file `info` names is, when `info` is `version`'s and names
 * only `folder`'s own files, `<folder>-<version>-…`; `missing`, when one
 * is not all there yet; `refused`, why it is not this app's. */
function filesOf(
  info: unknown,
  release: Release,
  version: string,
  folder: string
):
  { urls: Record<string, string> } | { missing: string } | { refused: string } {
  if (!isUpdateFiles(info)) return { refused: "it names no files" }
  if (info.version !== version)
    return { refused: `it is ${info.version}'s, not ${version}'s` }
  const urls: Record<string, string> = {}
  for (const { url: name } of info.files) {
    if (!name.startsWith(`${folder}-${version}-`) || name.includes("/"))
      return { refused: `${name} is not ${folder}'s` }
    const asset = fileOf(release, name)
    if (!asset) return { missing: name }
    urls[name] = asset.browser_download_url
  }
  return { urls }
}

/** What changed up to `version`, newest first, of the releases `above`
 * the running version: each release's notes. */
function notesUpTo(
  above: ReturnType<typeof releasesAbove>,
  version: string
): { version: string; note: string | null }[] {
  return above
    .filter((one) => !isAbove(one.version, version))
    .map((one) => ({
      version: one.version,
      note: one.release.body_text ?? null,
    }))
}

/** A version a look offers; `coming`, the newer one that is out, while its
 * files for this system are not there yet. */
export type Offer = UpdateInfo & { coming?: string }

/** An update file `Releases` found, with where its files are. */
type Found = Offer & { urls: Record<string, string> }

/** A coded error, as electron-updater's are. */
const coded = (message: string, code: string) =>
  Object.assign(new Error(message), { code })

/** The look's answer when nothing is above `have`: `have` itself, which
 * electron-updater takes for no update. */
const nothingAbove = (have: string): Found => ({
  version: have,
  files: [],
  path: "",
  sha512: "",
  releaseDate: "",
  urls: {},
})

/**
 * The error to show for `error`, an answer of GitHub's API, when it is the
 * limit of calls without a token, 60 an hour from one address, as on a
 * network many share: the next look after the hour's reset finds the
 * version, so it says when that is, `at` being now.
 */
export function limitOf(error: unknown, at: number): Error | undefined {
  const { statusCode, message = "" } = error as {
    statusCode?: number
    message?: string
  }
  const header = (name: string) =>
    new RegExp(`"x-ratelimit-${name}":\\s*"(\\d+)"`).exec(message)?.[1]
  if ((statusCode !== 403 && statusCode !== 429) || header("remaining") !== "0")
    return undefined
  const reset = Number(header("reset")) * 1000
  const minutes = Math.max(1, Math.ceil((reset - at) / 60_000))
  return coded(
    `GitHub takes no more looks from this network ${Number.isFinite(minutes) ? `for ${minutes} min` : "this hour"}; Banda looks again later`,
    "ERR_BANDA_LIMITED"
  )
}

/** What `Releases` reads of electron-updater's updater. */
type Updater = { readonly currentVersion: { readonly version: string } }

/**
 * The source itself. electron-updater asks it for the newest version it
 * may install, compares that with the running one and downloads from
 * `resolveFiles`. It never installs one below or at its own, as
 * `allowDowngrade` is off.
 */
export class Releases extends Provider<Found> {
  private readonly source: Source
  private readonly updater: Updater

  constructor(
    options: Source,
    updater: Updater,
    runtime: ProviderRuntimeOptions
  ) {
    // GitHub keeps release files where a request takes one range.
    super({ ...runtime, isUseMultipleRangeRequest: false })
    this.source = options
    this.updater = updater
  }

  /** electron-updater puts `x-user-staging-id` on each look, a random
   * ID for a rollout in stages, which Banda has none of: no request says
   * which install asks (#5224). The library still keeps the ID in the
   * window's folder, in `.updaterId`, and nothing sends it. */
  override setRequestHeaders(headers: OutgoingHttpHeaders | null): void {
    const kept = { ...headers }
    delete kept["x-user-staging-id"]
    super.setRequestHeaders(kept)
  }

  async getLatestVersion(): Promise<Found> {
    const have = this.updater.currentVersion.version
    const { which } = this.source
    const newest = this.source.newest()
    if (newest === undefined || !isAbove(newest, have))
      return nothingAbove(have)
    const file = `${this.getCustomChannelName(which === "dev" ? "dev" : "latest")}.yml`
    // Banda Dev's notes are every Dev's since its own: one call for the
    // list, which holds the newest too.
    const above =
      which === "dev"
        ? releasesAbove(
            readReleases(await this.api("/releases?per_page=100")),
            have
          )
        : []
    // The newest, by its tag where it is past the list's hundred, then
    // those below it.
    const upTo = [
      above.find((one) => one.version === newest) ?? {
        release: readRelease(await this.api(`/releases/tags/v${newest}`)),
        version: newest,
      },
      ...above.filter((one) => isAbove(newest, one.version)),
    ]
    /** The newest's file that is not there yet. A release is published
     * before its files for this platform, as a Mac's and Windows' are
     * today (ADR 0033, decision 6): the highest below it that has them is
     * taken meanwhile (#5831), and a look again soon finds them. */
    let missing: string | undefined
    for (const { release, version } of upTo) {
      let read
      try {
        read = await this.read(release, version, file)
      } catch (error) {
        // One below that cannot be read, as with no network: the wait for
        // the newest goes on, and offers none lower than it did.
        if (missing === undefined) throw error
        break
      }
      if ("missing" in read) {
        missing ??= read.missing
        continue
      }
      if ("refused" in read) {
        console.warn(`Banda does not take ${version}: ${file} ${read.refused}`)
        if (missing === undefined) return nothingAbove(have)
        continue
      }
      return {
        ...read.info,
        urls: read.urls,
        ...(missing !== undefined && { coming: newest }),
        releaseName: release.name,
        releaseNotes: notesUpTo(upTo, version),
      }
    }
    throw coded(
      `${newest} has no ${missing} yet`,
      "ERR_UPDATER_CHANNEL_FILE_NOT_FOUND"
    )
  }

  /** What `release`, of `version`, holds for this app, as its update
   * file `file` says: that file, and where each it names is. */
  private async read(release: Release, version: string, file: string) {
    const update = fileOf(release, file)
    if (!update) return { missing: file }
    const url = new URL(update.browser_download_url)
    const info = parseUpdateInfo(await this.httpRequest(url), file, url)
    const files = filesOf(info, release, version, this.source.folder)
    return "urls" in files ? { info, urls: files.urls } : files
  }

  resolveFiles(info: Found): ResolvedUpdateFileInfo[] {
    return info.files.map((file) => {
      const url = info.urls[file.url]
      if (!url)
        throw coded(`${file.url} is not in its release`, "ERR_BANDA_NO_FILE")
      return { url: new URL(url), info: file }
    })
  }

  /** GitHub's REST API at `path` of Banda's repository, with each
   * release's notes as text. */
  private async api(path: string): Promise<string> {
    const { owner, repo } = this.source.repository
    let text: string | null
    try {
      text = await this.httpRequest(
        new URL(`https://api.github.com/repos/${owner}/${repo}${path}`),
        {
          accept: "application/vnd.github.text+json",
          "x-github-api-version": "2022-11-28",
        }
      )
    } catch (error) {
      throw limitOf(error, Date.now()) ?? error
    }
    if (text === null)
      throw coded(`GitHub gave nothing for ${path}`, "ERR_BANDA_NO_RELEASES")
    return text
  }
}
