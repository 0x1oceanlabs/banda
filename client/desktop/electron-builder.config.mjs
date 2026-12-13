// Packs the window, the engine and the page into one app (ADR 0033, step 2):
// scripts/package.sh runs it once the engine, the page and main are built,
// with the same BANDA_CHANNEL and BANDA_VERSION. On Windows also once
// scripts/node.mjs downloaded the Node the app carries (ADR 0090, step 5).
import { CHANNELS, DESCRIPTION, REPOSITORY } from "./src/channel.ts"

const which = process.env.BANDA_CHANNEL || "local"
const channel = CHANNELS[which]
if (!channel) throw new Error("BANDA_CHANNEL is stable, dev or local.")
const version = process.env.BANDA_VERSION
if (!version) throw new Error("BANDA_VERSION names the version to pack.")

// Windows' files signed where the release environment names their
// publisher, SIGNING_PUBLISHER, the certificate's CN (#3095): every .exe
// the app carries and the installer. The road is Artifact Signing's, by
// its account's three AZURE_SIGNING_* names, with Azure's CLI signed in
// (release.yml); elsewhere, as a PR's pack, unsigned.
const publisher = process.env.SIGNING_PUBLISHER
const azure = [
  process.env.AZURE_SIGNING_ENDPOINT,
  process.env.AZURE_SIGNING_ACCOUNT,
  process.env.AZURE_SIGNING_PROFILE,
]
if (publisher && !azure.every(Boolean))
  throw new Error(
    "SIGNING_PUBLISHER names a publisher, and no road signs for it: AZURE_SIGNING_ENDPOINT, _ACCOUNT and _PROFILE."
  )
const signing = publisher && {
  endpoint: azure[0],
  codeSigningAccountName: azure[1],
  certificateProfileName: azure[2],
  // Written into app-update.yml for electron-updater, which older Bandas
  // update by.
  publisherName: publisher,
}

/** @type {import("electron-builder").Configuration} */
export default {
  appId: channel.appId,
  productName: channel.name,
  executableName: channel.folder,
  // Each app in a folder of its own, as a release packs Banda and Banda
  // Dev from one commit (ADR 0092, step 5b): scripts/package.sh and
  // scripts/engine.mjs read the same one.
  directories: { output: `dist/${which}` },
  // The version alone numbers the build, whatever a runner's environment
  // counts (ADR 0092, decision 5): both of a Mac's bundle versions are
  // MAJOR.N.PATCH, and Windows' file version MAJOR.N.PATCH.0.
  buildVersion: version,
  buildNumber: "0",
  // The packed package.json: the app's name, version and description, and
  // its entry's name, as main names the window's class (src/main.ts).
  extraMetadata: {
    name: channel.folder,
    version,
    description: DESCRIPTION,
    desktopName: `${channel.folder}.desktop`,
  },
  // Main and its preload are bundled (build.mjs); the packages it leaves
  // out of the bundle come from node_modules.
  files: ["out/**"],
  // Where main looks for them packed: resources/banda (each system's,
  // below), resources/web/dist, resources/adapters and
  // resources/browser-driver.
  // Beside them, Banda's license and the notices of what it is built from
  // (scripts/licenses.mjs, ADR 0038).
  extraResources: [
    { from: "../web/dist", to: "web/dist" },
    // The ACP adapters, bundled, that the engine runs (ADR 0059): the
    // harnesses' host package. The engine finds them beside its program,
    // and the engine's own copy carries them (src/program.ts).
    { from: "../../platform/harnesses/adapters/dist", to: "adapters" },
    // The driver of the Chromium an Agent's pages run in, with Playwright
    // in its node_modules (ADR 0132, decision 3): the browser's host
    // package, found and carried as the adapters are. electron-builder
    // leaves out a node_modules at the top of the folder it copies, so
    // that one is named itself.
    { from: "../../apps/browser/driver/dist", to: "browser-driver" },
    {
      from: "../../apps/browser/driver/dist/node_modules",
      to: "browser-driver/node_modules",
    },
    { from: "../../LICENSE", to: "LICENSE" },
    { from: "../../NOTICE", to: "NOTICE" },
    {
      from: "../../target/release/THIRD-PARTY-NOTICES.txt",
      to: "THIRD-PARTY-NOTICES.txt",
    },
  ],
  artifactName: `${channel.folder}-\${version}-\${arch}.\${ext}`,
  icon: channel.icon,
  linux: {
    category: "Development",
    target: ["AppImage"],
    extraResources: [
      { from: "../../target/release/banda", to: "banda" },
      // The updater beside it, a program of its own (ADR 0131).
      { from: "../../target/release/banda-update", to: "banda-update" },
      // What Install in Settings → Machines runs on another machine over
      // ssh, of this build (ADR 0119, decision 8; src/hosts.ts).
      { from: "../../scripts/install.sh", to: "install.sh" },
    ],
  },
  // Apple silicon, signed ad hoc until there is a certificate (ADR 0033,
  // decision 6): a zip of the app. Ad hoc, the hardened runtime would
  // refuse Electron's own frameworks, signed by another team.
  mac: {
    category: "public.app-category.developer-tools",
    target: [{ target: "zip", arch: ["arm64"] }],
    identity: "-",
    hardenedRuntime: false,
    // The engine's line tables, which its backtrace finds beside it
    // (scripts/package.sh, ADR 0039, decision 9).
    extraResources: [
      { from: "../../target/release/banda", to: "banda" },
      { from: "../../target/release/banda-update", to: "banda-update" },
      { from: "../../target/release/banda.dSYM", to: "banda.dSYM" },
      { from: "../../scripts/install.sh", to: "install.sh" },
    ],
  },
  // x64, signed where `signing` is (ADR 0090, decision 8): a per-user
  // installer. The engine comes with its line tables (banda.pdb), and with
  // the Node the adapters run on there (scripts/node.mjs, decision 5): in
  // a folder of its own, as the engine puts its own folder first on every
  // Agent's PATH.
  win: {
    target: [{ target: "nsis", arch: ["x64"] }],
    ...(signing && { azureSignOptions: signing }),
    extraResources: [
      // The engine and the updater, which looks for the window's app (ADR
      // 0090, step 6). Taken from their folder, not each by its name:
      // electron-builder signs an .exe it copies from a folder, and copies
      // a file named alone as it is (#3095).
      {
        from: "../../target/release",
        to: ".",
        filter: ["banda.exe", "banda-update.exe", "banda.pdb"],
      },
      // Node's own, signed by its makers (scripts/node.mjs checks it).
      { from: "../../target/node/win-${arch}/node.exe", to: "node/node.exe" },
    ],
  },
  // One click, into %LOCALAPPDATA%\Programs\<folder>, with no admin, so
  // Banda and Banda Dev install side by side. A per-user install never
  // elevates: no elevate helper. installer.nsh has Banda's own check for a
  // running Banda, and refuses a Windows older than Banda runs on.
  nsis: {
    oneClick: true,
    perMachine: false,
    packElevateHelper: false,
    include: "installer.nsh",
  },
  // The static runtime, with FUSE 3 inside: it runs where only fuse3 is,
  // as on Omarchy, with no libfuse2.
  toolsets: { appimage: "1.0.3" },
  // Releases are published by the release workflow (step 3), not here:
  // scripts/package.sh packs with --publish never. The entry makes
  // electron-builder write the update file electron-updater reads beside
  // the AppImage, and app-update.yml into it (ADR 0041, decision 1). Each
  // app's file has its own name, as a release will hold both apps' (ADR
  // 0092, decision 12): Banda Dev's `dev-linux.yml`, `dev-mac.yml` and
  // `dev.yml`, Banda's `latest-…`. A checkout's Banda Local never updates.
  publish:
    channel === CHANNELS.local
      ? null
      : {
          provider: "github",
          ...REPOSITORY,
          ...(channel === CHANNELS.dev && { channel: "dev" }),
        },
}
