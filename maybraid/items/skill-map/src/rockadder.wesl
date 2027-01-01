// The three crests are functions of radial travel time. The underlying
// tile coordinates never influence the timing or the shape of the front.
const DELAY:f32 = 0.30;
const INK:vec3<f32> = vec3<f32>(0.016,0.029,0.054);
const LAPIS:vec3<f32> = vec3<f32>(0.043,0.128,0.25);
const TEAL:vec3<f32> = vec3<f32>(0.026,0.407,0.359);
const CLAY:vec3<f32> = vec3<f32>(0.77,0.162,0.069);
const CREAM:vec3<f32> = vec3<f32>(0.95,0.797,0.54);
const HONEY:vec3<f32> = vec3<f32>(1.11,0.548,0.091);
const CIRCLE:f32 = 6.2831853;
const EIGHTH:f32 = 0.78539816;

struct Tile {
    p:vec3<f32>,
    color:vec3<f32>,
}

fn pigment(n:u32)->vec3<f32>{
    switch n%8u {
        case 0u,5u: {return CLAY;}
        case 1u,3u: {return TEAL;}
        case 2u: {return CREAM;}
        case 4u: {return HONEY;}
        case 6u: {return LAPIS;}
        default: {return vec3<f32>(0.092,0.646,0.59);}
    }
}

// The four wall segments share corners. A cap spans the full square.
fn perimeter(u:f32)->vec2<f32>{
    let theta=u*3.14159265+EIGHTH;
    return sign(vec2<f32>(cos(theta),sin(theta)));
}

// A rapid rise and a longer downslope. The second and third crests
// only move the stones, they have no gameplay hit volume.
fn crest(age:f32)->f32{
    return smoothstep(0.,0.072,age)*(1.-smoothstep(0.083,0.246,age));
}

fn box_vertex(k:u32,id:u32,uv:vec2<f32>,t:f32,span:vec4<f32>)->Tile{
    // Row j begins at j*(j+5), the sum of 6, 8, ... 6+2*(j-1).
    let n=f32(id);
    let row=floor(sqrt(6.25+n)-2.5);
    let index=n-row*(row+5.);
    let count=6.+2.*row;
    let angle=CIRCLE*(index+0.055*sin(n*3.7))/count+2.4*row;
    let dir=vec2<f32>(cos(angle),sin(angle));
    let variation=fract(n*0.618034+row*0.36);
    let radius=span.x*(0.106+row*0.077+0.006*sin(n*1.7));
    let age=t-radius/span.x*span.y;
    let wave=crest(age)+0.68*crest(age-DELAY)+0.4*crest(age-2.*DELAY);
    let levels=3.+f32(id%2u);
    let height=levels*wave+0.16*smoothstep(0.,0.035,age)*(1.-smoothstep(0.62,0.96,age));
    let layer=f32((k-20u)/2u);
    let upper=f32(k%2u);
    let fill=saturate(height-layer);
    // A tier begins only after the one below has filled. Every upper
    // surface meets the next base and the bottom stays on the mosaic.
    let pitch=0.61+0.021*row+0.083*variation;
    let half_width=0.53*pitch*(1.-0.045*layer)*smoothstep(0.,0.14,fill);
    let yaw=angle+0.15*(variation-0.5)+0.045*layer;
    let delta=half_width*vec2<f32>(cos(yaw)*uv.x-sin(yaw)*uv.y,sin(yaw)*uv.x+cos(yaw)*uv.y);
    let center=radius*dir+delta;
    let y=0.05+pitch*(min(layer,height)+upper*fill);
    let base=id+u32(row)*3u;
    let paint=pigment(base+u32(layer)*3u);
    return Tile(vec3<f32>(center.x,y,center.y),paint*(0.84+0.12*layer+0.17*wave));
}

fn chip_vertex(i:f32,uv:vec2<f32>,s:vec3<f32>,t:f32,span:vec4<f32>)->Tile{
    let angle=i*2.4+0.25*s.y;
    let radial=vec3<f32>(cos(angle),0.,sin(angle));
    let radius=span.x*(0.13+0.031*i);
    let b=saturate((t-radius/span.x*span.y)/(0.39+0.19*s.y));
    let arc=4.*b*(1.-b);
    let u=uv.y*0.5+0.5;
    let q=perimeter(uv.x)*(1.-u)*arc*(0.115+0.13*s.y);
    let p=radial*(radius+b*1.36+u*arc*(0.65-b))+vec3<f32>(q.x,arc*(1.12+s.x*1.48+u*0.85),q.y);
    return Tile(p,mix(pigment(u32(i))*0.62,CREAM*1.36,u*u));
}

fn square_distance(p:vec2<f32>)->f32{
    return max(abs(p.x),abs(p.y));
}
fn glaze(p:vec3<f32>,paint:vec3<f32>)->vec4<f32>{
    let cap=abs(p.y)>0.9999;
    let across=abs(p.x)>abs(p.z);
    let uv=select(vec2<f32>(select(p.x,p.z,across),p.y),p.xz,cap);
    let edge=square_distance(uv);
    let light=select(select(0.52,0.76,across)+0.09*p.y,1.,cap);
    var c=paint*light;
    c=mix(c,INK,0.82*smoothstep(0.89,0.99,edge));
    c=mix(c,CREAM,select(0.19,0.46,cap)*(1.-smoothstep(0.017,0.068,abs(edge-0.81))));
    if cap {
        let diamond=abs(uv.x)+abs(uv.y);
        c=mix(c,INK,0.78*(1.-smoothstep(0.45,0.54,diamond)));
        c=mix(c,HONEY,1.-smoothstep(0.24,0.34,diamond));
    }
    return vec4<f32>(c,1.);
}

// Local eightfold tilework under a circular wash. The floor stays still
// as the columns grow, exposing the inlay in the troughs between them.
fn mosaic(p:vec2<f32>,t:f32,span:vec4<f32>)->vec4<f32>{
    let r=length(p);
    let age=t-r/span.x*span.y;
    if age<=0. || age>1.06 || r>span.x {discard;}
    let cell=p/3.42;
    let grid=floor(cell+0.5);
    let uv=cell-grid;
    let x=square_distance(uv)*1.41421356;
    let z=abs(uv.x)+abs(uv.y);
    let flower=min(x,z);
    let alt=step(0.5,fract((grid.x+grid.y)*0.5));
    let blue=mix(LAPIS,TEAL,alt);
    var c=mix(INK,blue,0.53);
    c=mix(c,mix(CLAY*0.56,LAPIS,alt),1.-smoothstep(0.30,0.32,flower));
    c=mix(c,INK,1.-smoothstep(0.052,0.074,abs(flower-0.406)));
    c=mix(c,CREAM,1.-smoothstep(0.012,0.032,abs(flower-0.406)));
    c=mix(c,HONEY,1.-smoothstep(0.01,0.026,abs(flower-0.29)));
    c=mix(c,INK,1.-smoothstep(0.13,0.16,z));
    c=mix(c,CREAM,1.-smoothstep(0.075,0.107,z));
    let seam=1.-smoothstep(0.011,0.031,abs(max(x,z)-0.63));
    c=mix(c,TEAL*0.83,seam);
    let fade=1.-smoothstep(0.62,1.06,age);
    let front=1.-smoothstep(0.,0.08,age);
    let rim=1.-smoothstep(0.001,0.008,abs(age-0.008));
    let wash=mix(c*(0.87+0.61*front),CREAM*1.6,rim);
    return vec4<f32>(wash,fade*(0.63+0.22*front)*smoothstep(0.,0.007,age));
}
