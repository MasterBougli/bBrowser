# menu.py <pid> [texte > sous-texte] : liste le menu ouvert de ce programme, ou y choisit une ligne.
import ctypes as C,sys,time; from ctypes import wintypes as W
u=C.WinDLL('user32'); u.SendMessageW.restype=C.c_ssize_t; u.SendMessageW.argtypes=[W.HWND,W.UINT,C.c_size_t,C.c_ssize_t]; sys.stdout.reconfigure(encoding='utf-8')
u.GetMenuStringW.argtypes=[C.c_void_p,W.UINT,C.c_wchar_p,C.c_int,W.UINT]; u.GetMenuItemCount.argtypes=[C.c_void_p]; u.GetMenuState.argtypes=[C.c_void_p,W.UINT,W.UINT]
P=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
def menus(pid):
    out=[]
    def f(h,_):
        p=W.DWORD(); u.GetWindowThreadProcessId(h,C.byref(p)); c=C.create_unicode_buffer(50); u.GetClassNameW(h,c,50)
        if p.value==pid and c.value=='#32768' and u.IsWindowVisible(h): out.append(h)
        return True
    u.EnumWindows(P(f),0); return out
def items(h):
    m=u.SendMessageW(h,0x1E1,0,0); r=[]
    for i in range(u.GetMenuItemCount(m)):
        b=C.create_unicode_buffer(200); u.GetMenuStringW(m,i,b,200,0x400); r.append((b.value,u.GetMenuState(m,i,0x400)))
    return r
pid=int(sys.argv[1]); steps=sys.argv[2].split(' > ') if len(sys.argv)>2 else []
seen=set(); h=None
def new():
    for _ in range(60):
        l=[x for x in menus(pid) if x not in seen]
        if l:
            u.SetWindowLongW(W.HWND(l[0]),-20,u.GetWindowLongW(W.HWND(l[0]),-20)|0x80000); u.SetLayeredWindowAttributes(W.HWND(l[0]),0,1,2); return l[0]
        time.sleep(.05)
h=new()
if not h: print('AUCUN MENU'); sys.exit()
if not steps:
    for t,s in items(h): print(('[x] ' if s&8 and s&0xff!=0xff and t else '    ')+t if t else '    --')
    u.PostMessageW(W.HWND(h),0x100,0x1B,0); sys.exit()
for n,step in enumerate(steps):
    seen.add(h); its=items(h); i=next((i for i,(t,_) in enumerate(its) if step in t),None)
    if i is None: print('ABSENT',step,[t for t,_ in its]); u.PostMessageW(W.HWND(h),0x100,0x1B,0); u.PostMessageW(W.HWND(h),0x100,0x1B,0); sys.exit()
    u.SendMessageW(h,0x1E5,i,0); time.sleep(.05); u.PostMessageW(W.HWND(h),0x100,0x27 if n<len(steps)-1 else 0x0D,0)
    if n<len(steps)-1:
        h2=new()
        if not h2: print('PAS DE SOUS-MENU'); sys.exit()
        h=h2
print('choisi',sys.argv[2])
