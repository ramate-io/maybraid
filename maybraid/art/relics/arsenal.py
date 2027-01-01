"""Six silhouette studies. All face local +X, with independent detail layers."""
span,height=10.5,6.7
ebony='172132'
steel='596878'
frost='a7beb8'
clay='b36a47'
ochre='cfa65d'
teal='267573'
bone='f1ddad'
violet='765c91'
def slab(p,c,d=.17,y=0,k='receiver'): prism(k,p,y,d,c)
def block(x,z,w,h,c,d=.12,y=0,k='casing'): box(k,x,y,z,w,d,h,c)
def rod(a,b,z,r,c,k='barrel'): wire(k,[(a,0,z),(b,0,z)],r,c,14)
def rivet(x,z,y=-.114,c=gold,r=.021):
    circle('inlay',x,y,z,r,.007,c,n=12)
def motif(x,z,r,c=gold,y=-.142):
    circle('inlay',x,y,z,r,.009,c)
    circle('inlay',x,y,z,r*.67,.006,c)
    for j in range(6):
        a=j*pi/3
        gem('inlay',x+cos(a)*r*.81,y,z+sin(a)*r*.81,r*.093,r*.093,c)
    gem('inlay',x,y,z,r*.25,r*.54,c)
def grip(x,z,w,c,guard=1):
    slab([(x-.11,z),(x+.105,z),(x+.07,z-.138),(x-.03,z-w),(x-.249,z-w+.025),(x-.12,z-.08)],c,.148,k='grip')
    for j in range(5):
        y=z-.126-(w-.20)*j/4
        block(x-.064-j*.018,y,.139,.014,steel,.014,-.077,'grip')
    if guard:
        wire('guard',[(x+.06,0,z-.21),(x+.246,0,z-.21),(x+.314,0,z-.15),(x+.32,0,z)],.019,c)
        wire('guard',[(x+.158,0,z),(x+.134,0,z-.101),(x+.165,0,z-.14)],.014,brass)
def irons(a,b,z):
    for x in (a,b):
        slab([(x-.068,z),(x-.05,z+.063),(x+.025,z+.063),(x+.042,z)],ink,.07,k='sight')
        block(x,z+.056,.038,.014,red,.075,k='sight')
def optic(x,z,c):
    block(x,z-.117,.35,.097,coal,k='sight')
    rod(x-.265,x+.255,z,.077,c,'sight')
    for u,r in [(-.256,.1),(.267,.12),(.15,.09),(0,.099)]: rod(x+u-.042,x+u+.042,z,r,ink,'sight')
    rod(x+.312,x+.334,z,.104,mint,'sight')
def pipit():
    grip(-.286,-.018,.575,'36414a')
    slab([(-.563,.093),(.454,.093),(.438,-.066),(.192,-.094),(.04,-.053),(-.194,-.04),(-.32,-.128),(-.538,-.067)],'626b59')
    slab([(-.551,.074),(-.511,.255),(.529,.255),(.572,.172),(.572,.073)],steel,.19,k='slide')
    block(.069,.226,.902,.039,frost,.01,-.098,'slide')
    block(.149,.144,.318,.084,ink,.012,-.099,'slide')
    for i in range(6):
        u=-.467+i*.041
        wire('slide',[(u,-.104,.10),(u+.037,-.104,.209)],.01,ink,4)
    rod(.57,.66,.146,.065,ink)
    irons(-.46,.45,.251)
    rivet(-.278,.014)
    block(.297,-.117,.236,.071,ink)
    block(.355,-.118,.053,.04,'fa724b',.13)
def spaniel():
    slab([(-1.2,.123),(-1.02,.195),(-.54,.178),(-.41,.058),(-.687,-.033),(-1.2,-.262)],'827359',.18,k='stock')
    slab([(-1.15,.056),(-.77,.092),(-.759,.018),(-1.14,-.14)],coal,.013,-.096,'stock')
    block(-1.218,-.068,.056,.407,ink,.191,k='stock')
    grip(-.452,-.019,.439,coal)
    slab([(-.611,.158),(-.485,.257),(.138,.257),(.255,.087),(.125,-.117),(-.068,-.103),(-.229,-.035),(-.59,.009)],steel,.2)
    slab([(-.1,-.075),(.084,-.066),(.192,-.455),(-.013,-.491)],'4c5149',.148,k='magazine')
    for i in range(3):
        x=-.065+.047*i
        wire('magazine',[(x,-.081,-.101),(x+.083,-.081,-.425)],.008,coal)
    rod(.11,1.18,.146,.061,ink)
    block(.45,.124,.722,.201,'9d865e',.172)
    for i in range(8):
        block(.207+i*.074,.158,.052,.058,ink,.012,-.092,'vents')
        block(.21+i*.074,.061,.051,.011,ebony,.012,-.092,'vents')
    rod(1.,1.265,.146,.088,steel)
    for j in range(3): rod(1.036+j*.06,1.066+j*.06,.146,.091,coal)
    block(.034,.258,1.199,.04,ink)
    for i in range(23): block(-.524+i*.05,.289,.031,.034,steel)
    optic(-.197,.439,'83775c')
    block(-.229,.167,.352,.066,coal,.009,-.103)
    for x in [-.495,-.092,.076]:rivet(x,.045)
    wire('sling',[(-1.085,.106,-.139),(-.442,.24,-.458),(.13,.167,-.525),(.658,.092,.061)],.027,'95714c')
def quarry():
    grip(-.231,-.03,.445,'6f4942')
    slab([(-.832,.18),(-.523,.38),(-.058,.247),(.334,.359),(.853,.24),(.949,.084),(.807,-.156),(.307,-.26),(.045,-.097),(-.414,-.103),(-.735,-.214)],'996549',.32)
    stones=[
    [(-.832,.18),(-.523,.38),(-.343,.275),(-.501,-.001),(-.737,-.214)],
    [(-.333,.27),(-.071,.246),(.043,.012),(-.122,-.085),(-.483,.012)],
    [(.027,.196),(.351,.358),(.52,.202),(.319,-.218),(.077,-.117)],
    [(.538,.192),(.863,.212),(.876,.008),(.756,-.137),(.354,-.202)]]
    for i,p in enumerate(stones):
        slab(p,[ochre,clay,'b78861','87604b'][i],.065,-.174,'basalt')
        mid=(sum(x for x,z in p)/len(p),sum(z for x,z in p)/len(p))
        mesh('basalt',[(x,-.212,z) for x,z in p]+[(mid[0],-.26,mid[1])],[(j,len(p),(j+1)%len(p)) for j in range(len(p))],['c18c62','deb784','9c694f','885445','bc8656'])
    for x in (-.45,.515,.58): block(x,.066,.039,.552,'604344',.536,k='rawhide')
    wire('veins',[(-.26,-.263,.251),(-.16,-.265,.123),(-.02,-.266,.104),(.078,-.266,-.07),(.284,-.266,-.198)],.009,mint)
    rod(.833,1.035,.105,.127,coal)
    motif(.237,.085,.101,bone,-.28)
def needle():
    grip(-.47,.033,.414,ink)
    rod(-.471,1.462,.126,.038,steel)
    slab([(-1.429,.102),(-1.259,.216),(-.519,.186),(-.207,.076),(-.411,-.069),(-.756,.01),(-1.357,-.234)],wine,.168,k='stock')
    slab([(-.723,.191),(-.449,.26),(.132,.189),(.392,.081),(.092,-.014),(-.632,.035)],'613c40',.2)
    slab([(-.337,.121),(.541,.126),(1.122,.051),(.117,-.005),(-.151,-.061)],brass,.155)
    for i in range(10):
        x=-1.31+i*.21
        path=[(x+j*.012,-.117,.092+.055*sin(j*pi/9)*cos(i*pi)) for j in range(18)]
        wire('damascene',path,.006,gold)
        gem('damascene',x+.07,-.126,.097,.015,.027,bone)
    for x in [.37,.823,1.32,1.407]: rod(x,x+.037,.125,.061,gold)
    rod(1.38,1.554,.126,.084,brass)
    optic(-.264,.401,brass)
    motif(-.474,.129,.119,gold)
    wire('tassel',[(-.985,0,.002),(-1.043,0,-.157),(-1.032,0,-.271)],.012,gold)
    for j in range(-3,4): wire('tassel',[(-1.032,0,-.264),(-1.094+.02*j,0,-.44+.007*j)],[.02,.006],red)
def nautilus():
    grip(-.229,-.034,.452,'31465a',0)
    for j in range(6):
        a=j*tau/6
        tri=[(.62,-.04),(.25,.411),(.367,-.086)]
        slab([(x*cos(a)-z*sin(a),.057+x*sin(a)+z*cos(a)) for x,z in tri],['577785','2f4a61',teal][j%3],.14,k='vanes')
    for i,(r,w,c) in enumerate([(.374,.049,ink),(.33,.019,mint),(.279,.04,teal),(.218,.014,ice),(.168,.022,blue)]):
        circle('rotor',0,-.031*i,.054,r,w,c,n=48)
    for i in range(18):
        t=i*tau/18
        gem('inlay',.32*cos(t),-.102,.054+.32*sin(t),.013,.02,gold)
    for d in [-1,1]:
        wire('prongs',[(.286,0,.05+d*.256),(.601,0,.05+d*.136),(.962,0,.05+d*.223)],[.126,.089,.002],teal,8)
        wire('prongs',[(.32,-.122,.05+d*.254),(.60,-.085,.05+d*.139),(.962,0,.05+d*.223)],[.018,.016,.002],mint)
    rod(.324,.815,.05,.028,ice)
    gem('core',0,-.128,.053,.105,.152,ice)
def comet():
    grip(-.344,.038,.506,coal)
    slab([(-.839,-.201),(-.842,.332),(-.623,.307),(-.391,.124),(-.508,-.106)],'c7644e',.22,k='stock')
    block(-.089,.149,1.247,.27,'3e475e',.19)
    rod(.246,1.175,.128,.121,violet)
    for i in range(10):
        x=.23+.076*i
        rod(x,x+.041,.128,.169-.004*i,ink)
        rod(x+.045,x+.072,.128,.13,'ffc674')
    for d in [-1,1]:
        slab([(-.527,.13+d*.105),(-.278,.13+d*.329),(.675,.13+d*.29),(1.22,.13+d*.14),(.11,.13+d*.123)],bone,.242)
        wire('channel',[(-.292,-.124,.13+d*.27),(.67,-.124,.13+d*.237),(1.151,-.124,.13+d*.135)],.014,red)
    motif(-.327,.134,.174,gold,-.146)
    for j in range(6): block(-.106+.044*j,.131,.024,.112,'ff9965',.021,-.124)
    for j in range(2): circle('coil',.128+j*.195,0,.124,.284,.022,gold,.99)
    rod(1.02,1.237,.128,.088,ink)
    rod(1.239,1.254,.128,.071,'fff496')
if MODE=='arsenal':
    for i,(name,label,make) in enumerate([
     ('Pipit','SERVICE PISTOL',pipit),('Spaniel','FIELD CARBINE',spaniel),('Quarry','SANDSTONE CASTER',quarry),
     ('Needle','INLAID LONG RIFLE',needle),('Nautilus','TIDAL ROTOR',nautilus),('Comet','SOLAR COIL',comet)]):
        x=(-1 if i%2==0 else 1)*2.58
        z=2.49-2.13*(i//2)
        make()
        root=exhibit(name,x,z,-.134)
        root.rotation_euler.x=.138
        root.scale=(1.29,)*3
        text(name,x,z-.92,.224,chalk,True)
        text('0'+str(i+1)+'    /    '+label,x,z-1.124,.126,'d8ab65')
