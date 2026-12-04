import { spawnSync } from "node:child_process"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, expect, it } from "vitest"
import { CHANNELS } from "./channel"
import {
  entryText,
  ownIcon,
  putCommand,
  putOmarchyIcon,
  shortcutOf,
} from "./entry"

const PACKED = `[Desktop Entry]
Name=Banda Dev
Exec=AppRun %U
Icon=banda-dev
StartupWMClass=banda-dev
`

describe("an AppImage's entry", () => {
  it("is the packed one, starting the file where it is, quoted", () => {
    const text = entryText(PACKED, '/home/a "b"/$x.AppImage')
    expect(text).toBe(`[Desktop Entry]
Name=Banda Dev
Exec="/home/a \\"b\\"/\\$x.AppImage" %U
TryExec=/home/a "b"/$x.AppImage
Icon=banda-dev
StartupWMClass=banda-dev
`)
  })
})

describe("Banda's icon in Omarchy's set", () => {
  const drawn = (name: string) =>
    readFileSync(
      join(import.meta.dirname, "../icons/omarchy", `${name}.svg.tpl`),
      "utf8"
    )

  it("is drawn for Banda and Banda Dev, the theme's orange Dev's alone", () => {
    expect(drawn("banda")).not.toContain("icon_orange")
    expect(drawn("banda-dev")).toContain("{{ icon_orange }}")
    expect(drawn("banda")).toContain(ownIcon(CHANNELS.stable.name))
    expect(drawn("banda-dev")).toContain(ownIcon(CHANNELS.dev.name))
  })

  it("is put, written again when it is its own, and never over another", () => {
    const set = join(mkdtempSync(join(tmpdir(), "omarchy-")), "papercraft")
    const own = CHANNELS.dev
    const file = join(set, "banda-dev.svg.tpl")
    expect(putOmarchyIcon(set, drawn("banda-dev"), own)).toBe(true)
    expect(readFileSync(file, "utf8")).toBe(drawn("banda-dev"))
    expect(putOmarchyIcon(set, drawn("banda-dev"), own)).toBe(false)
    writeFileSync(file, drawn("banda-dev").replace("icon_orange", "icon_red"))
    expect(putOmarchyIcon(set, drawn("banda-dev"), own)).toBe(true)
    writeFileSync(file, "<svg>the Person's own</svg>")
    expect(putOmarchyIcon(set, drawn("banda-dev"), own)).toBe(false)
    expect(readFileSync(file, "utf8")).toBe("<svg>the Person's own</svg>")
  })

  it("leaves a set cloned with git whole", () => {
    const set = mkdtempSync(join(tmpdir(), "omarchy-"))
    mkdirSync(join(set, ".git"))
    expect(putOmarchyIcon(set, drawn("banda"), CHANNELS.stable)).toBe(false)
  })
})

describe("Banda Local's shortcut on Windows", () => {
  it("is in the Start menu, starts this Electron on the checkout's window, and carries the app ID", () => {
    const { path, link } = shortcutOf(
      "C:\\Users\\Ro\\AppData\\Roaming",
      "C:\\src\\banda\\node_modules\\electron\\dist\\electron.exe",
      "C:\\src\\banda\\client\\desktop"
    )
    expect(path).toBe(
      "C:\\Users\\Ro\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Banda Local.lnk"
    )
    expect(link).toMatchObject({
      target: "C:\\src\\banda\\node_modules\\electron\\dist\\electron.exe",
      args: '"C:\\src\\banda\\client\\desktop"',
      appUserModelId: "so.banda.local",
    })
  })
})

describe.skipIf(process.platform === "win32")("a Banda's command", () => {
  /** A home with engines of `versions` kept in it, each saying its own. */
  const home = (...versions: string[]) => {
    const dir = mkdtempSync(join(tmpdir(), "banda command's-"))
    const [bin, copies] = [join(dir, "bin"), join(dir, "engine")]
    for (const version of versions) {
      mkdirSync(join(copies, version), { recursive: true })
      writeFileSync(
        join(copies, version, "banda"),
        `#!/bin/sh\necho "${version} $*"\n`,
        { mode: 0o755 }
      )
    }
    return { bin, copies }
  }
  /** Runs `file` inside the Banda whose program is `banda`, or in none. */
  const runIn = (banda: string | undefined, file: string, ...args: string[]) =>
    spawnSync(file, args, {
      encoding: "utf8",
      env: { PATH: process.env.PATH, ...(banda && { BANDA_BIN: banda }) },
    })
  const run = (file: string, ...args: string[]) =>
    runIn(undefined, file, ...args)

  it("runs the newest engine its app keeps, with what it was given", () => {
    const { bin, copies } = home("0.9.0", "0.1763.0", "0.1.0-dev.969")
    mkdirSync(join(copies, ".0.1800.0-half"))
    expect(putCommand(copies, bin, CHANNELS.dev)).toBeUndefined()
    const said = run(join(bin, "banda-dev"), "status", "a b")
    expect(said.stdout).toBe("0.1763.0 status a b\n")
  })

  it("says so where its app keeps no engine", () => {
    const { bin, copies } = home()
    putCommand(copies, bin, CHANNELS.stable)
    const said = run(join(bin, "banda"))
    expect(said.status).toBe(127)
    expect(said.stderr).toContain("open Banda once")
  })

  it("does not answer to another name", () => {
    const { bin, copies } = home("0.1763.0")
    putCommand(copies, bin, CHANNELS.dev)
    symlinkSync("banda-dev", join(bin, "banda"))
    const said = run(join(bin, "banda"), "status")
    expect(said.status).toBe(64)
    expect(said.stdout).toBe("")
    expect(said.stderr).toContain("Banda Dev's command, which is banda-dev")
    // Banda writes over neither the link nor what it leads to.
    const dev = readFileSync(join(bin, "banda-dev"), "utf8")
    expect(putCommand(copies, bin, CHANNELS.stable)).toContain("not Banda's")
    expect(readFileSync(join(bin, "banda-dev"), "utf8")).toBe(dev)
  })

  it("is the Banda one is in under the name banda, whichever that is", () => {
    const dev = home("0.1763.0")
    const stable = home("0.1751.0")
    putCommand(stable.copies, stable.bin, CHANNELS.stable)
    const inDev = join(dev.copies, "0.1763.0", "banda")
    const said = runIn(inDev, join(stable.bin, "banda"), "status")
    expect(said.stdout).toBe("0.1763.0 status\n")
    // A link named banda to Banda Dev's command too, inside a Banda.
    putCommand(dev.copies, dev.bin, CHANNELS.dev)
    symlinkSync("banda-dev", join(dev.bin, "banda"))
    const inStable = join(stable.copies, "0.1751.0", "banda")
    const linked = runIn(inStable, join(dev.bin, "banda"), "status")
    expect(linked.stdout).toBe("0.1751.0 status\n")
  })

  it("stays its own under its own name inside another Banda", () => {
    const dev = home("0.1763.0")
    const stable = home("0.1751.0")
    putCommand(dev.copies, dev.bin, CHANNELS.dev)
    const inStable = join(stable.copies, "0.1751.0", "banda")
    const said = runIn(inStable, join(dev.bin, "banda-dev"), "status")
    expect(said.stdout).toBe("0.1763.0 status\n")
  })

  it("is the copy its own engine runs inside its own Banda, not a newer", () => {
    const { bin, copies } = home("0.1763.0", "0.1751.0")
    putCommand(copies, bin, CHANNELS.dev)
    const steppedBack = join(copies, "0.1751.0", "banda")
    const said = runIn(steppedBack, join(bin, "banda-dev"), "status")
    expect(said.stdout).toBe("0.1751.0 status\n")
    // One that is gone: the newest it keeps.
    const gone = runIn(
      join(copies, "0.1700.0", "banda"),
      join(bin, "banda-dev")
    )
    expect(gone.stdout).toBe("0.1763.0 \n")
  })

  it("is the newest copy of the Banda it is in, whose copy went", () => {
    const dev = home("0.1763.0", "0.1764.0")
    const { bin, copies } = home("0.1751.0")
    putCommand(copies, bin, CHANNELS.stable)
    const went = join(dev.copies, "0.1700.0", "banda")
    const said = runIn(went, join(bin, "banda"), "status")
    expect(said.stdout).toBe("0.1764.0 status\n")
  })

  it("is no other Banda where the one it is in is gone", () => {
    const { bin, copies } = home("0.1751.0")
    putCommand(copies, bin, CHANNELS.stable)
    const said = runIn("/gone/trial/bin/banda", join(bin, "banda"), "status")
    expect(said.status).toBe(127)
    expect(said.stdout).toBe("")
    expect(said.stderr).toContain("/gone/trial/bin/banda, which is gone")
  })

  it("leaves a file it did not write", () => {
    const { bin, copies } = home("0.1763.0")
    mkdirSync(bin)
    const file = join(bin, "banda-dev")
    writeFileSync(file, "#!/bin/sh\nexec made-by-hand\n")
    expect(putCommand(copies, bin, CHANNELS.dev)).toContain("Remove it")
    expect(readFileSync(file, "utf8")).toContain("made-by-hand")
  })

  it("writes its own again when it says something else", () => {
    const { bin, copies } = home("0.1763.0")
    putCommand(copies, bin, CHANNELS.dev)
    const moved = join(copies, "..", "moved")
    expect(putCommand(moved, bin, CHANNELS.dev)).toBeUndefined()
    expect(readFileSync(join(bin, "banda-dev"), "utf8")).toContain("/moved'/")
  })
})
