# Read-only native frame checks on the existing packaged smoke process.
import ctypes
from ctypes import wintypes as wt
import time


def frame_sample(user, hwnd):
    dpi = user.GetDpiForWindow(hwnd)
    if not dpi:
        raise ValueError('Cannot read frame DPI')
    scale = dpi / 96
    client, outer, origin = wt.RECT(), wt.RECT(), wt.POINT()
    if not (user.GetClientRect(hwnd, ctypes.byref(client))
            and user.GetWindowRect(hwnd, ctypes.byref(outer))
            and user.ClientToScreen(hwnd, ctypes.byref(origin))):
        raise ValueError('Cannot read frame geometry')
    width, height = client.right - client.left, client.bottom - client.top
    if width / scale < 250 or height / scale < 80:
        raise ValueError('Main window has no usable caption geometry')
    maximized = bool(user.IsZoomed(hwnd))
    samples = []

    def hit(name, x, y, expected):
        # WM_NCHITTEST uses signed 16-bit physical screen coordinates.
        if not (-32768 <= x <= 32767 and -32768 <= y <= 32767):
            raise ValueError('Frame coordinates outside WM_NCHITTEST range')
        packed = (x & 0xffff) | ((y & 0xffff) << 16)
        result = ctypes.c_size_t()
        if not user.SendMessageTimeoutW(hwnd, 0x84, 0, packed, 2, 200, ctypes.byref(result)):
            raise ValueError('WM_NCHITTEST timed out')
        actual = ctypes.c_ssize_t(result.value).value
        samples.append({'region': name, 'expected': expected, 'actual': actual,
                        'status': 'passed' if actual == expected else 'failed'})

    y = origin.y + round(20 * scale)
    # The icon is 40 DIP wide; the first menu begins immediately after it.
    hit('menu', origin.x + round(48 * scale), y, 1)
    # The flexible drag region ends at the three 46 DIP caption buttons.
    hit('blank-caption', origin.x + width - round(154 * scale), y, 2)
    for name, offset, expected in (('minimize', 115, 8), ('maximize', 69, 9), ('close', 23, 20)):
        hit(name, origin.x + width - round(offset * scale), y, expected)
    if not maximized:
        hit('top-resize', (outer.left + outer.right) // 2, outer.top + 1, 12)
    return {'status': 'passed' if all(s['status'] == 'passed' for s in samples) else 'failed',
            'window_dpi': dpi, 'scale': scale, 'client_size_px': [width, height],
            'maximized': maximized, 'hit_tests': samples,
            'top_resize': 'not-run' if maximized else samples[-1]['status'],
            'maximized_work_area': 'not-run',
            'interactive_100_150_percent_and_snap_hover': 'not-run'}


def inspect_window_frame(pid):
    user = ctypes.WinDLL('user32', use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    user.EnumWindows.argtypes = [callback_type, wt.LPARAM]
    user.GetWindowThreadProcessId.argtypes = [wt.HWND, ctypes.POINTER(wt.DWORD)]
    user.IsWindowVisible.argtypes = [wt.HWND]
    user.GetWindow.argtypes = [wt.HWND, wt.UINT]
    user.GetWindow.restype = wt.HWND
    user.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
    user.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
    user.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
    user.IsZoomed.argtypes = [wt.HWND]
    user.GetDpiForWindow.argtypes = [wt.HWND]
    user.GetDpiForWindow.restype = wt.UINT
    user.SendMessageTimeoutW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM,
                                       wt.UINT, wt.UINT, ctypes.POINTER(ctypes.c_size_t)]
    user.SendMessageTimeoutW.restype = ctypes.c_ssize_t
    user.SetThreadDpiAwarenessContext.argtypes = [ctypes.c_void_p]
    user.SetThreadDpiAwarenessContext.restype = ctypes.c_void_p
    # Disable coordinate virtualization for this probe only, including 150% DPI.
    previous = user.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    if not previous:
        raise ValueError('Cannot enable per-monitor DPI coordinates')
    found = []

    @callback_type
    def visit(hwnd, unused):
        owner = wt.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd) and not user.GetWindow(hwnd, 4):
            found.append(hwnd)
        return True

    try:
        deadline = time.monotonic() + 5
        result = None
        while time.monotonic() < deadline:
            found.clear()
            user.EnumWindows(visit, 0)
            if len(found) > 1:
                raise ValueError('Ambiguous process-owned main HWND')
            if found:
                result = frame_sample(user, found[0])
                if result['status'] == 'passed':
                    return result
            # A visible HWND can precede its first painted caption regions.
            time.sleep(.05)
        return result or {'status': 'not-run', 'reason': 'No visible process-owned HWND within five seconds'}
    finally:
        user.SetThreadDpiAwarenessContext(previous)
