import { defineConfig } from "@playwright/test"

/**
 * The specs that run at a door too, by their files' names. One that holds
 * no Electron handle comes in once it passes there, whole; of those,
 * these do not yet (#3666):
 * - `thread-card`, `thread-navigation`: `banda act` reached no browser
 *   before P1-7 (#4185), and they are not tried there since;
 * - `projects`, `roma-day`, `limits`: a browser writes no machine's
 *   settings (`device.settings.writes`);
 * - `remote-bytes`, `-git`, `-move`, `-run`, `-settings`, `same-path`:
 *   they need a second machine over ssh;
 * - `themes`: the glass is the desktop's;
 * - `placing`: it tries `banda` itself, whose calls reach the owner's
 *   arrangement, not the browser's (a spec's own go by `asWindow`).
 * `tiles`, `remote-files`, `remote-panes` and `remote-terminal` hold the
 * handle in some tests.
 */
const AT_THE_DOOR = [
  "act.spec.ts",
  "app-view.spec.ts",
  "door-origin.spec.ts",
  "effort.spec.ts",
  "files-agent.spec.ts",
  "files-edit.spec.ts",
  "files-views.spec.ts",
  "safe.spec.ts",
  "sidebar-panes.spec.ts",
  "thread-open.spec.ts",
  "thread-size.spec.ts",
  "top-layer.spec.ts",
]

// The window runs one at a time: each test starts the app and its engine.
export default defineConfig({
  testDir: "e2e",
  // Each test starts the engine and the fake agent from target/debug: none
  // runs unless both were built from this checkout's sources.
  globalSetup: "../../sdk/contract/test/built.ts",
  timeout: 60_000,
  expect: { timeout: 15_000 },
  workers: 1,
  // CI's shards split the tests one by one, not file by file: window.spec.ts
  // alone holds half of them. Each test starts and closes its own window,
  // so none needs another to have run first.
  fullyParallel: true,
  // In CI a test that fails runs once more; the report still names it.
  retries: process.env.CI ? 1 : 0,
  reporter: [["list"]],
  outputDir: "test-results",
  // The shots e2e/themes.spec.ts compares, by their names: CI's own. One
  // missing fails its test, which no retry passes against the shot the
  // first try wrote; scripts/bless-shots.sh keeps what a failed run shot.
  snapshotPathTemplate: "{testDir}/shots/{arg}{ext}",
  use: { trace: "retain-on-failure" },
  projects: [
    { name: "window" },
    // The same specs, the page at an engine's door in a real browser with
    // no window anywhere: a second client shows the same and carries no
    // rule (P1-1 of docs/research/2026-12-07-deep-refactor-plan.md). The
    // specs that hold no Electron handle come in as each passes there;
    // scripts/check.sh runs them as the part `door`.
    {
      name: "page at a door",
      testMatch: AT_THE_DOOR.map((spec) => new RegExp(`/${spec}$`)),
      metadata: { door: true },
    },
    // How the Tiling moves, once more on a screen of 1.6 pixels to the
    // point, as Roma's (ADR 0088, decision 13).
    {
      name: "scale 1.6",
      testMatch: /motion\.spec\.ts$/,
      metadata: { scale: 1.6 },
    },
  ],
})
