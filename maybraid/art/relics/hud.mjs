// Ink on torn mulberry paper. The cutouts and ink are transparent HUD art.
// Live labels, bars, skill map and actual weapon silhouettes stay in Bevy.
import {execFileSync} from 'node:child_process';
import {mkdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
const dir=fileURLToPath(new URL('../../assets/hud/inlay/',import.meta.url));
mkdirSync(dir,{recursive:true});
let seed=730;
const rand=()=>((seed=Math.imul(1664525,seed)+1013904223>>>0)/4294967296);
function flecks(w,h) {
    return Array.from({length:Math.round(w*h/14)},()=>{
        const x=(rand()*w).toFixed(2), y=(rand()*h).toFixed(2);
        return `<path d="M${x} ${y}l${(.2+rand()**4*5).toFixed(2)} ${(rand()-.5).toFixed(2)}"
        stroke="${rand()<.56?'#784321':'#fffde6'}" stroke-width="${(.25+rand()*.65).toFixed(2)}" opacity="${(.04+rand()*.22).toFixed(2)}"/>`;
    }).join('');
}
function sheet(w,h) {
    let path='M5 3';
    for(let x=9;x<w-6;x+=4) path+='L'+x+' '+(2.5+rand()*1.8).toFixed(1);
    path+=`L${w-2} 6l-2 5 1 4 -2 4 1 8 -3 ${h-36} -8 5`;
    for(let x=w-16;x>10;x-=5) path+='L'+x+' '+(h-3.7+rand()*1.9).toFixed(1);
    return path+`L4 ${h-4} 2 ${h-8} 4 ${h-13} 2 16 4 13 2 7Z`;
}
function plate(name,w,h,art,frame=false){
 const path=sheet(w,h);
 const svg=`<svg xmlns="http://www.w3.org/2000/svg" width="${w*3}" height="${h*3}" viewBox="0 0 ${w} ${h}">
 <defs>
 <linearGradient id="vellum" x1="0" y1="0" x2=".16" y2="1"><stop stop-color="#d5a66b"/><stop offset=".16" stop-color="#f7dfaf"/><stop offset=".6" stop-color="#f1d9a7"/><stop offset=".92" stop-color="#e4bf86"/><stop offset="1" stop-color="#c38752"/></linearGradient>
 <clipPath id="edge"><path d="${path}"/></clipPath></defs>
 ${frame?'':`<path transform="translate(0 1.2)" d="${path}" fill="#291c23" opacity=".67" stroke="#291c23" stroke-width="2"/>
 <path d="${path}" fill="url(#vellum)" stroke="#583b29" stroke-width=".7"/>
 <g clip-path="url(#edge)">${flecks(w,h)}
 <path d="M0 0L42 0Q54 ${h/2} 18 ${h}H0Z" fill="#a96333" opacity=".1"/>
 <path d="M3 ${h-6}Q70 ${h-4} ${w-11} ${h-7}" stroke="#8e512b" opacity=".55" fill="none" stroke-width=".8"/>
 </g>`}
 <g stroke-linecap="round" stroke-linejoin="round">${art}</g></svg>`;
 execFileSync('inkscape',['--pipe','--export-filename='+dir+name+'.png'],{input:svg});
}
const brush=(color,mark)=>`<path d="M9 25Q14 6 31 10L40 15 36 16Q47 29 32 40L32 38 19 42Q9 37 11 28L7 33Z" fill="${color}"/>
<g transform="translate(25 26)" fill="#ffe9b7">${mark}</g>`;
plate('life',232,52,brush('#a03f2b','<path d="M0 10Q-18 0 -10 -7Q-4 -12 0 -4Q6 -13 11 -7Q16 0 0 10Z"/><path d="M-8 -4Q-6 -7 -4 -5" stroke="#bd6250" fill="none"/>'));
plate('charge',232,52,brush('#18655f','<path d="M-8 4Q-9 -5 3 -12Q1 -4 7 -3L9 -6Q14 8 1 10Q9 4 2 0Q1 6 -4 8Q-7 7 -8 4Z"/>'));
plate('mode',232,42,`<g transform="translate(5 5)" fill="#503122"><path d="M3 17Q17 17 30 5Q23 19 10 20ZM8 23Q21 20 26 16Q20 26 13 26Z"/><circle cx="15" cy="10" r="3"/></g>`);
plate('weapon',184,110,`<path d="M13 29Q60 30 171 28M12 81Q65 80 170 82" fill="none" stroke="#98633f" stroke-width=".8"/>
<path d="M7 39l4 15 -5 10M176 63l-3 -12 5 -11" fill="#ac5334"/>`);
// Leave the chart open. Four broken ink strokes follow the paper edges.
plate('chart',184,184,`<rect x="2" y="2" width="180" height="180" rx="24" stroke="#342226" stroke-width="5" fill="none"/>
<rect x="4" y="4" width="176" height="176" rx="23" stroke="url(#vellum)" stroke-width="5" fill="none"/>
<path d="M12 72L8 31Q8 7 37 9L67 10M172 96L175 149Q176 175 148 175L96 174" fill="none" stroke="#f9dd99" stroke-width="1.3"/>`,true);
