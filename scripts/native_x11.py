"""Read native X11 client geometry for pixel-accurate capture evidence."""

import ctypes
import ctypes.util


def clipboard_owner(*, clear: bool = False) -> int:
    """Inspect, or restore the absence of, the private X11 clipboard owner."""
    x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
    x11.XOpenDisplay.argtypes, x11.XOpenDisplay.restype = [ctypes.c_char_p], ctypes.c_void_p
    x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
    x11.XInternAtom.argtypes, x11.XInternAtom.restype = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int], ctypes.c_ulong
    x11.XGetSelectionOwner.argtypes, x11.XGetSelectionOwner.restype = [ctypes.c_void_p, ctypes.c_ulong], ctypes.c_ulong
    x11.XSetSelectionOwner.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_ulong]
    x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    display = x11.XOpenDisplay(None)
    if not display:
        raise RuntimeError("XOpenDisplay failed while inspecting the private clipboard")
    try:
        selection = x11.XInternAtom(display, b"CLIPBOARD", 0)
        if clear:
            x11.XSetSelectionOwner(display, selection, 0, 0)
            x11.XSync(display, 0)
        return x11.XGetSelectionOwner(display, selection)
    finally:
        x11.XCloseDisplay(display)


def client_geometry(window: str) -> dict:
    """Read the client drawable itself; do not mistake a WM frame for its content."""
    class Attributes(ctypes.Structure):
        _fields_ = [
            (name, kind) for name, kind in (
                ("x", ctypes.c_int), ("y", ctypes.c_int), ("width", ctypes.c_int),
                ("height", ctypes.c_int), ("border_width", ctypes.c_int), ("depth", ctypes.c_int),
                ("visual", ctypes.c_void_p), ("root", ctypes.c_ulong), ("window_class", ctypes.c_int),
                ("bit_gravity", ctypes.c_int), ("win_gravity", ctypes.c_int), ("backing_store", ctypes.c_int),
                ("backing_planes", ctypes.c_ulong), ("backing_pixel", ctypes.c_ulong),
                ("save_under", ctypes.c_int), ("colormap", ctypes.c_ulong), ("map_installed", ctypes.c_int),
                ("map_state", ctypes.c_int), ("all_event_masks", ctypes.c_long),
                ("your_event_mask", ctypes.c_long), ("do_not_propagate_mask", ctypes.c_long),
                ("override_redirect", ctypes.c_int), ("screen", ctypes.c_void_p),
            )
        ]

    x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
    x11.XOpenDisplay.argtypes, x11.XOpenDisplay.restype = [ctypes.c_char_p], ctypes.c_void_p
    x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
    for function in ("XDefaultScreen",):
        getattr(x11, function).argtypes = [ctypes.c_void_p]
    for function in ("XDisplayWidth", "XDisplayHeight", "XDisplayWidthMM", "XDisplayHeightMM"):
        getattr(x11, function).argtypes = [ctypes.c_void_p, ctypes.c_int]
    x11.XGetWindowAttributes.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.POINTER(Attributes)]
    x11.XTranslateCoordinates.argtypes = [
        ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_int, ctypes.c_int,
        ctypes.POINTER(ctypes.c_int), ctypes.POINTER(ctypes.c_int), ctypes.POINTER(ctypes.c_ulong),
    ]
    display = x11.XOpenDisplay(None)
    if not display:
        raise RuntimeError("XOpenDisplay failed")
    try:
        attributes = Attributes()
        if not x11.XGetWindowAttributes(display, int(window, 0), ctypes.byref(attributes)):
            raise RuntimeError("XGetWindowAttributes failed for the native client")
        x, y, child = ctypes.c_int(), ctypes.c_int(), ctypes.c_ulong()
        if not x11.XTranslateCoordinates(
            display, int(window, 0), attributes.root, 0, 0, ctypes.byref(x), ctypes.byref(y), ctypes.byref(child),
        ):
            raise RuntimeError("XTranslateCoordinates failed for the native client")
        screen = x11.XDefaultScreen(display)
        dpi_x = x11.XDisplayWidth(display, screen) * 25.4 / max(1, x11.XDisplayWidthMM(display, screen))
        dpi_y = x11.XDisplayHeight(display, screen) * 25.4 / max(1, x11.XDisplayHeightMM(display, screen))
        return {
            "width": attributes.width, "height": attributes.height,
            "screen_x": x.value, "screen_y": y.value, "border_width": attributes.border_width,
            "depth": attributes.depth, "source": "XGetWindowAttributes + XTranslateCoordinates",
            "display_dpi": {"x": dpi_x, "y": dpi_y},
            "display_size": {"width": x11.XDisplayWidth(display, screen), "height": x11.XDisplayHeight(display, screen)},
        }
    finally:
        x11.XCloseDisplay(display)
