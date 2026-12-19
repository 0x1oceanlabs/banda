/**
 * The frame's borders (ADR 0202, decisions 3 and 9; #4307):
 * - it takes the client from `@banda/contract` and `@banda/core` and
 *   nothing of the page, the window or a module's Pane;
 * - it names no iroh: the link's crate dials;
 * - its install has no settings of its own, so the supply-chain policy
 *   and `allowBuilds` it runs under are the repository's
 *   (`pnpm-workspace.yaml` at the root), one text.
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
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

test("the frame names no iroh", () => {
  const naming = files.filter(
    (path) =>
      path !== __filename && /\biroh\b/i.test(readFileSync(path, "utf8"))
  )
  expect(naming.map((path) => relative(phone, path))).toEqual([])
  expect(readFileSync(join(phone, "package.json"), "utf8")).not.toMatch(/iroh/i)
})

test("the phone's install has no settings of its own", () => {
  for (const name of ["pnpm-workspace.yaml", ".npmrc", ".pnpmfile.cjs"])
    expect(existsSync(join(phone, name)), name).toBe(false)
  const own = JSON.parse(readFileSync(join(phone, "package.json"), "utf8")) as {
    pnpm?: unknown
  }
  expect(own.pnpm).toBeUndefined()
})
