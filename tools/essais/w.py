# w.py move <pid> | sizes <pid,pid…> | windows <pid> : petites fonctions Windows, sans PowerShell
import ctypes as C,sys
from ctypes import wintypes as W
u=C.WinDLL('user32'); k=C.WinDLL('kernel32'); k.OpenProcess.restype=W.HANDLE
class PMC(C.Structure): _fields_=[('cb',W.DWORD),('pf',W.DWORD)]+[(n,C.c_size_t) for n in ('a','ws','b','c','d','e','pagefile','peak','private')]
P=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
def windows(pid):
    out=[]
    def f(h,_):
        p=W.DWORD(); u.GetWindowThreadProcessId(h,C.byref(p))
        if p.value==pid and u.IsWindowVisible(h):
            t=C.create_unicode_buffer(300); u.GetWindowTextW(h,t,300); c=C.create_unicode_buffer(100); u.GetClassNameW(h,c,100); r=W.RECT(); u.GetWindowRect(h,C.byref(r)); out.append((h,c.value,t.value,(r.left,r.top,r.right,r.bottom),bool(u.GetWindowLongW(h,-20)&8)))
        return True
    u.EnumWindows(P(f),0); return out
if __name__=='__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    if sys.argv[1]=='sizes':
        for p in sys.argv[2].split(','):
            h=k.OpenProcess(0x1000,False,int(p)); m=PMC(); m.cb=C.sizeof(m)
            if h and k.K32GetProcessMemoryInfo(W.HANDLE(h),C.byref(m),m.cb): print(f'{p}={m.private>>20}')
    elif sys.argv[1]=='move':
        for w in windows(int(sys.argv[2])): u.SetWindowPos(W.HWND(w[0]),W.HWND(1),-2600,40,0,0,0x11)
    else:
        for w in windows(int(sys.argv[2])): print(w)
