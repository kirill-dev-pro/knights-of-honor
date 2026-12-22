"""Рамка списка выбора (рис. 36 и 86): файла рамки на диске нет, она вырезана из двух скриншотов
оригинала: совпавшие пиксели — рамка, прочее — фон. Девять частей, край 30 px → ui/orig/tile/pick.png.

Запуск из корня репозитория:  venv/bin/python web/prepare_pick_frame.py
"""
import numpy as np, glob
from PIL import Image
g=lambda n:np.asarray(Image.open(glob.glob('screenshots/ingame/'+n+'*')[0]).convert('RGB')).astype(int)
a=g('36_'); b=g('86_'); W,H=210,264; ox,oy=215,131
A=a[oy:oy+H,ox:ox+W]
best=max(((np.abs(A-b[y:y+H,x:x+W]).max(2)<=6).sum(),x,y) for x in range(325,348) for y in range(122,142))
B=b[best[2]:best[2]+H,best[1]:best[1]+W]
eq=(np.abs(A-B).max(2)<=6)
yy,xx=np.mgrid[0:H,0:W]
d=np.minimum(np.minimum(yy,H-1-yy),np.minimum(xx,W-1-xx))
diff=np.abs(A-B).max(2); gray=(A.max(2)-A.min(2)<=18)
out=np.zeros((H,W,4),np.uint8)
out[...]=(0,0,0,131); out[d==7]=(0,0,0,170); out[d==6]=(0,0,0,180); out[d<=2]=(0,0,0,0)
m=((d>=3)&(d<=5))|((d==2)&(diff<=30)&gray)|((d==6)&(diff<=30)&gray)|((d<2)&(diff<=6)&gray)
out[m,:3]=A[m]; out[m,3]=255
im=Image.fromarray(out)
bd=30; s=2*bd+30
o=Image.new('RGBA',(s,s))
xs=[(0,0,bd),(bd,60,30),(bd+30,W-bd,bd)]; ys=[(0,0,bd),(bd,60,30),(bd+30,H-bd,bd)]
for dx,sx,w in xs:
    for dy,sy,h in ys: o.paste(im.crop((sx,sy,sx+w,sy+h)),(dx,dy))
o.save('web/assets/ui/orig/tile/pick.png', optimize=True)
