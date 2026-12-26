import js from "@eslint/js"
import globals from "globals"
import reactHooks from "eslint-plugin-react-hooks"
import reactRefresh from "eslint-plugin-react-refresh"
import tseslint from "typescript-eslint"
import { defineConfig, globalIgnores } from "eslint/config"

/** The client's core (ADR 0089, decision 1). */
const CORE = "client/core/src/**/*.{ts,tsx}"

/** The contract's client, which every client takes, the window's main
 * process too, where no page is. */
const CONTRACT = "sdk/contract/src/**/*.{ts,tsx}"

/** What only a browser's page has, as globals. */
const DOM_GLOBALS = [
  "window",
  "document",
  "localStorage",
  "sessionStorage",
  "navigator",
  "location",
]

/** The contract's files that still read the page's globals, by name: a
 * list that only falls. */
// list: contract-dom
const CONTRACT_DOM = []

/** The one file of the contract that reads them, by design (P4-13): what
 * a client takes from where it runs, a page's own by default, and what a
 * client with no page says instead. */
const RUNS = "sdk/contract/src/runs.ts"

/** What a page or a browser gives a client that the contract takes from
 * `runs.ts` alone: a client with no page gives its own there. */
const RUNS_GLOBALS = ["WebSocket", "crypto"]

/** What the core never imports (ADR 0089, decision 11): no DOM renderer,
 * no Electron or Node, no kit, no page, no desktop, no App or platform
 * part. It takes the contract, and React only in its bindings. Each block
 * adds the DOM renderer's rule, which a test of the bindings bends. */
const NO_DOM = {
  regex: "^react-dom(/.*)?$",
  message: "The core draws nothing: no react-dom (ADR 0089).",
}
const CORE_BORDERS = [
  {
    regex: "^(electron(/.*)?|node:.*)$",
    message: "The core runs on every client: no Electron or Node (ADR 0089).",
  },
  {
    regex:
      "^@banda/(ui|web|desktop|desktop-kit|[\\w-]+-pane|[\\w-]+-desktop)(/.*)?$",
    message:
      "The core imports no kit, no page, no desktop and no App: they import it (ADR 0089).",
  },
]

/** What is called instead; the core and the contract take no kit. */
const SIGNAL =
  "within(ms, stop) of @banda/ui/lib/within, or the caller's own signal"
const MARKS = "markFound of @banda/ui/lib/mark-found"
const ADDRESS = "asUrl of @banda/ui/lib/as-url, or `new URL` in a try"

/** What an older Safari lacks, by the version that has it: the page never
 * calls it (#4182, #5542, #5544). */
const NEWER_SAFARI = [
  ["AbortSignal", "timeout", "16", SIGNAL],
  ["AbortSignal", "any", "17.4", SIGNAL],
  ["CSS", "highlights", "17.2", MARKS],
  ["URL", "canParse", "17", ADDRESS],
  ["URL", "parse", "18", ADDRESS],
].map(([object, property, since, instead]) => ({
  object,
  property,
  message: `Safari has it from ${since} alone: ${instead}.`,
}))

export default defineConfig([
  globalIgnores([
    "**/dist",
    "**/out",
    "**/node_modules",
    "**/.astro",
    "sdk/contract/src/generated",
    "target",
    "client/desktop/test-results",
    // T3 Code's terminal adapter, vendored as it is: a newer pin is a copy.
    "client/ghostty/src/t3",
  ]),
  {
    files: ["**/*.{ts,tsx}"],
    extends: [
      js.configs.recommended,
      tseslint.configs.recommended,
      reactHooks.configs.flat.recommended,
      reactRefresh.configs.vite,
    ],
    languageOptions: {
      globals: { ...globals.browser, ...globals.node },
    },
    rules: {
      "react-refresh/only-export-components": "off",
    },
  },
  {
    // The window's main process has no React; Effect's `Service.use` is
    // not a hook (ADR 0020).
    files: [
      "client/desktop/src/**/*.ts",
      "client/desktop-kit/src/**/*.ts",
      "apps/*/desktop/src/**/*.ts",
      "platform/*/desktop/src/**/*.ts",
    ],
    rules: { "react-hooks/rules-of-hooks": "off" },
  },
  {
    // What the page is built from.
    files: [
      CORE,
      CONTRACT,
      "client/{ghostty,ui,web}/src/**/*.{ts,tsx}",
      "{apps,platform}/*/pane/src/**/*.{ts,tsx}",
    ],
    ignores: ["**/*.test.{ts,tsx}"],
    rules: { "no-restricted-properties": ["error", ...NEWER_SAFARI] },
  },
  {
    // The client's core reads no device (ADR 0089, decision 1): what only
    // a browser or the desktop has comes through the Window's device
    // port, never as a global.
    files: [CORE],
    rules: {
      "no-restricted-globals": [
        "error",
        ...[...DOM_GLOBALS, "process"].map((name) => ({
          name,
          message:
            "The core has no device: the Window's device port has it (ADR 0089).",
        })),
      ],
      "no-restricted-imports": [
        "error",
        { patterns: [NO_DOM, ...CORE_BORDERS] },
      ],
    },
  },
  {
    // Its React bindings are `@banda/core/react`: the rest of it imports
    // no React, so Electron main and a worker can take it in.
    files: [CORE],
    ignores: ["client/core/src/react/**"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          patterns: [
            NO_DOM,
            ...CORE_BORDERS,
            {
              regex: "^react(/.*)?$",
              message: "Only client/core/src/react imports React (ADR 0089).",
            },
          ],
        },
      ],
    },
  },
  {
    // The contract's client needs no DOM: it reads none of the page's
    // globals, on `globalThis` either, and imports no DOM renderer. A
    // socket, crypto and the build's version it takes from `runs.ts`.
    files: [CONTRACT],
    ignores: [
      "sdk/contract/src/generated/**",
      "sdk/contract/src/**/*.test.{ts,tsx}",
      ...CONTRACT_DOM,
      RUNS,
    ],
    rules: {
      "no-restricted-globals": [
        "error",
        {
          globals: [
            ...DOM_GLOBALS.map((name) => ({
              name,
              message: "The contract's client runs where no page is: no DOM.",
            })),
            ...RUNS_GLOBALS.map((name) => ({
              name,
              message:
                "The contract's client takes it from where it runs: here(), in runs.ts (P4-13).",
            })),
          ],
          checkGlobalObject: true,
        },
      ],
      "no-restricted-syntax": [
        "error",
        {
          selector: "MetaProperty[meta.name='import']",
          message:
            "The contract's client takes its build's version from where it runs: here().version(), in runs.ts (P4-13).",
        },
      ],
      "no-restricted-imports": ["error", { patterns: [NO_DOM] }],
    },
  },
  {
    // A test of the React bindings draws to text, as the page's tests do.
    files: ["client/core/src/react/**/*.test.{ts,tsx}"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          patterns: [
            { ...NO_DOM, regex: "^react-dom(?!/server$)(/.*)?$" },
            ...CORE_BORDERS,
          ],
        },
      ],
    },
  },
])
