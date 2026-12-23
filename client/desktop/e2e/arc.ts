/**
 * The machine "arc" for the end-to-end tests, as much another machine as
 * one computer can make it (ADR 0106, step 1a′). ssh is a fake first on
 * the window's PATH, as in hosts.spec.ts: it runs what main asks there
 * with arc's own folders, and forwards the port itself, as ssh does. Two
 * things keep arc from being this machine under another name.
 *
 * Its disk. Where bwrap can make a mount namespace, everything that runs
 * on arc runs in one where arc's own home is mounted over a throwaway
 * home in the test's folder, which stands in for this machine's (the
 * real one is never touched): one path names arc's file for arc and this
 * machine's for the window, as ~/code/banda does on Roma's two machines,
 * and a window that reads its own file for arc's reads "mac". Where it
 * cannot, as in devbox's containers, which give no user namespaces,
 * arc's Projects are only in arc's own folders: a window that asks this
 * machine's engine for them finds nothing there. A whole path read from
 * this machine's disk still finds arc's file then, which only the
 * namespace catches, so the job that runs same-path.spec.ts on a VM of
 * its own sets BANDA_SAME_PATH=require (ci.yml's `same-path`).
 *
 * Its link. The forward holds what it carries `latency` ms a round trip,
 * half each way, as from far away. In a black hole it carries nothing and
 * says nothing, with no reset either, as a machine gone to sleep or a
 * network gone dead: what was sent waits, as TCP keeps it, and goes on if
 * the hole closes first. Else the engine's hold ends the forward, as its
 * pings go unanswered: its ssh would wait minutes more, by its options,
 * where a port the Person opened ends in some 20 s. A new ssh waits its
 * ConnectTimeout and gives up. The hole holds the forward and each ssh
 * started in it, not one that runs already; and a forward started in it
 * gives up even if it closes meanwhile. No test here needs more. The
 * forward notes each message the window sends arc, so a test counts what a
 * gesture costs.
 *
 * hosts.spec.ts still makes an arc of its own, as #1189 changes it; it
 * takes this one in #1221. Only arc's home is arc's own yet: its Banda
 * folders and HOME are shared until #1267.
 */
import { execFileSync, spawn } from "node:child_process"
import { once } from "node:events"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { type AddressInfo, connect, createServer as netServer } from "node:net"
import type { Duplex } from "node:stream"
import { tmpdir } from "node:os"
import { createServer } from "node:tls"
import { dirname, join, relative, resolve } from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { apart } from "../../../sdk/contract/test/built"
import { atDoor, read, startWindow, toastsOf, type Window } from "./window"

const repository = resolve(import.meta.dirname, "../../..")
const program = join(repository, "target/debug/banda")
const agent = join(repository, "target/debug/banda-fake-agent")

/** Why `file` with `args` did not run here and end well, if it did not. */
function fails(file: string, args: string[]): unknown {
  try {
    execFileSync(file, args, { stdio: "pipe" })
    return undefined
  } catch (error) {
    return error ?? "it failed"
  }
}

/**
 * Whether arc gets a mount namespace of its own here: bwrap, and the user
 * namespace it needs where it is not setuid. `BANDA_SAME_PATH=require`
 * fails the spec where it cannot, so the job that runs for it never
 * passes on arc's own folders alone; `off` never tries. Outside CI, a
 * system that gives user namespaces requires it, as scripts/check.sh
 * requires the fence's tests: the weaker arc would hide a window that
 * reads its own file for arc's. Where arc goes without, the spec says so.
 */
export const SAME_PATH = (() => {
  const asked =
    process.env.BANDA_SAME_PATH ??
    (!process.env.CI && !fails("unshare", ["-Ur", "true"])
      ? "require"
      : undefined)
  if (asked === "off") return false
  const why = fails("bwrap", ["--dev-bind", "/", "/", "--", "true"])
  if (!why) return true
  if (asked === "require")
    throw new Error(
      "bwrap makes no mount namespace for arc here, and this run requires one (set BANDA_SAME_PATH=off to run without)",
      { cause: why }
    )
  console.warn(
    "same-path: bwrap makes no mount namespace here, so arc's Projects are only in arc's own folders (arc.ts)"
  )
  return false
})()

/** A word as sh takes it, whatever it holds. */
const quoted = (word: string) => `'${word.replaceAll("'", `'\\''`)}'`

/**
 * ssh as main runs it, for the host "arc": `-G` says a config with no
 * forwards; the forward (`-N`) is forward.cjs; `-W` joins its own pipes to
 * a port on arc, as an engine reaches arc's door; any other runs its command
 * on arc, through `on` with `exports`, once the round trips of ssh's
 * handshake are done. In a black hole it waits its ConnectTimeout and
 * gives up.
 */
/**
 * arc's service manager, the fake ssh's half. \`banda start\` there starts
 * no engine where it is nobody's service, as in a test, so before the
 * fake runs one, where no engine runs it asks the test for arc's own
 * (\`serviceFor\`), by a file beside it, and waits for it. \`on\` is what
 * every program on arc runs through. It reads \`$last\`, ssh's command.
 */
export const service = (on: string[]) => {
  const there = on.map(quoted).join(" ")
  const runs = `case "$(${there} sh -c "$stem status'" 2>/dev/null)" in *'"running":true'*)`
  return `case "$last" in *" start'")
  stem=\${last%" start'"}
  ${runs} ;; *)
    : > "$here/start"
    for try in $(seq 100); do
      ${runs} break ;; esac
      sleep 0.1
    done ;;
  esac ;;
esac`
}

/**
 * arc's service manager, the test's half: as the fake ssh in \`bin\` asks,
 * it starts arc's engine with \`serve\`, apart from the window and its
 * ssh, as a service is, so the window's end leaves it running. How to
 * stop asking; the engine itself stops as arc's \`banda stop\` says.
 */
export const serviceFor = (bin: string, serve: () => void) => {
  const asked = join(bin, "start")
  const timer = setInterval(() => {
    if (!existsSync(asked)) return
    rmSync(asked, { force: true })
    serve()
  }, 50)
  return () => clearInterval(timer)
}

/** `ssh -W host:port`: its stdin and stdout are the bytes of a
 * connection to that port on arc. */
const PIPE = `const [host, port] = process.argv[2].split(":")
const socket = require("node:net").connect(Number(port), host)
process.stdin.pipe(socket)
socket.pipe(process.stdout)
socket.on("error", () => process.exit(255))
socket.on("close", () => process.exit(0))
`

const fakeSsh = (on: string[], exports: Record<string, string>) => `#!/bin/sh
here=$(dirname "$0")
case "$1" in -G) printf 'hostname arc\\nport 22\\n'; exit 0 ;; esac
wait=10
for arg; do
  last=$arg
  case $arg in ConnectTimeout=*) wait=\${arg#ConnectTimeout=} ;; esac
done
for arg; do
  if [ "$arg" = -N ]; then
    exec ${quoted(process.execPath)} "$here/forward.cjs" "$@"
  fi
done
if [ -e "$here/blackhole" ]; then
  sleep "$wait"
  echo "ssh: connect to host arc port 22: Connection timed out" >&2
  exit 255
fi
sleep "$(cat "$here/handshake")"
before=
for arg; do
  if [ "$before" = -W ]; then
    exec ${quoted(process.execPath)} "$here/pipe.cjs" "$arg"
  fi
  before=$arg
done
unset BANDA_TOKEN BANDA_ENGINE
# arc's own programs come first there, as for what arc.start runs.
export PATH="$here/../arc/bin:$PATH"
${Object.entries(exports)
  .map(([name, value]) => `export ${name}=${quoted(value)}`)
  .join("\n")}
${service(on)}
exec ${[...on.map(quoted), "sh", "-c", '"$last"'].join(" ")}
`

/** The round trips ssh's handshake takes: TCP's, the versions, the keys,
 * the sign-in and the channel. */
const HANDSHAKE = 4

/**
 * The fake forward: 127.0.0.1:FROM to 127.0.0.1:TO, as `-L` names them,
 * listening once the handshake's round trips are done. Each chunk is held
 * half the `latency` in its folder, in order, each way; while `blackhole`
 * is there nothing moves, and ssh gives up as its options say. Where that
 * file says "dead", the connections there then never move again, as after
 * a road that went: only those made once out of it do. It writes
 * its two ports to `forward.port`, what it now applies to `applies`, and
 * what the window asks to `asked`. Its clock is monotonic and finer than
 * a millisecond, so no hold comes up short of its latency.
 */
const FORWARD = `
const fs = require("node:fs")
const net = require("node:net")
const path = require("node:path")
const args = process.argv.slice(2)
const option = (name, or) => {
  for (let at = 0; at < args.length - 1; at++)
    if (args[at] === "-o" && args[at + 1].startsWith(name + "="))
      return Number(args[at + 1].slice(name.length + 1))
  return or
}
const [, from, , to] = args[args.indexOf("-L") + 1].split(":")
const read = (name) => {
  try {
    return fs.readFileSync(path.join(__dirname, name), "utf8")
  } catch {
    return undefined
  }
}
// A port of arc's the Person opened here (\`pages\`), not the engine's:
// it is carried as late, and counted and named nowhere.
const page = (read("pages") ?? "").split(" ").includes(to)
let latency = Number(read("latency") ?? 0)
let hole = read("blackhole") !== undefined
// What it applies, for a test to wait for rather than for its poll.
const applies = () =>
  fs.writeFileSync(
    path.join(__dirname, "applies"),
    JSON.stringify({ latency, hole })
  )
applies()
const END = Symbol("end")
const ways = new Set()

// One way of one connection: each chunk waits until its time, and none
// moves while in the hole; once out, all that waited goes, in order.
const way = (into) => {
  const held = []
  let timer
  let dead = false
  const pump = () => {
    timer = undefined
    if (hole || dead || into.destroyed) return
    while (held.length > 0 && held[0].at <= performance.now()) {
      const { chunk } = held.shift()
      if (chunk === END) into.end()
      else into.write(chunk)
    }
    if (held.length > 0) timer = setTimeout(pump, held[0].at - performance.now())
  }
  const one = {
    carry(chunk) {
      held.push({ at: performance.now() + latency / 2, chunk })
      if (timer === undefined) pump()
    },
    again() {
      if (timer === undefined) pump()
    },
    die() {
      dead = true
    },
  }
  ways.add(one)
  into.on("close", () => (clearTimeout(timer), ways.delete(one)))
  return one
}

// What \`from\` says goes to \`into\`, as late as the link is; a side that
// goes without ending ends the other as it goes.
const carry = (from, into) => {
  const one = way(into)
  let ended = false
  from.on("data", (chunk) => one.carry(chunk))
  from.on("end", () => ((ended = true), one.carry(END)))
  from.on("close", () => ended || into.destroy())
  from.on("error", () => {})
}

// What the window asks arc on \`socket\`, a JSON line each in \`asked\`:
// each frame of the engine's WebSocket, by its type and the method it
// names, as the window sends it. A connection that is no WebSocket's
// notes its first request's line.
const asked = (socket) => {
  const note = (what) =>
    fs.appendFileSync(path.join(__dirname, "asked"), JSON.stringify(what) + "\\n")
  let held = Buffer.alloc(0)
  let upgraded = false
  let other = false
  let parts = []
  socket.on("data", (chunk) => {
    if (other) return
    held = Buffer.concat([held, chunk])
    if (!upgraded) {
      const end = held.indexOf("\\r\\n\\r\\n")
      if (end < 0) return
      const head = held.subarray(0, end).toString()
      if (!/^upgrade: *websocket/im.test(head)) {
        other = true
        return note({ type: "http", method: head.split("\\r\\n")[0] })
      }
      upgraded = true
      held = held.subarray(end + 4)
    }
    // RFC 6455's frames, masked as a client sends them.
    while (held.length >= 2) {
      let length = held[1] & 0x7f
      let at = 2
      if (length === 126) {
        if (held.length < 4) return
        length = held.readUInt16BE(2)
        at = 4
      } else if (length === 127) {
        if (held.length < 10) return
        length = Number(held.readBigUInt64BE(2))
        at = 10
      }
      const mask = held[1] & 0x80 ? held.subarray(at, (at += 4)) : undefined
      if (held.length < at + length) return
      const payload = Buffer.from(held.subarray(at, at + length))
      if (mask)
        for (let byte = 0; byte < length; byte++) payload[byte] ^= mask[byte % 4]
      const last = held[0] & 0x80
      const control = (held[0] & 0x0f) >= 8
      held = held.subarray(at + length)
      if (control) continue
      parts.push(payload)
      if (!last) continue
      const text = Buffer.concat(parts).toString()
      parts = []
      try {
        const frame = JSON.parse(text)
        note({ type: frame.type, method: frame.method })
      } catch {
        note({ type: "binary" })
      }
    }
  })
}

const gone = (said) => {
  console.error(said)
  process.exit(255)
}

if (hole) {
  setTimeout(
    () => gone("ssh: connect to host arc port 22: Connection timed out"),
    option("ConnectTimeout", 10) * 1000
  )
} else {
  let giveUp
  setInterval(() => {
    const far = Number(read("latency") ?? 0)
    const now = read("blackhole") !== undefined
    if (far === latency && now === hole) return
    latency = far
    if (now === hole) return applies()
    hole = now
    if (read("blackhole") === "dead") for (const one of ways) one.die()
    // ssh asks every ServerAliveInterval s with nothing heard, and goes
    // once more than ServerAliveCountMax asks were not answered.
    const every = option("ServerAliveInterval", 0)
    if (hole && every > 0)
      giveUp = setTimeout(
        () => gone("Timeout, server arc not responding."),
        every * (option("ServerAliveCountMax", 3) + 1) * 1000
      )
    if (!hole) {
      clearTimeout(giveUp)
      for (const one of ways) one.again()
    }
    applies()
  }, 50)
  setTimeout(() => {
    net
      .createServer({ allowHalfOpen: true }, (socket) => {
        const there = net.connect({
          port: Number(to),
          host: "127.0.0.1",
          allowHalfOpen: true,
        })
        if (!page) asked(socket)
        carry(socket, there)
        carry(there, socket)
      })
      .listen(Number(from), "127.0.0.1", () => {
        if (!page)
          fs.writeFileSync(path.join(__dirname, "forward.port"), from + " " + to)
      })
  }, latency * ${HANDSHAKE})
}
`

export type Arc = {
  dir: string
  /** Whether one path names arc's file for arc and this machine's for
   * the window (above). */
  samePath: boolean
  /** The folder each machine keeps its Projects in, as it names it: the
   * same path where `samePath`. */
  code: { arc: string; here: string }
  /** Where the file arc names `path` is on this machine's disk, for the
   * test to put arc's files there or read them. */
  disk: (path: string) => string
  /** The environment of a program on arc. */
  env: NodeJS.ProcessEnv
  /** Whether the fake Harness signed in on arc, with `account`. */
  signedIn: () => boolean
  /** Where the fake ssh is, for the window's PATH. */
  bin: string
  /** Runs `banda` on arc; what it printed. */
  banda: (...args: string[]) => string
  /** arc's engine, started apart from the window's ssh, as a service
   * there is: the window's ssh follows it, and its going leaves it
   * running, its Agents' turns with it. How to stop it. */
  start: () => Promise<() => Promise<void>>
  /** Starts a Thread on arc's engine in `project` with `text`. */
  send: (project: string, text: string) => void
  /** arc's Threads in `project`, each its title and how its turn stands. */
  states: (project: string) => (string | undefined)[][]
  /** arc's link holds each round trip `ms` from now on. */
  latency: (ms: number) => void
  /** arc's link is a black hole while `on`; `"dead"`, what is connected
   * then is lost for good, and no side is told (above). */
  blackhole: (on: boolean | "dead") => void
  /** What arc's forward applies now, once one runs: its latency, and
   * whether it is in the black hole. */
  applies: () => { latency: number; hole: boolean } | undefined
  /** What the window has asked arc through its link so far, in order:
   * each WebSocket frame's type and the method it names, or an HTTP
   * request's line, to count what a gesture costs. */
  asked: () => { type: string; method?: string }[]
  /** The forward's port on this machine's loopback, and the engine's it
   * carries to there, once it listens. */
  ports: () => { from: number; to: number }
  /** Says `port` is one of arc's own pages, as a dev server's: a forward
   * to it is the Person's, not the engine's. 3000 is one from the start. */
  serves: (port: number) => void
  close: () => void
}

/** The machine "arc": its own folders and disk, the fake agent its
 * Harness, `latency` ms a round trip away. `bare`, it runs in no mount
 * namespace, its Projects only in its own folders: for what makes a
 * namespace of its own there, as a Chromium its sandbox, which Ubuntu
 * keeps from what bwrap runs. */
export function newArc({
  latency = 0,
  account = false,
  bare = false,
}: {
  latency?: number
  account?: boolean | "codex"
  bare?: boolean
} = {}): Arc {
  const samePath = SAME_PATH && !bare
  const dir = mkdtempSync(join(tmpdir(), "banda-arc-"))
  const at = (path: string) => join(dir, path)
  // A throwaway home that stands in for this machine's, and arc's own,
  // which arc's namespace mounts over it.
  const home = at("home")
  const own = at("arc/home")
  for (const folder of [home, own])
    mkdirSync(join(folder, "code"), { recursive: true })
  mkdirSync(at("config"), { recursive: true })
  mkdirSync(at("bin"))
  // What arc's shell runs is arc's: `hostname` says so, as on a machine
  // of that name. Its programs are found first through arc's own bin.
  mkdirSync(at("arc/bin"), { recursive: true })
  writeFileSync(at("arc/bin/hostname"), "#!/bin/sh\necho arc\n", {
    mode: 0o755,
  })
  // With `account`, the fake Harness has one on arc, kept there, signed
  // out, and a turn on arc needs its Person to sign in.
  const signedIn = account
    ? `FAKE_AGENT_HOME = ${JSON.stringify(at("arc/fake-home"))}, `
    : ""
  if (account) mkdirSync(at("arc/fake-home"))
  // As `codex`, it is an account of Codex's with Codex's CLI, a fake of
  // it: its `login` says where to sign in, and Enter stands for the
  // Person having done so there.
  const codex = account === "codex"
  if (codex)
    writeFileSync(
      at("arc/bin/codex"),
      `#!/bin/sh
[ "$1" = --version ] && echo "codex-cli 9.9.9" && exit 0
[ "$1" = login ] || exit 1
if [ "$2" = --device-auth ]; then
  printf '1. Visit https://example.invalid/device\\n2. Enter this one-time code\\n   FAKE-CODE\\r\\n'
else
  printf 'Starting local login server on http://localhost:1455.\\r\\n'
fi
read done
printf yes > "$FAKE_AGENT_HOME/signed-in"
`,
      { mode: 0o755 }
    )
  const harness = codex ? "codex" : "fake"
  const cli = codex
    ? `cli = { program = ${JSON.stringify(at("arc/bin/codex"))}, variable = "CODEX_PATH" }\n`
    : ""
  writeFileSync(
    at("config/harnesses.toml"),
    `[[harness]]\nid = "${harness}"\nname = "Fake AI"\ncommand = ${JSON.stringify(agent)}\n${cli}env = { ${signedIn}FAKE_AGENT_MCP = ${JSON.stringify(at("mcp.json"))} }\n`
  )
  writeFileSync(at("config/sharing.toml"), "problems = false\n")
  writeFileSync(at("config/machine.toml"), 'name = "arc"\nicon = "server"\n')
  const folders = {
    BANDA_ROOT: at("root"),
    BANDA_DATA: at("data"),
    BANDA_STATE: at("state"),
    BANDA_CONFIG: at("config"),
    BANDA_CACHE: at("cache"),
    // The engine stays in arc's namespace: never a systemd unit, which
    // its user manager would start outside it.
    BANDA_ENGINE_AS: "child",
    // Nothing of this machine's desktop, as window.ts keeps the window's
    // engine from it: no Omarchy, Hyprland, wallpaper or pictures cache.
    BANDA_THUMBNAILS: "",
    BANDA_OMARCHY: "",
    BANDA_FONTCONFIG: "",
    HYPRLAND_INSTANCE_SIGNATURE: "",
    XDG_CURRENT_DESKTOP: "",
    // A terminal on arc runs a shell every machine has, and its Trash is
    // in arc's home, on the same mount as its Projects.
    SHELL: "/bin/sh",
    XDG_DATA_HOME: join(samePath ? home : own, ".local/share"),
  }
  // What every program on arc runs through. Killed, bwrap takes what it
  // runs with it, as an ssh that ends takes its command.
  const on = samePath
    ? [
        "bwrap",
        "--dev-bind",
        "/",
        "/",
        "--bind",
        own,
        home,
        "--die-with-parent",
        "--",
      ]
    : []
  const run = (what: string, args: string[]) =>
    on.length > 0
      ? { file: on[0]!, args: [...on.slice(1), what, ...args] }
      : { file: what, args }
  writeFileSync(at("bin/ssh"), fakeSsh(on, folders), { mode: 0o755 })
  writeFileSync(at("bin/forward.cjs"), FORWARD)
  writeFileSync(at("bin/pipe.cjs"), PIPE)
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    ...folders,
    PATH: `${at("arc/bin")}:${process.env.PATH}`,
    BANDA_LOG: "warn",
    BANDA_FENCE: "off",
    BANDA_AUTO_TITLE: "off",
  }
  apart(env, at("arc/gh"))
  const banda = (...args: string[]) => {
    const { file, args: all } = run(program, args)
    return execFileSync(file, all, { env, encoding: "utf8" })
  }
  const served = serviceFor(at("bin"), () => {
    const { file, args } = run(program, ["serve"])
    spawn(file, args, { env, stdio: "ignore" })
  })
  const arc: Arc = {
    dir,
    samePath,
    code: {
      arc: join(samePath ? home : own, "code"),
      here: join(home, "code"),
    },
    disk: (path) => {
      const inside = relative(home, path)
      return samePath && !inside.startsWith("..") ? join(own, inside) : path
    },
    env,
    signedIn: () => existsSync(at("arc/fake-home/signed-in")),
    bin: at("bin"),
    banda,
    start: async () => {
      const { file, args } = run(program, ["start", "--with-parent"])
      const engine = spawn(file, args, {
        env,
        stdio: ["pipe", "pipe", "inherit"],
      })
      // It says a word once it runs; one that ends first says why here,
      // not as the test's timeout.
      await new Promise<void>((started, failed) => {
        engine.stdout.once("data", () => started())
        engine.once("error", failed)
        engine.once("exit", (code, signal) =>
          failed(
            new Error(`arc's engine ended (${code ?? signal}) before it ran`)
          )
        )
      })
      return async () => {
        if (engine.exitCode !== null || engine.signalCode !== null) return
        engine.stdin.end()
        await once(engine, "close")
      }
    },
    send: (project, text) => {
      banda(
        "call",
        "agents.send",
        "--project",
        project,
        "--params",
        JSON.stringify({ harness, text, settings: null })
      )
    },
    states: (project) => {
      const { ok } = JSON.parse(
        banda("call", "agents.tasks", "--project", project)
      ) as { ok: { tasks: { title: string; latest?: { state: string } }[] } }
      return ok.tasks.map((thread) => [thread.title, thread.latest?.state])
    },
    latency: (ms) => {
      writeFileSync(at("bin/latency"), String(ms))
      writeFileSync(at("bin/handshake"), String((ms * HANDSHAKE) / 1000))
    },
    blackhole: (on) =>
      on
        ? writeFileSync(at("bin/blackhole"), on === "dead" ? "dead" : "")
        : rmSync(at("bin/blackhole"), { force: true }),
    applies: () => {
      try {
        return JSON.parse(readFileSync(at("bin/applies"), "utf8")) as {
          latency: number
          hole: boolean
        }
      } catch {
        // No forward yet, or one writing it now.
        return undefined
      }
    },
    asked: () =>
      (read(at("bin/asked")) ?? "")
        .split("\n")
        .filter(Boolean)
        .map((line) => JSON.parse(line) as { type: string; method?: string }),
    ports: () => {
      const [from, to] = readFileSync(at("bin/forward.port"), "utf8")
        .split(" ")
        .map(Number)
      return { from: from!, to: to! }
    },
    serves: (port) =>
      writeFileSync(
        at("bin/pages"),
        `${read(at("bin/pages")) ?? ""} ${port}`.trim()
      ),
    close: () => {
      served()
      try {
        execFileSync(program, ["stop", "--force"], { env, stdio: "ignore" })
      } catch {
        // It stopped already.
      }
      rmSync(dir, { recursive: true, force: true })
    },
  }
  arc.latency(latency)
  arc.serves(3000)
  return arc
}

/** Writes `files`, by their paths in `folder`, each with its text. */
export function put(
  folder: string,
  files: Record<string, string | Uint8Array>
) {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true })
    writeFileSync(join(folder, path), text)
  }
}

/** The window, its hosts.toml naming arc and the fake ssh first on its
 * PATH, its sidebar grouped by Project unless `sidebar` says otherwise,
 * with more `files`; in `dir`, a window's folder before, it opens again
 * on what that window left. At a door, where no main reaches arc by ssh,
 * the browser is handed arc at arc's own door (`handedArc`), once for a
 * fresh arc whose engine runs. */
export const withArc = async (
  arc: Arc,
  {
    dir,
    sidebar = 'group = "project"\n',
    files = {},
  }: {
    dir?: string
    sidebar?: string
    files?: Record<string, string>
  } = {}
) => {
  const window = await startWindow({
    look: 'mode = "dark"\n',
    sidebar,
    files: {
      "config/hosts.toml": `[[hosts]]\nname = "arc"\nssh = "arc"\nbanda = ${JSON.stringify(program)}\n`,
      ...files,
    },
    env: { PATH: `${arc.bin}:${process.env.PATH}` },
    dir,
  })
  // A hand that went wrong leaves no engine or browser behind.
  if (atDoor())
    await handedArc(window, arc).catch(async (error) => {
      await window.close()
      throw error
    })
  return window
}

/**
 * arc for a browser at this machine's door, as a Person's two machines
 * are for theirs (ADR 0124, decision 7): this machine and arc become one
 * network (`network.admit` here, `network.join` there, `network.take`
 * here), and the browser this machine let in is handed arc at arc's own
 * door (`network.hand`), as arc says no door of Tailscale's in its log.
 * The browser reaches arc there by its own key, with no main and no ssh.
 * arc's engine runs already (`arc.start`).
 */
async function handedArc(window: Window, arc: Arc): Promise<void> {
  const call = (banda: Arc["banda"], method: string, params: object = {}) => {
    const said = banda("call", method, "--params", JSON.stringify(params))
    const { ok } = JSON.parse(said)
    if (ok === undefined) throw new Error(`${method}: ${said}`)
    return ok
  }
  const hostKey = call(arc.banda, "network.list").host_key as string
  const log = call(window.banda, "network.admit", {
    host_key: hostKey,
    name: "arc",
  })
  const joined = call(arc.banda, "network.join", { entries: log })
  call(window.banda, "network.take", { entries: joined.entries })
  const { door } = JSON.parse(
    readFileSync(join(arc.env.BANDA_STATE!, "engine.json"), "utf8")
  ) as { door: number }
  const port = await tlsDoor(arc, door)
  const devices = JSON.parse(window.banda("devices", "list")).ok.devices as {
    id: string
    kind: string
  }[]
  const browsers = devices.filter((device) => device.kind === "browser")
  if (browsers.length !== 1)
    throw new Error(`one browser let in, not ${JSON.stringify(devices)}`)
  const [browser] = browsers
  call(window.banda, "network.hand", {
    device: browser.id,
    machines: [
      {
        name: "arc",
        host_key: hostKey,
        door: `https://localhost:${port}`,
        device: browser.id,
      },
    ],
  })
}

/**
 * arc's door `door` served over TLS on this machine's loopback, as a
 * door a browser is handed is `https://` (ADR 0124): by a certificate
 * made for `localhost` in arc's folder, which a tab at a door takes
 * (`atTheDoor`), and none of Banda's. Each connection is
 * carried to the door by arc's fake link (`FORWARD`), as late as arc is
 * and held in its black hole, its `Host` and `Origin` the tab's. It
 * listens until arc closes. Its port.
 */
async function tlsDoor(arc: Arc, door: number): Promise<number> {
  const key = join(arc.dir, "door-key.pem")
  const cert = join(arc.dir, "door-cert.pem")
  const made =
    "req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes " +
    "-days 1 -subj /CN=localhost -addext subjectAltName=DNS:localhost"
  execFileSync("openssl", [...made.split(" "), "-keyout", key, "-out", cert], {
    stdio: ["ignore", "ignore", "inherit"],
  })
  const free = netServer().listen(0, "127.0.0.1")
  await once(free, "listening")
  const link = (free.address() as AddressInfo).port
  await new Promise((closed) => free.close(closed))
  const listens = join(arc.bin, "forward.port")
  rmSync(listens, { force: true })
  const forward = spawn(
    process.execPath,
    [
      join(arc.bin, "forward.cjs"),
      "-N",
      "-L",
      `127.0.0.1:${link}:127.0.0.1:${door}`,
    ],
    { stdio: ["ignore", "ignore", "inherit"] }
  )
  const open = new Set<Duplex>()
  const server = createServer(
    { key: readFileSync(key), cert: readFileSync(cert) },
    (tab) => {
      const there = connect(link, "127.0.0.1")
      for (const [from, into] of [
        [tab, there],
        [there, tab],
      ] as const) {
        // A side that goes without ending ends the other as it goes.
        let ended = false
        open.add(from)
        from.pipe(into)
        from.on("end", () => (ended = true))
        from.on("error", () => into.destroy())
        from.on("close", () => (open.delete(from), ended || into.destroy()))
      }
    }
  )
  const close = arc.close
  arc.close = () => {
    server.close()
    for (const socket of open) socket.destroy()
    forward.kill()
    close()
  }
  await expect
    .poll(() => (forward.exitCode === null ? existsSync(listens) : "gone"))
    .toBe(true)
  server.listen(0, "127.0.0.1")
  await once(server, "listening")
  return (server.address() as AddressInfo).port
}

/**
 * The toast of a click on arc's own `localhost:<port>`, once its forward
 * listens here (ADR 0120, decision 2), and the port it has here: arc's
 * own where that is free on this computer, else the next free one, as
 * where a test's arc is this computer and its server holds the port.
 */
export async function openedFromArc(
  page: Page,
  port: number
): Promise<{ toast: Locator; here: number }> {
  const toast = toastsOf(page)
    .getByRole("listitem")
    .filter({
      hasText: new RegExp(
        `localhost:${port} opens from arc|${port} is taken on this .+: opens as localhost:\\d+`
      ),
    })
  await expect(toast).toBeVisible()
  const moved = /opens as localhost:(\d+)/.exec((await toast.textContent())!)
  return { toast, here: moved ? Number(moved[1]) : port }
}

/** The toast that a close did not reach arc, where what it shows runs on. */
export const runsOn = (page: Page) =>
  toastsOf(page).getByText(/^Still running on arc: /)

/** That no such toast came of what `page` did last. Counted once: a check
 * that waits outlasts the toast (#3765). */
export async function leftNothingRunning(page: Page): Promise<void> {
  await page.waitForTimeout(1000)
  expect(await runsOn(page).count()).toBe(0)
}

/** Where the pictures for the Person go, when they asked for them. */
export const SHOTS = process.env.BANDA_E2E_SHOTS

/**
 * A picture of the window for the Person, when they asked for them, once
 * the logo has done its move, the pointer `at` a place where it hovers
 * nothing: with the toasts that show, where `toasts`; else once they have
 * gone.
 */
export async function shot(
  page: Page,
  name: string,
  { at = { x: 900, y: 700 }, toasts = false } = {}
) {
  if (!SHOTS) return
  await page.mouse.move(at.x, at.y)
  if (!toasts)
    await expect(
      page.getByRole("region", { name: "Notifications" }).getByRole("listitem")
    ).toHaveCount(0, { timeout: 30_000 })
  await page.waitForTimeout(toasts ? 500 : 3_000)
  await page.screenshot({ path: join(SHOTS, `${name}.png`) })
}
