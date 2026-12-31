"""Facial construction in Blender local space. The same surface functions
inform skin, eyelids, brow strokes, marks and mouth at every yaw."""
from math import sin, cos, pi, tau, sqrt, exp
from bisect import bisect_right

import study as s
from study import cut, egg, sweep, cord, ring, ink, hair, cream, gold, shell, skin, wine


def curve(values, x):
    k=max(0,min(len(values)-2, bisect_right([v[0] for v in values],x)-1))
    lo,hi=values[k:k+2]
    t=max(0,min(1,(x-lo[0])/(hi[0]-lo[0])))
    return [a+(b-a)*t for a,b in zip(lo[1:],hi[1:])]


def patch(label, surf, x0,x1,lower,upper,dye,lift,bulge=0,n=21,m=5):
    points=[]
    faces=[]
    for j in range(n+1):
        u=j/n
        x=x0+(x1-x0)*u
        for k in range(m+1):
            v=k/m
            z=lower(x)*(1-v)+upper(x)*v
            points.append((x,surf(x,z)-lift-bulge*sin(pi*u)*sin(pi*v),z))
            if k*j:
                a=j*(m+1)+k
                f=(a-m-2,a-1,a,a-m-1)
                faces.append(f if x1>x0 else f[::-1])
    return s.mesh(label,points,faces,dye)


def stroke(label,surf,profile,dye,lift):
    patch(label,surf,profile[0][0],profile[-1][0],lambda x:curve(profile,x)[0]-curve(profile,x)[1],
          lambda x:sum(curve(profile,x)),dye,lift,n=24,m=2)


def eye(surf, cx,z, w,h,tilt, iris, side, pupil=.44, direction=.0, lids=ink, sclera=cream):
    """A lens with tapered corners. The iris and pupil stop at the lid."""
    def coord(x):
        return (x-cx)/w*side
    def axis(x):
        return z+tilt*coord(x)
    def aperture(x):
        return max(.00003,1-abs(coord(x))**1.59)**.8
    def up(x):
        return axis(x)+h*aperture(x)
    def down(x):
        return axis(x)-h*.715*aperture(x)
    left,right=cx-w,cx+w
    patch("Waterline",surf,left,right,down,up,sclera,w*.048)
    for label,r,color,d in [("Iris",pupil,iris,.072),("Pupil",pupil*.54,ink,.094)]:
        size=w*r
        c=cx+direction*w
        def extent(x):
            return .97*size*sqrt(max(0,1-((x-c)/size)**2))
        def bottom(x):
            return max(down(x),z+.008*h-extent(x))
        def top(x):
            return min(up(x),z+.008*h+extent(x))
        patch(label,surf,c-size,c+size,bottom,lambda x:max(bottom(x),top(x)),color,w*d,n=26)
    patch("Lash",surf,left,right,up,lambda x:up(x)+w*(.049+.066*aperture(x)+.028*coord(x)),lids,w*.105,m=2)
    patch("Lid",surf,left,right,lambda x:down(x)-w*(.032+.024*coord(x)),down,lids,w*.071,m=2)
    x=cx+w*(direction-.125)
    egg("Glint",(x,surf(x,z+.34*h)-w*.105,z+.34*h),(w*.092,w*.033,w*.096),s.glint,n=10,sub=0)


def dome(rows,dye,detail=lambda x,z:0, label="Planes",power=2.5,segments=96):
    def surf(x,z):
        w,d,y=curve(rows,z)
        return y-d*(max(0,1-abs(x/w)**power))**(1/power)+detail(x,z)
    loops=[]
    for j in range((len(rows)-1)*5+1):
        k=min(j//5,len(rows)-2)
        z=rows[k][0]+(rows[k+1][0]-rows[k][0])*(j/5-k)
        w,d,y=curve(rows,z)
        pts=[]
        for i in range(segments):
            a=tau*i/segments
            x=w*sin(a)
            pts.append((x,surf(x,z) if cos(a)>=-1e-7 else y-d*cos(a),z))
        loops.append(pts)
    ob=s.rings(label,loops,dye,sub=0)
    if label=="Reed":
        ob.data.materials.append(s.paint(cream))
        for p in ob.data.polygons:
            x,y,z=p.center
            if z<2.154 and y<curve(rows,z)[2]-.013-(max(0,z-2.026)**2)*9:
                p.material_index=1
    return surf


def human(i):
    # Three mandibular profiles. Form the nose, cheeks, sockets, philtrum and
    # brow ridge in the skull itself so there is no overlapping nose sphere.
    w=[.176,.156,.174][i]
    q=[.482,.421,.581][i]
    chin=[1.444,1.43,1.419][i]
    z=[1.618,1.644,1.636][i]
    a=[.071,.064,.07][i]
    nose=[1.554,1.538,1.542][i]
    mouth=nose-.046
    d=[.152,.161,.168][i]
    rows=[(chin,.028,.037,-.067),(chin+.015,q*w*.8,.091,-.053),
          (chin+.039,w*q,.118,-.036),(mouth,w*(q+.188),.145,-.018),
          (nose+.003,w*.86,d,-.006),(z-.029,w,.162,.002),
          (z+.012,.989*w,.155,.007),(z+.05,.964*w,.163,.007),
          (1.744,.941*w,.159,.019),(1.808,w*.728,.127,.018),
          (1.85,w*.433,.086,.018),(1.862,.034,.04,.01)]
    def gauss(v):
        return exp(-v*v)
    def bones(x,t):
        u=abs(x)
        ridge=gauss(u/.022)*gauss((t-nose-.035)/.069)
        tip=gauss(u/.026)*gauss((t-nose)/.017)
        wing=gauss((u-.02)/.014)*gauss((t-nose+.004)/.009)
        socket=gauss((u-a)/.041)*gauss((t-z)/.025)
        cheek=gauss((u-.094)/.048)*gauss((t-z+.043)/.023)
        return (-[.025,.041,.041][i]*ridge-[.016,.024,.028][i]*tip-.014*wing
                +.012*socket-.009*cheek-.006*gauss(u/.054)*gauss((t-mouth)/.012))
    surf=dome(rows,skin,bones,power=[2.35,2.66,2.9][i],segments=132)
    for sign in [-1,1]:
        eye(surf,sign*a,z,[.041,.037,.038][i],[.019,.0136,.0118][i],
            [.004,.006,-.0015][i],"307780" if i==1 else "875033",sign,pupil=[.454,.392,.358][i],direction=[.085,-.127,.06][i])
        # Brows and bridge marks turn over the same planes as the eye.
        def pencil(label,path,dye,lift=.002):
            stroke(label,surf,sorted((x*sign,y,b) for x,y,b in path),dye,lift)
        h=z+[.033,.03,.024][i]
        pencil("Brow",[(.018,h-.005,.002),(.032,h-.002,.008),(.091,h+.012,.0065),
               (.116,h+.006,.003),(.129,h-.002,.0001)],hair,.004)
        pencil("Nostril",[(.009,nose-.007,.0003),(.018,nose-.004,.0026),(.026,nose-.006,.0002)],"683632")
        pencil("Eyelid crease",[(.041,z+.018,.0002),(.082,z+.024,.0017),(.107,z+.014,.0003)],"824635")
        if i==2:
            for j in range(2):
                pencil("Crow foot",[(.103,z-.004,.0003),(.128,z-.003-.007*j,.0014),(.144,z-.004-.011*j,.0001)],"734539")
            pencil("Cheek crease",[(.026,nose-.009,.0002),(.047,mouth+.018,.0017),(.06,mouth-.008,.0001)],"784837")
        if i==0:
            for j in range(5):
                x=sign*(.074+.012*j)
                zz=z-.033+.004*sin(2*j)
                egg("Freckle",(x,surf(x,zz)-.002,zz),(.0026,.0017,.0022),shell,n=8,sub=0)
        egg("Ear",(sign*w,-.016,z-.021),(.034,.029,.061),skin,tilt=sign*.29)
        egg("Concha",(sign*(w+.011),-.042,z-.019),(.014,.007,.032),"9a513e",tilt=sign*.32)
        if i!=2 or sign<0:
            ring((sign*(w+.009),-.046,z-.082),[.031,.017,.022][i],gold,tube=.14)
        if i==1:
            sweep("Drop",[(sign*(w+.01),-.044,z-.092,.003),(sign*(w+.01),-.045,z-.136,.013),
                           (sign*(w+.01),-.045,z-.171,.001)],s.jade,n=5,sub=0)
    uplift=[.009,.001,-.006][i]
    mw=[.043,.041,.054][i]
    stroke("Upper lip",surf,[(-mw,mouth+uplift,.0001),(-.014,mouth+.003,.005),(.0,mouth+.002,.0035),
          (.012,mouth+.004,.005),(mw,mouth+uplift+.002,.0001)],"963f40",.002)
    stroke("Lower lip",surf,[(-mw,mouth+uplift,.0001),(-.016,mouth-.005,.004),(.012,mouth-.005,.004),
          (mw,mouth+uplift+.002,.0001)],"cf755b",.0025)
    stroke("Lip line",surf,[(-mw,mouth+uplift,.0006),(-.014,mouth,.0014),(.015,mouth,.0014),
          (mw,mouth+uplift+.002,.0006)],"542338",.004)
    if i==1:
        # Indigo bridge tattoo with two fine strokes below the far eye.
        for j in [0,1]:
            stroke("Reed mark",surf,[(.091+.011*j,z-.055,.0003),(.103+.01*j,z-.03,.003),
                   (.108+.012*j,z-.024,.001)],s.lake,.003)
    if i==2:
        for sign in [-1,1]:
            sweep("Whiskers",[(.001*sign,-.19,mouth+.021,.005),(.034*sign,-.179,mouth+.019,.012),
                (.057*sign,-.155,mouth+.006,.015),(.081*sign,-.149,mouth-.021,.0004)],hair)
        for j in range(-3,4):
            sweep("Chin beard",[(j*.021,-.134,chin+.04,.022),(j*.019,-.161,chin+.013,.025),
                 (j*.012,-.131,chin-.048+.009*abs(j),.001)],hair if j%3 else "aa9e83",n=7)
    s.actor("Hair",0,0)
    # The hairline follows the brow. The gathered masses vary in height and direction.
    cut("Hairline",[(0,.054,z-.044,w*.966,.116),(0,.05,z+.065,w*1.051,.151),
        (0,.019,1.747,w*1.089,.192),(0,.024,1.818,w*1.026,.194),
        (0,.018,1.88,w*.605,.111),(0,.024,1.897,.034,.036)],hair,n=28)
    for sign in [-1,1]:
        for k in range(4):
            sweep("Lock",[(sign*.024,-.119,1.829+.007*k,.029),
                    (sign*(.103+.011*k),-.151+.012*k,1.789+.018*k,.038),
                    (sign*(w-.009),-.092+.017*k,1.713+.018*k,.025),
                    (sign*(w-.017),-.087+.016*k,z-.022+.019*k,.001)],hair if k!=2 else "453349")
    if i==0:
        for j in range(3):
            path=[]
            for k in range(65):
                u=k/64
                a=tau*(.042+.84*u)
                t=tau*(4.45*u+j/3)
                r=.218+.044*cos(t)
                path.append((-.257+r*cos(a),.134+.043*sin(t),1.841+r*sin(a),.053-.013*u))
            sweep("Loop",path,hair if j!=1 else ink,n=9)
        sweep("Fall",[(.039,-.111,1.836,.051),(-.021,-.168,1.759,.052),
               (-.101,-.191,1.714,.033),(-.16,-.163,1.695,.002)],hair)
    elif i==1:
        egg("Bound hair",(0,.124,1.929),(.111,.105,.113),hair)
        cut("Comb",[(0,.085,1.838,.109,.119),(0,.082,1.871,.104,.112),(0,.1,1.905,.107,.112)],[gold,s.lake])
        sweep("Hairpin",[(-.154,.115,1.838,.003),(.131,.111,1.927,.008),
               (.203,.123,1.956,.021),(.24,.123,1.964,.001)],gold,n=6)
        for j in range(3):
            sweep("Part",[(.044,-.148,1.769,.013),(-.058,-.147,1.741,.027),
                (-.131,-.122,1.69,.013),(-.162,-.11,1.549+.022*j,.002)],hair)
    else:
        for j in range(7):
            x=(j-3)*.043
            sweep("Windswept",[(x,-.076,1.757,.041),(x-.003,-.084,1.902,.058),
                  (x-.078,.041,1.966-.017*abs(j-3),.048),
                  (x-.153,.144,1.883-.023*abs(j-3),.002)],"95887a" if j%3 else hair)


def make(fit,i):
    s.actor(fit+str(i),0,0)
    if fit=="Braidman":
        face=s.root
        human(i)
        for parent in [face,s.root]:
            for ob in parent.children:
                ob.location.z+=.19
        return dict(head=face,hair=s.root)
    return other(fit,i)


def giant(fit,i):
    import hide
    elder=fit=="Bikanwarda"
    inside="196570" if elder else "cb7762"
    body,depth,edge=("29455d","162c4b","61948a") if elder else ("68959c","396477","edad85")
    light=s.mint if elder else cream
    parts={"hide":s.root}
    hide.make(i,elder)
    # The soft tissue markings, toenails and eyes share a fit.
    parts["gaze"]=s.root
    a,b,h=hide.head(i)
    def surf(x,z):
        return -.76-b*sqrt(max(.01,1-(x/a)**2-((z-1.656)/h)**2))
    for d in [-1,1]:
        x=d*a*.475
        z=[1.692,1.752,1.642][i]
        w=[.14,.122,.143][i]
        tall=[.087,.056,.057][i]
        eye(surf,x,z,w,tall,[.009,.017,-.013][i],s.jade if elder else s.lake,
            d,pupil=.442,direction=-d*.062,lids=depth,sclera=light)
        def arch(label,rows,col,lift):
            stroke(label,surf,sorted((x+d*u*w,z+t*w,width*w) for u,t,width in rows),col,lift)
        arch("Lower socket",[(-.814,-.34,.012),(-.25,-.634,.096),(.424,-.606,.041),
             (1.055,-.176,.001)],depth,.009)
        arch("Upper ridge",[(-1.2,.723,.04),(-.63,.913,.192),(.338,1.18,.243),
             (1.315,.729,.008)],depth,.024)
        arch("Crest light",[(-1.136,.838,.032),(-.334,1.13,.074),(.398,1.392,.034),
             (1.013,1.104,.001)],edge,.034)
        for j in range(2+i):
            u=x+d*(.035+j*.043)
            z0=z-.093-j*.016
            pts=[]
            for t in (0,.38,.86,1):
                xx=u+d*t*.041
                zz=z0-t*.061
                pts.append((xx,surf(xx,zz)-.019,zz,.012*(1.12-t)))
            sweep("Tear mark",pts,light if elder else edge,n=7)
    s.actor("Folded fans",0,0)
    parts["ears"]=s.root
    for d in [-1,1]:
        # Splayed, cupped and pendant ears share one broad root.
        width=[.718,.654,.842][i]
        height=[.681,.827,.592][i]
        def fan(t,r,back=False):
            tip=sin(t)
            u=.913+cos(t)*width*r+[.056,.206,-.126][i]*tip*r
            v=1.847+height*tip*r+.115*cos(t)*r
            if i==2:
                v-=.141*r*abs(cos(t))**4
            dep=-.643+.178*(u-.79)-.224*r*r+.052*sin(3*t)*r
            return (d*u,dep+(.285 if back else 0),v)
        loops=[]
        for r,back in [(.029,False),(.37,False),(.717,False),(.866,False),
                       (.946,False),(1,False),(1.034,True),(.894,True),(.38,True),(.05,True)]:
            ringpts=[fan(d*tau*j/44,r,back) for j in range(44)]
            loops.append(ringpts)
        s.rings("Anvil",loops,[inside,inside,inside,edge,body,body,body,body,body],sub=1)
        path=[]
        for j in range(43):
            t=3.34-j*.191
            r=.995-.025*j/42-.583*(j/42)**3
            xx,yy,zz=fan(t,r)
            path.append((xx,yy-.055,zz,(.128-.056*j/42)*min(1,(43-j)/4)))
        sweep("Fold",path,[body]*16+[edge]*17+[light]*9,n=11)
        for j in range(3):
            t=-.09+j*.297
            path=[]
            for r in [.29,.535,.786]:
                xx,yy,zz=fan(t,r)
                path.append((xx,yy-.014,zz,.009 if r==.535 else .002))
            sweep("Ear vein",path,edge,n=6)
        if elder:
            xx,yy,zz=fan(-1.316,.932)
            cord("Cord",[(xx,yy,zz+.086),(xx,yy-.073,zz-.112)],.017,gold)
            ring((xx,yy-.073,zz-.184),.083,gold,tube=.19)
    s.actor("Ivory",0,0)
    parts["ivory"]=s.root
    for d in [-1,1]:
        length=[.639,.889,1.07][i]+(.139 if elder else 0)
        if i==2 and d==1:
            length*=.55
        sweep("Tusk",[(d*.362,-1.204,1.351,.14),(d*.426,-1.403,1.224,.117),
              (d*.539,-1.349-length*.52,1.133,.095),(d*.673,-1.359-length*.781,1.137+.139*i,.06),
              (d*.743,-1.39-length,1.299+.126*i,.005)],cream,n=12)
    if elder:
        s.actor("Watershed",0,0)
        parts["crown"]=s.root
        for d in [-1,1]:
            width=[1.035,.725,1.281][i]
            high=[.94,1.154,.673][i]
            def branch(x,z,r):
                return (d*(.113+x*width),-1.405+.315*x,1.934+high*z,r,r*.685)
            sweep("Ridge",[branch(0,0,.036),branch(.177,.239,.13),branch(.598,.567,.125),
                  branch(.89,.909,.061),branch(1.085,1.239,.002)],[s.brass,gold,gold,light],n=6,sub=0)
            for j in range(2+i):
                u=.193+j*.178
                sweep("Headwater",[branch(u,.102+u*.778,.079),branch(u+.051,u+.341,.055),
                     branch(u*1.057,u+.612+.154*sin(j*3.8),.002)],[gold,light],n=6,sub=0)
            for k in range(4):
                x=d*(.177+k*.082)
                z=2.065+.044*sin(k)
                egg("Gem",(x,surf(x,z)-.018,z),(.019,.017,.041),light,tilt=d*.445,n=7)
        sweep("Spring",[(0,-1.489,1.885,.002),(0,-1.502,2.126,.136),
              (0,-1.396,2.413+i*.079,.003)],[s.jade,s.mint],n=5,sub=0)
    return parts


def other(fit,i):
    if fit in ("Epiphant","Bikanwarda"):
        return giant(fit,i)
    return animal(fit,i)


def brokker(i):
    moss,straw,pine="71934a","b1be55","184554"
    w=[.181,.162,.201][i]
    h=[2.431,2.488,2.414][i]
    surf=dome([(1.552,.122,.165,-.053),(1.709,.148,.189,-.096),
               (1.824,.116,.14,-.092),(1.94,.091,.125,-.121),
               (2.012,.095,.14,-.179),(2.066,.115,.177,-.271),
               (2.129,.146,.223,-.368),
               (2.19,.91*w,.241,-.405),(2.272,w,.236,-.429),
               (2.333,w*.973,.217,-.428),(h-.039,w*.67,.169,-.395),
               (h,.042,.072,-.398)],moss,power=2.08,label="Reed")
    # Paired mandibles with an independent, dark cutting edge.
    length=[.614,.693,.441][i]
    down=[-.035,-.235,-.158][i]
    base=[.117,.084,.136][i]
    for layer,col in enumerate([s.brass,pine,gold]):
        path=[]
        for u,k in [(0,.94),(.165,1),(.42,.746),(.728,.49),(.925,.26),(1,.035)]:
            t=(.085-.04*(i==1)+.027*(i==2))*k
            z=2.189+down*u**(2+i)-.024*u
            path.append((0,-.557-length*u,z+[-.256,0,.49][layer]*t,
                         k*base*[.885,1,1][layer],t*[.31,.112,.569][layer]))
        sweep("Beak",path,col,n=8,axis=(1,0,0))
    for d in [-1,1]:
        x,z=d*w*.593,[2.276,2.311,2.267][i]
        def mask(name,rows,c,depth):
            stroke(name,surf,sorted((x+d*u,z+v,r) for u,v,r in rows),c,depth)
        mask("Cheek", [(-.091,-.025,.002),(-.035,-.063,.025),(.025,-.061,.025),
             (w*.39,-.026,.001)],cream,.005)
        mask("Kohl", [(-.086,-.015,.003),(-.025,0,.046),(.033,.005,.05),
             (w*.405,.039,.002)],pine,.009)
        mask("Crown line",[(-.079,.028,.002),(-.018,.062,.014),
             (w*.378,.062,.004)],straw,.01)
        def socket(x,z):
            return surf(x,z)-.012
        eye(socket,x,z,w*.302,[.032,.027,.024][i],[.004,.015,.009][i],
            s.lake if i==1 else gold,d,pupil=.536,direction=-d*.105,lids=pine)
        egg("Cere",(d*.563*base,-.706,[2.242,2.208,2.233][i]),(.011,.034,.009),pine,yaw=-d*.44)
    body=s.root
    s.actor("Flight feathers",0,0)
    for j in range(-2,3):
        u=j*.052
        sweep("Quill",[(u,-.497,2.346,.034,.022),(u,-.287,2.392,.058,.055),
              (1.7*u,-.135,2.411+[.042,.195,.013][i],.057,.028),
              (u*2.2,[.291,.103,.394][i]-.119*abs(j),[2.503,2.755,2.181][i]-.069*abs(j),.001,.002)],
              [moss,pine,straw if j%2 else pine],n=8,axis=(1,0,0))
    return dict(head=body,crest=s.root)


def beast(i,cat):
    # Feline and heavy-set faces use different skulls. Both carry the
    # pigment boundary over the jaw and along the planes of the snout.
    if cat:
        coat,rim,dark="e9812b","ffa136","522536"
        w=[.218,.184,.237][i]
        xeye=w*.438
        y=-.25
        z=1.764
        tip=[-.526,-.547,-.534][i]
        nose=1.68
        rows=[(1.548,.059,.093,-.293),(1.581,w*.532,.157,-.307),
              (1.637,w*.741,.166,-.318),(nose,.923*w,.202,-.288),
              (z-.04,w,.192,y),(z+.034,w*.934,.171,y),
              (1.877,w*.797,.157,-.239),(1.931,w*.491,.106,-.219),(1.941,.041,.047,-.226)]
        eye_w,eye_h=.278*w,[.031,.024,.022][i]
        scale=.5
    else:
        coat,rim,dark=s.nut,s.clay,"482837"
        w=[.449,.396,.492][i]
        xeye=w*.434
        y=-.348
        z=1.834
        tip=[-.913,-.984,-.922][i]
        nose=1.683
        rows=[(1.421,.115,.137,-.499),(1.486,.59*w,.269,-.491),
              (1.571,.795*w,.314,-.482),(nose,.966*w,.359,-.426),
              (1.743,w,.352,-.395),(z,.966*w,.329,y),
              (1.95,.946*w,.305,y),(2.078,w*.766,.266,-.31),
              (2.147,.46*w,.197,-.321),(2.168,.094,.081,-.309)]
        eye_w,eye_h=.225*w,[.052,.037,.033][i]
        scale=1
    front=next(c-b for a,_,b,c in rows if a==nose)
    def relief(x,v):
        return ((tip-front)*exp(-(x/(.405*w))**2-((v-nose)/(.162*scale))**2)
              + .037*scale*exp(-((abs(x)-xeye)/eye_w)**2-((v-z)/(.078*scale))**2))
    surf=dome(rows,coat,relief,power=2.34)
    for d in [-1,1]:
        def mark(label,points,c,lift=.006):
            stroke(label,surf,sorted((d*u*scale,nose+v*scale,r*scale) for u,v,r in points),c,lift*scale)
        muzzle=cream if cat else s.toast
        mark("Velvet",[(0,-.058,.108),(.078,-.07,.107),(.155,-.076,.069),(.238,-.043,.001)],muzzle)
        mark("Bridge",[(0,.089,.057),(.055,.086,.021),(.103,.026,.001)],rim)
        mark("Mouth",[(0,-.083,.005),(.056,-.104,.009),(.134,-.093,.004),
             (.181,-.073+.013*(i==0),.0004)],dark,.016)
        for j in range(3):
            u=d*(.075+.035*j)
            v=-.042-.019*(j%2)
            egg("Whisker pad",(u*scale,surf(u*scale,nose+v*scale)-.01*scale,nose+v*scale),
                (.007*scale,.005*scale,.007*scale),dark,n=8,sub=0)
        if cat:
            for j in range(2):
                sweep("Vibrissa",[(d*.069,-.511,1.652-.012*j,.002),
                    (d*.188,-.505,1.669-.025*j,.002),
                    (d*.309,-.481,1.691-.053*j,.00045)],cream,n=5)
            for j in range(3):
                mark("Temple",[(.209+j*.023,.091-j*.082,.001),(.318,.109-j*.082,.028),
                     (.956*w/scale,.137-j*.082,.041)],dark,.009)
            mark("Blaze",[(.01,.377,.037),(.059,.356,.044),(.113,.226,.002)],dark)
        x=d*xeye
        for name,offset,r,c in [("Upper fold",.086,.032,dark if cat else s.toast),
                               ("Lower fold",-.059,.011,rim)]:
            stroke(name,surf,sorted((x+d*u*eye_w,z+scale*(offset+v),a*scale*r)
                for u,v,a in [(-1.23,.009 if i==2 else -.036,.062),(-.72,.022 if i==2 else -.017,.79),
                              (.361,.016+.025*(i==1),1),(1.45,-.011 if i==2 else .038,.017)]),c,.012*scale)
        eye(surf,x,z,eye_w,eye_h,[.012,.019,-.001][i]*scale,
            [gold,s.jade,s.lake][i],d,pupil=.481,direction=-d*.084,lids=dark)
        for j in range(3):
            x0=d*(w-.085*scale)
            z0=z-.062*scale-j*.078*scale
            sweep("Ruff",[(x0,y-.095*scale,z0,.104*scale),
                 (d*(w+.015*scale),y-.114*scale,z0-.046*scale,.123*scale),
                 (d*(w+(.139-.01*j)*scale),y+.092*scale,z0-(.084+.063*j)*scale,.007*scale)],
                  [coat,rim if j%2 or i==2 else coat])
    r=[.117,.089,.142][i]*scale*(.791 if cat else 1)
    cut("Leather",[(0,tip-.011*scale,nose-.059*scale,.015*scale,.018*scale),
        (0,tip-.017*scale,nose-.018*scale,r,.057*scale),
        (0,tip-.006*scale,nose+.041*scale,1.12*r,.052*scale),
        (0,tip,nose+.061*scale,.553*r,.036*scale)],dark)
    cord("Lip",[(0,tip-.018*scale,nose-.023*scale),(0,surf(0,nose-.083*scale)-.016*scale,
         nose-.083*scale)],.007*scale,dark)
    if not cat and i==2:
        for j in range(-4,5):
            x=.041*j
            sweep("Silver tuft",[(x,-.712,1.527,.052),(x,-.777,1.468,.042),
                (x*.787,-.751,1.344+.027*abs(j),.002)],s.toast if j%3 else rim)
    face=s.root
    s.actor("Listening",0,0)
    for d in [-1,1]:
        if cat:
            tx=[.227,.195,.279][i]*d
            high=[2.063,2.145,2.012][i]
            sweep("Pinna",[(d*.119,-.22,1.794,.112,.087),(d*.147,-.217,1.904,.11,.076),
                (tx,-.181,high,.006,.009)],[coat,dark],axis=(1,0,0),sub=0,n=9)
            sweep("Ear silk",[(d*.132,-.291,1.858,.048,.014),(d*.163,-.296,1.899,.06,.023),
                (tx,-.2,high-.024,.001,.003)],s.shell,axis=(1,0,0),sub=0,n=8)
            sweep("Brush",[(tx*.896,-.189,high-.064,.017),(tx,-.176,high,.016),
                  (tx*1.102,-.161,high+.063,.001)],dark)
        else:
            u=d*[.359,.311,.421][i]
            high=[2.042,2.159,2.003][i]
            egg("Pinna",(u,-.303,high),(.161,.095,.173),coat,tilt=.451*d)
            egg("Heart",(u,-.359,high),(.122,.066,.121),dark)
            egg("Down",(u,-.384,high-.016),(.091,.052,.084),rim)
        if (i==2 and d==1) or i==1:
            ring((d*w,-.281 if cat else -.411,1.843 if cat else 1.98),.059*scale,gold,.153)
    if cat:
        for parent in [face,s.root]:
            for ob in parent.children:
                ob.location.x+=.321
    return dict(head=face,ears=s.root)


def animal(fit,i):
    return brokker(i) if fit=="Brokker" else beast(i,fit=="Mygr")
