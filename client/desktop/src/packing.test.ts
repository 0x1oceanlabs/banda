/**
 * What the packed app carries (`electron-builder.config.mjs`, ADR 0033):
 * the ACP adapters the harnesses' host package builds, as
 * `resources/adapters` beside the engine, where the engine looks for them
 * and the engine's own copy takes them from (ADR 0059; program.ts), and
 * the driver of its Agents' Chromium beside them (ADR 0132). On
 * Linux and Windows also the Node they run on there, which
 * scripts/node.mjs downloads from a pinned Node release (ADR 0090,
 * decision 5; #5388), and on Windows the engine's line tables. And the
 * icons of the menu bar and the tray, which build.mjs copies beside main.
 */
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { afterEach, expect, test, vi } from "vitest"
import { BROWSER_DRIVER, CARRIED, ELECTRON, NODE_FOLDER } from "./program"

const root = resolve(import.meta.dirname, "../../..")
const text = (path: string) => readFileSync(resolve(root, path), "utf8")

afterEach(() => vi.unstubAllEnvs())

type Resource = { from: string; to: string }
type Config = {
  buildVersion: string
  buildNumber: string
  files: string[]
  extraResources: Resource[]
  linux: { extraResources: Resource[] }
  mac: { extraResources: Resource[] } & Record<string, unknown>
  extraMetadata: Record<string, unknown>
  electronFuses: Record<string, boolean>
  win: {
    target: { target: string; arch: string[] }[]
    extraResources: Resource[]
  }
  nsis: Record<string, unknown>
  directories: { output: string }
  publish: { channel?: string } | null
}

/** The config, as electron-builder reads it; its file has no types. */
async function config(): Promise<Config> {
  vi.stubEnv("BANDA_VERSION", "0.0.0-test")
  const file = "../electron-builder.config.mjs"
  return ((await import(/* @vite-ignore */ file)) as { default: Config })
    .default
}

test("the version alone numbers the build, on a Mac and on Windows", async () => {
  vi.stubEnv("BUILD_NUMBER", "77")
  // electron-builder writes both of a Mac's bundle versions from these,
  // and Windows' file version as MAJOR.N.PATCH.<buildNumber>.
  expect(await config()).toMatchObject({
    buildVersion: "0.0.0-test",
    buildNumber: "0",
  })
})

test("the app carries the harnesses' host package's adapters beside its engine", async () => {
  expect((await config()).extraResources).toContainEqual({
    from: "../../platform/harnesses/adapters/dist",
    to: CARRIED,
  })
  // The window's build builds them first, as scripts/package.sh runs it
  // before electron-builder; the host package builds them into dist/.
  expect(text("client/desktop/build.mjs")).toContain(
    'import "../../platform/harnesses/adapters/build.mjs"'
  )
  expect(text("platform/harnesses/adapters/build.mjs")).toContain(
    'join(here, "dist")'
  )
  expect(text("pnpm-workspace.yaml")).toContain(
    "  - platform/harnesses/adapters\n"
  )
  // The folder the engine looks for beside its program, and the file
  // beside its copy that names the app's Electron.
  const carried = text("platform/harnesses/engine/src/carried.rs")
  expect(carried).toContain(`pub const FOLDER: &str = "${CARRIED}";`)
  expect(carried).toContain(`pub const ELECTRON: &str = "${ELECTRON}";`)
  expect(carried).toContain(`pub const NODE_FOLDER: &str = "${NODE_FOLDER}";`)
})

test("the app carries the driver of its Agents' Chromium beside its engine", async () => {
  const { extraResources } = await config()
  expect(extraResources).toContainEqual({
    from: "../../apps/browser/driver/dist",
    to: BROWSER_DRIVER,
  })
  // Playwright, which electron-builder would leave out with the folder's
  // own node_modules (scripts/package.sh looks for it in what was packed).
  expect(extraResources).toContainEqual({
    from: "../../apps/browser/driver/dist/node_modules",
    to: `${BROWSER_DRIVER}/node_modules`,
  })
  // Built with the window, as the adapters are, into dist/, Playwright
  // beside it.
  expect(text("client/desktop/build.mjs")).toContain(
    'import "../../apps/browser/driver/build.mjs"'
  )
  const build = text("apps/browser/driver/build.mjs")
  expect(build).toContain('const out = join(here, "dist")')
  expect(build).toContain('join(out, "node_modules/playwright-core")')
  // The folder the engine looks for beside its program.
  expect(text("apps/browser/engine/src/driver.rs")).toContain(
    `pub const FOLDER: &str = "${BROWSER_DRIVER}";`
  )
})

test("the app carries the menu bar's icons and the tray's, beside main", async () => {
  // Main reads them from `menu-bar/` beside itself (tray.ts): build.mjs
  // copies the folder whole, `tray/` with it, into what is packed.
  expect(text("client/desktop/build.mjs")).toContain(
    'cpSync("icons/menu-bar", "out/menu-bar", {\n  recursive: true,'
  )
  expect((await config()).files).toEqual(["out/**"])
})

test("the app carries Omarchy's templates of its icon, beside main", async () => {
  // Main reads them from `omarchy/` beside itself (entry.ts).
  expect(text("client/desktop/build.mjs")).toContain(
    'cpSync("icons/omarchy", "out/omarchy", { recursive: true })'
  )
  expect(text("client/desktop/src/entry.ts")).toContain(
    'join(import.meta.dirname, "omarchy", `${channel.folder}.svg.tpl`)'
  )
})

test("each system's app carries its own engine and updater, Linux' and Windows' a Node, and Windows' its line tables", async () => {
  const { linux, mac, win } = await config()
  const engine = { from: "../../target/release/banda", to: "banda" }
  expect(linux.extraResources).toEqual([
    engine,
    { from: "../../target/release/banda-update", to: "banda-update" },
    // Where scripts/node.mjs takes it out to.
    {
      from: "../../target/node/linux-${arch}/node/node",
      to: `${NODE_FOLDER}/node`,
    },
  ])
  expect(mac.extraResources).toContainEqual(engine)
  expect(win.extraResources).toEqual([
    { from: "../../target/release/banda.exe", to: "banda.exe" },
    { from: "../../target/release/banda-update.exe", to: "banda-update.exe" },
    { from: "../../target/release/banda.pdb", to: "banda.pdb" },
    // Where scripts/node.mjs takes it out to, for each arch.
    {
      from: "../../target/node/win-${arch}/node.exe",
      to: `${NODE_FOLDER}/node.exe`,
    },
  ])
  expect(win.target).toEqual([{ target: "nsis", arch: ["x64"] }])
})

test("Windows' installer is per user, never elevates, and has Banda's own part", async () => {
  expect((await config()).nsis).toMatchObject({
    oneClick: true,
    perMachine: false,
    packElevateHelper: false,
    include: "installer.nsh",
  })
})

test("the Node Windows' app carries is pinned for each arch it is built for", async () => {
  const file = pathToFileURL(resolve(root, "scripts/node.mjs")).href
  const { NODE_RELEASE } = (await import(/* @vite-ignore */ file)) as {
    NODE_RELEASE: { version: string; sha256: Record<string, string> }
  }
  const { win } = await config()
  for (const arch of win.target.flatMap((target) => target.arch))
    expect(
      NODE_RELEASE.sha256[`node-v${NODE_RELEASE.version}-win-${arch}.zip`]
    ).toMatch(/^[0-9a-f]{64}$/)
})

test("each app's update file has a name of its own, which the release workflow publishes (ADR 0092)", async () => {
  const publish = async (channel: string) => {
    vi.stubEnv("BANDA_CHANNEL", channel)
    vi.resetModules()
    return (await config()).publish
  }
  // Banda Dev's is dev-linux.yml, dev-mac.yml or dev.yml; Banda's keeps
  // electron-builder's latest-…; Banda Local has none.
  const github = { provider: "github", owner: "0x1oceanlabs", repo: "banda" }
  expect(await publish("dev")).toEqual({ ...github, channel: "dev" })
  expect(await publish("stable")).toEqual(github)
  expect(await publish("local")).toBeNull()
  const release = text(".github/workflows/release.yml")
  expect(release).toContain('"$DIST"/*-linux.yml')
  expect(release).toContain('"$MAC"/*-mac.yml')
  expect(release).toContain('"$DIST/$feed.yml" windows/')
  // Each app is packed into a folder of its own, which the workflow, the
  // pack script and the engine's bundle name alike (step 5b).
  for (const channel of ["dev", "stable", "local"]) {
    vi.stubEnv("BANDA_CHANNEL", channel)
    vi.resetModules()
    expect((await config()).directories.output).toBe(`dist/${channel}`)
  }
  expect(release).toContain("DIST: client/desktop/dist/${{ matrix.app }}")
  expect(text("scripts/package.sh")).toContain(
    "dist=client/desktop/dist/$BANDA_CHANNEL"
  )
  expect(text("scripts/engine.mjs")).toContain(
    "const dist = `client/desktop/dist/${which}`"
  )
})

test("the Mac's app is signed with a Developer ID where the pack is given one, else ad hoc (#3095)", async () => {
  const mac = async (env: Record<string, string>) => {
    for (const [name, value] of Object.entries(env)) vi.stubEnv(name, value)
    vi.resetModules()
    return (await config()).mac
  }
  expect(await mac({ CSC_LINK: "", APPLE_API_KEY: "" })).toMatchObject({
    identity: "-",
    hardenedRuntime: false,
    notarize: false,
  })
  // The updater reads which way it was signed (ADR 0205).
  vi.resetModules()
  expect((await config()).extraMetadata).not.toHaveProperty("signed")
  const signed = await mac({ CSC_LINK: "developer-id.p12" })
  expect((await config()).extraMetadata).toMatchObject({
    signed: "developer-id",
  })
  expect(signed).not.toHaveProperty("identity")
  expect(signed).toMatchObject({
    hardenedRuntime: true,
    entitlements: "entitlements.mac.plist",
    entitlementsInherit: "entitlements.mac.plist",
    notarize: false,
  })
  expect(
    await mac({ CSC_LINK: "developer-id.p12", APPLE_API_KEY: "key.p8" })
  ).toMatchObject({
    notarize: true,
  })
  // What the hardened runtime lets V8 and an App's native modules do.
  const entitlements = text("client/desktop/entitlements.mac.plist")
  for (const right of ["allow-jit", "disable-library-validation"])
    expect(entitlements).toContain(`com.apple.security.cs.${right}`)
})

test("the packed Electron still runs as Node and reads NODE_OPTIONS and NODE_EXTRA_CA_CERTS, and refuses a debugger and code outside its asar (#348)", async () => {
  // The engine runs the adapters, the browser's driver and the Apps'
  // workers on it as Node; NODE_OPTIONS's fuse is NODE_EXTRA_CA_CERTS's
  // too, by which they trust a company's own authority. packed.test.ts
  // tries Node and NODE_EXTRA_CA_CERTS on what was packed.
  expect((await config()).electronFuses).toEqual({
    runAsNode: true,
    enableNodeOptionsEnvironmentVariable: true,
    enableNodeCliInspectArguments: false,
    enableEmbeddedAsarIntegrityValidation: true,
    onlyLoadAppFromAsar: true,
  })
})
