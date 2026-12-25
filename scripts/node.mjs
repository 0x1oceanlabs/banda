// The Node that Banda carries, which runs the ACP adapters where no Electron
// does: the Windows app's (ADR 0090, decision 5), never the installed app's
// Electron, which has no console and which Windows locks while it runs;
// and the engine bundle's on Linux and macOS (ADR 0119, step 1b), for a
// machine with no window, as a server is; and Linux's app, whose Electron
// goes with its AppImage.
//
//   node scripts/node.mjs [win-x64|win-arm64|linux-x64|darwin-arm64]
//
// It downloads a pinned Node release from nodejs.org into
// target/node/<platform>/, with Node's LICENSE, each checked against the
// SHA-256 pinned below; one already there as pinned is kept.
// - Windows: node.exe, which electron-builder.config.mjs packs as
//   resources/node/node.exe, and the LICENSE from the release's tag.
// - Linux and macOS: the release's tarball, whose bin/node is taken out as
//   node/node, which scripts/engine.mjs puts in the engine bundle as it is
//   (platform/harnesses' carried::NODE_FOLDER), and
//   electron-builder.config.mjs in Linux's app; its LICENSE beside it.
//
// It is the newest Node LTS that starts on a bare Linux: from 26 on, Node's
// Linux build needs libatomic.so.1, which a fresh Ubuntu server lacks, so
// an Agent did not start there (#5387). scripts/bare.sh holds it.
// scripts/licenses.mjs (--node) reads the license for the notices.
//
// The SHA-256s are those the release's SHASUMS256.txt lists, its
// signature checked against Node's release keys
// (github.com/nodejs/release-keys) when the version was pinned:
//
//   gpg --import release-keys/keys/*.asc
//   gpg --verify SHASUMS256.txt.sig SHASUMS256.txt
//
// 24.24.0's is signed by 5BE8A3F6C8A5C01D106C0AD820B1A390B168D356, in
// release-keys' keys.list (checked 2026-12-24, release-keys at aa9c60e).
// A Node security release means a new pin here, and a new Banda release.
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { bytesAt } from "./again.mjs"

export const NODE_RELEASE = {
  version: "24.24.0",
  sha256: {
    "win-x64/node.exe":
      "48d1892809ac34d21aed7b21b3fbf6d6a4273b34a6637215e02f2d8fcefcb38e",
    "win-arm64/node.exe":
      "d195496fd982b3eb399836039a4e94a110c887aa500d33ac3e4c0a4f347de096",
    "node-v24.24.0-linux-x64.tar.gz":
      "dde10a3a9dc4b3a942ecd0aef322dd9ed3ad869eebe7988cfba8101efd6ea937",
    "node-v24.24.0-darwin-arm64.tar.gz":
      "a729e07b7a04780eaf657544ab0a6d6c25a64a06f835cbc4caf50d9fe4126e14",
    LICENSE: "0d3371e921ea91519c5fb046f169eb2fb3ac3a9cee53d06a7e87604425dc491b",
  },
}

const sha256 = (data) => createHash("sha256").update(data).digest("hex")

/** `url` in `file`, checked against `pinned`: the file there when it is
 * the one pinned, else downloaded again. */
async function fetched(url, file, pinned) {
  if (existsSync(file) && sha256(readFileSync(file)) === pinned) return
  const data = await bytesAt(url)
  if (sha256(data) !== pinned)
    throw new Error(
      `node.mjs: ${url} has SHA-256 ${sha256(data)}, not the ${pinned} pinned`
    )
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(`${file}.part`, data)
  renameSync(`${file}.part`, file)
}

// Run, not imported, as scripts/licenses.mjs imports it.
if (import.meta.main) {
  const platform = process.argv[2] ?? "win-x64"
  const { version, sha256: pins } = NODE_RELEASE
  const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
  const folder = join(root, "target", "node", platform)
  const exe = `${platform}/node.exe`
  const tarball = `node-v${version}-${platform}.tar.gz`
  if (pins[exe]) {
    await fetched(
      `https://nodejs.org/dist/v${version}/${exe}`,
      join(folder, "node.exe"),
      pins[exe]
    )
    await fetched(
      `https://raw.githubusercontent.com/nodejs/node/v${version}/LICENSE`,
      join(folder, "LICENSE"),
      pins.LICENSE
    )
  } else if (pins[tarball]) {
    await fetched(
      `https://nodejs.org/dist/v${version}/${tarball}`,
      join(folder, tarball),
      pins[tarball]
    )
    // Its bin/node alone, as node/node: tar takes it out as it is, its
    // mode too, on GNU's tar and macOS's. And its LICENSE.
    rmSync(join(folder, "node"), { recursive: true, force: true })
    mkdirSync(join(folder, "node"))
    const taken = (file, into) =>
      execFileSync("tar", [
        "-xzf",
        join(folder, tarball),
        "-C",
        into,
        `--strip-components=${file.split("/").length}`,
        `node-v${version}-${platform}/${file}`,
      ])
    taken("bin/node", join(folder, "node"))
    taken("LICENSE", folder)
  } else {
    throw new Error(`node.mjs: no Node is pinned for ${platform}`)
  }
  console.log(`node.mjs: Node ${version} for ${platform} in ${folder}`)
}
