// Flat River inlays. Bevy draws the labels, meters, silhouettes and map.
import {execFileSync} from 'node:child_process';
import {mkdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';

const dir = fileURLToPath(new URL('../../assets/hud/inlay/', import.meta.url));
mkdirSync(dir, {recursive:true});
const ink = '#10282f', inset = '#1d4045', gold = '#ffbc67', mint = '#78d9c5', coral = '#ef8868';
const rule = '#8d8061';
function plate(name, w, h, art) {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w*3}" height="${h*3}"
        viewBox="0 0 ${w} ${h}">${art}</svg>`;
    execFileSync('inkscape', ['--pipe', '--export-filename='+dir+name+'.png'], {input:svg});
}
function meter(name, h, color, mark) {
    const y = h/2;
    plate(name, 232, h, `
        <path d="M13 2H224L230 8V${h-13}L219 ${h-2}H8L2 ${h-8}V13Z"
            fill="${ink}" stroke="${rule}" stroke-width="1"/>
        <g transform="translate(25 ${y})">
            <path d="M-18 -7L-8 -16H8L17 -7V7L8 16H-8L-18 7Z" fill="${inset}"/>
            <path d="${mark}" fill="${color}"/>
            <path d="M192 0l3 -5 3 5 -3 5Z" fill="${color}"/>
        </g>`);
}
meter('life', 52, coral, 'M0 10L-10 0Q-15 -6 -8 -9Q-4 -11 0 -6Q4 -11 8 -9Q15 -6 10 0Z');
meter('charge', 52, mint, 'M-9 2Q-9 -4 3 -12Q1 -6 6 -2L9 -5Q13 7 1 11Q7 5 2 0Q1 6 -4 9Q-9 6 -9 2Z');
meter('mode', 42, gold, 'M-13 1Q1 1 13 -10Q9 2 -8 4ZM-7 7Q2 6 8 2Q4 10 -3 10ZM-9 -6l3 -3 3 3 -3 3Z');
plate('weapon', 184, 110, `
    <path d="M14 2H170L182 14V102L176 108H8L2 102V14Z" fill="${ink}" stroke="${rule}"/>
    <path d="M14 29H170M14 81H170" fill="none" stroke="${inset}" stroke-width="1.5"/>
    <path d="M9 55l3 -6 3 6 -3 6ZM169 55l3 -6 3 6 -3 6Z" fill="${gold}"/>`);
// Transparent center keeps the live map and cursor unobstructed.
plate('chart', 184, 184, `
    <g fill="none">
        <rect x="4" y="4" width="176" height="176" rx="23" stroke="${ink}" stroke-width="8"/>
        <rect x="4" y="4" width="176" height="176" rx="23" stroke="${rule}"/>
        ${[0,90,180,270].map(angle => `
            <g transform="rotate(${angle} 92 92)">
                <path d="M4 34V27Q4 4 27 4H34" stroke="${gold}" stroke-width="2"/>
                <path d="M7 11L11 6L15 11L11 16Z" fill="${gold}" stroke="${ink}"/>
            </g>`).join('')}
    </g>`);
