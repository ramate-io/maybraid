import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

// World-space feet and scale, +Z heading and stride, XZ velocity with strike phase (negative for falling) in Y and seed in W,
// support plane and hit envelope, fixed seconds / grounded / signed tick (negative when armed) / HP (negative for dissolve).
struct Member {
    feet: vec4<f32>,
    heading: vec4<f32>,
    velocity: vec4<f32>,
    support: vec4<f32>,
    state: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<storage, read> pack: array<vec4<f32>>;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) pigment: vec4<f32>,
    @location(2) weights: vec4<f32>,
}

struct Painted {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) wash: vec4<f32>,
}

fn bend(p: vec2<f32>, pivot: vec2<f32>, angle: f32) -> vec2<f32> {
    let d = p - pivot;
    return pivot + vec2<f32>(d.x*cos(angle)-d.y*sin(angle),d.x*sin(angle)+d.y*cos(angle));
}

// At strike the forefoot is ahead. Diagonals pair at trot. The two
// forelegs lead the haunches in a shorter, gathered gallop.
fn pose(v: Vertex, m: Member) -> vec3<f32> {
    let bind = v.position;
    let seed = m.velocity.w;
    let t = m.state.x + seed*17.;
    let hit = m.support.w;
    let grounded = m.state.y;
    let speed = length(m.velocity.xz)/m.feet.w;
    let run = smoothstep(1.4,3.5,speed);
    let moving = smoothstep(0.02,0.66,speed)*grounded;
    let fore = step(0.,bind.z);
    let side = step(0.,bind.x);
    let cycle = (m.heading.w+seed)*6.2831853;
    let phase = cycle + 3.14159265*fore + side*mix(3.14159265,0.77,run);
    let lift = max(0.,-sin(phase));
    let strain = moving*(1.-0.3*hit);
    let air = 1.-grounded;
    let swing = cos(phase)*strain*mix(0.39,0.57,run);
    let flex = (lift*strain*(0.49+0.33*run)+air*0.5)*mix(-1.,1.,fore);
    let hip = vec2<f32>(mix(.536,.485,fore),mix(-.30,.30,fore));
    let knee = vec2<f32>(.241,hip.y+mix(.028,-.017,fore));
    let shin = bend(bind.yz,knee,flex);
    let limb = bend(mix(bind.yz,shin,v.weights.y),hip,-swing-flex*.48);
    var p = vec3<f32>(bind.x,mix(bind.yz,limb,v.weights.x));
    let body = smoothstep(.04,.43,bind.y);
    let breath = sin(3.3*t)*.008;
    let bounce = .036*strain*sin(cycle*2.+.1) + breath - .091*hit;
    p.y += body*bounce;
    p.y += v.weights.x*(lift*strain*.086 + .067*air);
    p.z += body*(.034*run*sin(cycle)*bind.z - .052*hit);
    p.x *= 0.91+.18*seed+.015*sin(3.3*t)*body;
    let nod = -.028*sin(t*2.5) + .13*strain + hit*.29;
    let neck = bend(p.yz,vec2<f32>(.52,.34),nod);
    p = vec3<f32>(p.x,mix(p.yz,neck,v.weights.z));
    p.x += v.weights.z*(p.z-.34)*.24*sin(1.45*t)*(1.-moving);
    p.z += v.weights.z*smoothstep(.8,.97,bind.y)*(.065*sin(7.*t+side*2.)-.18*hit);
    p.x += v.weights.w*(.14*sin(3.1*t+bind.z*4.)+.09*sin(cycle)*moving);
    p.y += v.weights.w*(.068*cos(2.7*t)-.19*run-.12*hit);
    return p;
}

// Height of leg joint, fore/hind spacing from root and neck offset.
// Positive spacing means a second pair of feet. Waders use a negative
// value to distinguish their wings from the travelers' articulated arms.
fn proportions(species: u32) -> vec3<f32> {
    switch species {
        case 4u:  { return vec3<f32>(.46, .46, .55); } // Caole
        case 6u:  { return vec3<f32>(.25, .56, .69); } // Claber
        case 7u:  { return vec3<f32>(.27, .74, .89); } // Croconot
        case 9u:  { return vec3<f32>(.41, .29, .26); } // Epiphant
        case 10u: { return vec3<f32>(.42, .19, .19); } // Hars
        case 17u: { return vec3<f32>(.39, .30, .28); } // Sonyak
        case 25u: { return vec3<f32>(.44, .18, .15); } // Ylter
        case 0u:  { return vec3<f32>(.42, 0., .66); } // Braidman
        case 2u:  { return vec3<f32>(.37, 0., .67); } // Brodler
        case 8u:  { return vec3<f32>(.46, 0., .77); } // Dui
        case 14u: { return vec3<f32>(.40, 0., .68); } // Lero
        case 16u: { return vec3<f32>(.37, 0., .69); } // Mygr
        case 18u: { return vec3<f32>(.23, 0., .52); } // Spibmom
        case 23u: { return vec3<f32>(.36, 0., .61); } // Tuberwaber
        case 24u: { return vec3<f32>(.23, 0., .69); } // Wumbus
        case 15u: { return vec3<f32>(.47, -1., .74); } // Lidder
        case 12u, 21u, 22u: { return vec3<f32>(.26, -1., .51); }
        default: { return vec3<f32>(.36, -1., .56); }
    }
}

// Centers of the palms in Kin's painted rest poses, including the raised
// staff hand and Mygr's crossed wrist. Negative X holds the trigger.
fn palm(species: u32, side: f32) -> vec3<f32> {
    switch species {
        case 0u: { return select(vec3<f32>(-.218,.56,.09), vec3<f32>(.13,.43,.06), side>0.); }
        case 2u: { return select(vec3<f32>(-.18,.31,.06), vec3<f32>(.08,.45,.12), side>0.); }
        case 8u: { return vec3<f32>(side*.174,.44,.10); }
        case 14u: { return vec3<f32>(side*.24,.49+side*.054,.15); }
        case 16u: { return select(vec3<f32>(.01,.52,.26), vec3<f32>(.28,.44,.27), side>0.); }
        case 18u: { return vec3<f32>(side*.10,.31,.22); }
        case 23u: { return vec3<f32>(side*.10,.35,-.09); }
        default: { return vec3<f32>(side*.09,.53,.36); }
    }
}

fn crowd_pose(v: Vertex, m: Member, species: u32, i: u32) -> vec3<f32> {
    let b = v.position;
    let w = v.weights;
    let seed = m.velocity.w;
    let t = m.state.x + 17.*seed;
    let hit = m.support.w;
    let speed = length(m.velocity.xz)/m.feet.w;
    let run = smoothstep(1.4,3.5,speed);
    let moving = smoothstep(.02,.6,speed)*m.state.y;
    let air = 1.-m.state.y;
    let cycle = (m.heading.w+seed)*6.2831853;
    let breath = sin(t*(2.4+seed))*.008;
    var p = b;

    if species == 20u {
        // Thumplus drives a wave through the flukes and rows with its fins.
        let beat = 2.2*t + 2.8*b.z;
        p.y += .045 + .024*sin(2.2*t) + .16*w.w*sin(beat) + w.x*.11*cos(beat);
        p.x += (.06+.11*moving)*sin(beat)*smoothstep(.1,1.1,-b.z);
        p.z += .06*w.x*sin(beat) - .10*hit*w.z;
        p.y += w.y*(breath-.08*hit);
        return p;
    }

    let rig = proportions(species);
    let quad = rig.y > 0.;
    let bird = rig.y < 0.;
    let side = select(-1.,1.,b.x>0.);
    let fore = step(0.,b.z);
    let phase = cycle + select(0.,3.141593,side>0.) + select(0.,fore*3.141593,quad);
    let swing = cos(phase)*moving;
    let lift = max(0.,-sin(phase))*moving;
    let hip = vec2<f32>(rig.x, max(0.,rig.y)*(2.*fore-1.));
    let flex = (lift*(.59+.36*run)+air*.52)*select(1.,-1.,bird || (quad && fore==0.));
    let shin = select(1.-smoothstep(.35,.66,b.y/rig.x),w.y,quad);
    let knee = bend(b.yz,vec2<f32>(hip.x*.47,hip.y),flex*shin);
    let leg = bend(knee,hip,-(.43+.23*run)*swing-.46*flex);
    p = vec3<f32>(p.x,mix(p.yz,leg,w.x));
    // Keep soles planted through the low point of each step.
    p.y += w.x*(.069*lift+.058*air);
    p.y = max(0.,p.y);
    let body = smoothstep(.045,rig.x,b.y);
    p.y += body*(breath+moving*.029*sin(2.*cycle)-.08*hit);
    p.x += body*sin(cycle)*moving*select(.016,.033,bird);
    p.z += body*(.075*b.y*run-.052*hit);
    let neck = select(vec2<f32>(rig.z,0.),vec2<f32>(.49,rig.z),quad);
    let nod = .046*sin(2.9*t)+.19*hit+.041*moving*cos(cycle*2.);
    let look = bend(p.yz,neck,nod);
    p = vec3<f32>(p.x,mix(p.yz,look,w.z));
    p.x += w.z*(b.z-neck.y)*.19*sin(1.62*t)*(1.-moving);
    p.z += w.z*select(0.,.047*cos(2.*cycle)*moving,bird);

    if species == 9u {
        p.z += w.w*.10*sin(3.*t);
        p.x += smoothstep(.57,.88,b.z)*.08*sin(2.*t);
    } else {
        p.x += w.w*(.082*sin(3.*t+4.*b.z)+.06*swing*side);
        p.y += w.w*(.041*cos(2.7*t+2.*b.z)-.071*hit);
    }
    if bird {
        let fan = .062*sin(3.*t) + (.18*moving+.47*air)*(1.+.7*sin(11.*t));
        let wing = bend(p.xy,vec2<f32>(side*.12,.51),side*fan);
        p = vec3<f32>(mix(p.xy,wing,w.y),p.z);
    } else if !quad && w.y > 0. {
        if m.state.z < 0. {
            // Hands follow the actual equipped item, already converted to
            // the support frame by the simulation. Keep fingers rigid.
            let hand = select(side,select(-1.,1.,b.x>.11),species==16u);
            let rest = palm(species,hand);
            let grip = pack[60u+2u*i+select(0u,1u,hand>0.)].xyz;
            let reach = 1.-smoothstep(.056,.27,distance(b,rest));
            p = mix(p,b+grip-rest,w.y*reach);
        } else {
            let arm = bend(p.yz,vec2<f32>(rig.z-.06,0.),swing*.52+.047*sin(2.4*t));
            p = vec3<f32>(p.x,mix(p.yz,arm,w.y));
        }
    }
    return p;
}

// Phase 0..1 is the species-specific windup. The last third releases
// the strike. Phase 1..2 recovers from the exact damage marker.
fn strike_pose(rest: vec3<f32>, v: Vertex, species: u32, phase: f32) -> vec3<f32> {
    let load = smoothstep(0., .59, phase)*(1.-smoothstep(.61, 1., phase));
    let drive = smoothstep(.61, 1., phase)*(1.-smoothstep(1.06, 2., phase));
    let b = v.position;
    let fore = smoothstep(-.2, .3, b.z);
    let neck = v.weights.z;
    let tail = v.weights.w;
    var p = rest;
    if species == 1u {
        // Brenal crouches on its haunches and springs, forepaws first.
        let paw = fore*v.weights.x;
        let arc = smoothstep(.56, .93, phase)*(1.-smoothstep(.93, 1.6, phase));
        let leap = bend(p.yz, vec2<f32>(.49,.30), -.98*arc*paw);
        p = vec3<f32>(p.x, leap);
        p.y += .16*arc - .17*load*smoothstep(.01,.5,b.y);
        p.z += .32*drive - .14*load*smoothstep(.01,.5,b.y);
        let bite = bend(p.yz, vec2<f32>(.54,.34+.32*drive), neck*(.41*drive-.24*load));
        p = vec3<f32>(p.x,bite);
        p.y += tail*(.21*load-.13*drive);
    } else if species == 6u {
        // Claber rocks back on planted hind feet and slams its crown down.
        let rear = bend(p.yz, vec2<f32>(.03,-.56), -.37*load*fore);
        p = vec3<f32>(p.x,rear);
        p.z += .27*drive*smoothstep(-.82,.1,b.z);
        p.y -= .12*drive*smoothstep(.01,.33,b.y);
        let ram = bend(p.yz,vec2<f32>(.40,.92), .09*neck*drive);
        p = vec3<f32>(p.x,ram);
        p.x += sign(b.x)*v.weights.x*fore*.14*load;
    } else if species == 7u {
        // Croconot coils sideways and snaps across the prey. The long tail
        // counterbalances the neck, then unwinds after the jaws pass.
        let swing = -.76*load+.32*smoothstep(.95,1.24,phase)*(1.-smoothstep(1.24,2.,phase));
        let yaw = bend(p.xz, vec2<f32>(0.,.77), neck*swing);
        p = vec3<f32>(yaw.x, p.y+.12*neck*load, yaw.y);
        p.z += .34*drive*smoothstep(-.9,1.1,b.z);
        let whip = bend(p.xz, vec2<f32>(0.,-.56), tail*swing*.81);
        p = vec3<f32>(whip.x,p.y,whip.y);
    }
    p.y = max(0.,p.y);
    return p;
}

@vertex
fn vertex(v: Vertex) -> Painted {
    let address = u32(v.pigment.w);
    let species = address / 16u;
    let i = mesh_functions::get_tag(v.instance) + address % 16u;
    let row = i*5u;
    let m = Member(pack[row], pack[row+1u], pack[row+2u], pack[row+3u], pack[row+4u]);
    var out: Painted;
    out.wash = vec4<f32>(0.);
    if m.feet.w <= 0. {
        out.clip = vec4<f32>(0.,0.,-1.,1.);
        out.color = vec3<f32>(0.);
        return out;
    }
    // The mandible reuses the two idle leg channels for its hinge.
    // Articulate in bind space, before neck yaw, lunge or hill alignment.
    var articulated = v;
    if v.weights.x < 0. {
        let phase = m.velocity.y;
        let open = smoothstep(.09,.56,phase)*(1.-smoothstep(.78,1.,phase));
        let rebound = .16*smoothstep(1.,1.22,phase)*(1.-smoothstep(1.22,1.7,phase));
        let angle = select(.71,.93,species==1u)*(open+rebound);
        let hinge = vec2<f32>(v.weights.y,-v.weights.x);
        articulated.position = vec3<f32>(v.position.x,bend(v.position.yz,hinge,angle));
        articulated.weights = vec4<f32>(0.,0.,1.,0.);
    }
    var local: vec3<f32>;
    if species == 1u {
        local = pose(articulated,m);
    } else {
        local = crowd_pose(articulated,m,species,i);
    }
    if m.velocity.y < 0. {
        // Fold the legs, roll onto the support plane, then hold still
        // until the gameplay corpse retires or the spirit effect hides it.
        let t = -m.velocity.y;
        let fold = smoothstep(0.,.51,t);
        let roll = smoothstep(.19,.88,t);
        let quad = species==1u || proportions(species).y>0.;
        let side = select(-1.,1.,m.velocity.w>.5);
        let spread = select(.13,.21,quad);
        var b = v.position;
        b.z -= articulated.weights.x*fold*select(.12,-.10,quad && b.z<0.);
        b.y -= .09*fold*articulated.weights.z;
        let lean = bend(b.xy,vec2<f32>(0.,.36),side*(1.49*roll+.10*sin(t*3.14159)));
        let height = mix(b.y*(1.-.43*fold),lean.y-.36+spread,roll);
        local = mix(local,vec3<f32>(lean.x, max(.005,height),b.z),smoothstep(0.,.27,t));
    } else if m.velocity.y > 0. {
        local = strike_pose(local,articulated,species,m.velocity.y);
    }
    if m.state.w < 0. {
        out.wash = vec4<f32>(local,-m.state.w);
    }
    local *= m.feet.w;
    let up = m.support.xyz;
    let right = normalize(cross(up,m.heading.xyz));
    let fwd = cross(right,up);
    let world = m.feet.xyz + right*local.x + up*local.y + fwd*local.z;
    out.clip = position_world_to_clip(world);
    let wash = mix(vec3<f32>(.84,.91,1.10),vec3<f32>(1.16,1.,.83),m.velocity.w);
    // Tint the paint without washing the dark edges out of the silhouette.
    let paint = v.pigment.rgb*wash*(.86+.14*max(m.state.w,0.));
    out.color = mix(paint,paint*vec3<f32>(1.22,.71,.67)+vec3<f32>(.056,.012,.004),m.support.w);
    return out;
}

@fragment
fn fragment(v: Painted) -> @location(0) vec4<f32> {
    if v.wash.w > 0. {
        // Anchor the moving edge in body space so it follows the support
        // plane and never crawls when the camera moves.
        let p = v.wash.xyz;
        let t = v.wash.w;
        let curl = .047*sin(p.z*10.+p.x*3.-t*4.)+.019*sin(p.x*21.+p.z*26.+t*5.);
        let d = p.y+curl-mix(-.08,.75,t*t);
        if d < 0. { discard; }
        let ink = mix(v.color,vec3<f32>(.22,.46,.43),.72*(1.-smoothstep(.035,.19,d)));
        return vec4<f32>(mix(vec3<f32>(1.38,1.03,.58),ink,smoothstep(.006,.041,d)),1.);
    }
    return vec4<f32>(v.color,1.);
}
