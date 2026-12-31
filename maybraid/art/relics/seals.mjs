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
const file=new URL('../../items/skill-map/src/tile_material.wesl',import.meta.url);
const src=readFileSync(file,'utf8');
writeFileSync(file,src.replace(/\/\/ BEGIN RUNES[\s\S]*?\/\/ END RUNES/,'// BEGIN RUNES\n'+shader+'    return d;\n}\n// END RUNES'));

// Cold-cache firearm mark. The baked silhouette takes over as soon as it loads.
const weapon = `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="168" viewBox="0 0 240 84">
<g stroke="#112632" stroke-width="2" stroke-linejoin="round">
<path fill="#dcaf70" d="M10 28L65 23L76 31L62 47L48 45L11 61Z"/>
<path fill="#193746" d="M19 36L51 32L22 46Z"/>
<path fill="#7fcdc5" d="M59 38L95 39L86 71L64 69L72 49Z"/>
<path fill="#ddad69" d="M106 40L128 39L138 68L119 73Z"/>
<path fill="#b6dbd0" d="M157 28H223V24H234V40H219V36H157Z"/>
<path fill="#68b2b1" d="M63 21H173V43H128L121 49H71L59 40Z"/>
<path fill="#ffdc95" d="M134 22H195V40H128Z"/>
<path fill="#edd4a2" d="M75 9H120V5H132V18H119V16H75V19H66V6H75Z"/>
<path fill="#2d5261" d="M71 27H108V32H71Z"/>
<path stroke="#183742" stroke-width="4" d="M145 27V36M155 27V36M165 27V36M175 27V36M185 27V36"/>
<circle cx="117" cy="35" r="6" fill="#ffd186"/>
</g></svg>`;
execFileSync('inkscape',['--pipe','--export-filename='+fileURLToPath(new URL('../../assets/skill-map/firearm.png',import.meta.url))],{input:weapon});
