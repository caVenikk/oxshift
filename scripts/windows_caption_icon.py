# Inspect only the smoke process's own native window. This is not visual acceptance.
import ctypes
from ctypes import wintypes as wt
import time


def inspect_caption_icon(pid):
    user = ctypes.WinDLL('user32', use_last_error=True)
    gdi = ctypes.WinDLL('gdi32', use_last_error=True)
    pointer = ctypes.c_void_p
    callback_type = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    user.EnumWindows.argtypes = [callback_type, wt.LPARAM]
    user.GetWindowThreadProcessId.argtypes = [wt.HWND, ctypes.POINTER(wt.DWORD)]
    user.IsWindowVisible.argtypes = [wt.HWND]
    user.GetWindow.argtypes = [wt.HWND, wt.UINT]
    user.GetWindow.restype = wt.HWND
    user.GetWindowLongPtrW.argtypes = [wt.HWND, ctypes.c_int]
    user.GetWindowLongPtrW.restype = ctypes.c_ssize_t
    user.SendMessageTimeoutW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM, wt.UINT, wt.UINT, ctypes.POINTER(ctypes.c_size_t)]
    user.SendMessageTimeoutW.restype = ctypes.c_ssize_t
    user.GetClassLongPtrW.argtypes = [wt.HWND, ctypes.c_int]
    user.GetClassLongPtrW.restype = ctypes.c_size_t
    user.GetDpiForWindow.argtypes = [wt.HWND]
    user.GetDpiForWindow.restype = wt.UINT
    found = []

    @callback_type
    def visit(hwnd, unused):
        owner = wt.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if (owner.value == pid and user.IsWindowVisible(hwnd)
                and not user.GetWindow(hwnd, 4)  # GW_OWNER: exclude owned dialogs.
                and user.GetWindowLongPtrW(hwnd, -16) & 0x00c00000 == 0x00c00000):
            found.append(hwnd)
            return False
        return True

    deadline = time.monotonic() + 5
    while not found and time.monotonic() < deadline:
        user.EnumWindows(visit, 0)
        if not found:
            time.sleep(.05)
    if not found:
        return {'status': 'not-run', 'reason': 'No visible process-owned HWND within five seconds'}
    hwnd = found[0]
    icon = 0
    source = None
    # WM_GETICON can be unhandled; do not report class fallback as a small HICON.
    for value, label in ((2, 'WM_GETICON/ICON_SMALL2'), (0, 'WM_GETICON/ICON_SMALL')):
        result = ctypes.c_size_t()
        if user.SendMessageTimeoutW(hwnd, 0x7f, value, 0, 2, 200, ctypes.byref(result)) and result.value:
            icon, source = result.value, label
            break
    if not icon:
        for index, label in ((-34, 'class-small-fallback'), (-14, 'class-large-fallback')):
            icon = user.GetClassLongPtrW(hwnd, index)
            if icon:
                source = label
                break
    if not icon:
        return {'status': 'failed', 'reason': 'No window or class icon'}

    class BitmapInfo(ctypes.Structure):
        _fields_ = [('size', wt.DWORD), ('width', wt.LONG), ('height', wt.LONG),
                    ('planes', wt.WORD), ('bits', wt.WORD), ('compression', wt.DWORD),
                    ('image_size', wt.DWORD), ('xppm', wt.LONG), ('yppm', wt.LONG),
                    ('colors', wt.DWORD), ('important', wt.DWORD)]

    gdi.CreateCompatibleDC.argtypes = [pointer]
    gdi.CreateCompatibleDC.restype = pointer
    gdi.CreateDIBSection.argtypes = [pointer, pointer, wt.UINT, ctypes.POINTER(pointer), pointer, wt.DWORD]
    gdi.CreateDIBSection.restype = pointer
    gdi.SelectObject.argtypes = [pointer, pointer]
    gdi.SelectObject.restype = pointer
    gdi.DeleteObject.argtypes = [pointer]
    gdi.DeleteDC.argtypes = [pointer]
    user.DrawIconEx.argtypes = [pointer, ctypes.c_int, ctypes.c_int, pointer, ctypes.c_int, ctypes.c_int, wt.UINT, pointer, wt.UINT]
    samples = []
    for size in (16, 24):
        dc = gdi.CreateCompatibleDC(None)
        pixels = pointer()
        info = BitmapInfo(40, size, -size, 1, 32, 0, size * size * 4, 0, 0, 0, 0)
        bitmap = gdi.CreateDIBSection(dc, ctypes.byref(info), 0, ctypes.byref(pixels), None, 0)
        if not dc or not bitmap or not pixels:
            if bitmap:
                gdi.DeleteObject(bitmap)
            if dc:
                gdi.DeleteDC(dc)
            return {'status': 'failed', 'reason': 'Cannot allocate icon inspection surface'}
        previous = gdi.SelectObject(dc, bitmap)
        try:
            for background in (24, 240):
                ctypes.memset(pixels, background, size * size * 4)
                drawn = user.DrawIconEx(dc, 0, 0, icon, size, size, 0, None, 3)
                gdi.GdiFlush()
                data = ctypes.string_at(pixels, size * size * 4)
                corners = (0, size - 1, size * (size - 1), size * size - 1)
                clear = all(data[index * 4:index * 4 + 3] == bytes([background]) * 3 for index in corners)
                # A missing/empty icon must not pass merely because corners are clear.
                painted = any(data[index:index + 3] != bytes([background]) * 3 for index in range(0, len(data), 4))
                samples.append({'size': size, 'background': background, 'passed': bool(drawn and clear and painted)})
        finally:
            gdi.SelectObject(dc, previous)
            gdi.DeleteObject(bitmap)
            gdi.DeleteDC(dc)
    return {'status': 'passed' if all(sample['passed'] for sample in samples) else 'failed',
            'source': source, 'window_dpi': user.GetDpiForWindow(hwnd), 'renders': samples,
            'interactive_caption_acceptance': 'not-run'}
