// Strokes in metres. "span" is reach, travel time (wake speed for Fireball),
// total lifetime and the period of Bevy's wrapped clock.
import package::rockadder::{box_vertex, chip_vertex, mosaic, glaze};
import bevy_pbr::render::{
    mesh_functions::{get_world_from_local,get_tag},
    mesh_view_bindings::{view,globals},
    view_transformations::position_world_to_clip,
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> span:vec4<f32>;

struct Input {
    @builtin(instance_index) instance:u32,
    @location(0) strip:vec3<f32>,
}
struct Stroke {
    @builtin(position) position:vec4<f32>,
    @location(0) ink:vec4<f32>,
    @location(1) brush:vec4<f32>,
}
const TURN:f32=6.2831853;
const Y:vec3<f32> = vec3<f32>(0.,1.,0.);
const IVORY:vec3<f32> = vec3<f32>(2.8,2.15,1.26);
const GOLD:vec3<f32> = vec3<f32>(1.8,0.65,0.08);
const FLAME:vec3<f32> = vec3<f32>(1.48,0.114,0.009);
const ICE:vec3<f32> = vec3<f32>(0.46,1.39,0.99);
const IRIS:vec3<f32> = vec3<f32>(0.61,0.23,1.52);

fn direction(a:f32)->vec3<f32>{return vec3<f32>(cos(a),0.,sin(a));}
fn ease(x:f32)->f32{let q=1.-saturate(x);return 1.-q*q*q;}
fn seeds(i:u32)->vec3<f32>{
    var h=vec3<u32>(i,i+3481u,i+9723u);
    h=(h^(h>>vec3<u32>(16u)))*2246822519u;
    h=(h^(h>>vec3<u32>(13u)))*3266489917u;
    return vec3<f32>(h>>vec3<u32>(8u))*(1./16777216.);
}

@vertex
fn vertex(input:Input)->Stroke{
    var out:Stroke;
    let world=get_world_from_local(input.instance);
    let delta=globals.time-bitcast<f32>(get_tag(input.instance));
    let t=select(delta,delta+span.w,delta < -0.001);
    let life=saturate(t/span.z);
    let id=u32(input.strip.z+0.5);
    let k=id/256u;
    let i=f32(id%256u);
    let s=seeds(id);
    let a=s.x*TURN;
    let u=input.strip.x;
    let side=input.strip.y;
    let tip=max(0.,sin(3.141593*u));
    let corner=vec2<f32>(u*2.-1.,side);
    let right=view.world_from_view[0].xyz;
    let up=view.world_from_view[1].xyz;
    var p=vec3<f32>(0.);
    var color=GOLD;
    var alpha=1.-smoothstep(0.50,1.,life);
    // 0 = painted ribbon, 1 = mist, 2 = star, 3 = incandescence, 4 = rock.
    var mode=0.;
    var size=0.;

    // A spinning corona hugs the projectile's local Y axis. Limit its length
    // to actual distance in flight so the plume never grows behind the caster.
    if k==0u {
        let b=fract(s.z+t*2.55);
        p=-Y*b*min(t*span.y,10.)+direction(a+t*2.)*(0.55+1.1*b);
        size=(0.8+s.y)*sin(b*3.14159);
        color=mix(vec3<f32>(0.115,0.045,0.024),FLAME,0.48*(1.-b));
        alpha=0.83;
        mode=1.;
    } else if k==1u {
        let twist=a+u*(3.8+3.*s.z)+t*5.;
        let r=0.42+0.9*sin(u*2.62)+0.36*s.y+0.15*sin(u*16.+a+t*8.);
        let width=(0.12+0.52*s.z)*tip;
        p=direction(twist)*(r+side*width)+Y*(0.97-u*min(1.+span.y*t,4.+7.5*s.y));
        color=mix(IVORY,mix(GOLD,FLAME,s.y),smoothstep(0.,0.54,u));
        alpha=1.-u*u;
    } else if k==2u {
        size=2.65;
        color=GOLD;
        alpha=0.48;
        mode=1.;
    }

    // First contact. A flat pressure ring cuts underneath a crown of fire,
    // then the smoke continues upwards while falling flecks cool.
    if k==3u {
        let b=ease(t/(0.38+0.43*s.z));
        p=direction(a)*(s.y*3.4*b)+Y*((1.+3.2*s.z)*life+0.5*b);
        size=(0.75+1.73*s.z)*b;
        color=mix(FLAME,vec3<f32>(0.09,0.035,0.029),smoothstep(0.26,0.52,life));
        alpha*=0.89;
        mode=5.;
    } else if k==4u {
        let b=saturate(t/(span.y+0.17*i));
        p=direction(TURN*u)*(span.x*ease(b)+side*(0.39-0.135*i)*(1.-b));
        p.y=-0.64+0.22*i+0.15*sin(12.*TURN*u+i);
        color=mix(IVORY,FLAME,0.44*i);
        alpha=1.-b*b;
    } else if k==5u {
        let b=saturate((t-s.z*0.07)/(0.54+0.43*s.x));
        let f=mix(b*b,ease(1.4*b),u);
        let r=f*(1.7+3.9*s.y)+side*tip*(0.49+1.08*s.z)*(1.-b);
        p=direction(a+0.52*f+0.14*sin(7.*u+a))*r+Y*((0.74+5.2*s.z)*f-1.2*f*f);
        color=mix(IVORY,FLAME,saturate(0.23*u+1.6*b+0.35*s.y));
        alpha=1.-b*b;
    } else if k==6u {
        let b=saturate(t/(0.54+0.86*s.y));
        p=direction(a)*((1.+5.6*s.z)*ease(b))+Y*(b*(6.+10.*s.x)-12.*b*b);
        mode=2.;
        size=(0.048+0.28*s.z)*(1.-b);
        color=mix(IVORY,GOLD,b);
    } else if k==7u {
        p=Y*(t+0.42);
        size=4.1+1.1*sin(12.*t);
        color=mix(IVORY,FLAME,smoothstep(0.04,0.52,t));
        alpha=1.-smoothstep(0.11,0.76,t);
        mode=3.;
    }

    // Dumbwave: six delayed wavelets and two banks of travelling crests.
    if k==8u {
        let b=saturate((t-0.082*i)/span.y);
        let angle=u*TURN;
        let wave=sin(9.*angle-5.*b+i);
        let r=span.x*ease(b);
        let w=select(0.09,0.85,i==0.||i==3.);
        p=direction(angle)*(r+side*w*(1.-0.72*b));
        p.y=0.25*wave+0.18*sin(5.*angle+6.*b)-0.14*i;
        color=mix(ICE,vec3<f32>(0.49,0.82,0.26),0.13*i);
        alpha=sin(3.14159*sqrt(b));
    } else if k==9u {
        let row=floor(i/10.);
        let b=saturate((t-0.08*row)/1.42);
        let angle=i*TURN/10.+row*0.27+u*0.99+b*0.87;
        let r=(0.34+0.33*row)*span.x*ease(b*1.24);
        let crest=tip*tip*(1.45+1.81*s.z)*sin(3.14*sqrt(b));
        p=direction(angle)*(r+0.54*sin(6.28*u)+crest*0.36);
        p.y=-0.47+crest+side*tip*(0.15+0.57*s.y);
        color=mix(vec3<f32>(0.08,0.59,0.43),ICE,u);
        alpha=0.82*sin(3.14159*sqrt(b));
    } else if k==10u {
        let b=saturate((life-0.15*s.z)*1.18);
        p=direction(a+b*0.43)*(0.13+0.81*s.y)*span.x*ease(b);
        p.y=-0.61+sin(3.14*b)*(0.52+3.34*s.z);
        size=0.29*s.x*sin(3.14*b);
        color=mix(ICE,IVORY,s.z);
        mode=2.;
    }

    // Each tier shares its eight corners. Pass local XYZ through to the
    // fragment stage to resolve the top and the four different wall faces.
    var detail=a;
    if k>=20u && k<28u {
        let tile=box_vertex(k,id%256u,corner,t,span);
        p=tile.p;
        color=tile.color;
        detail=f32(k%2u)*2.-1.;
        mode=4.;
    } else if k==12u {
        let xz=corner*span.x*saturate(t/span.y);
        p=vec3<f32>(xz.x,0.049,xz.y);
        color=vec3<f32>(xz,t);
        mode=7.;
    } else if k==13u {
        let chip=chip_vertex(i,corner,s,t,span);
        p=chip.p;
        color=chip.color;
        mode=8.;
    } else if k==14u {
        let r=(0.09+0.9*s.y)*span.x;
        let b=saturate((t-r/span.x*span.y)/0.79);
        p=direction(a)*(r+0.58*b);
        let arc=4.*b*(1.-b);
        p.y=arc*(0.48+s.z*1.56);
        size=(0.045+0.14*s.y)*arc;
        color=mix(GOLD,IVORY,s.z);
        mode=2.;
    }

    // Cosimo: a ground seal, a spreading lotus and counter-wound ribbons
    // that follow the launch into the air.
    if k==15u {
        let b=saturate((t-0.07*i)/span.y);
        let angle=u*TURN;
        let r=(span.x-i*1.78)*ease(b);
        p=direction(angle)*(r+side*0.23+0.16*sin(12.*angle+2.*t));
        p.y=0.12+0.09*i;
        color=mix(IRIS,IVORY,0.28*i);
        alpha*=b;
    } else if k==16u {
        let b=saturate(t/(0.43+0.18*s.x));
        let angle=i*TURN/14.+0.46*u+t*0.28;
        let r=u*(5.+4.8*s.z)*ease(b);
        p=direction(angle+side*0.115*tip)*r;
        p.y=0.14+u*u*(1.82+6.*s.y)*b+tip*0.82*b+t*t*0.74;
        color=mix(IRIS,select(vec3<f32>(1.41,0.37,0.58),GOLD,s.y>0.55),u);
        alpha*=1.-smoothstep(1.16,2.48,t);
    } else if k==17u {
        let b=saturate(t*0.65);
        let turn=select(-1.,1.,i<6.);
        let angle=i*TURN/9.+turn*(u*8.+t*2.6);
        // Follow the nominal 40 m launch under player gravity. Hold the
        // apex as the caster falls clear of the dissolving streamers.
        let lift=saturate(t/2.55);
        let h=u*(1.+40.*lift*(2.-lift))*(0.88+0.105*s.x);
        let r=(0.65+1.85*s.y+0.7*sin(h*0.64+a))*(0.7+0.84*b);
        p=direction(angle)*(r+side*tip*(0.36+0.71*s.z))+Y*(h+b*b*2.2);
        color=mix(IRIS,select(ICE,vec3<f32>(1.41,0.33,0.69),turn>0.),s.x);
        alpha*=1.-smoothstep(1.65,3.05,t);
    } else if k==18u {
        let b=saturate(t/(1.32+s.z*1.85));
        p=direction(a+1.32*b)*(0.55+8.2*s.x)*ease(b*3.);
        p.y=(1.4+28.*s.y*s.y)*b;
        size=(0.05+0.32*s.z)*sin(3.14*sqrt(b));
        mode=2.;
        color=mix(IVORY,IRIS,s.y*0.74);
    } else if k==19u {
        size=5.;
        mode=3.;
        p.y=0.85+1.6*t;
        color=mix(IVORY,IRIS,ease(t));
        alpha=1.-smoothstep(0.15,1.48,t);
    }
    let center=(world*vec4<f32>(p,1.)).xyz;
    let pos=center+size*(right*corner.x+up*corner.y);
    out.position=position_world_to_clip(pos);
    out.ink=vec4<f32>(color,alpha);
    out.brush=vec4<f32>(corner,mode,detail);
    return out;
}
@fragment
fn fragment(in:Stroke)->@location(0) vec4<f32>{
    let q=in.brush.xy;
    let m=in.brush.z;
    let r=length(q);
    let c=in.ink.rgb;
    var a=in.ink.a;
    if m>7.5 { return vec4<f32>(c,1.); }
    if m>6.5 { return mosaic(c.xy,c.z,span); }
    if m>3.5 && m<4.5 { return glaze(vec3<f32>(q.x,in.brush.w,q.y),c); }
    if m>4.5 {
        let theta=atan2(q.y,q.x);
        let lobe=r+0.071*sin(5.*theta+in.brush.w+3.*r)+0.037*sin(11.*theta);
        let edge=smoothstep(0.24,0.64,lobe);
        let flame=smoothstep(0.24,0.99,c.r);
        let pigment=mix(c*0.66,mix(c,GOLD,flame),edge);
        return vec4<f32>(pigment,a*(1.-smoothstep(0.6,0.98,lobe)));
    }
    if m>2.5 {
        let fire=1.-smoothstep(0.14,0.51,r+0.038*sin(atan2(q.y,q.x)*9.+r*14.));
        return vec4<f32>(mix(c,IVORY,fire),a*max(fire,1.-smoothstep(0.,1.,r)));
    }
    if m>1.5 {
        let ray=1.-smoothstep(0.008,0.076,abs(q.x*q.y));
        return vec4<f32>(c,a*max(1.-smoothstep(0.03,0.49,r),ray*(1.-smoothstep(0.34,1.,r))));
    }
    if m>0.5 {
        let lobe=0.085*sin(atan2(q.y,q.x)*6.+in.brush.w+3.*r);
        return vec4<f32>(c,a*(1.-smoothstep(0.08,0.94,r+lobe)));
    }
    let line=1.-smoothstep(0.015,0.14,abs(q.y+0.26));
    let edge=1.-smoothstep(0.4,1.,abs(q.y));
    return vec4<f32>(mix(c,IVORY,line*0.86),a*(0.22+0.72*edge+0.06*line));
}
