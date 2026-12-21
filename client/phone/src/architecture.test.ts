/**
 * The frame's borders (ADR 0202, decisions 3 and 9; #4307):
 * - it takes the client from `@banda/contract` and `@banda/core` and
 *   nothing of the page, the window or a module's Pane;
 * - it names no iroh: the link's crate dials;
 * - the bridge's object in the page is one thing, written by each
 *   system's native view as the page's boot reads it;
 * - its install has no settings of its own, so the supply-chain policy
 *   and `allowBuilds` it runs under are the repository's
 *   (`pnpm-workspace.yaml` at the root), one text.
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import { execFileSync } from "node:child_process"
import { join, relative, resolve } from "node:path"
import { expect, test } from "vitest"

const phone = resolve(__dirname, "..")
/** What a build leaves, anywhere; and the native projects Expo writes. */
const BUILT = new Set(["node_modules", "dist", ".expo", "prebuilt", "build"])
const WRITTEN = new Set(["android", "ios"])
/** The page as built, which `scripts/page.sh` copies in for the native
 * view to serve: the page's code, not the frame's. */
const GIVEN = new Set([
  "modules/banda-page/android/src/main/assets/page",
  "modules/banda-page/ios/page",
])

function sources(folder: string): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name)
    if (!statSync(path).isDirectory())
      return /\.(ts|tsx|js)$/.test(name) ? [path] : []
    return BUILT.has(name) ||
      (folder === phone && WRITTEN.has(name)) ||
      GIVEN.has(relative(phone, path))
      ? []
      : sources(path)
  })
}
const files = sources(phone)
const imports = (path: string) =>
  [
    ...readFileSync(path, "utf8").matchAll(
      /(?:from|import|require\()\s*["']([^"']+)["']/g
    ),
  ].map((match) => match[1])

test("the frame imports the contract and the core, and no page, window or Pane", () => {
  const taken = files.flatMap((path) =>
    imports(path).map((name) => ({ path: relative(phone, path), name }))
  )
  const banda = taken.filter(({ name }) => name.startsWith("@banda/"))
  expect(banda.length).toBeGreaterThan(0)
  expect(
    banda.filter(({ name }) => !/^@banda\/(contract|core)(\/|$)/.test(name))
  ).toEqual([])
  // A path out of the package would reach what a package's name does not.
  expect(
    taken.filter(
      ({ path, name }) =>
        name.startsWith(".") &&
        relative(phone, resolve(phone, path, "..", name)).startsWith("..")
    )
  ).toEqual([])

  const { dependencies } = JSON.parse(
    readFileSync(join(phone, "package.json"), "utf8")
  ) as {
    dependencies: Record<string, string>
  }
  expect(
    Object.keys(dependencies)
      .filter((name) => name.startsWith("@banda/"))
      .sort()
  ).toEqual(["@banda/contract", "@banda/core"])
})

test("hosts alone reads addresses and follows the network, and KeptHosts owns the engines", () => {
  const outside = files.filter((path) => {
    if (!path.startsWith(join(phone, "src")) || /\.test\.ts$/.test(path))
      return false
    const code = readFileSync(path, "utf8")
    return (
      /\bnew\s+Engine\b|\bconnect\s*\(/.test(code) ||
      (path !== join(phone, "src/hosts.ts") &&
        /\bnew\s+KeptHosts\b|\bnative\.machine\s*\(|["']network\.machines["']/.test(
          code
        ))
    )
  })
  expect(outside.map((path) => relative(phone, path))).toEqual([])
})

test("the frame names no iroh", () => {
  const naming = files.filter(
    (path) =>
      path !== __filename && /\biroh\b/i.test(readFileSync(path, "utf8"))
  )
  expect(naming.map((path) => relative(phone, path))).toEqual([])
  expect(readFileSync(join(phone, "package.json"), "utf8")).not.toMatch(/iroh/i)
})

test("the frame sends no message of its own: the Thread does, in the page", () => {
  // What the Person writes crosses the bridge (`Bridge.written`), and the
  // page sends it as its composer would (#4422): a second sender here
  // would lack the Thread's rules.
  // Every method of the Agents' that acts, as the contract's table says.
  const acts = [
    ...readFileSync(
      join(phone, "../../sdk/contract/src/generated/does.ts"),
      "utf8"
    ).matchAll(/"(agents\.\w+)": "act"/g),
  ].map(([, method]) => method)
  expect(acts).toContain("agents.send")
  const sending = files.flatMap((path) => {
    if (path === __filename) return []
    const text = readFileSync(path, "utf8")
    return acts
      .filter((method) => new RegExp(`["'\`]${method}\\b`).test(text))
      .map((method) => `${relative(phone, path)}: ${method}`)
  })
  expect(sending).toEqual([])
})

test("the phone's install has no settings of its own", () => {
  for (const name of ["pnpm-workspace.yaml", ".npmrc", ".pnpmfile.cjs"])
    expect(existsSync(join(phone, name)), name).toBe(false)
  const own = JSON.parse(readFileSync(join(phone, "package.json"), "utf8")) as {
    pnpm?: unknown
  }
  expect(own.pnpm).toBeUndefined()
})

test("each system's view gives the main document the bridge the page's boot reads", () => {
  // The page's side, read as text: the frame imports nothing of it.
  const boot = readFileSync(join(phone, "../web/src/boot/phone.ts"), "utf8")
  const [, bridge] = /type Bridge = \{([\s\S]*?)\n\}/.exec(boot) ?? []
  const fields = [...(bridge ?? "").matchAll(/^ {2}(\w+):/gm)].map(
    ([, field]) => field!
  )
  expect(fields.sort()).toEqual(["hears", "say", "token"])
  expect(boot).toMatch(/\{ bandaPhone\?: Bridge \}/)
  const page = join(phone, "modules/banda-page")
  for (const view of [
    "android/src/main/java/so/banda/page/BandaPageModule.kt",
    "ios/BandaPageModule.swift",
  ]) {
    const native = readFileSync(join(page, view), "utf8")
    const [, object] =
      /window\.bandaPhone\s*=\s*\{([\s\S]*?)\n?\s*\}[;\n]/.exec(native) ?? []
    expect(object, view).toBeDefined()
    for (const field of fields)
      expect(object, `${view}: ${field}`).toMatch(
        new RegExp(`\\b${field}\\s*:`)
      )
  }
})

test("the look is written once: no colour and no length outside look.ts", () => {
  // A colour is a hex or an rgb() in a string; a length is a number a
  // style's key is given. The Marks are the kit's drawing, written by a
  // script; lucide's paths are no colour and no style.
  const own = files.filter(
    (path) =>
      path.startsWith(join(phone, "src")) &&
      !/\.test\.ts$/.test(path) &&
      !["look.ts", "marks.ts"].includes(relative(join(phone, "src"), path))
  )
  const written = own.flatMap((path) =>
    readFileSync(path, "utf8")
      .split("\n")
      .flatMap((line, at) =>
        /["'`](#[0-9a-f]{3,8}|rgba?\()/i.test(line) ||
        // 0 and 1 are no length of the look: an edge, a flex.
        (/^\s*[a-zA-Z]+: -?(\d+\.?\d*|\.\d+),?$/.test(line) &&
          !/: [01],?$/.test(line))
          ? [`${relative(phone, path)}:${at + 1}: ${line.trim()}`]
          : []
      )
  )
  expect(written).toEqual([])
})

test("the Marks are what the kit's drawing gives", () => {
  const says = execFileSync(
    process.execPath,
    [join(phone, "scripts/marks.mjs"), "--print"],
    { encoding: "utf8" }
  )
  expect(readFileSync(join(phone, "src/marks.ts"), "utf8")).toBe(says)
})
