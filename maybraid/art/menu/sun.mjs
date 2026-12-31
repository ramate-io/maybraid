// Rebuild the menu texture with Node and Inkscape. Coordinates of the six
// unequal rays follow the 270-unit Maybraid home icon, centered on its disc.
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';

let seed = 2305;
const random = () => (seed = Math.imul(seed, 1664525) + 1013904223 >>> 0) / 2**32;
const tau = Math.PI * 2;
const polar = (r, a) => [r * Math.cos(a), r * Math.sin(a)];
const mix = (p, q, t) => p.map((v,i) => v + t * (q[i] - v));
const gold = [195, 141, 76], sand = [230, 189, 125], clay = [162, 87, 55];
const jade = [63, 121, 116], slate = [34, 74, 77], black = [19, 46, 53];
let svg = '<svg xmlns="http://www.w3.org/2000/svg" width="1536" height="1536" viewBox="-768 -768 1536 1536">';

// Hand-cut edges, small gaps in the grout and occasional missing stones.
function tile(points, color, opacity = 1) {
    if (random() < 0.012) return;
    const center = points.reduce((p,q) => [p[0]+q[0]/4,p[1]+q[1]/4], [0,0]);
    const light = 0.78 + random() * 0.38 - (center[0]+center[1])/5000;
    const rgb = color.map(c => Math.min(255,Math.round(c*light)));
    const cut = 0.055 + random() * 0.085;
    const path = points.map(p => mix(p,center,cut).map(v => (v+random()*1.65-0.825).toFixed(1)));
    svg += `<polygon points="${path.join(' ')}" fill="rgb(${rgb})" opacity="${opacity.toFixed(2)}"/>`;
}
function ring(radius, width, paint, count = Math.round(tau*(radius+width/2)/14), alpha=1) {
    const offset = random();
    for (let i=0; i<count; i++) {
        const a = (i+offset)*tau/count, b = a + tau/count;
        const color = typeof paint === 'function' ? paint(i,a) : paint;
        if (color) tile([polar(radius,a),polar(radius+width,a),polar(radius+width,b),polar(radius,b)],color,alpha);
    }
}

// Outer braid. A pair of stone ribbons cross over alternating dark ground.
for (let j=0; j<7; j++) {
    ring(504+j*12, 12, i => {
        const x = i % 24, y = Math.round(3 + 2.6*Math.sin(x*tau/24));
        if (j === y) return x < 12 ? gold : jade;
        if (j === 6-y) return x < 12 ? jade : gold;
        if (j===3 && (x===6 || x===18)) return sand;
        return slate;
    }, 240, 0.68);
}
ring(486, 12, jade);
ring(472, 9, gold, 230, 0.8);
ring(594, 9, jade, 265, 0.7);
ring(607, 7, gold, 288, 0.5);
for (let j=0;j<8;j++) {
    ring(618+j*16,16,(i,a) => {
        const wear = Math.sin(a*7)+Math.sin(a*11)+Math.sin(a*23);
        if (j + wear + random()*4 > 7) return;
        return i%9===0 && j===0 ? sand : jade;
    }, 265, 0.36-j*0.04);
}

// Taper the rows of each ray to a point, with a glazed edge on one side.
const rays = [
    [[96,20],[92,57],[198,47]],
    [[244,155],[270,133],[191,63]],
    [[211,185],[205,236],[250,154]],
    [[135,261],[213,249],[73,215]],
    [[31,217],[66,223],[19,117]],
    [[25,62],[46,112],[80,37]],
];
for (const ray of rays) {
    const [p,q,tip] = ray.map(([x,y])=>[(x-135)*3.4,(y-143)*3.4]);
    const steps = Math.round(Math.hypot(...mix(p,q,0.5).map((v,i)=>v-tip[i]))/15);
    for (let i=0;i<steps;i++) {
        const a=i/steps, b=(i+1)/steps;
        const left=mix(p,tip,a), right=mix(q,tip,a);
        const next=mix(p,tip,b), end=mix(q,tip,b);
        const n = Math.max(1,Math.round(Math.hypot(...left.map((v,k)=>v-right[k]))/13));
        for (let j=0;j<n;j++) {
            const t=j/n, u=(j+1)/n;
            tile([mix(left,right,t),mix(left,right,u),mix(next,end,u),mix(next,end,t)],
                j===0 ? sand : j===n-1 ? clay : gold);
        }
    }
}

// The center stays quieter behind the live figure.
for (let j=0;j<14;j++) {
    ring(j*14,14, (i,a) => mix(slate, jade, 0.06*j+0.15*Math.cos(a*3)), undefined, 0.76);
}
ring(198, 12, jade);
ring(214, 9, sand);
ring(227, 14, i => i%6===0 ? clay : gold, 108);
ring(244, 12, sand);
ring(261, 6, gold);
svg+='</svg>';
const output = fileURLToPath(new URL('../../assets/menu/sun.png',import.meta.url));
execFileSync('inkscape',['--pipe','--export-filename='+output],{input:svg});
