# Elliptical fabric courses. Each row is height, breadth, depth, bias and pleat.
span,height=10.6,6.65
def ring(row,t):
    z,x,y,tilt,fold=row
    r=1+fold*cos(12*t+.28*sin(5*t))
    return (r*x*sin(t),-r*y*cos(t),z+tilt*sin(t)+fold*.28*sin(6*t))
def fabric(slot,rows,c,n=72):
    join(slot,[[ring(row,tau*i/n) for i in range(n)] for row in rows],c,True)
def edge(slot,row,r,c):
    wire(slot,[ring(row,tau*i/96) for i in range(96)],r,c,6,True)
def pendant(x,y,z,r,c):
    gem('jewelry',x,y,z,r,r*1.6,gold)
    gem('jewelry',x,y-r*.25,z,r*.58,r,c)
def belt(color=ink):
    fabric('belt',[(.966,.321,.261,.04,0),(1.067,.307,.25,.04,0)],color)
    edge('belt',(1.05,.312,.258,.04,0),.008,gold)
    box('buckle',.12,-.239,1.026,.11,.046,.084,brass)
    gem('buckle',.12,-.27,1.026,.037,.034,gold)
def streamer(slot,path,c,width):
    rows=[]
    for i,(x,y,z) in enumerate(path):
        w=width*(1-.68*(i/(len(path)-1))**2)
        rows.append([(x,y,z-w),(x+.05,y-.034,z),(x+.07,y,z+w)])
    join(slot,rows,c)
    wire(slot,[r[0] for r in rows],.006,gold)
def scales(z,x,y,n,drop,c,slot):
    for j in range(n):
        t=tau*j/n
        a=pi/n*1.02
        tip=(x*sin(t)*1.1,-y*cos(t)*1.1,z-drop)
        left=(x*sin(t-a),-y*cos(t-a),z)
        right=(x*sin(t+a),-y*cos(t+a),z)
        high=(x*sin(t)*1.2,-y*cos(t)*1.2,z-.03)
        mesh(slot,[left,tip,right,high],[(0,1,3),(3,1,2)],[c[j%len(c)],c[(j+1)%len(c)]])
        wire(slot,[left,tip,right],.0045,gold,4)
def vesper():
    # Open hood around the hairline and a pulled-up veil.
    for j in [0,1]:
        arc=[]
        for i in range(39):
            t=pi*(-.18+i*1.36/38)
            arc.append((.245*cos(t),-.181+j*.11,1.776+.332*sin(t)+.067*max(0,sin(t))**18))
        if j==0: wire('hood',arc,.014,brass); front=arc
    join('hood',[front,[(x*1.15,.045,z+.027) for x,y,z in arc],[(x*.87,.227,z-.04) for x,y,z in arc],[(x*.16,.303,z-.11) for x,y,z in arc]],coal)
    fabric('veil',[(1.54,.178,.18,0,0),(1.648,.201,.23,-.023,0),(1.747,.196,.226,.012,0)],ink)
    for j,c in enumerate(['354159','384466','454367']):
        row=(1.12+.107*j,.515-.055*j,.327-.019*j,-.13 if j!=1 else .085,.018)
        fabric('shawl',[row,(1.45+.069*j,.39-.063*j,.282,-.04,0),(1.595+.024*j,.2,.21,0,0)],c)
        edge('shawl',row,.009,brass if j!=1 else wine)
    for j in range(2):
        streamer('shawl',[(.24,.11,1.44),(.51,.15,1.39-j*.13),(.76,.22,1.58-j*.24),(.93,.36,1.57-j*.23),(1.12,.54,1.69-j*.26)],(wine,red)[j],.08-j*.041)
    pendant(.26,-.26,1.4,.047,red)
    belt(wine)
def meridian():
    rows=[(.16,.535,.402,.097,.028),(.36,.49,.366,.063,.04),(.8,.382,.299,0,.018),(1.23,.335,.279,0,0),(1.42,.379,.218,0,0),(1.54,.17,.18,0,0)]
    fabric('robe',rows,'e0e0c9')
    for u in [-1,1]:
        panel=[]
        for j,row in enumerate(rows):
            panel.append([tuple(v*1.035 if l<2 else v for l,v in enumerate(ring(row,u*t))) for t in (.035,.21,.42+.11*cos(j))])
        join('circuit stole',panel,blue)
        wire('circuit stole',[p[1] for p in panel],.009,mint)
        wire('circuit stole',[p[2] for p in panel],.011,gold)
    edge('robe',rows[0],.021,brass)
    for i in range(4):
        z=1.48+i*.058
        edge('orbital collar',(z,.435-i*.047,.271,.01,0),.022 if i==0 else .012,[blue,gold,mint,ice][i])
    for j in range(6):
        gem('conduit',0,-.296,1.4-j*.075,.019,.034,mint)
    pendant(0,-.30,1.44,.067,blue)
    circle('diadem',0,.25,1.94,.373,.009,gold)
    for i in range(-3,4): gem('diadem',.37*sin(.29*i),.25,1.94+.37*cos(.29*i),.012,.046,ice)
def thorn():
    fabric('gorget',[(1.399,.341,.239,0,0),(1.513,.23,.212,0,0),(1.649,.169,.156,0,0)],coal)
    edge('gorget',(1.637,.177,.162,0,0),.015,gold)
    edge('gorget',(1.596,.204,.187,0,0),.008,slate)
    for i in range(4):
        scales(.79+i*.118,.419-.028*i,.31-.012*i,16,.172,[blue,'16394b','397b7f'],'tassets')
    for i in range(3):
        scales(1.224+i*.106,.365+i*.036,.289,16,.163,[slate,blue,coal],'cuirass')
    for d in (-1,1):
        for k in range(3):
            x=d*(.33+k*.077)
            z=1.54-k*.089
            prism('pauldrons',[(x-.12*d,z-.09),(x+.053*d,z-.143),(x+.246*d,z+.093),(x+.02*d,z+.05)],0,.41,blue if k==1 else '3e8281')
            wire('pauldrons',[(x-.12*d,-.208,z-.09),(x+.053*d,-.208,z-.143),(x+.246*d,-.208,z+.093)],.009,gold)
        for k in range(3):
            x=d*(.30+k*.069)
            wire('thorns',[(x,.04,1.49),(x+d*.092,.07,1.58),(x+d*(.13+k*.056),.13,1.94-k*.09)],[.082,.062,.002],[chalk,brass,gold],7)
    pendant(0,-.36,1.37,.076,red)
    belt()
def pilot():
    belt('594044')
    for sign in (-1,1):
        path=[(.29*sign,-.124,1.474),(.22*sign,-.224,1.34),(.12*sign,-.264,1.09)]
        wire('harness',path,.037,ink,8)
        wire('harness',[(x,y-.036,z) for x,y,z in path],.007,chalk)
        box('harness',sign*.215,-.267,1.326,.099,.055,.062,gold)
        box('cargo',sign*.231,-.182,.682,.18,.078,.211,brass)
        box('cargo',sign*.231,-.222,.735,.19,.047,.064,'f4a347')
        box('cargo',sign*.231,-.252,.735,.022,.018,.055,ink)
        box('life support',sign*.291,.174,1.282,.125,.179,.508,slate)
    for i in range(3):
        edge('seal',(1.471+i*.047,.246,.2,0,0),.029,[ink,chalk,blue][i])
    box('gauge',-.01,-.277,1.196,.234,.077,.164,coal)
    for i in range(4): box('gauge',-.074+i*.042,-.323,1.196,.022,.012,.088,ice if i<3 else red)
    wire('umbilical',[(-.1,-.312,1.18),(-.19,-.32,1.086),(-.34,-.316,1.049),(-.4,-.22,1.12),(-.4,.04,1.406)],.016,'afdbd4')
def barley():
    row=(.522,.49,.351,.055,.086)
    fabric('skirt',[row,(.713,.441,.333,.04,.066),(1.07,.31,.26,0,.014)],'a43a40')
    for i,c in enumerate([brass,gold,chalk]):
        edge('embroidery',(.53+i*.048,.495-i*.011,.36-i*.003,.055,.087),.012,c)
    for j in range(24):
        t=tau*j/24
        a=(.704,.466,.353,.04,.082)
        wire('embroidery',[ring(a,t-.10),ring((.815,.444,.34,.04,.045),t),ring(a,t+.10)],.01,gold)
    row=(1.182,.53,.344,.108,.039)
    fabric('woven shawl',[row,(1.414,.446,.317,0,.017),(1.553,.202,.197,0,.014)],'edbd71')
    for j in range(44):
        t=tau*j/44
        x,y,z=ring(row,t)
        wire('fringe',[(x,y,z),(x*1.019,y*1.016,z-.08),(x*1.028,y*1.024,z-.132)],[.006,.016,.008],red if j%2 else chalk)
        gem('shawl embroidery',x*.964,y*.992,z+.067,.017,.033,blue)
    edge('woven shawl',row,.019,wine)
    pendant(.143,-.319,1.396,.061,blue)
    belt('204c52')
def argent():
    rows=[(.51,.45,.35,0,.015),(.91,.361,.292,0,0),(1.13,.315,.26,0,0),(1.47,.409,.28,0,0),(1.55,.18,.181,0,0)]
    fabric('mail backing',rows,'557185')
    for k in range(22):
        z=.558+.041*k
        a,b=next((a,b) for a,b in zip(rows,rows[1:]) if a[0]<=z<=b[0])
        u=(z-a[0])/(b[0]-a[0])
        row=[z]+[(1-u)*a[j]+u*b[j]+.009 for j in [1,2]]+[0,0]
        n=round(row[1]*108)
        for j in range(n):
            t=tau*(j+.5*(k%2))/n
            path=[ring((z+.039*sin(q),row[1],row[2],0,0),t+.031*cos(q)/row[1]) for q in [i*tau/10 for i in range(10)]]
            wire('mail',path,.0072,[ice,'8bc0ca',chalk,gold][(k//4 if k%5 else 3)%4],4,True)
    scales(1.496,.451,.311,21,.158,[ice,slate,'89d3d0'],'gorget')
    for j in range(3):
        edge('gorget',(1.49+.039*j,.433-.079*j,.315-.043*j,0,0),.015,gold)
    for j in range(7):
        z=1.316-.113*j
        gem('gems',.126*sin(j*2.4),-.366,z,.024,.054,ice)
    belt('42758b')
    pendant(0,-.34,1.413,.065,'6b5496')
looks=[
 ('Vesper','VEILED SHAWL',1,dict(base=ink,pants='33334a',blue='2d324f',coat='27293d'),vesper),
 ('Meridian','ORBITAL ROBE',2,dict(base=blue,pants=ink,blue=chalk),meridian),
 ('Thorn','SCALE ARMOR',1,dict(base=coal,pants='263944'),thorn),
 ('Kestrel','SURVEY SUIT',0,dict(base='cc592e',dark=coal,pants='e97939',boots='3d4654'),pilot),
 ('Barley','HARVEST WEAVE',0,dict(base=blue,pants='764b42',blue='467a80'),barley),
 ('Argent','FESTIVAL MAIL',2,dict(base='506984',pants='32425d',blue='7aa3b3'),argent)]
if MODE=='wardrobe':
    for i,(name,label,fit,pal,make) in enumerate(looks):
        x=(i%3-1)*3.35
        z=.475-3.19*(i//3)
        make()
        exhibit(name,x,z,[.17,-.13,.23,-.23,.125,-.2][i],(fit,pal))
        text(name,x,z-.21,.241,chalk,True)
        text('0'+str(i+1)+'    /    '+label,x,z-.422,.127,'d8ab65')
