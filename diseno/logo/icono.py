# Crea app/src-tauri/icons/icon.icns e icon.png con la C de metal oscura. Necesita Chrome.
import os,subprocess,sys,tempfile
os.chdir(os.path.dirname(os.path.abspath(__file__))); sys.dont_write_bytecode=True
import generar as g
CH='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'; I='../../app/src-tauri/icons/'
with tempfile.TemporaryDirectory() as t:
    def foto(n):
        s=g.icono('HexMetal',200,False)
        # Márgenes de los iconos de macOS: dibujo de 824 en un lienzo de 1024, con sombra propia.
        s=s.replace('width="200" height="200" viewBox="0 0 200 200"','width="850" height="850" viewBox="0 0 200 200"',1)
        open(f'{t}/{n}.html','w').write(f'<meta charset="utf-8"><style>body{{margin:87px;width:850px}}svg{{overflow:visible;filter:drop-shadow(0 10px 12px #0006)}}</style>{s}')
        subprocess.run([CH,'--headless=new',f'--user-data-dir={t}/p','--hide-scrollbars','--default-background-color=00000000','--window-size=1024,1024',f'--screenshot={t}/{n}.png',f'file://{t}/{n}.html'],stderr=subprocess.DEVNULL,stdout=subprocess.DEVNULL,timeout=40,check=True)
    foto('grande')
    os.mkdir(f'{t}/i.iconset')
    # Sin 16 ni 32 px: a esos tamaños macOS no reconoce la forma y pone un marco gris; así los reduce él.
    # Sin 1024 px: pesa más que todos los demás juntos y casi nunca se ve.
    for r,n in((128,'128x128'),(256,'128x128@2x'),(256,'256x256'),(512,'256x256@2x'),(512,'512x512')):
        subprocess.run(['sips','-z',str(r),str(r),f'{t}/grande.png','--out',f'{t}/i.iconset/icon_{n}.png'],stdout=subprocess.DEVNULL,check=True)
    subprocess.run(['iconutil','-c','icns',f'{t}/i.iconset','-o',I+'icon.icns'],check=True)
    # Va sin comprimir dentro del programa: a 256 px son 0,25 MB.
    subprocess.run(['sips','-z','256','256',f'{t}/grande.png','--out',I+'icon.png'],stdout=subprocess.DEVNULL,check=True)
