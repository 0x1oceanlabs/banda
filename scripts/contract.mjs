// Checks that this change keeps the engine's contract good for the windows
// of the last Dev (ADR 0119, decision 6; ADR 0086, decision 6): machines
// update apart, so a window and an engine a version apart work together.
//
//   node scripts/contract.mjs [base]
//
// It compares the methods of sdk/contract/src/generated here with those at
// <base>: by default where this branch left origin/main, or, on main
// itself, the commit before, the last Dev. For a client built at <base>:
//
// - each method it calls is still here, of the same kind;
// - the params it sends are still taken: no new required field, no
//   narrower type;
// - the answer it reads still reads: no field gone, no wider type.
//
// TypeScript says which: an old method's params must be assignable to the
// new ones, and a new answer to the old one.
//
// It compares the facts too, each part's as its `facts!` declares them
// (Facts.ts), by `<module>.<kind>`: a fact still here, a client built at
// <base> reads its payload as written now, and this one reads it as the
// log holds it from <base>. Where <base> has no Facts.ts yet, its facts
// are read from the same types at <base>. TypeScript sees no serde default:
// a fact's field an old log lacks is `#[ts(optional)]` too.
//
// A break that is meant is said in a commit of the branch, one trailer per
// method, with what an older window does without it:
//
//   Contract-Break: agents.snooze, renamed agents.later; an older window's Later fails until it updates
//
// The window of another build then lacks that method until it updates.
//
//   node scripts/contract.mjs --stable <tag>
//
// compares with the last Stable instead (ADR 0183, decision 7), as ci's
// `ts` runs it: a Banda of that Stable calling this one. The other way,
// this one calling a Stable's engine, is decision 4's: a call it lacks
// is refused by name, which ci/two-way.sh runs. A trailer excuses
// nothing there: a break is let through only when this build's lowest
// protocol rose past the Stable's highest, so a Banda of that Stable is
// refused with Update rather than misread (`kernel/README.md` says when
// the range rises).
import { execFileSync } from "node:child_process"
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { createRequire } from "node:module"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"

const GENERATED = "sdk/contract/src/generated"
const git = (...args) =>
  execFileSync("git", args, {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "ignore"],
  }).trim()
const tried = (...args) => {
  try {
    return git(...args)
  } catch {
    return undefined
  }
}

const head = git("rev-parse", "HEAD")
const [given, tag] = process.argv.slice(2)
const stable = given === "--stable" ? tag : undefined
let base = given ?? tried("merge-base", "HEAD", "origin/main")
if (given === "--stable") {
  if (!stable) {
    console.error("contract: --stable takes the last Stable's tag")
    process.exit(2)
  }
  if (tried("rev-parse", `${stable}^{commit}`) === head) {
    console.log(`contract: this is ${stable}; nothing to check`)
    process.exit(0)
  }
  base = stable
} else if (!base || git("rev-parse", base) === head)
  base = tried("rev-parse", "HEAD~1")
if (!base) {
  console.log("contract: no commit to compare with; nothing to check")
  process.exit(0)
}
// A shallow checkout, as CI's, may not have it yet.
if (tried("cat-file", "-e", `${base}^{commit}`) === undefined) {
  if (tried("fetch", "--quiet", "--depth=1", "origin", base) === undefined) {
    console.error(`contract: cannot fetch ${base} from origin`)
    process.exit(2)
  }
}
base = git("rev-parse", base)
if (tried("cat-file", "-e", `${base}:${GENERATED}/Methods.ts`) === undefined) {
  console.log(
    `contract: ${base.slice(0, 9)} has no ${GENERATED}; nothing to check`
  )
  process.exit(0)
}

// The protocols a build at `rev` speaks: its range, or the one protocol
// of a build from before ranges.
const protocols = (rev) => {
  const read = (file) =>
    (rev
      ? tried("show", `${rev}:${GENERATED}/${file}.ts`)
      : existsSync(`${GENERATED}/${file}.ts`)
        ? readFileSync(`${GENERATED}/${file}.ts`, "utf8")
        : undefined
    )?.replace(/\s+/g, "")
  const range = read("PROTOCOL_RANGE")?.match(/min:(\d+),max:(\d+)/)
  if (range) return { min: Number(range[1]), max: Number(range[2]) }
  const one = Number(read("PROTOCOL")?.match(/=(\d+)/)?.[1])
  if (Number.isInteger(one)) return { min: one, max: one }
  console.error(
    `contract: no protocols read in ${GENERATED} at ${rev ?? "this tree"}`
  )
  process.exit(2)
}
if (stable) {
  const [old, now] = [protocols(base), protocols()]
  if (now.min > old.max) {
    console.log(
      `contract: this build speaks protocols ${now.min} to ${now.max}, past ${stable}'s ${old.max}: a Banda of it is refused with Update, so nothing of its contract is kept`
    )
    process.exit(0)
  }
}

// What the branch's commits say they break on purpose; against a Stable,
// nothing: only the range lets a break through.
const said = new Map()
const log = stable
  ? ""
  : (tried(
      "log",
      "--format=%(trailers:key=Contract-Break,valueonly,separator=%x00)%x00",
      `${base}..HEAD`
    ) ?? "")
for (const line of log
  .split("\0")
  .map((l) => l.trim())
  .filter(Boolean)) {
  const [method, ...why] = line.split(",")
  said.set(method.trim(), why.join(",").trim())
}

const work = mkdtempSync(join(tmpdir(), "banda-contract-"))
try {
  // The generated types are over Node's megabyte for a child's output.
  const archive = execFileSync("git", ["archive", base, GENERATED], {
    maxBuffer: 1 << 28,
  })
  execFileSync("tar", ["-x", "-C", work], { input: archive })
  cpSync(join(work, GENERATED), join(work, "old"), { recursive: true })
  cpSync(GENERATED, join(work, "new"), { recursive: true })
  facted(work)

  const meant =
    [...said.keys()].map((m) => JSON.stringify(m)).join(" | ") || "never"
  const checks = {
    factGone: "Exclude<keyof OldFact, keyof NewFact>",
    factRead: `{ [F in SharedFact]: [NewFact[F]] extends [OldFact[F]] ? never : F }[SharedFact]`,
    factLog: `{ [F in SharedFact]: [OldFact[F]] extends [NewFact[F]] ? never : F }[SharedFact]`,
    gone: "Exclude<keyof Old, keyof New>",
    kind: `{ [M in Shared]: [New[M]["kind"]] extends [Old[M]["kind"]] ? never : M }[Shared]`,
    params: `{ [M in Shared]: [Old[M]["params"]] extends [New[M]["params"]] ? never : M }[Shared]`,
    answer: `{ [M in Shared]: [New[M]["answer"]] extends [Old[M]["answer"]] ? never : M }[Shared]`,
  }
  const names = Object.keys(checks)
  const prelude = [
    `import type { Methods as Old } from "./old/Methods"`,
    `import type { Methods as New } from "./new/Methods"`,
    `import type { Facts as OldFacts } from "./old/Facts"`,
    `import type { Facts as NewFacts } from "./new/Facts"`,
    // Each fact by `<module>.<kind>`, with its payload.
    `type Keyed<F> = { [P in keyof F & string]: F[P] extends infer U ? U extends { kind: infer K extends string } ? { key: \`\${P}.\${K}\`; payload: U extends { payload: infer X } ? X : undefined } : never : never }[keyof F & string]`,
    `type Flat<F> = { [E in Keyed<F> as E["key"]]: E["payload"] }`,
    `type OldFact = Flat<OldFacts>`,
    `type NewFact = Flat<NewFacts>`,
    `type SharedFact = keyof OldFact & keyof NewFact`,
    `type Meant = ${meant}`,
    `type Shared = keyof Old & keyof New`,
    `type Expect<T extends never> = T`,
  ]
  writeFileSync(
    join(work, "check.ts"),
    [
      ...prelude,
      ...names.map(
        (name) =>
          `export type ${name} = Expect<Exclude<${checks[name]}, Meant>>`
      ),
      "",
    ].join("\n")
  )
  const tsc = join(
    dirname(createRequire(import.meta.url).resolve("typescript/package.json")),
    "bin/tsc"
  )
  let output = ""
  try {
    execFileSync(
      process.execPath,
      [
        tsc,
        "--ignoreConfig",
        "--noEmit",
        "--strict",
        "--skipLibCheck",
        "--target",
        "es2022",
        "--module",
        "esnext",
        "--moduleResolution",
        "bundler",
        "check.ts",
      ],
      { cwd: work, encoding: "utf8" }
    )
  } catch (error) {
    output = `${error.stdout ?? ""}${error.stderr ?? ""}`
  }

  // What is said, of the last Stable or of the last Dev.
  const say = stable
    ? {
        older: `a Banda of ${stable}`,
        breaks: `The contract breaks Bandas of ${stable} (ADR 0183, decision 7):`,
        fix:
          `Keep the old method or field beside the new one, or raise PROTOCOLS' min past ${stable}'s max\n` +
          "(kernel/src/devices.rs), so a Banda of it is refused with Update: a trailer excuses no break against a Stable.",
        works: `contract: Bandas of ${stable} work with this one`,
      }
    : {
        older: "a window of the last Dev",
        breaks: `The contract breaks windows of ${base.slice(0, 9)} (ADR 0119, decision 6):`,
        fix:
          "Keep the old method or field beside the new one, make the new field optional (a fact's: #[ts(optional)] too), or say the break\n" +
          "in a commit's trailer: Contract-Break: <method>, <what an older window does without it>",
        works: `contract: the windows of ${base.slice(0, 9)} work with this engine`,
      }

  const why = {
    factGone: `a fact gone: the log keeps it, and this build reads it no more`,
    factRead: `a fact ${say.older} cannot read as written now (a field gone, or a wider type)`,
    factLog: `a fact this build cannot read as the log holds it (a new required field, or a narrower type)`,
    gone: `gone: ${say.older} calls it`,
    kind: `another kind: ${say.older} sends it as it was`,
    params: `takes less: ${say.older} sends what it took (a new required field, or a narrower type)`,
    answer: `answers more: ${say.older} cannot read it (a field gone, or a wider type)`,
  }
  const broken = []
  for (const line of output.split("\n")) {
    const at = line.match(/^check\.ts\((\d+),/)
    if (!at) continue
    const name = names[Number(at[1]) - prelude.length - 1]
    const methods = [...line.matchAll(/"([a-z_]+\.[a-z_.-]+)"/g)].map(
      (m) => m[1]
    )
    if (!name || !methods.length) {
      broken.push(line)
      continue
    }
    for (const method of new Set(methods))
      broken.push(`${method}: ${why[name]}`)
  }
  if (output && !broken.length) {
    console.error(output)
    throw new Error("contract: TypeScript failed on the comparison itself")
  }
  for (const [method, what] of said) {
    console.log(
      `contract: ${method} breaks on purpose: ${what || "(no reason given)"}`
    )
  }
  if (broken.length) {
    console.error(say.breaks)
    for (const line of broken) console.error(`  ${line}`)
    console.error(say.fix)
    process.exit(1)
  }
  console.log(say.works)
} finally {
  rmSync(work, { recursive: true, force: true })
}

/** Gives `work`'s old tree a Facts.ts where <base> has none yet, from the
 * types the new one names that <base> has. Remove once the last Stable
 * holds a Facts.ts (P4-4 of #2571). */
function facted(work) {
  const now = join(work, "new", "Facts.ts")
  const old = join(work, "old", "Facts.ts")
  if (existsSync(old)) return
  const kept = readFileSync(now, "utf8")
    .split("\n")
    .map((line) =>
      line.match(/^import type \{ (\w+) as (\w+)_facts \} from "\.\/(.+)"$/)
    )
    .filter((at) => at && existsSync(join(work, "old", `${at[3]}.ts`)))
  writeFileSync(
    old,
    [
      ...kept.map((at) => at[0]),
      `export type Facts = {`,
      ...kept.map((at) => `  ${at[2]}: ${at[2]}_facts`),
      `}`,
      "",
    ].join("\n")
  )
}
