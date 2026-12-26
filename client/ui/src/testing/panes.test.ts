/**
 * A Pane reaches the engine only through the API, and looks like the rest
 * of the window only through client/ui (docs/architecture.md, "Checks that
 * hold the shape"): one walk over every App's and platform part's
 * `pane/src`, its tests too.
 */
import { existsSync } from "node:fs"
import { join, relative } from "node:path"
import { expect, test } from "vitest"
import { beyond, code, imports, parts, sources } from "./architecture"

const root = join(import.meta.dirname, "../../../..")

/** The API, as every Pane takes it. */
const API = [
  /^@banda\/contract$/,
  // The client's core, by the one door an App takes to it (ADR 0089).
  /^@banda\/core\/react$/,
  /^@banda\/ui\//,
  /^react$/,
  /^lucide-react$/,
  /^\.\.?\//,
]
/** A test may also read files and use its runner. */
const TEST = [/^node:/, /^vitest$/]

/** The contract's words each part's Pane speaks beyond its root, by the
 * part's id: its own module's, and those of the modules it asks by name. */
const CONTRACT: Record<string, string[]> = {
  // The look and the settings contract too: the module's own files come
  // with the look, and it writes them (ADR 0016). The desktop bridge (ADR
  // 0028), the Harnesses' words, which its Threads run on (ADR 0040), and
  // the files a reply's paths name (ADR 0106, step 3c). What a Visual's
  // page and its frame say, which the window's main and the machine's
  // browser take too (ADR 0132, decision 7).
  agents: [
    "agents",
    "files",
    "harnesses",
    "look",
    "settings",
    "bridge",
    "visual",
  ],
  // The browser's contract says what `browser.toml` holds: where the tabs
  // go, and the search. The bridge says what the desktop does for the
  // browser (ADR 0028). The settings' say what its section of Settings
  // is about, and write a value as TOML.
  browser: ["browser", "bridge", "settings"],
  clock: [],
  // And the words of the modules it asks by name: the Agents' Threads and
  // the files their turns work on, and the Harnesses' colours (ADR 0073,
  // decision 9).
  files: ["files", "settings", "agents", "harnesses"],
  git: ["git", "agents"],
  pulls: ["pulls"],
  // The settings' say what its section of Settings is about.
  terminal: ["terminal", "settings"],
  // An App's views and settings, which this Pane draws for every App, and
  // a setting's title.
  apps: ["apps", "settings"],
  // The limits and usage it shows, its look written as TOML.
  harnesses: ["harnesses", "settings"],
  // What a machine says to tell of (ADR 0196). How the Person is told, a
  // setting of the look, and the desktop's own notice (ADR 0028).
  notifications: ["notifications", "look", "bridge"],
}

/**
 * What a Pane imports beyond the API, by file: a list that only falls.
 */
// list: pane-imports-beyond-api
const BEYOND = [
  // PDF.js draws a PDF, loaded only as one is shown (ADR 0073, decision
  // 6), as Ghostty draws a terminal.
  "apps/files/pane/src/views/pdf-worker.ts: pdfjs-dist/legacy/build/pdf.worker.min.mjs",
  "apps/files/pane/src/views/pdf.tsx: pdfjs-dist/legacy/build/pdf.mjs",
  "apps/files/pane/src/views/pdf.tsx: pdfjs-dist/wasm/jbig2.wasm?url",
  "apps/files/pane/src/views/pdf.tsx: pdfjs-dist/wasm/openjpeg.wasm?url",
  "apps/files/pane/src/views/pdf.tsx: pdfjs-dist/wasm/qcms_bg.wasm?url",
  // Ghostty draws the screen: T3 Code's adapter, vendored in client/ghostty.
  "apps/terminal/pane/src/TerminalPane.tsx: @banda/ghostty",
  "apps/terminal/pane/src/theme.ts: @banda/ghostty",
  // Recharts' marks inside client/ui's chart frame, which takes no marks
  // of its own yet.
  "platform/apps/pane/src/ChartNode.tsx: recharts",
  // A test draws a tree to text, as the page's tests do.
  "platform/apps/pane/src/TreeView.test.tsx: react-dom/server",
  // The Usage chart's marks, as the App's chart above.
  "platform/harnesses/pane/src/DaysChart.tsx: recharts",
]

test("every Pane imports only the API, the core, client/ui and React, but the listed", () => {
  const panes = [...parts(root)]
    .map(([id, folder]) => [id, join(folder, "pane/src")] as const)
    .filter(([, folder]) => existsSync(folder))
  expect(panes.map(([id]) => id).sort()).toEqual(Object.keys(CONTRACT).sort())
  const found = panes.flatMap(([id, folder]) => {
    const words = CONTRACT[id]!.map(
      (word) => new RegExp(`^@banda/contract/${word}$`)
    )
    return sources(folder).flatMap((file) => {
      const test = /\.test\.tsx?$|testing\.ts$/.test(file)
      const allowed = [...API, ...words, ...(test ? TEST : [])]
      return imports(code(file))
        .filter((name) => !allowed.some((rule) => rule.test(name)))
        .map((name) => `${relative(root, file)}: ${name}`)
    })
  })
  expect(beyond(found, BEYOND), "imports beyond the API").toEqual([])
  expect(beyond(BEYOND, found), "listed and no longer imported").toEqual([])
})
