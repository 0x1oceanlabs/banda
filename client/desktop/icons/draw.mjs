// Draws the app's icon of each Banda (ADR 0033, decision 1; ADR 0141,
// decision 5): Banda's mark, one tile and two with the hat tipped -8°, on
// a plate of the channel's colour (src/channel.ts). Banda is black, Banda
// Dev orange, and a build from a checkout yellow with dark tiles, so a
// trial is never taken for the Dev one works in. Each is an SVG, which
// the installer's card reads (setup/src/card.rs), and a PNG of 512 px,
// which electron-builder packs as each system's icon. Run it again after
// a change, with resvg on the PATH:
//
//   node client/desktop/icons/draw.mjs
import { execFileSync } from "node:child_process"
import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { CHANNELS } from "../src/channel.ts"

const here = import.meta.dirname

/** Each channel's tiles on its plate, and what the file says of it. */
const TILES = {
  stable: { ink: "#f4f4f4", note: "rest" },
  dev: { ink: "#ffffff", note: "rest; orange as when it asks, for Dev" },
  local: {
    ink: CHANNELS.stable.color,
    note: "rest; yellow with dark tiles, for a build from a checkout",
  },
}

for (const [name, { ink, note }] of Object.entries(TILES)) {
  const { folder, color } = CHANNELS[name]
  const svg = join(here, `${folder}.svg`)
  writeFileSync(
    svg,
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <!-- Banda's mark, one tile and two (brand: banda-mark-states.png, ${note}). -->
  <rect x="16" y="16" width="480" height="480" rx="112" fill="${color}"/>
  <rect x="120" y="112" width="120" height="288" rx="44" fill="${ink}"/>
  <rect x="276" y="112" width="120" height="120" rx="40" fill="${ink}" transform="rotate(-8 336 172)"/>
  <rect x="276" y="280" width="120" height="120" rx="40" fill="${ink}"/>
</svg>
`
  )
  execFileSync("resvg", [svg, join(here, `${folder}.png`)])
}
