import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import { execFile } from "node:child_process"
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { promisify } from "node:util"
import { normalizePath, type Plugin } from "vite"
import { defineConfig } from "vitest/config"

/**
 * The built page's maps, beside its scripts and named by none of them,
 * keep where each place of a script is in Banda's source, and not the
 * source itself: the page reads them as it keeps a Problem (ADR 0039,
 * decision 9).
 */
function placesOnly(): Plugin {
  return {
    name: "banda:maps-places-only",
    apply: "build",
    // Once written: the maps rolldown hands its plugins are copies.
    writeBundle({ dir }, bundle) {
      for (const name of Object.keys(bundle)) {
        if (!dir || !name.endsWith(".map")) continue
        const file = join(dir, name)
        const map = JSON.parse(readFileSync(file, "utf8"))
        delete map.sourcesContent
        writeFileSync(file, JSON.stringify(map))
      }
    },
  }
}

/**
 * The engine's model of the workspaces as the page runs it (ADR 0088,
 * decision 11): `platform/tiling/wasm`, built for WebAssembly as
 * `tiling/engine.wasm.ts` is first asked for, and handed over as base64 text, so the page,
 * a test and a browser load it the same way, with no fetch. Cargo builds
 * only what changed, and says where it wrote the file. A change to the
 * model's source builds it again in a server that stays.
 */
function tilingModel(): Plugin {
  const root = join(import.meta.dirname, "../..")
  const source = join(root, "platform/tiling")
  // The file the build writes in the place of.
  const file = normalizePath(
    join(import.meta.dirname, "src/tiling/engine.wasm.ts")
  )
  let built = false
  return {
    name: "banda:tiling-model",
    // What `load` gives is not in the file's own text, by which Vitest
    // would keep it from one run to the next.
    configureVitest({ defineCacheKeyGenerator }) {
      defineCacheKeyGenerator(({ id }) =>
        id.split("?")[0] === file ? false : undefined
      )
    },
    async load(loaded) {
      if (loaded.split("?")[0] !== file) return undefined
      for (const name of readdirSync(source, { recursive: true }))
        if (/\.(rs|toml)$/.test(String(name)))
          this.addWatchFile(join(source, String(name)))
      // Cargo's warnings stay unsaid; what a failed build said is in the
      // error this throws.
      const { stdout } = await promisify(execFile)(
        "cargo",
        [
          "build",
          "--quiet",
          "--package=banda-tiling-wasm",
          "--target=wasm32-unknown-unknown",
          "--profile=wasm",
          "--message-format=json",
        ],
        { cwd: root, maxBuffer: 64 * 1024 * 1024 }
      )
      const made = stdout
        .split("\n")
        .filter((line) => line.startsWith("{"))
        .flatMap((line) => {
          const said = JSON.parse(line) as { filenames?: string[] }
          return said.filenames ?? []
        })
        .find((file) => file.endsWith("banda_tiling_wasm.wasm"))
      if (!made) throw new Error("cargo built no banda_tiling_wasm.wasm")
      const bytes = readFileSync(made).toString("base64")
      built = true
      return `export default ${JSON.stringify(bytes)}`
    },
    // A page built with the file as it stands, empty, would never draw.
    generateBundle() {
      if (!built) this.error("The Tiling's model was not built into the page.")
    },
  }
}

/**
 * The page's first file for Banda Dev and a build from a checkout (ADR
 * 0141, decision 5): the built `index.html` with that Banda's name as its
 * title and its colour as the theme's, as its manifest in
 * `public/channels/<folder>/` says them (drawn by
 * client/desktop/icons/draw.mjs), written beside that manifest in the
 * build. The page stays one build: the engine of each Banda serves its
 * own folder's files first (engine/src/page.rs).
 */
function channelPages(): Plugin {
  const own = join(import.meta.dirname, "public/channels")
  return {
    name: "banda:channel-pages",
    apply: "build",
    writeBundle({ dir }) {
      if (!dir) return
      const index = readFileSync(join(dir, "index.html"), "utf8")
      const title = /<title>[^<]*<\/title>/
      const theme = /(<meta name="theme-color" content=")[^"]*/
      if (!title.test(index) || !theme.test(index))
        this.error("index.html has no title or no theme-color to change.")
      for (const entry of readdirSync(own, { withFileTypes: true })) {
        // Not a file a system left there.
        if (!entry.isDirectory()) continue
        const folder = entry.name
        const said = JSON.parse(
          readFileSync(join(own, folder, "manifest.webmanifest"), "utf8")
        ) as { name: string; theme_color: string }
        mkdirSync(join(dir, "channels", folder), { recursive: true })
        writeFileSync(
          join(dir, "channels", folder, "index.html"),
          index
            .replace(title, `<title>${said.name}</title>`)
            .replace(theme, `$1${said.theme_color}`)
        )
      }
    },
  }
}

// The desktop loads the built page from app://banda, so every path is
// relative; in development it loads the dev server instead.
export default defineConfig({
  base: "./",
  plugins: [
    react(),
    tailwindcss(),
    placesOnly(),
    tilingModel(),
    channelPages(),
  ],
  // One React for the page, whichever package asks for it: `@banda/core`
  // has it as a peer, and a second copy would give each its own contexts
  // and hooks (ADR 0089).
  resolve: { dedupe: ["react", "react-dom"] },
  // The page's version, as scripts/package.sh names the build's, so it
  // says when an engine it calls is older (ADR 0183, decision 4).
  define: {
    "import.meta.env.BANDA_VERSION": JSON.stringify(
      process.env.BANDA_VERSION ?? ""
    ),
  },
  // The page loads from disk, so one large chunk costs nothing to fetch.
  build: {
    target: "es2023",
    chunkSizeWarningLimit: 2048,
    sourcemap: "hidden",
  },
  server: { port: 5173, strictPort: true },
})
