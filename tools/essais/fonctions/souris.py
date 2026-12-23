# souris.py drag <hwnd> x1 y1 x2 y2 | page <hwnd> x y : messages de souris, sans toucher au vrai pointeur.
import ctypes as C,sys,time; from ctypes import wintypes as W
u=C.WinDLL('user32',use_last_error=True); u.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]; a=sys.argv; h=int(a[2]); n=list(map(int,a[3:]))
lp=lambda x,y:(y&0xffff)<<16|(x&0xffff)
def post(h,m,w,x,y): u.PostMessageW(W.HWND(h),m,w,lp(x,y)); time.sleep(.04)
if a[1]=='drag':
    x1,y1,x2,y2=n; post(h,0x200,0,x1,y1); post(h,0x201,1,x1,y1)
    for i in range(1,11): post(h,0x200,1,x1+(x2-x1)*i//10,y1+(y2-y1)*i//10)
    post(h,0x202,0,x2,y2)
else:
    p=W.POINT(n[0],n[1]); u.ClientToScreen(W.HWND(h),C.byref(p)); found=[]
    def f(c,_):
        b=C.create_unicode_buffer(99); u.GetClassNameW(W.HWND(c),b,99); r=W.RECT(); u.GetWindowRect(W.HWND(c),C.byref(r))
        if b.value=='Chrome_RenderWidgetHostHWND' and r.left<=p.x<r.right and r.top<=p.y<r.bottom and u.IsWindowVisible(W.HWND(c)): found.append((c,p.x-r.left,p.y-r.top))
        return True
    u.EnumChildWindows(W.HWND(h),C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)(f),0); print(len(found),'cible')
    for c,x,y in found[:1]: post(c,0x200,0,x,y); post(c,0x201,1,x,y); post(c,0x202,0,x,y)
