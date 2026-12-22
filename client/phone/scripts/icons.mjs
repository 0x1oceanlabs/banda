// Redraw the home screen icons after a change to the desktop sign (#5195).
// Like client/desktop/icons/draw.mjs this needs resvg only when drawing.
import { execFile } from "node:child_process"
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { promisify } from "node:util"

const phone = join(import.meta.dirname, "..")
const assets = join(phone, "assets")
const sign = readFileSync(join(phone, "../desktop/icons/banda.svg"), "utf8")
// The first rect is the desktop plate. Both launchers provide the mask.
const rects = sign.match(/<rect [^>]+\/>/g)
if (rects?.length !== 4) throw Error("Expected Banda's plate and three tiles")
const tiles = rects.slice(1).join("\n  ")
const icon = (view, content) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${view}" width="1024" height="1024">
  ${content}
</svg>
`
const square = "0 0 512 512"

// Icon Composer lights the bare tiles and draws the graphite ground.
const apple = join(assets, "Banda.icon/Assets")
mkdirSync(apple, { recursive: true })
writeFileSync(join(apple, "Tiles.svg"), icon(square, tiles))

// Android's 108 dp layers show the middle 72 dp. Keep the relief within
// the safe 66 dp circle. A theme takes the silhouette alone.
const layer = "-128 -128 768 768"
const shapes = tiles.replaceAll(/ fill="[^"]+"/g, "")
const centered = (scale, content) =>
  `<g transform="translate(256 256) scale(${scale}) translate(-256 -256)">${content}</g>`
const graphite = `<defs>
  <radialGradient id="ground" gradientUnits="userSpaceOnUse" cx="128" cy="10" r="502">
    <stop stop-color="#424347"/>
    <stop offset=".54" stop-color="#212225"/>
    <stop offset="1" stop-color="#0c0c0e"/>
  </radialGradient>
</defs>
<rect x="-128" y="-128" width="768" height="768" fill="url(#ground)"/>`
const relief = `<defs>
  <linearGradient id="face" x1=".1" y1="0" x2=".68" y2="1">
    <stop stop-color="#fff"/>
    <stop offset=".48" stop-color="#f1f1f3"/>
    <stop offset="1" stop-color="#cbccd0"/>
  </linearGradient>
  <linearGradient id="rim" x1=".1" y1="0" x2=".68" y2="1">
    <stop stop-color="#fff"/>
    <stop offset=".52" stop-color="#dadbde"/>
    <stop offset="1" stop-color="#929397"/>
  </linearGradient>
  <filter id="edge"><feGaussianBlur stdDeviation="1.1"/></filter>
</defs>
<g transform="translate(0 1.7)" filter="url(#edge)" opacity=".7">${shapes}</g>
<g transform="translate(0 1.7)" fill="url(#rim)" stroke="url(#rim)" stroke-width="3.3">${shapes}</g>
<g transform="translate(0 -1.7)" fill="url(#face)" stroke="url(#rim)" stroke-width="2.4">${shapes}</g>`
const white = `<g fill="white">${shapes}</g>`

const run = promisify(execFile)
function png(path, svg, size = 1024) {
  mkdirSync(dirname(path), { recursive: true })
  const drawing = run("resvg", [
    "-w",
    String(size),
    "--resources-dir",
    assets,
    "-",
    path,
  ])
  drawing.child.stdin.end(svg)
  return drawing
}

await png(join(assets, "icon.png"), icon(square, graphite + relief))
await png(join(assets, "background.png"), icon(layer, graphite))
await png(join(assets, "tiles.png"), icon(layer, centered(1.24, relief)))
await png(join(assets, "monochrome.png"), icon(layer, centered(1.24, white)))
// The 24 dp notification icon has no plate or launcher insets.
await png(
  join(
    phone,
    "modules/banda-link/android/src/main/res/drawable-xxxhdpi/banda_notification.png"
  ),
  icon(square, centered(1.44, white)),
  96
)
