#!/usr/bin/env node
// Measures how the window of a trial draws long Tasks, at rest and while
// their Agents work, so a change to the window's speed says its numbers
// before and after (#2448). It writes the Tasks with the fake agent's
// `toil`, opens them in the trial's window, shows one Task's card
// and runs `scripts/drive.mjs profile` twice.
//
//   scripts/try.sh --hidden --detach
//   scripts/bench.mjs [--trial SLUG] [--tasks 8] [--turns 30] [--calls 60]
//                     [--seconds 12] [--others 0]
//
// Each of TASKS Tasks is TURNS turns of CALLS tool calls, some 1.4 entries
// a call, written anew each run. Then one turn more works in each, its
// events 50 ms apart, for the second measure, and is stopped after it.
// OTHERS more Tasks of one short turn stand in the list beside them, as a
// Person's hundred do: what the list costs shows with them. A run takes
// its Project and Tasks out of the trial as it ends, so runs compare.
// Between the two it says what one row more costs a Thread: the style the
// page works out again when a row is added to the first Task's, and when
// it is taken out.

import { execFileSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { homedir, tmpdir } from "node:os"
import { basename, dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"

const scripts = dirname(fileURLToPath(import.meta.url))
const { values: options } = parseArgs({
  options: {
    trial: { type: "string" },
    tasks: { type: "string", default: "8" },
    turns: { type: "string", default: "30" },
    calls: { type: "string", default: "60" },
    seconds: { type: "string", default: "12" },
    others: { type: "string", default: "0" },
    help: { type: "boolean", short: "h" },
  },
})
if (options.help) {
  const text = readFileSync(fileURLToPath(import.meta.url), "utf8")
  const head = text.split("\nimport ")[0].split("\n").slice(1)
  console.log(head.map((line) => line.replace(/^\/\/ ?/, "")).join("\n"))
  process.exit(0)
}
const fail = (words) => {
  console.error(`bench.mjs: ${words}`)
  process.exit(1)
}
const slug = options.trial ?? basename(dirname(scripts))
// Where try.sh and drive.mjs look for trials, as they do.
const trials =
  process.env.BANDA_TRIALS ||
  join(
    process.env.XDG_STATE_HOME || join(homedir(), ".local/state"),
    "banda-trial"
  )
const trial = join(trials, slug)
const [count, turns, calls] = [options.tasks, options.turns, options.calls].map(
  Number
)
const pause = (ms) => new Promise((done) => setTimeout(done, ms))

/** One call of the trial's engine, in `project` where it is one's. */
function call(method, params = {}, project) {
  let said
  try {
    said = execFileSync(
      join(trial, "banda"),
      [
        "call",
        ...(project ? ["--project", project] : []),
        method,
        JSON.stringify(params),
      ],
      {
        encoding: "utf8",
        maxBuffer: 1 << 30,
        stdio: ["ignore", "pipe", "pipe"],
      }
    )
  } catch (error) {
    said = error.stdout
    if (!said) fail(`no trial ${slug} runs: scripts/try.sh --hidden --detach`)
  }
  const answer = JSON.parse(said)
  if (answer.error) fail(`${method}: ${answer.error.message}`)
  return answer.ok
}
const drive = (...args) =>
  execFileSync(join(scripts, "drive.mjs"), ["--trial", slug, ...args], {
    encoding: "utf8",
  })

/** How many turns of the Tasks wait or run, and the ones that run. */
function turnsLeft(project, tasks) {
  const left = tasks.flatMap((task) =>
    call("agents.task", { task }, project).turns.filter((turn) =>
      ["queued", "running"].includes(turn.state)
    )
  )
  return left
}

// The Tasks, written anew each time: a run leaves a stopped turn in each,
// and the next would measure other Tasks than this one did.
const folder = mkdtempSync(join(tmpdir(), "banda-bench-"))
const project = call("projects.add", { folder, name: "bench" }).id
const text = `toil ${calls}`
const tasks = []
for (let one = 0; one < count; one++) {
  const task = call("agents.send", { harness: "fake", text }, project).task
  for (let turn = 1; turn < turns; turn++)
    call("agents.send", { task, text }, project)
  tasks.push(task)
}
// The others, which stand in the list alone.
const others = []
for (let one = 0; one < Number(options.others); one++)
  others.push(
    call("agents.send", { harness: "fake", text: "hi" }, project).task
  )
console.error(
  `Writing ${count} Tasks of ${turns} turns of ${calls} calls each, and ${others.length} others:`
)
for (;;) {
  const left = turnsLeft(project, [...tasks, ...others]).length
  if (left === 0) break
  process.stderr.write(`\r  ${left} turns to go `)
  await pause(2000)
}
console.error("")

// They alone in the window. All stay mounted while one card shows.
for (const workspace of call("workspaces.list").workspaces)
  for (const column of workspace.columns)
    for (const pane of column.panes) call("workspaces.close", { pane: pane.id })
// Each with its Harness, as the sidebar opens one: a Task's Pane with its
// ID alone breaks (#3284).
const panes = tasks.map(
  (task) =>
    call("workspaces.open", {
      project,
      kind: "agents.task",
      args: { thread: task, harness: "fake" },
    }).pane
)
const entries = call("agents.task", { task: tasks[0] }, project).items.length
drive("wait", "[data-next-card]")
// A fresh trial asks its first run's question over the window, and the
// page under its blurred backdrop is another page to draw: answered as a
// Person does who ticks neither box.
drive(
  "eval",
  `(() => {
    const asked = [...document.querySelectorAll("[role=dialog]")].find(
      (dialog) => dialog.textContent.includes("Help make Banda better?")
    )
    const button = [...(asked?.querySelectorAll("button") ?? [])].find(
      (button) => button.textContent === "Continue"
    )
    button?.click()
    return Boolean(button)
  })()`
)
// The workspace in front may be empty after closing its last Pane.
const index = call("workspaces.list").workspaces.findIndex((workspace) =>
  workspace.columns.some((column) =>
    column.panes.some((pane) => pane.id === panes[0])
  )
)
if (index < 0) fail("the first Task's Pane is missing")
execFileSync(join(trial, "banda"), [
  "act",
  "workspace.go",
  "--args",
  JSON.stringify({ index }),
])
// A hidden Thread has messages too. Measure only the one in front (#5098).
const opened = panes.map((id) => `[data-tile="${id}"]`).join(",")
const shown = `[data-next-card] :is(${opened})[data-focused=true]`
drive("wait", `${shown} [data-slot=message-scroller-item]`)
await pause(3000)

console.log(
  `${count} Tasks open, each of ${entries} entries in ${turns} turns, at rest.`
)
console.log(drive("profile", "5"))

// A row more: the middle one of nine tries, each read back at once, so
// the time is the style and layout the row asked for and nothing else.
const row = drive(
  "eval",
  `(() => {
    const content = document.querySelector('${shown} [data-slot=message-scroller-content]')
    if (!content?.checkVisibility()) throw new Error("The measured Thread is hidden")
    const middle = (times) => times.sort((a, b) => a - b)[4].toFixed(1)
    const added = [], taken = []
    for (let one = 0; one < 9; one++) {
      const row = document.createElement("div")
      row.setAttribute("data-slot", "message-scroller-item")
      void content.offsetHeight
      let from = performance.now()
      content.append(row)
      void content.offsetHeight
      added.push(performance.now() - from)
      from = performance.now()
      row.remove()
      void content.offsetHeight
      taken.push(performance.now() - from)
    }
    return \`\${middle(added)} ms added, \${middle(taken)} ms taken out\`
  })()`
)
console.log(`A row more in a Thread costs ${JSON.parse(row)}.\n`)

for (const task of tasks)
  call("agents.send", { task, text: "toil 1000 paced" }, project)
await pause(2000)
console.log("The same Tasks while each one's Agent works.")
console.log(drive("profile", options.seconds))
for (const turn of turnsLeft(project, tasks))
  call("agents.stop", { turn: turn.id }, project)
// The run's Project goes with its Tasks and its folder, so the next run
// measures the trial as this one found it: the list costs by what stands
// in it.
while (turnsLeft(project, tasks).length > 0) await pause(500)
call("projects.remove", { project })
rmSync(folder, { recursive: true, force: true })
