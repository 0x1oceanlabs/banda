// Draws the app's icon of each Banda (ADR 0033, decision 1; ADR 0141,
// decision 5): Banda's mark, one tile and two with the hat tipped -8°, on
// a plate of the channel's colour (src/channel.ts). Banda is black, Banda
// Dev orange, and a build from a checkout yellow with dark tiles, so a
// trial is never taken for the Dev one works in. Each is an SVG, which
// the installer's card reads (setup/src/card.rs), and a PNG of 512 px,
// which electron-builder packs as each system's icon.
//
// The page a browser or a phone gets wears the same (client/web/public):
// its icons, whose plate fills the square as a phone rounds it itself,
// and its manifest, with the channel's name and its colour as the theme's.
// Banda's are the page's own; Banda Dev's and a checkout's are in
// `channels/<folder>/`, where their engine looks first (engine/src/page.rs).
//
// On Omarchy an app's icon is drawn in the theme's colours from a
// template (`omarchy-theme-set-icons`): Banda's and Banda Dev's are in
// `omarchy/`, the mark on its own as Omarchy draws T3 Code's, Banda
// Dev's lower tile in the theme's orange. Main puts its Banda's in
// Omarchy's set as it starts (src/entry.ts).
//
// Run it again after a change, with resvg on the PATH:
//
//   node client/desktop/icons/draw.mjs
import { execFileSync } from "node:child_process"
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { CHANNELS, ownFolder } from "../src/channel.ts"

const here = import.meta.dirname
/** The page's own files, as its build copies them. */
const page = join(here, "../../web/public")
/** The page's icons, each by its width: a manifest's two and an iPhone's. */
const PAGE_ICONS = {
  "icon-192.png": 192,
  "icon-512.png": 512,
  "apple-touch-icon.png": 180,
}

/** Each channel's tiles on its plate, and what the file says of it. */
const TILES = {
  stable: { ink: "#f4f4f4", note: "rest" },
  dev: { ink: "#ffffff", note: "rest; orange as when it asks, for Dev" },
  local: {
    ink: CHANNELS.stable.color,
    note: "rest; yellow with dark tiles, for a build from a checkout",
  },
}

/** The mark's three tiles in `ink`, the lower in `low`, in the icon's
 * 512 units. */
const mark = (
  ink,
  low = ink
) => `  <rect x="120" y="112" width="120" height="288" rx="44" fill="${ink}"/>
  <rect x="276" y="112" width="120" height="120" rx="40" fill="${ink}" transform="rotate(-8 336 172)"/>
  <rect x="276" y="280" width="120" height="120" rx="40" fill="${low}"/>`

/** The mark on its own in the theme's colours, with a hard shadow, as
 * Omarchy draws T3 Code's and Zed's; the lower tile in `low`. */
const omarchy = (
  name,
  low
) => `<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>${name}</title>
  <desc>${name}'s mark on its own, one tile and two, with a hard shadow. Drawn by Banda's client/desktop/icons/draw.mjs; ${name} writes this file again as it starts.</desc>
  <defs>
    <linearGradient id="main" x1="0" y1="0" x2="1" y2="1">
      <stop stop-color="{{ icon_main }}"/>
      <stop offset="1" stop-color="{{ icon_main_end }}"/>
    </linearGradient>
  </defs>
  <g transform="translate(256 256) scale(1.25) translate(-256 -256)">
    <g transform="translate(0 9)">
${mark("{{ icon_shadow }}")}
    </g>
${mark("url(#main)", low ?? "url(#main)")}
  </g>
</svg>
`

/** Omarchy's templates, of the Bandas it lists: a checkout's has none. */
const OMARCHY = { stable: undefined, dev: "{{ icon_orange }}" }
mkdirSync(join(here, "omarchy"), { recursive: true })
for (const [key, low] of Object.entries(OMARCHY)) {
  const { name, folder } = CHANNELS[key]
  writeFileSync(join(here, "omarchy", `${folder}.svg.tpl`), omarchy(name, low))
}

const SVG =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">'

for (const [key, { ink, note }] of Object.entries(TILES)) {
  const { name, folder, color } = CHANNELS[key]
  const svg = join(here, `${folder}.svg`)
  writeFileSync(
    svg,
    `${SVG}
  <!-- Banda's mark, one tile and two (brand: banda-mark-states.png, ${note}). -->
  <rect x="16" y="16" width="480" height="480" rx="112" fill="${color}"/>
${mark(ink)}
</svg>
`
  )
  execFileSync("resvg", [svg, join(here, `${folder}.png`)])

  const mine = ownFolder(CHANNELS[key])
  const own = join(page, mine && "channels", mine)
  mkdirSync(own, { recursive: true })
  const whole = `${SVG}<rect width="512" height="512" fill="${color}"/>${mark(ink)}</svg>`
  for (const [file, px] of Object.entries(PAGE_ICONS))
    execFileSync(
      "resvg",
      ["-w", String(px), "--resources-dir", here, "-", join(own, file)],
      { input: whole }
    )
  const icon = (px, more) => ({
    src: `icon-${px}.png`,
    sizes: `${px}x${px}`,
    type: "image/png",
    ...more,
  })
  writeFileSync(
    join(own, "manifest.webmanifest"),
    `${JSON.stringify(
      {
        name,
        short_name: name,
        start_url: "./",
        scope: "./",
        display: "standalone",
        // What shows while the page loads: Banda's dark ground, in each.
        background_color: CHANNELS.stable.color,
        theme_color: color,
        icons: [icon(192), icon(512), icon(512, { purpose: "maskable" })],
      },
      null,
      2
    )}\n`
  )
}
