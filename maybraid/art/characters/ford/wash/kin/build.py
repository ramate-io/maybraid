"""Build three new heads per fit, preserving the previous Thaw kit."""
from pathlib import Path
import json, sys, shutil
from collections import defaultdict
import bpy

HERE=Path(__file__).resolve().parent
sys.path[:0]=[str(HERE),str(HERE.parent)]
import sculpt as g
import study as s
import features
import kit

LIB=HERE/"library"
names={
    "Braidman":["Neri","Seren","Orr"],
    "Brokker":["Rail","Ibis","Kite"],
    "Wumbus":["Rowan","Sedge","Old Moss"],
    "Mygr":["Sorrel","Rush","Ash"],
    "Epiphant":["Pebble","Willow","Basalt"],
    "Bikanwarda":["First rain","Frost","High water"]
}
slots={
    "Braidman":"boots coat pants cape staff",
    "Brokker":"wings post",
    "Wumbus":"apron cup",
    "Mygr":"carbine coat pants coat_tails tail",
    "Epiphant":"",
    "Bikanwarda":""
}
remove={
    "Braidman":"Face Ear",
    "Brokker":"Head Throat",
    "Wumbus":"Head Ear Muzzle Chin",
    "Mygr":"Head Muzzle Chin"
}
replaced={
    "Brokker":["Long neck","Nape","Lower bill","Upper bill","Bill seam"],
    "Wumbus":["Inner ear","Ear velvet"],
    "Mygr":["Stripe"],
}
extras={
    "Braidman":[{},{"cape":"Braidman.cape.wind","clasp":"clasp.star"},{"clasp":"clasp.tassel"}],
    "Brokker":[{},{"clasp":"clasp.tassel"},{"clasp":"clasp.star"}],
    "Wumbus":[{},{"apron":"Wumbus.apron.wind","clasp":"clasp.star"},{"clasp":"clasp.tassel"}],
    "Mygr":[{},{"coat_tails":"Mygr.coat_tails.wind","clasp":"clasp.star"},{"clasp":"clasp.tassel"}],
}
dyes={
    "Braidman":[{"skin":"c8754c","hair":"35273c"},{"skin":"aa6849","hair":"252338","lake":"396573","red":"386a73","wine":"274057","flame":"c37c52"},
        {"skin":"945a43","hair":"726057","red":"62637b","wine":"473751","flame":"b9916a","blue":"293c49"}],
    "Brokker":[{},{"reed":"8fa2a0","larch":"ffe7c2","pine":"485c69","lake":"6c8e96","gold":"b25442"},
        {"reed":"a45435","larch":"d68b48","pine":"36344b","lake":"684044","cream":"ebd3a3"}],
    "Wumbus":[{},{"nut":"8b4634","toast":"de9765","bark":"503234","clay":"be7046","blue":"24495a"},
        {"nut":"625359","bark":"403a46","clay":"a68468","toast":"d6b68d","honey":"63787b","gold":"c5884d","rust":"655257"}],
    "Mygr":[{},{"copper":"c1a887","saffron":"efd6ac","pepper":"514358","plum":"384862","wine":"38666a"},
        {"copper":"794132","pepper":"332332","saffron":"cd7141","plum":"443448","wine":"6a4145"}],
    "Epiphant":[{},{"mist":"839b88","accent_396477":"425565","accent_cb7762":"ae7977","accent_edad85":"ecbf9e"},
        {"mist":"68627a","accent_396477":"43435f","accent_edad85":"d6a579","accent_cb7762":"b36c54"}],
    "Bikanwarda":[{},{"tide":"7585a0","foam":"aecbcc","accent_196570":"55567b","gold":"d6c6a9"},
        {"tide":"374657","foam":"a4826a","accent_196570":"734949","gold":"dc9157"}],
}


def native(fit,key,p):
    return p


def build(fit):
    group=defaultdict(list)
    spec=dict(slots={},optional=[])
    g.catalog["fits"][fit]=spec
    if fit in ("Epiphant","Bikanwarda"):
        spec["companions"]={fit+".hide."+str(i):{"gaze":fit+".gaze."+str(i)} for i in range(3)}
    source=json.loads((HERE.parent/"library/catalog.json").read_text())
    if fit in g.sockets:
        {"Braidman":s.surveyor,"Brokker":s.courier,"Wumbus":s.potter,"Mygr":s.guard}[fit]()
        g.detail(fit)
        bpy.context.view_layer.update()
        for ob in s.root.children:
            slot=g.group(fit,ob)
            key=ob.name.split('.')[0]
            if key in remove[fit].split() or key in replaced.get(fit,[]) or slot not in ("body","ruff"):
                continue
            if slot=="ruff" and key not in ["Elbow fur","Guard hair"]:
                continue
            group["body"].append(ob)
        spec.update(socket=source["fits"][fit]["socket"])
        for k in slots[fit].split()+["clasp"]:
            if k not in source["fits"][fit]["slots"]:
                continue
            spec["slots"][k]=source["fits"][fit]["slots"][k]
            for key,part in source["parts"].items():
                if part["slot"]==k and part["fit"] in [fit,"clasp"]:
                    path=part["path"]
                    shutil.copyfile(HERE.parent/"library"/path,LIB/path)
                    g.catalog["parts"][key]=part
        spec["optional"].append("clasp")
        graph=bpy.context.evaluated_depsgraph_get()
        spec["slots"]["body"]=fit+".frame"
        g.write_part(fit,"body",fit+".frame",group["body"],graph)
    for i,name in enumerate(names[fit]):
        created=features.make(fit,i)
        bpy.context.view_layer.update()
        graph=bpy.context.evaluated_depsgraph_get()
        swap=dict(extras.get(fit,[{}, {}, {}])[i])
        for k,parts in created.items():
            key=fit+"."+k+"."+str(i)
            g.write_part(fit,k,key,list(parts.children),graph,transform=native)
            if i==0:
                spec["slots"][k]=key
            swap[k]=key
        spec["members"]=names[fit]
        recipe=dict(fit=fit,palette="ford",swap=swap,dyes=dyes[fit][i])
        (HERE/"recipes"/f"{fit}-{i}.json").write_text(json.dumps(recipe,indent=2)+"\n")


if __name__=="__main__":
    assert bpy.app.background
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s.scene=bpy.context.scene
    g.LIB=LIB
    (LIB/"parts").mkdir(exist_ok=True,parents=True)
    (HERE/"recipes").mkdir(exist_ok=True)
    base=json.loads((HERE.parent/"library/catalog.json").read_text())
    g.swatches.update(base["palettes"]["ford"])
    fits=sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else []
    if fits and (LIB/"catalog.json").exists():
        g.catalog=json.loads((LIB/"catalog.json").read_text())
        g.swatches.update(g.catalog["palettes"]["ford"])
    for fit in fits or names:
        build(fit)
    g.catalog["palettes"]={k:dict(g.swatches,**v) for k,v in base["palettes"].items()}
    (LIB/"catalog.json").write_text(json.dumps(g.catalog,indent=2)+"\n")
    (HERE/"models").mkdir(exist_ok=True)
    for fit in fits or names:
        for i in range(3):
            file=f"{fit}-{i}"
            kit.compose(LIB,json.loads((HERE/"recipes"/(file+".json")).read_text()),
                        HERE/"models"/(file+".glb"))
