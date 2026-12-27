# Dibujos del logo en cristal y metal. La app usa HexMetal en oscuro.
import math,json
def sq(c=100,r=97,n=5):
    p=[]
    for i in range(120):
        t=2*math.pi*i/120; f=lambda v:math.copysign(abs(v)**(2/n),v)
        p.append(f'{c+r*f(math.cos(t)):.1f} {c+r*f(math.sin(t)):.1f}')
    return 'M'+'L'.join(p)+'z'
SQ=sq()
def lg(i,stops,x1=0,y1=0,x2=0,y2=1,u=False):
    s=''.join(f'<stop offset="{o}" stop-color="{c}" stop-opacity="{a}"/>' for o,c,a in stops)
    return f'<linearGradient id="{i}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"{" gradientUnits=%suserSpaceOnUse%s"%(chr(34),chr(34)) if u else ""}>{s}</linearGradient>'
def rg(i,c,a,cx,cy,r):
    return f'<radialGradient id="{i}" cx="{cx}" cy="{cy}" r="{r}"><stop offset="0" stop-color="{c}" stop-opacity="{a}"/><stop offset="1" stop-color="{c}" stop-opacity="0"/></radialGradient>'
def base(u,cl):
    if cl: a,b,l1,l2='#efeae1','#cfc7ba','#ffffff','#b3a896'
    else: a,b,l1,l2='#3a3631','#131210','#8a8276','#5d564c'
    d=lg(u+'b',[(0,a,1),(1,b,1)],.2,0,.7,1)+rg(u+'l',l1,.95,.25,.02,.7)+rg(u+'m',l2,.8,.85,1.02,.6)
    d+=lg(u+'r',[(0,'#fff',.95 if cl else .7),(.4,'#fff',.25 if cl else .1),(.75,'#fff',.1 if cl else .04),(1,'#fff',.7 if cl else .32)],.2,0,.8,1)
    d+=f'<filter id="{u}s" x="-40%" y="-40%" width="180%" height="190%"><feGaussianBlur stdDeviation="6"/></filter><filter id="{u}f" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="5"/></filter>'
    return d,f'<path d="{SQ}" fill="url(#{u}b)"/><path d="{SQ}" fill="url(#{u}l)"/><path d="{SQ}" fill="url(#{u}m)"/>',f'<path d="{SQ}" fill="none" stroke="url(#{u}r)" stroke-width="2"/>'
def metal(i,cl,**k):
    return lg(i,[(0,'#5b5348',1),(.45,'#2c2721',1),(1,'#4a4339',1)] if cl else [(0,'#fffdf8',1),(.45,'#e6dece',1),(1,'#a79c8a',1)],**k)
def sombra(u,s,cl): return f'<g filter="url(#{u}s)" opacity="{.3 if cl else .6}" transform="translate(0 8)">{s}</g>'
HEX='M100 44 150 73v58l-50 29-50-29V73z'
def cubo(u,cl):
    d=lg(u+'t',[(0,'#fff',.98),(1,'#fff',.62)] if not cl else [(0,'#fff',1),(1,'#fff',.7)])
    d+=lg(u+'i',[(0,'#fff',.5),(1,'#fff',.13)] if not cl else [(0,'#6e6353',.42),(1,'#6e6353',.16)],0,0,.6,1)
    d+=lg(u+'d',[(0,'#fff',.26),(1,'#fff',.05)] if not cl else [(0,'#3b332877',.78),(1,'#3b3328',.42)],1,0,.3,1).replace('#3b332877','#3b3328')
    d+=lg(u+'e',[(0,'#fff',1),(.5,'#fff',.35),(1,'#fff',.75)],0,0,1,1)
    d+=rg(u+'g','#fff3da' if not cl else '#ffffff',.95,.5,.5,.5)
    g=sombra(u,f'<path d="{HEX}" fill="#000"/>',cl)
    g+=f'<path d="{HEX}" fill="#{"fff" if cl else "000"}" fill-opacity=".12"/><circle cx="100" cy="118" r="40" fill="url(#{u}g)" opacity=".7"/>'
    j='stroke-linejoin="round" stroke-width="7"'
    g+=f'<path d="M54 80 96.500 105v49L54 129z" fill="url(#{u}i)" stroke="url(#{u}i)" {j}/><path d="M146 80 103.500 105v49L146 129z" fill="url(#{u}d)" stroke="url(#{u}d)" {j}/><path d="M100 48 143 73l-43 25-43-25z" fill="url(#{u}t)" stroke="url(#{u}t)" {j}/>'
    g+=f'<path d="M50.500 80V129.500a3.500 3.500 0 0 0 1.800 3L98 159" fill="none" stroke="url(#{u}e)" stroke-width="1.300" stroke-linecap="round"/><path d="M149.500 80v49.500a3.500 3.500 0 0 1-1.800 3L102 159" fill="none" stroke="#fff" stroke-opacity=".4" stroke-width="1.300" stroke-linecap="round"/>'
    return d,g
def hexc(u,cl):
    P='M147 71 100 44 53 71v56l47 27 47-27'
    st='fill="none" stroke-linecap="round" stroke-linejoin="round"'
    d=metal(u+'a',cl,x1=60,y1=36,x2=130,y2=166,u=True)+lg(u+'h',[(0,'#fff',.95 if not cl else .6),(.5,'#fff',0),(1,'#fff',.35)],60,34,130,166,True)
    d+=lg(u+'c',[(0,'#fff',.62 if not cl else .95),(1,'#fff',.14 if not cl else .4)])+lg(u+'e',[(0,'#fff',1),(1,'#fff',.25)])
    m=f'<mask id="{u}k"><rect width="200" height="200" fill="#fff"/><path d="{P}" {st} stroke="#000" stroke-width="21.500"/></mask>'
    q='M100 78 120 89.500v23L100 124 80 112.500v-23z'
    g=sombra(u,f'<path d="{P}" {st} stroke="#000" stroke-width="24"/>',cl)
    g+=f'<path d="{P}" {st} stroke="url(#{u}a)" stroke-width="24"/><g mask="url(#{u}k)"><path d="{P}" {st} stroke="url(#{u}h)" stroke-width="24"/></g>'
    g+=f'<path d="{q}" fill="url(#{u}c)" stroke="url(#{u}c)" stroke-width="6" stroke-linejoin="round"/><path d="M100 75 122.500 88v26L100 127 77.500 114V88z" fill="none" stroke="url(#{u}e)" stroke-width="1.200" stroke-linejoin="round"/><path d="M80 90l20 11.500L120 90M100 101.500V124" fill="none" stroke="#{"3b3328" if cl else "fff"}" stroke-opacity=".5" stroke-width="1.500" stroke-linecap="round" stroke-linejoin="round"/>'
    return d+m,g
def bandeja(u,cl):
    d=metal(u+'a',cl,x1=.1,x2=.7)+lg(u+'v',[(0,'#fff',.5 if not cl else .82),(1,'#fff',.14 if not cl else .42)])+lg(u+'e',[(0,'#fff',1),(.5,'#fff',.25),(1,'#fff',.6)],0,0,.6,1)
    d+=f'<clipPath id="{u}c"><rect x="37" y="92" width="126" height="70" rx="24"/></clipPath>'
    at=f'<rect x="66" y="38" width="68" height="70" rx="13" fill="url(#{u}a)" opacity=".5"/><rect x="53" y="55" width="94" height="86" rx="16" fill="url(#{u}a)"/><rect x="53.700" y="55.700" width="92.600" height="84.600" rx="15.500" fill="none" stroke="#fff" stroke-opacity=".5"/>'
    g=sombra(u,'<rect x="37" y="60" width="126" height="102" rx="24" fill="#000"/>',cl)+at
    g+=f'<g clip-path="url(#{u}c)"><rect x="37" y="92" width="126" height="70" fill="{"#d8d1c5" if cl else "#2a2723"}"/><g filter="url(#{u}f)">{at}</g><rect x="37" y="92" width="126" height="70" fill="{"#fff" if cl else "#2a2723"}" opacity="{.35 if cl else .5}"/><rect x="37" y="92" width="126" height="70" fill="url(#{u}v)"/></g>'
    g+=f'<rect x="37.700" y="92.700" width="124.600" height="68.600" rx="23.300" fill="none" stroke="url(#{u}e)" stroke-width="1.500"/><rect x="82" y="121" width="36" height="9" rx="4.500" fill="{"#2c2721" if cl else "#fffaf0"}" opacity=".92"/>'
    return d,g
def anillo(u,cl):
    A='M133.900 66.100A48 48 0 1 0 133.900 133.900'
    st='fill="none" stroke-linecap="round"'
    d=metal(u+'a',cl,x1=.1,x2=.7)+lg(u+'v',[(0,'#fff',.72 if not cl else .95),(1,'#fff',.2 if not cl else .5)],60,50,120,150,True)+lg(u+'e',[(0,'#fff',1),(.5,'#fff',.3),(1,'#fff',.7)],55,45,130,155,True)
    d+=f'<mask id="{u}k"><path d="{A}" {st} stroke="#fff" stroke-width="26"/></mask><mask id="{u}o"><path d="{A}" {st} stroke="#fff" stroke-width="26"/><path d="{A}" {st} stroke="#000" stroke-width="23.300"/></mask>'
    b=f'<rect x="78" y="74" width="60" height="52" rx="15" fill="url(#{u}a)"/>'
    b=f'<rect x="74" y="74" width="52" height="52" rx="15" fill="url(#{u}a)"/><rect x="74.700" y="74.700" width="50.600" height="50.600" rx="14.500" fill="none" stroke="#fff" stroke-opacity=".5"/>'
    g=sombra(u,f'<path d="{A}" {st} stroke="#000" stroke-width="26"/>',cl)+sombra(u,b,cl)+b
    g+=f'<g mask="url(#{u}k)"><g filter="url(#{u}f)">{b}</g><rect width="200" height="200" fill="url(#{u}v)"/></g><rect width="200" height="200" fill="url(#{u}e)" mask="url(#{u}o)"/>'
    return d,g
def g_cubo(c): return f'<path d="M100 48 143 73l-43 25-43-25z" fill="{c}" stroke="{c}" stroke-width="7" stroke-linejoin="round"/><path d="M54 84 95 108v46L54 130z" fill="{c}" stroke="{c}" stroke-width="7" stroke-linejoin="round" opacity=".55"/><path d="M146 84 105 108v46l41-24z" fill="{c}" stroke="{c}" stroke-width="7" stroke-linejoin="round" opacity=".3"/>'
def g_hex(c): return f'<path d="M147 71 100 44 53 71v56l47 27 47-27" fill="none" stroke="{c}" stroke-width="20" stroke-linecap="round" stroke-linejoin="round"/><path d="M100 82 116 91v18l-16 9-16-9V91z" fill="{c}" stroke="{c}" stroke-width="5" stroke-linejoin="round" opacity=".6"/>'
def g_ban(c): return f'<rect x="66" y="38" width="68" height="40" rx="13" fill="{c}" opacity=".3"/><path d="M53 86V71a16 16 0 0 1 16-16h62a16 16 0 0 1 16 16v15z" fill="{c}" opacity=".6"/><path fill-rule="evenodd" d="M61 94h78a24 24 0 0 1 24 24v20a24 24 0 0 1-24 24H61a24 24 0 0 1-24-24v-20a24 24 0 0 1 24-24zM86.500 121a4.500 4.500 0 0 0 0 9h27a4.500 4.500 0 0 0 0-9z" fill="{c}"/>'
def g_ani(c): return f'<path d="M133.900 66.100A48 48 0 1 0 133.900 133.900" fill="none" stroke="{c}" stroke-width="22" stroke-linecap="round"/><rect x="82" y="82" width="36" height="36" rx="10" fill="{c}" opacity=".6"/>'
L={'Cubo':('A · Cubo de cristal','Cubo de cristal con luz dentro',cubo,g_cubo),'Bandeja':('B · Caja de cristal','Caja de cristal con fichas de metal',bandeja,g_ban),'HexMetal':('C · C de metal','Caja de metal en forma de C con un cubo de cristal',hexc,g_hex),'Anillo':('D · C de cristal','C de cristal alrededor de una pieza de metal',anillo,g_ani)}
def icono(k,px,cl,alt=True):
    u=f'{k[0].lower()}{px}{int(cl)}'; d,f,r=base(u,cl); d2,g=L[k][2](u,cl)
    e=f'role="img" aria-label="Icono de CleanBOX: {L[k][1]}"' if alt else 'aria-hidden="true"'
    z='' if px>40 else ' transform="translate(-14 -14) scale(1.14)"'
    return f'<svg width="{px}" height="{px}" viewBox="0 0 200 200" {e} style="flex: none; display: block"><defs>{d}{d2}</defs>{f}<g{z}>{g}</g>{r}</svg>'
def marca(k,cl):
    bg,t=('#e4dfd6','#221e18') if cl else ('#2b2926','#f7f5f1')
    return f'<div style="flex: 1; height: 96px; border-radius: 20px; background: {bg}; color: {t}; display: flex; align-items: center; justify-content: center; gap: 12px; font-size: 30px; letter-spacing: -0.02em"><svg width="44" height="44" viewBox="28 28 144 144" aria-hidden="true">{L[k][3](t)}</svg><span>Clean<strong style="font-weight: 700">BOX</strong></span></div>'
def cuerpo(k):
    p=''.join(f'<div style="display: flex; flex-direction: column; align-items: center; gap: 12px"><div style="height: 72px; display: flex; align-items: center">{icono(k,x,False,False)}</div><span style="font-size: 14px; color: #cfcac1">{x} px</span></div>' for x in(72,48,32,16))
    return f'''<div style="width: 720px; height: 680px; box-sizing: border-box; padding: 48px; background: radial-gradient(56% 58% at 28% 0, #3a3630 0, rgba(58, 54, 48, 0) 100%), radial-gradient(60% 60% at 80% 104%, #302d28 0, rgba(48, 45, 40, 0) 100%), #141311; color: #f7f5f1; font-family: 'Instrument Sans', system-ui, sans-serif; display: flex; flex-direction: column; gap: 32px">
<div style="display: flex; justify-content: space-between; gap: 24px">
{icono(k,300,False)}
{icono(k,300,True)}
</div>
<div style="display: flex; gap: 24px">
{marca(k,False)}
{marca(k,True)}
</div>
<div style="display: flex; justify-content: space-around; align-items: center; padding: 0 40px">{p}</div>
</div>'''
