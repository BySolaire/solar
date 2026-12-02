#!/usr/bin/env python3
"""Keyboard and pointer for the app window under Xvfb, through XTest.

    xdrive.py focus key:ctrl+b sleep:1 park

- focus        gives the keyboard to the largest window on the screen (Xvfb
               runs no window manager, so nothing else would).
- key:A+B      presses keys by X keysym name (ctrl, shift, comma, b, ...).
- move:X,Y / click:X,Y
- park         moves the pointer to the screen's top-left pixel, outside the
               window, so no hover state shows in a capture.
- sleep:S
Needs libX11 and libXtst (installed with Xvfb).
"""
import ctypes
import sys
import time

x11 = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x11.XStringToKeysym.restype = ctypes.c_ulong
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XQueryTree.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.POINTER(ctypes.c_ulong),
                           ctypes.POINTER(ctypes.c_ulong), ctypes.POINTER(ctypes.POINTER(ctypes.c_ulong)),
                           ctypes.POINTER(ctypes.c_uint)]
x11.XSetInputFocus.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_ulong]
x11.XRaiseWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong]


class Attributes(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int), ("width", ctypes.c_int),
                ("height", ctypes.c_int), ("border_width", ctypes.c_int), ("depth", ctypes.c_int),
                ("visual", ctypes.c_void_p), ("root", ctypes.c_ulong), ("class", ctypes.c_int),
                ("bit_gravity", ctypes.c_int), ("win_gravity", ctypes.c_int),
                ("backing_store", ctypes.c_int), ("backing_planes", ctypes.c_ulong),
                ("backing_pixel", ctypes.c_ulong), ("save_under", ctypes.c_int),
                ("colormap", ctypes.c_ulong), ("map_installed", ctypes.c_int),
                ("map_state", ctypes.c_int), ("all_event_masks", ctypes.c_long),
                ("your_event_mask", ctypes.c_long), ("do_not_propagate_mask", ctypes.c_long),
                ("override_redirect", ctypes.c_int), ("screen", ctypes.c_void_p)]


x11.XGetWindowAttributes.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.POINTER(Attributes)]

display = x11.XOpenDisplay(None)
if not display:
    sys.exit("xdrive: cannot open $DISPLAY")
d = ctypes.c_void_p(display)


def flush():
    x11.XFlush(d)


def app_window():
    root = x11.XDefaultRootWindow(d)
    root_ret, parent = ctypes.c_ulong(), ctypes.c_ulong()
    children, count = ctypes.POINTER(ctypes.c_ulong)(), ctypes.c_uint()
    x11.XQueryTree(d, root, ctypes.byref(root_ret), ctypes.byref(parent), ctypes.byref(children),
                   ctypes.byref(count))
    best, area = None, 0
    for i in range(count.value):
        attrs = Attributes()
        x11.XGetWindowAttributes(d, children[i], ctypes.byref(attrs))
        if attrs.map_state == 2 and attrs.width * attrs.height > area:  # IsViewable
            best, area = children[i], attrs.width * attrs.height
    return best


def focus():
    window = app_window()
    if window is None:
        sys.exit("xdrive: no window on screen")
    x11.XRaiseWindow(d, window)
    x11.XSetInputFocus(d, window, 1, 0)  # RevertToPointerRoot, CurrentTime
    flush()
    time.sleep(0.2)


def move(x, y):
    xtst.XTestFakeMotionEvent(d, -1, int(x), int(y), 0)
    flush()


def click(x, y):
    move(x, y)
    time.sleep(0.15)
    xtst.XTestFakeButtonEvent(d, 1, 1, 0)
    flush()
    time.sleep(0.05)
    xtst.XTestFakeButtonEvent(d, 1, 0, 0)
    flush()


def key(spec):
    codes = [x11.XKeysymToKeycode(d, x11.XStringToKeysym(name.encode()))
             for name in spec.replace("ctrl", "Control_L").replace("shift", "Shift_L").split("+")]
    if 0 in codes:
        sys.exit(f"xdrive: unknown key in {spec}")
    for code in codes:
        xtst.XTestFakeKeyEvent(d, code, 1, 0)
        flush()
    for code in reversed(codes):
        xtst.XTestFakeKeyEvent(d, code, 0, 0)
        flush()
    time.sleep(0.05)


for command in sys.argv[1:]:
    op, _, arg = command.partition(":")
    if op == "focus":
        focus()
    elif op == "key":
        key(arg)
    elif op == "move":
        move(*arg.split(","))
    elif op == "click":
        click(*arg.split(","))
    elif op == "park":
        move(0, 0)
    elif op == "sleep":
        time.sleep(float(arg))
    else:
        sys.exit(f"xdrive: unknown command {command}")
