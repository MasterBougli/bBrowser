# ghost.py <pid> : la fenêtre reste sur l'écran mais invisible (opacité 1/255), derrière tout, et laisse passer la souris.
import ctypes as C,sys; from ctypes import wintypes as W
sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__)))); import w; u=w.u
for x in w.windows(int(sys.argv[1])):
    h=W.HWND(x[0]); u.SetWindowLongW(h,-20,(u.GetWindowLongW(h,-20)|0x80000|0x20|0x08000000)); u.SetLayeredWindowAttributes(h,0,1,2); u.SetWindowPos(h,W.HWND(1),60,40,0,0,0x11)
