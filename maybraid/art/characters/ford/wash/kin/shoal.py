"""The concept picker also includes a shark and a sprite fish."""
from math import sin, cos, tau, sqrt
import study as s
from features import eye, stroke, curve


def make(fit, i):
    shark = fit == "Grener"
    palettes = (["306480 203553 c3e1ce ea7852","605684 403757 f8d9ae f5b759",
                 "26756c 143f54 b8d69c eb9774"] if shark else
                ["ce574a 802f54 ffdb99 6ed8be","368a92 333763 fadaa3 e98b7b",
                 "79539b 3a3257 f5babb ffb950"])
    coat, dark, light, flash = palettes[i].split()
    # Section at each station along the spine. The eye patches use exactly
    # the same contour as the skin on both flanks.
    sections = ([(-1.26,.021,.019,.761),(-1.19,.204,.092,.767),
                 (-.94,.323,.221,.741),(-.617,.362,.323,.745),(-.25,.37,.374,.774),
                 (.216,.3,.301,.751),(.72,.16,.18,.754),(1.118,.069,.085,.78),
                 (1.326,.056,.067,.86)] if shark else
                [(-.863,.04,.044,.774),(-.8,.131,.117,.756),(-.641,.24,.254,.773),
                 (-.354,.324,.416,.784),(-.075,.348,.47,.79),(.24,.291,.38,.769),
                 (.476,.157,.216,.721),(.667,.071,.104,.695),(.794,.045,.072,.713)])
    def contour(y,z):
        a,b,c=curve(sections,y)
        return -a*sqrt(max(.001,1-((z-c)/b)**2))

    s.actor("Keel",0,0)
    parts={"body":s.root}
    loops=[]
    for j in range(65):
        y=curve(list(enumerate(v[0] for v in sections)),j/8)[0]
        a,b,c=curve(sections,y)
        loops.append([(a*sin(tau*k/40),y,c+b*cos(tau*k/40)) for k in range(40)])
    ob=s.rings("Waterline",loops,coat,sub=0)
    for col in [dark, light, flash]:
        ob.data.materials.append(s.paint(col))
    for poly in ob.data.polygons:
        x,y,z=poly.center
        a,b,c=curve(sections,y)
        u=(z-c)/b
        if u<-.41+.089*sin(y*4):
            poly.material_index=2
        elif u>.61+.21*cos(y*6):
            poly.material_index=1
        elif y>.03 and sin(y*16+u*1.65)>.83 and u>.045:
            poly.material_index=3
    for d in [-1,1]:
        cy,cz,w=(-.897,.807,.115) if shark else (-.509,.857,.131)
        def flank(x,z):
            return contour(x*d,z)
        def line(path,col,lift):
            stroke("Ink",flank,sorted((d*x,z,r) for x,z,r in path),col,lift)
        first=set(s.root.children)
        line([(cy-w*1.4,cz,.002),(cy,cz+.005,.094),(cy+w*1.67,cz+.05,.004)],dark,.006)
        eye(lambda x,z: flank(x,z)-.012,d*cy,cz,w,.046 if shark else .076,
            .019,flash,d,pupil=.47,direction=-d*.151,lids=dark)
        nose=-1.216 if shark else -.832
        line([(nose,.731,.004),(nose+.094,.699,.01),(cy,.708,.002)],dark,.007)
        for v in range(3):
            y=cy+.24+.052*v
            line([(y-.035,.73,.005),(y,.799,.015),(y+.027,.906,.001)],light,.006)
        for p in set(s.root.children)-first:
            p.rotation_euler.z=d*tau/4
        for j in range(7):
            y=cy+.473+.107*j
            z=.853+.051*sin(7*y)
            s.egg("Scute",(-d*contour(y,z),y,z),(.014,.024,.027),light,n=7,sub=0)
    s.actor("Sails",0,0)
    parts["fins"]=s.root
    for d in [-1,1]:
        if shark:
            s.sweep("Scythe",[(d*.195,-.398,.688,.208,.105),(d*.41,-.19,.655,.235,.075),
                (d*.731,.041,.603,.132,.041),(d*(.865+.09*i),.51,.526,.006,.006)],
                [coat,dark,flash],axis=(0,1,0),n=9)
        else:
            for j in range(4):
                s.sweep("Silk",[(d*.26,-.243,.747,.072),(d*.464,.011,.694-.053*j,.092),
                    (d*.547,.404,.71-.104*j,.071),(d*.527,.726,.95-.184*j,.001)],
                    [dark,flash if j%2 else light,coat],n=7)
    for j in range(1 if shark else 6):
        y=-.154+.113*j
        peak=1.64+.128*i-.08*j
        s.sweep("Spinnaker",[(0,y,1.016,.09,.339 if shark else .103),
            (0,y+.088,1.282,.052,.225 if shark else .118),
            (0,y+.12+.06*i,peak-.118,.033,.129 if shark else .065),
            (0,y+.311+.12*i,peak,.003,.006)],
            [coat,dark if shark or j%2 else flash,light],n=7,axis=(1,0,0))
    s.actor("Current",0,0)
    parts["tail"]=s.root
    if shark:
        for d in [-1,1]:
            s.sweep("Fork",[(0,1.113,.798,.054,.126),(0,1.37,.836+d*.107,.075,.169),
                (0,1.463,.862+d*.329,.049,.132),(0,1.663+.111*i,.914+d*(.55+.147*d),.004,.003)],
                [coat,dark,flash],axis=(1,0,0))
    else:
        for j in range(-4,5):
            s.sweep("Veil",[(0,.609,.69,.041,.042),(.031*j,.943,.664+.06*j,.061,.126),
                (.056*j,1.151,.716+.133*j,.041,.113),
                (.041*j,1.373+.143*cos(1.87*j)+.107*i,.684+.171*j,.003,.009)],
                [dark,coat if j%2 else flash,light],axis=(1,0,0),n=7)
    return parts
