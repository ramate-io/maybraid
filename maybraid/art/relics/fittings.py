"""Recipes operate on the same geometry as the first Relics plates.
Run through atelier.py with -- fittings <output> [custom JSON recipes].
"""
exec((HERE/'wardrobe.py').read_text())
exec((HERE/'arsenal.py').read_text())
volumes={'slim':-.28,'regular':0.,'full':.53,'large':1.}
def torso_fit(chest,belly):
    # Y-up game coordinates become Z-up in Blender. Work in root space
    # so trims, fastenings and scaled mesh primitives deform together.
    def fit(ob):
        if ob['slot'] in ('head','hair','boots','hood','veil'):
            return
        # Reference bounds of Braidman-0, shared with kin/parts.py.
        h=2.330620073
        foot=Vector((0,0,.004147507))
        tm=ob.matrix_basis
        inv=tm.inverted()
        def falloff(a): return max(0.,1.-a*a)**2
        for point in ob.data.vertices:
            x,back,y=(tm @ point.co-foot)/h
            z=-back
            b=belly*falloff((y-.464)/.18)
            c=chest*falloff((y-.572)/.093)
            front=min(1.,max(0.,(z+.043)/.118))
            influence=falloff(max(0.,abs(x)-.115)/.087)
            width=.24*b+.23*c
            point.co=inv @ (foot+h*Vector((x*(1+width*influence),
                -z-influence*(front*(.087*b+.047*c)+z*width*.32),y)))
        ob.data.update()
    return fit

# Keep long hems whole until a pattern has a real waist seam.
cut={
 'Vesper':('hood','veil','shawl','jewelry'),
 'Thorn':('cuirass','pauldrons','thorns','jewelry','gorget'),
 'Barley':('woven shawl','fringe','shawl embroidery','jewelry'),
 'Kestrel':('harness','life support','seal','gauge','umbilical'),
}
lower={'Thorn':('tassets',),'Barley':('skirt','embroidery'),'Kestrel':('cargo',),'Vesper':()}
garments={key:(i,palette,make) for key,_,i,palette,make in looks}

def clothing(recipe,x,depth,yaw):
    name=recipe['name']
    top,bottom=recipe['top'],recipe['bottom']
    if recipe['species']!='Braidman':
        raise ValueError(f"{name} has no fit for {recipe['species']}")
    if top not in cut or bottom not in lower:
        raise ValueError("Choose a separate top and bottom. Meridian and Argent are full length.")
    i,pal,make=garments[top]
    _,pants,other=garments[bottom]
    # Generate fresh source meshes, then collect one copy of each named slot.
    make()
    upper={k:parts[k] for k in cut[top]}
    parts.clear()
    other()
    legs={k:parts[k] for k in (*lower[bottom],'belt','buckle')}
    parts.clear()
    parts.update(upper)
    parts.update(legs)
    dyes={**pal,'pants':pants.get('pants',pants['base']),'boots':pants.get('boots',pants['base'])}
    adapt=torso_fit(volumes[recipe['chest']],volumes[recipe['belly']])
    exhibit(name,x,depth,yaw,(i,dyes),adapt)
    catalog[-1]['recipe']=recipe

# Authored mounting points in the same local space as arsenal.py.
# Parts are translated at their mounting points, not scaled to bounding boxes.
grips={'Pipit':(-.286,-.018),'Spaniel':(-.452,-.019),'Quarry':(-.231,-.03),
       'Needle':(-.47,.033),'Nautilus':(-.229,-.034),'Comet':(-.344,.038)}
mounts={'Pipit':(.57,.146),'Spaniel':(.11,.146),'Quarry':(.833,.105)}
tips={'Pipit':.66,'Spaniel':1.265,'Quarry':1.035}
makers={'Pipit':pipit,'Spaniel':spaniel,'Quarry':quarry,'Needle':needle,'Nautilus':nautilus,'Comet':comet}
def gun(recipe,x,z):
    name,base,handle,barrel=(recipe[k] for k in ('name','frame','grip','barrel'))
    if base not in mounts or barrel not in mounts:
        raise ValueError("The rotor, long rifle and solar coil have integral barrels")
    makers[base]()
    frame={k:v for k,v in parts.items() if k not in ('grip','guard','barrel')}
    parts.clear()
    def graft(model,slots,target,anchor):
        makers[model]()
        delta=Vector((target[0]-anchor[0],0,target[1]-anchor[1]))
        for slot in slots:
            if slot in parts:
                verts,faces,colors=parts[slot]
                frame[slot]=([Vector(p)+delta for p in verts],faces,colors)
        parts.clear()
    graft(handle,('grip','guard'),grips[base],grips[handle])
    bx,bz=mounts[base]
    # Seat short barrels at the end of a long handguard or a stone nose.
    if base=='Spaniel' and barrel!='Spaniel':
        bx=.80
    if base=='Quarry' and barrel=='Pipit':
        bx=.91
    graft(barrel,('barrel',),(bx,bz),mounts[barrel])
    parts.update(frame)
    tip=bx+tips[barrel]-mounts[barrel][0]
    gx,gz=grips[base]
    anchors={'grip':(gx,0,gz),'barrel':(bx,0,bz),'muzzle':(tip,0,bz)}
    root=exhibit(name,x,z,-.12,sockets=anchors,finish=base)
    root.rotation_euler.x=.10
    catalog[-1]['recipe']=recipe
    catalog[-1]['mounts_blender']=anchors

if MODE=='fittings':
    path=Path(sys.argv[sys.argv.index('--')+3]) if len(sys.argv)>sys.argv.index('--')+3 else HERE/'fittings.json'
    spec=json.loads(path.read_text())
    names=set()
    for group in ('outfits','weapons'):
        if len(spec[group])>3:
            raise ValueError('A plate has space for up to three of each kind.')
        for r in spec[group]:
            key=r['name'].casefold()
            if not key.isalnum() or key in names:
                raise ValueError('Use distinct alphanumeric design names.')
            names.add(key)
    span,height=10.35,6.85
    for i,r in enumerate(spec['outfits']):
        x=(i-1)*3.36
        clothing(r,x,.53,[-.32,.49,-.15][i])
        text(r['name'],x,.21,.224,chalk,True)
        text(r['top'].upper()+'    /    '+r['bottom'].upper(),x,-.027,.124,gold)
    for i,r in enumerate(spec['weapons']):
        x=(i-1)*3.36
        gun(r,x+[-.55,.05,0][i],-1.48)
        text(r['name'],x,-2.49,.224,chalk,True)
        text('   /   '.join(r[k].upper() for k in ['frame','grip','barrel']),x,-2.747,.117,gold)
