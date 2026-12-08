// The window's tests that failed, and those that passed only on their
// retry, as lines of ci.yml's summary (scripts/check.sh's `report`):
// `<part>\t<failed|flaky>\t<file:line>\t<title>`.
//
//   node ci/playwright-report.mjs <part> <Playwright's JSON report>
import { readFileSync } from "node:fs"

const [part, path] = process.argv.slice(2)
const report = JSON.parse(readFileSync(path, "utf8"))
const outcomes = { unexpected: "failed", flaky: "flaky" }

const walk = (suite, titles) => {
  const inside = suite.file === suite.title ? titles : [...titles, suite.title]
  for (const spec of suite.specs ?? []) {
    for (const test of spec.tests) {
      const outcome = outcomes[test.status]
      if (!outcome) continue
      const title = [...inside, spec.title].join(" › ")
      const where = `client/desktop/e2e/${spec.file}:${spec.line}`
      console.log(
        [part, outcome, where, `[${test.projectName}] ${title}`].join("\t")
      )
    }
  }
  for (const child of suite.suites ?? []) walk(child, inside)
}
for (const suite of report.suites ?? []) walk(suite, [])
