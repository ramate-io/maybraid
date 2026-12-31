"""Bundle the local study viewer and its GLB library in a self-contained HTML file."""
from base64 import b64encode
from pathlib import Path
import json
import sys

HERE = Path(__file__).resolve().parent
lib = HERE/"library"
catalog = json.loads((lib/"catalog.json").read_text())
for part in catalog["parts"].values():
    part["bytes"] = b64encode((lib/part["path"]).read_bytes()).decode()
out = Path(sys.argv[1]) if len(sys.argv)>1 else HERE/"Thaw.html"
out.write_text((HERE/"viewer.html").read_text().replace("/*LIBRARY*/null",json.dumps(catalog)))
