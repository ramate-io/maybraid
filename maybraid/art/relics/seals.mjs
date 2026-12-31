// Draw transparent inventory runes and emit the same linework for GPU power cells.
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {readFileSync,writeFileSync} from 'node:fs';
// Each inscription starts with a floating seed, then a long sweep. The
// terminal closes inward, falls, or repeats to distinguish the action.
// Quadratic strokes are sampled once here for both the icon and the shader.
function stroke(x,y,...segments) {
    const points=[x,y];
    for(const [cx,cy,u,v] of segments) {
        for(let j=1;j<=5;j++){
            const t=j/5, a=1-t;
            points.push(a*a*x+2*a*t*cx+t*t*u, a*a*y+2*a*t*cy+t*t*v);
        }
        x=u; y=v;
    }
    return points;
}
const seed=(x,y)=>[x,y,x+.32,y-.35];
const runes = [
 ['fireball',2,[seed(-4,-6),stroke(6,-7,[-5,-5,-5,2],[-5,8,1,7],[7,6,5,1],[3,-2,0,2]),stroke(-7,-1,[-2,0,1,-5])]],
 ['dumbwave',3,[seed(5,-5),stroke(-7,-2,[-1,-8,1,-3],[3,1,-3,2],[-6,7,0,7],[6,7,7,1]),stroke(-6,4,[-1,3,6,-1])]],
 ['rockadder',8,[seed(-4,5),stroke(-7,1,[-1,1,0,-6],[2,-9,5,-5],[7,0,2,0],[-2,0,-1,6]),stroke(-1,7,[1,3,7,2])]],
 ['cosimo',9,[seed(0,0),stroke(5,-6,[-5,-6,-6,1],[-7,7,0,6],[8,5,6,-1],[5,-3,2,-3]),stroke(-3,-8,[-4,-3,-8,-2]),stroke(0,8,[6,7,8,4])]],
 ['rockadder-feed',null,[seed(-5,-6),seed(-7,-2),stroke(-5,3,[0,1,2,-6],[4,-8,6,-4]),stroke(-4,7,[2,5,3,0],[4,-2,7,0]),seed(5,5)]],
];
let shader='fn rune_distance(p: vec2<f32>, k: f32) -> f32 {\n    var d = 4.0;\n';
for (const [id,code,paths] of runes) {
    const glyph=paths.map(points=>'M'+points.join(' ')).join(' ');
    const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="-10 -10 20 20">
        <g stroke-linejoin="round" stroke-linecap="round" fill="none">
        <path d="${glyph}" stroke="#071720" stroke-width="3.1" opacity=".52"/>
        <path d="${glyph}" stroke="#101825" stroke-width="2.3"/>
        <path d="${glyph}" stroke="#ffde8e" stroke-width="1.42"/>
        <path d="${glyph}" stroke="#fffadd" stroke-width=".63"/>
        </g></svg>`;
    execFileSync('inkscape',['--pipe','--export-filename='+fileURLToPath(new URL('../../assets/skill-map/'+id+'.png',import.meta.url))],{input:svg});
    if(code === null) continue;
    shader += '    if k == '+code+'.0 {\n';
    for(const line of paths) {
        const pt=i=>'vec2<f32>('+(line[i]/8).toFixed(3)+', '+(line[i+1]/8).toFixed(3)+')';
        for(let j=2;j<line.length;j+=2)
            shader += '        d = min(d, line_dist(p, '+pt(j-2)+', '+pt(j)+'));\n';
    }
    shader+='    }\n';
}
const file=new URL('../../items/skill-map/src/runes.wesl',import.meta.url);
const src=readFileSync(file,'utf8');
writeFileSync(file,src.replace(/\/\/ BEGIN RUNES[\s\S]*?\/\/ END RUNES/,'// BEGIN RUNES\n'+shader+'    return d;\n}\n// END RUNES'));

// Cold-cache firearm mark. The baked silhouette takes over as soon as it loads.
const weapon = `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="168" viewBox="0 0 240 84">
<path fill="white" fill-rule="evenodd" d="
 M10 29L59 24L64 21H80V17H76V19H66V6H76V8H118V5H133V19H118V16H105V21H195V28H221V24H234V40H221V36H195V42H137L146 67L123 74L112 49H94L84 71L63 68L72 49L60 41L11 61Z
 M21 36L46 33L21 46Z M74 28H102V33H74Z
 M150 27H155V36H150Z M161 27H166V36H161Z M172 27H177V36H172Z"/>
</svg>`;
execFileSync('inkscape',['--pipe','--export-filename='+fileURLToPath(new URL('../../assets/skill-map/firearm.png',import.meta.url))],{input:weapon});
