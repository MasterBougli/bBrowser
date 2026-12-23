# ui.py shot <hwnd|pid> <fichier.png> [x0 y0 x1 y1] | click <hwnd> x y | list <pid> | cover <hwnd> <secondes> | close|minimize|restore <hwnd>
import os,sys,ctypes as C; from ctypes import wintypes as W; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import w; u=w.u; g=C.WinDLL('gdi32'); sys.stdout.reconfigure(encoding='utf-8')
for f in (u.GetDC,g.CreateCompatibleDC,g.CreateCompatibleBitmap,g.SelectObject): f.restype=C.c_void_p
def shot(h,path,crop=None):
    from PIL import Image
    r=W.RECT(); u.GetWindowRect(W.HWND(h),C.byref(r)); W_,H_=r.right-r.left,r.bottom-r.top
    s=u.GetDC(None); d=g.CreateCompatibleDC(C.c_void_p(s)); b=g.CreateCompatibleBitmap(C.c_void_p(s),W_,H_); g.SelectObject(C.c_void_p(d),C.c_void_p(b)); u.PrintWindow(W.HWND(h),C.c_void_p(d),2)
    class BI(C.Structure): _fields_=[('sz',W.DWORD),('w',W.LONG),('h',W.LONG),('pl',W.WORD),('bc',W.WORD),('co',W.DWORD),('si',W.DWORD),('x',W.LONG),('y',W.LONG),('cu',W.DWORD),('ci',W.DWORD)]
    i=BI(40,W_,-H_,1,32,0,0,0,0,0,0); buf=C.create_string_buffer(W_*H_*4); g.GetDIBits(C.c_void_p(d),C.c_void_p(b),0,H_,buf,C.byref(i),0)
    im=Image.frombuffer('RGB',(W_,H_),buf,'raw','BGRX',0,1)
    if crop: im=im.crop(crop)
    im.save(path); print(im.size)
a=sys.argv
if a[1]=='list':
    for x in w.windows(int(a[2])): print(x)
elif a[1]=='shot': shot(int(a[2]),a[3],tuple(map(int,a[4:8])) if len(a)>7 else None)
elif a[1]=='click':
    h,x,y=int(a[2]),int(a[3]),int(a[4]); l=(y<<16)|(x&0xffff)
    for m,p in ((0x200,0),(0x201,1),(0x202,0)): u.PostMessageW(W.HWND(h),m,p,l)
elif a[1]=='rclick':
    h,x,y=map(int,a[2:5]); l=(y<<16)|x
    for m,p in ((0x200,0),(0x204,2),(0x205,0)): u.PostMessageW(W.HWND(h),m,p,l)
elif a[1]=='wheel': # wheel <hwnd> <x> <y> <crans> : vers le bas si négatif
    h,x,y,n=map(int,a[2:6]); u.PostMessageW(W.HWND(h),0x200,0,(y<<16)|x); u.PostMessageW(W.HWND(h),0x20A,((n*120)&0xffff)<<16,(y<<16)|x)
elif a[1]=='close': u.PostMessageW(W.HWND(int(a[2])),0x10,0,0)
elif a[1]=='grab': # ce que l'écran montre à l'endroit de cette fenêtre (seulement si elle est au premier plan permanent)
    from PIL import ImageGrab
    r=W.RECT(); u.GetWindowRect(W.HWND(int(a[2])),C.byref(r)); im=ImageGrab.grab((r.left,r.top,r.right,r.bottom),all_screens=True); im.save(a[3]); print(im.size)
elif a[1] in ('minimize','restore'): u.ShowWindowAsync(W.HWND(int(a[2])),6 if a[1]=='minimize' else 9)
elif a[1]=='corner': # le coin de l'écran où Windows montre ses notifications
    from PIL import ImageGrab
    im=ImageGrab.grab(); im=im.crop((im.width-560,im.height-460,im.width,im.height)); im.save(a[2]); print(im.size)
elif a[1]=='cover': # une fenêtre unie juste au-dessus de celle-ci, comme un autre programme ; le PiP reste devant
    import tkinter
    r=W.RECT(); u.GetWindowRect(W.HWND(int(a[2])),C.byref(r)); t=tkinter.Tk(); t.overrideredirect(True); t.configure(bg='#336'); t.geometry(f'{r.right-r.left+40}x{r.bottom-r.top+40}+{r.left-20}+{r.top-20}'); t.update()
    h=u.GetAncestor(t.winfo_id(),2)
    for z in (-1,-2): u.SetWindowPos(W.HWND(h),W.HWND(z),0,0,0,0,0x13)
    t.after(int(a[3])*1000,t.destroy); t.mainloop()
elif a[1]=='bottom':
    for x in w.windows(int(a[2])): u.SetWindowPos(W.HWND(x[0]),W.HWND(1),0,0,0,0,0x13)
