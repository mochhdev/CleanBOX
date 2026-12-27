import re,json,datetime,sys,html
src=open(__import__('os').path.join(__import__('os').path.dirname(__import__('os').path.abspath(__file__)),'../../app/ui/app.ts')).read()
MENU=re.findall(r'^  \["(\w+)", "([^"]+)", \'(.*)\'\],$',src,re.M)
def F(a,b,c): return f'radial-gradient(56% 58% at 28% 0, {a} 0, {a}00 100%), radial-gradient(60% 60% at 80% 104%, {b} 0, {b}00 100%), {c}'
P={
'Main':('A · Titanio natural',dict(fondo=F('#cdc6bb','#8f877b','#aea79c'),velo='#b9b2a780',panel='#e9e2d626',tarjeta='#ece5d938',sel='#f1ebe075',linea='#2b251d2b',tinta='#1b1814',suave='#38322a',pista='#2b251d33',acento='#2c2721',sobre='#f3ede1',bienf='#2c27211f',bien='#2c2721',ojo='#432405',ojof='#b06a2229',mal='#5c0e07',malf='#9a261a21',barra='#cbc4b9e6',canto='inset 0 1px 0 #f7f1e64d')),
'Grafito':('B · Aluminio mate',dict(fondo=F('#cbccce','#8b8d91','#abadb0'),velo='#b6b8bb80',panel='#e6e8ea26',tarjeta='#e9ebed38',sel='#eff0f275',linea='#1f22262b',tinta='#16181b',suave='#31353a',pista='#1f222633',acento='#24272b',sobre='#eef0f2',bienf='#24272b1f',bien='#24272b',ojo='#432405',ojof='#b06a222e',mal='#5c0e07',malf='#9a261a21',barra='#c8cacde6',canto='inset 0 1px 0 #f4f6f84d')),
'Arena':('C · Titanio desierto',dict(fondo=F('#d0c3b4','#91816f','#b3a595'),velo='#bdb0a080',panel='#ecdfcd26',tarjeta='#efe3d238',sel='#f3e9da75',linea='#2e22152b',tinta='#1d160e',suave='#3a2e20',pista='#2e221533',acento='#33271a',sobre='#f5ebdc',bienf='#33271a1f',bien='#33271a',ojo='#3f2003',ojof='#b5682229',mal='#5c0e07',malf='#9a261a21',barra='#cfc3b4e6',canto='inset 0 1px 0 #f9efdf4d')),
'BlurSuave':('B1 · Aluminio, blur suave',dict(fondo='radial-gradient(58% 62% at 26% -4%, #dcdee1 0, #d3d5d99c 45%, #d3d5d900 100%), radial-gradient(56% 62% at 84% 106%, #d0d3d7 0, #c6c9cd94 45%, #c6c9cd00 100%), #989ba0',velo='#aeb1b52e',panel='#f2f4f630',tarjeta='#f2f4f638',sel='#f0f2f480',linea='#1a1d2130',tinta='#121416',suave='#24282c',pista='#1a1d2136',acento='#202327',sobre='#eef0f2',bienf='#2023271c',bien='#202327',ojo='#3c2004',ojof='#b06a222b',mal='#500a05',malf='#9a261a20',barra='#c6c9cddb',canto='inset 0 1px 0 #ffffff66')),
'BlurMarcado':('B2 · Aluminio, blur marcado',dict(fondo='radial-gradient(54% 60% at 26% -4%, #e0e2e5 0, #d8dade9c 45%, #d8dade00 100%), radial-gradient(52% 60% at 84% 106%, #d9dbdf 0, #cbced294 45%, #cbced200 100%), #8c9096',velo='#a4a7ac24',panel='#f2f4f630',tarjeta='#f2f4f640',sel='#f0f2f480',linea='#1a1d2130',tinta='#0f1113',suave='#1c1f23',pista='#1a1d2136',acento='#202327',sobre='#eef0f2',bienf='#2023271c',bien='#181a1d',ojo='#301902',ojof='#b06a222b',mal='#430703',malf='#9a261a20',barra='#c6c9cddb',canto='inset 0 1px 0 #ffffff66')),
'Actual':('El claro de ahora',dict(fondo=F('#eef0f4','#a3aebf','#cbd1db'),velo='#d6dbe39e',panel='#f0f3f84d',tarjeta='#f0f3f861',sel='#f0f3f8a8',linea='#26324826',tinta='#171f2b',suave='#3c4657',pista='#26324830',acento='#0b5b6e',sobre='#f0fafc',bienf='#0b5b6e24',bien='#0b5b6e',ojo='#69400f',ojof='#be7c2c33',mal='#8d2217',malf='#8d221721',barra='#dee3ebe0',canto='inset 0 1px 0 #ffffff80')),
'Titanio':('El titanio oscuro',dict(fondo=F('#57514a','#48443d','#141311'),velo='#25231fb3',panel='#ffffff0e',tarjeta='#ffffff0f',sel='#ffffff24',linea='#ffffff21',tinta='#f7f5f1',suave='#cfcac1',pista='#ffffff2b',acento='#ece6da',sobre='#1f1d19',bienf='#ece6da24',bien='#ece6da',ojo='#f8dab5',ojof='#f3cc9c24',mal='#ffcdc4',malf='#ffb5a826',barra='#4c4b48db',canto='inset 0 1px 0 #ffffff21')),
}
W,H=1120,760
def pant(c):
    ico=lambda g,w=22:f'<svg width="{w}" height="{w}" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" style="flex: none">'+re.sub(r'class="t"','fill="currentColor" stroke="none" opacity=".22"',re.sub(r' class="m[^"]*"','',g))+'</svg>'
    def nav(ids): return '\n'.join(f'<button type="button" style="display: flex; align-items: center; gap: 12px; height: 44px; padding: 0 12px; border: 0; border-radius: 12px; background: {c["sel"] if i=="caches" else "transparent"}; color: {c["tinta"] if i=="caches" else c["suave"]}; font: {600 if i=="caches" else 500} 14px \'Instrument Sans\', system-ui, sans-serif; text-align: left">{ico(g)}{n}</button>' for i,n,g in MENU if i in ids)
    pill=f'height: 44px; padding: 0 18px; border: 1px solid {c["linea"]}; border-radius: 22px; background: {c["sel"]}; color: {c["tinta"]}; font: 500 15px \'Instrument Sans\', system-ui, sans-serif'
    def fila(id,n,t,et,k,s,on,primera):
        b,f={'s':(c['bien'],c['bienf']),'d':(c['ojo'],c['ojof']),'r':(c['mal'],c['malf'])}[k]
        ch=f'<span style="position: relative; flex: none; width: 20px; height: 20px; display: block"><input id="{id}" type="checkbox" {"checked" if on else ""} style="appearance: none; margin: 0; width: 20px; height: 20px; border-radius: 6px; border: {"0" if on else "1.5px solid "+c["suave"]}; background: {c["acento"] if on else "transparent"}">'+(f'<svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="{c["sobre"]}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" style="position: absolute; inset: 0; pointer-events: none"><path d="M5.500 10.500l3 3 6-7"/></svg>' if on else '')+'</span>'
        return f'''<div style="display: flex; align-items: center; gap: 16px; padding: 12px 20px; {"" if primera else "border-top: 1px solid "+c["linea"]}">{ch}<label for="{id}" style="flex: 1; min-width: 0"><strong style="display: block; font-weight: 600">{n}</strong><span style="display: block; font-size: 14px; color: {c["suave"]}">{t}</span></label><span style="flex: none; padding: 3px 10px; border-radius: 7px; font-size: 13px; font-weight: 500; background: {f}; color: {b}">{et}</span><span style="flex: none; width: 64px; text-align: right; font-weight: 600">{s}</span><button type="button" style="flex: none; height: 36px; padding: 0 14px; border: 1px solid {c["linea"]}; border-radius: 18px; background: linear-gradient({c["sel"]}, {c["panel"]}); box-shadow: {c["canto"]}, 0 2px 8px #00000014; color: {c["tinta"]}; font: 500 14px 'Instrument Sans', system-ui, sans-serif">Proteger</button></div>'''
    caja=lambda t,fs:f'<div style="display: flex; flex-direction: column; gap: 8px"><h2 style="margin: 0; font-size: 15px; font-weight: 600">{t}</h2><div style="border: 1px solid {c["linea"]}; border-radius: 18px; background: {c["tarjeta"]}; box-shadow: {c["canto"]}; overflow: hidden">{fs}</div></div>'
    seg=caja('Se crean de nuevo solas',fila('a','Chrome','Las webs cargan algo más lentas la primera vez.','Sin perder datos','s','1,8 GB',1,1)+fila('b','npm','Las próximas instalaciones descargan de nuevo.','Sin perder datos','s','0,8 GB',1,0))
    dec=caja('Decide tú',fila('c','Codex','Tendrá que descargar sus herramientas otra vez.','Tarda en volver','d','1,9 GB',0,1)+fila('d','NuGet','Sin internet, tus proyectos pueden no compilar.','Tarda en volver','d','1,0 GB',0,0))
    rie=caja('Con más riesgo',fila('e','IntelliJ','Guarda tu historial local de cambios.','Pierdes historial','r','3,4 GB',0,1))
    luces=''.join(f'<span style="width: 12px; height: 12px; border-radius: 6px; background: {x}"></span>' for x in('#e0685d','#dcae4a','#5aa95c'))
    return f'''<div style="width: {W}px; height: {H}px; box-sizing: border-box; display: flex; overflow: hidden; background: linear-gradient({c["velo"]}, {c["velo"]}), {c["fondo"]}; color: {c["tinta"]}; font: 15px/1.45 'Instrument Sans', system-ui, sans-serif">
<div style="flex: none; width: 226px; box-sizing: border-box; margin: 10px 0 10px 10px; padding: 18px 10px 14px; display: flex; flex-direction: column; gap: 20px; border: 1px solid {c["linea"]}; border-radius: 18px; background: {c["panel"]}; box-shadow: {c["canto"]}">
<div style="display: flex; gap: 8px; padding: 0 8px">{luces}</div>
<div style="display: flex; align-items: center; gap: 10px; padding: 0 8px; font-size: 18px; font-weight: 500"><svg width="26" height="26" viewBox="37 33 134 134" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="20" stroke-linecap="round" stroke-linejoin="round"><path d="M147 71 100 44 53 71v56l47 27 47-27"/><path d="M100 82 116 91v18l-16 9-16-9V91z" fill="currentColor" stroke-width="5" opacity=".6"/></svg><span>Clean<strong style="font-weight: 600">BOX</strong></span></div>
<div style="display: flex; flex-direction: column; gap: 2px">{nav(["resumen","caches","archivos","apps","fondo","tm","iphone"])}</div>
<div style="margin-top: auto; padding-top: 12px; border-top: 1px solid {c["linea"]}; display: flex; flex-direction: column; gap: 2px">{nav(["historial","ajustes"])}</div>
</div>
<div style="position: relative; flex: 1; min-width: 0; box-sizing: border-box; padding: 40px 32px 0; display: flex; flex-direction: column; gap: 20px">
<div><h1 style="margin: 0; font-size: 28px; font-weight: 600; letter-spacing: -0.02em; line-height: 1.2">Cachés</h1><p style="margin: 4px 0 0; color: {c["suave"]}">Son copias que las apps guardan para ir más rápido. Marca las que quieras quitar.</p></div>
{seg}
{dec}
{rie}
<div style="position: absolute; left: 20px; right: 20px; bottom: 16px; height: 68px; box-sizing: border-box; padding: 0 12px 0 20px; display: flex; align-items: center; gap: 16px; border: 1px solid {c["linea"]}; border-radius: 34px; background: {c["barra"]}; box-shadow: {c["canto"]}, 0 10px 30px #00000026"><span style="flex: 1; font-size: 14px; color: {c["suave"]}">Podrás recuperarlo hasta que vacíes la Papelera.</span><span style="font-size: 22px; font-weight: 600">2,6 GB</span><button type="button" style="{pill}; border: 0; background: {c["acento"]}; color: {c["sobre"]}; font-weight: 600">Revisar limpieza</button></div>
</div>
</div>'''
for k,(t,c) in P.items():
    b=pant(c); open(f'v_{k}.html','w').write('<meta charset="utf-8"><style>body{margin:0}</style>'+b)
    open(f'n_{k}.html','w').write('<meta charset="utf-8"><style>body{margin:0}*{color:transparent!important}svg,input,label,strong{visibility:hidden}</style>'+b)
    open(f'project/{k}.dc.html','w').write(f'''<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8">
<title>{t}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Instrument+Sans:wght@400;500;600;700&amp;display=swap">
<style>
body{{margin:0}}
</style>
</helmet>
{b}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{W},"height":{H}}}}}'>
class Component extends DCLogic {{
renderVals() {{
return {{}};
}}
}}
</script>
</body>
</html>
''')
# El lienzo se ordena a mano: ver canvas.json
json.dump({k:c for k,(t,c) in P.items()},open('pal.json','w'))
