// Run with Node and Inkscape. Bake one HUD texture instead of spawning
// translucent entities for every mote. Local up points at the attacker.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const out = fileURLToPath(new URL('../../../assets/hud/inlay/', import.meta.url))
const paint = (name, input) => execFileSync('inkscape', [
  '--pipe', '--export-dpi=192', '--export-filename=' + out + name + '.png'
], { input })
for (const name of ['aim', 'hit', 'down']) {
  paint(name, readFileSync(new URL(name + '.svg', import.meta.url)))
}

let seed = 174
const random = () => ((seed = Math.imul(1664525, seed) + 1013904223 >>> 0) / 4294967296)
const dust = Array.from({ length: 94 }, () => ({
  x: (random() - random()) * 51, drift: random() * 12 - 6,
  y: random() * 13 - 6, speed: 5 + 12 * random(), size: .4 + 1.1 * random(),
  phase: random() * 6.28
}))
let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="126" height="768">
<defs>
  <radialGradient id="fog">
    <stop stop-color="#ff8659" stop-opacity=".75"/>
    <stop offset=".56" stop-color="#e1493d" stop-opacity=".47"/>
    <stop offset="1" stop-color="#9a2341" stop-opacity="0"/>
  </radialGradient>
  <linearGradient id="tide">
    <stop stop-color="#b52938" stop-opacity="0"/>
    <stop offset=".28" stop-color="#ff5c47" stop-opacity=".78"/>
    <stop offset=".5" stop-color="#fff4ba"/>
    <stop offset=".72" stop-color="#ff5c47" stop-opacity=".78"/>
    <stop offset="1" stop-color="#b52938" stop-opacity="0"/>
  </linearGradient>
</defs>`
for (let i = 0; i < 16; i++) {
  const t = i / 15
  svg += `<g transform="translate(63 ${i * 48})">`
  for (let x = -44; x <= 44; x += 8) {
    const y = 22 + x*x/155 + Math.sin(x*.14 + t*5)*1.8
    svg += `<ellipse cx="${x}" cy="${y}" rx="16" ry="11" opacity="${.94 - Math.abs(x)/65}" fill="url(#fog)"/>`
  }
  svg += `<path d="M-54 37Q-1 -6 54 37Q0 8 -54 37" fill="#511934" opacity=".42"/>
    <path d="M-57 37Q0 -3 57 37Q0 5 -57 37" fill="url(#tide)"/>
    <path d="M-20 21Q0 15 20 21Q0 18 -20 21" fill="#fff5c9" opacity=".94"/>`
  for (const p of dust) {
    const x = p.x + t*p.drift
    const y = 24 + p.y + x*x/160 - p.speed*t
    const a = (.63 + .35*Math.sin(p.phase+t*8)) * (1-Math.abs(x)/60)
    const color = p.phase < 3 ? '#ff9a68' : '#fffddd'
    svg += `<ellipse cx="${x}" cy="${y}" rx="${p.size*.76}" ry="${p.size}" fill="${color}" opacity="${a}"/>`
  }
  svg += '</g>'
}
paint('incoming', svg + '</svg>')
