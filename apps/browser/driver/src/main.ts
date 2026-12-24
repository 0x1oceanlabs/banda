/**
 * The driver as the engine starts it (ADR 0132, decision 3):
 *
 *   node browser-driver.mjs --chromium <chrome-headless-shell> [--first-tab <n>]
 *     [--lists <file>]
 *
 * Requests come on its input and answers go to its output, a line each
 * (lines.ts); what it has to say besides goes to its errors. It ends
 * when its input closes. Chromium always runs in its sandbox, and nothing
 * given here, as an argument or in the environment, starts it without.
 */
import { parseArgs } from "node:util"
import { browsers } from "./browsers"
import { serve } from "./lines"

const usage = () => {
  console.error(
    "browser-driver --chromium <chrome-headless-shell> [--first-tab <n>] [--lists <file>]"
  )
  process.exit(2)
}

const { values } = (() => {
  try {
    return parseArgs({
      options: {
        chromium: { type: "string" },
        "first-tab": { type: "string", default: "1" },
        lists: { type: "string" },
      },
    })
  } catch {
    return usage()
  }
})()
const firstTab = Number(values["first-tab"])
if (!values.chromium || !Number.isSafeInteger(firstTab) || firstTab < 1) usage()

// What Playwright leaves unhandled, as of a page that calls its binding with
// no JSON, is said, and the driver goes on: it holds every Agent's tab
// (#5375). A page can cause as much as it likes: the first few are said.
let said = 0
process.on("unhandledRejection", (error) => {
  if (said++ < 20) console.error("unhandledRejection:", error)
})

await serve(
  process.stdin,
  process.stdout,
  browsers({ chromium: values.chromium!, firstTab, lists: values.lists })
)
// Its last answers are written before it goes.
process.stdout.write("", () => process.exit(0))
