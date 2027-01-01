"""Hold the wearer, camera, dye and belt fixed for a comparison of volume."""
exec((HERE/'fittings.py').read_text())
span,height=7.55,3.24
cases=[('Slim','slim','slim'), ('Regular','regular','regular'),
       ('Broad chest','large','regular'), ('Full belly','regular','large')]
for i,(label,chest,belly) in enumerate(cases):
    x=(i-1.5)*1.87
    belt(wine)
    dyes=dict(base='407f81',coat='418481',pants='39485a',boots=coal)
    exhibit('Build-'+label.replace(' ',''),x,-1.04,-.93,(1,dyes),
            torso_fit(volumes[chest],volumes[belly]))
    catalog[-1].update(chest=chest,belly=belly)
    text(label,x,-1.30,.188,chalk,True)
