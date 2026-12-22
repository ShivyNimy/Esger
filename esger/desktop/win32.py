"""ctypes bindings for the Win32 calls Esger uses. Import only on Windows."""

from __future__ import annotations

import ctypes as C
from ctypes import wintypes as W

user32 = C.WinDLL("user32", use_last_error=True)
gdi32 = C.WinDLL("gdi32", use_last_error=True)
kernel32 = C.WinDLL("kernel32", use_last_error=True)
advapi32 = C.WinDLL("advapi32", use_last_error=True)
shell32 = C.WinDLL("shell32", use_last_error=True)
dwmapi = C.WinDLL("dwmapi", use_last_error=True)
winmm = C.WinDLL("winmm", use_last_error=True)

ULONG_PTR = C.c_size_t
LRESULT = C.c_ssize_t

# Stamped on every event Esger injects, so real user input can be told apart from ours.
SIGNATURE = 0x45534752  # "ESGR"

INPUT_MOUSE, INPUT_KEYBOARD = 0, 1

MOUSEEVENTF_MOVE = 0x0001
MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP = 0x0002, 0x0004
MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP = 0x0008, 0x0010
MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP = 0x0020, 0x0040
MOUSEEVENTF_WHEEL, MOUSEEVENTF_HWHEEL = 0x0800, 0x1000
MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_ABSOLUTE = 0x4000, 0x8000

KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP = 0x0001, 0x0002
KEYEVENTF_UNICODE = 0x0004

SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN = 76, 77
SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN = 78, 79

SRCCOPY = 0x00CC0020
COLORONCOLOR = 3

SW_RESTORE, SW_SHOWNORMAL = 9, 1
GA_ROOT = 2
GW_OWNER = 4
GWL_EXSTYLE = -20
WS_EX_TRANSPARENT, WS_EX_TOOLWINDOW = 0x20, 0x80
WS_EX_LAYERED, WS_EX_NOACTIVATE = 0x80000, 0x08000000
WDA_NONE, WDA_EXCLUDEFROMCAPTURE = 0x0, 0x11
MONITOR_DEFAULTTONEAREST = 2
DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_CLOAKED = 9, 14

WM_DESTROY, WM_CLOSE, WM_INPUT, WM_HOTKEY = 0x0002, 0x0010, 0x00FF, 0x0312
WM_APP = 0x8000
MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, MOD_NOREPEAT = 1, 2, 4, 8, 0x4000

PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
TOKEN_QUERY = 0x0008
TOKEN_ELEVATION = 20

CF_UNICODETEXT = 13
GMEM_MOVEABLE = 0x0002


class MOUSEINPUT(C.Structure):
    _fields_ = [
        ("dx", W.LONG),
        ("dy", W.LONG),
        ("mouseData", W.DWORD),
        ("dwFlags", W.DWORD),
        ("time", W.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class KEYBDINPUT(C.Structure):
    _fields_ = [
        ("wVk", W.WORD),
        ("wScan", W.WORD),
        ("dwFlags", W.DWORD),
        ("time", W.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class _INPUTUNION(C.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT)]


class INPUT(C.Structure):
    _anonymous_ = ("u",)
    _fields_ = [("type", W.DWORD), ("u", _INPUTUNION)]


class BITMAPINFOHEADER(C.Structure):
    _fields_ = [
        ("biSize", W.DWORD),
        ("biWidth", W.LONG),
        ("biHeight", W.LONG),
        ("biPlanes", W.WORD),
        ("biBitCount", W.WORD),
        ("biCompression", W.DWORD),
        ("biSizeImage", W.DWORD),
        ("biXPelsPerMeter", W.LONG),
        ("biYPelsPerMeter", W.LONG),
        ("biClrUsed", W.DWORD),
        ("biClrImportant", W.DWORD),
    ]


class MONITORINFO(C.Structure):
    _fields_ = [("cbSize", W.DWORD), ("rcMonitor", W.RECT), ("rcWork", W.RECT), ("dwFlags", W.DWORD)]


class RAWINPUTDEVICE(C.Structure):
    _fields_ = [("usUsagePage", W.USHORT), ("usUsage", W.USHORT), ("dwFlags", W.DWORD), ("hwndTarget", W.HWND)]


class RAWINPUTHEADER(C.Structure):
    _fields_ = [("dwType", W.DWORD), ("dwSize", W.DWORD), ("hDevice", W.HANDLE), ("wParam", W.WPARAM)]


class _RAWBUTTONS(C.Structure):
    _fields_ = [("usButtonFlags", W.USHORT), ("usButtonData", W.USHORT)]


class _RAWBUTTONSUNION(C.Union):
    _anonymous_ = ("s",)
    _fields_ = [("ulButtons", W.ULONG), ("s", _RAWBUTTONS)]


class RAWMOUSE(C.Structure):
    _anonymous_ = ("u",)
    _fields_ = [
        ("usFlags", W.USHORT),
        ("u", _RAWBUTTONSUNION),
        ("ulRawButtons", W.ULONG),
        ("lLastX", W.LONG),
        ("lLastY", W.LONG),
        ("ulExtraInformation", W.ULONG),
    ]


class RAWKEYBOARD(C.Structure):
    _fields_ = [
        ("MakeCode", W.USHORT),
        ("Flags", W.USHORT),
        ("Reserved", W.USHORT),
        ("VKey", W.USHORT),
        ("Message", W.UINT),
        ("ExtraInformation", W.ULONG),
    ]


class _RAWUNION(C.Union):
    _fields_ = [("mouse", RAWMOUSE), ("keyboard", RAWKEYBOARD)]


class RAWINPUT(C.Structure):
    _fields_ = [("header", RAWINPUTHEADER), ("data", _RAWUNION)]


RIM_TYPEMOUSE, RIM_TYPEKEYBOARD = 0, 1
RID_INPUT = 0x10000003
RIDEV_INPUTSINK, RIDEV_REMOVE = 0x100, 0x1
MOUSE_MOVE_ABSOLUTE = 0x01

WNDPROC = C.WINFUNCTYPE(LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
WNDENUMPROC = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)


class WNDCLASSW(C.Structure):
    _fields_ = [
        ("style", W.UINT),
        ("lpfnWndProc", WNDPROC),
        ("cbClsExtra", C.c_int),
        ("cbWndExtra", C.c_int),
        ("hInstance", W.HINSTANCE),
        ("hIcon", W.HICON),
        ("hCursor", W.HANDLE),
        ("hbrBackground", W.HBRUSH),
        ("lpszMenuName", W.LPCWSTR),
        ("lpszClassName", W.LPCWSTR),
    ]


def _bind(dll, name: str, restype, *argtypes):
    fn = getattr(dll, name)
    fn.restype = restype
    fn.argtypes = argtypes
    return fn


SendInput = _bind(user32, "SendInput", W.UINT, W.UINT, C.POINTER(INPUT), C.c_int)
GetCursorPos = _bind(user32, "GetCursorPos", W.BOOL, C.POINTER(W.POINT))
GetSystemMetrics = _bind(user32, "GetSystemMetrics", C.c_int, C.c_int)
VkKeyScanExW = _bind(user32, "VkKeyScanExW", C.c_short, W.WCHAR, W.HANDLE)
MapVirtualKeyW = _bind(user32, "MapVirtualKeyW", W.UINT, W.UINT, W.UINT)
GetKeyboardLayout = _bind(user32, "GetKeyboardLayout", W.HANDLE, W.DWORD)
GetAsyncKeyState = _bind(user32, "GetAsyncKeyState", C.c_short, C.c_int)
GetDoubleClickTime = _bind(user32, "GetDoubleClickTime", W.UINT)

GetDC = _bind(user32, "GetDC", W.HDC, W.HWND)
ReleaseDC = _bind(user32, "ReleaseDC", C.c_int, W.HWND, W.HDC)
CreateCompatibleDC = _bind(gdi32, "CreateCompatibleDC", W.HDC, W.HDC)
DeleteDC = _bind(gdi32, "DeleteDC", W.BOOL, W.HDC)
CreateDIBSection = _bind(
    gdi32, "CreateDIBSection", W.HBITMAP, W.HDC, C.c_void_p, W.UINT, C.POINTER(C.c_void_p), W.HANDLE, W.DWORD
)
SelectObject = _bind(gdi32, "SelectObject", W.HGDIOBJ, W.HDC, W.HGDIOBJ)
DeleteObject = _bind(gdi32, "DeleteObject", W.BOOL, W.HGDIOBJ)
SetStretchBltMode = _bind(gdi32, "SetStretchBltMode", C.c_int, W.HDC, C.c_int)
GdiFlush = _bind(gdi32, "GdiFlush", W.BOOL)
BitBlt = _bind(gdi32, "BitBlt", W.BOOL, W.HDC, C.c_int, C.c_int, C.c_int, C.c_int, W.HDC, C.c_int, C.c_int, W.DWORD)
StretchBlt = _bind(
    gdi32,
    "StretchBlt",
    W.BOOL,
    W.HDC, C.c_int, C.c_int, C.c_int, C.c_int,
    W.HDC, C.c_int, C.c_int, C.c_int, C.c_int,
    W.DWORD,
)  # fmt: skip

GetForegroundWindow = _bind(user32, "GetForegroundWindow", W.HWND)
SetForegroundWindow = _bind(user32, "SetForegroundWindow", W.BOOL, W.HWND)
BringWindowToTop = _bind(user32, "BringWindowToTop", W.BOOL, W.HWND)
ShowWindow = _bind(user32, "ShowWindow", W.BOOL, W.HWND, C.c_int)
IsIconic = _bind(user32, "IsIconic", W.BOOL, W.HWND)
IsWindow = _bind(user32, "IsWindow", W.BOOL, W.HWND)
IsWindowVisible = _bind(user32, "IsWindowVisible", W.BOOL, W.HWND)
GetWindowRect = _bind(user32, "GetWindowRect", W.BOOL, W.HWND, C.POINTER(W.RECT))
GetWindowTextLengthW = _bind(user32, "GetWindowTextLengthW", C.c_int, W.HWND)
GetWindowTextW = _bind(user32, "GetWindowTextW", C.c_int, W.HWND, W.LPWSTR, C.c_int)
GetClassNameW = _bind(user32, "GetClassNameW", C.c_int, W.HWND, W.LPWSTR, C.c_int)
GetWindowThreadProcessId = _bind(user32, "GetWindowThreadProcessId", W.DWORD, W.HWND, C.POINTER(W.DWORD))
GetWindow = _bind(user32, "GetWindow", W.HWND, W.HWND, W.UINT)
GetAncestor = _bind(user32, "GetAncestor", W.HWND, W.HWND, W.UINT)
WindowFromPoint = _bind(user32, "WindowFromPoint", W.HWND, W.POINT)
EnumWindows = _bind(user32, "EnumWindows", W.BOOL, WNDENUMPROC, W.LPARAM)
FindWindowW = _bind(user32, "FindWindowW", W.HWND, W.LPCWSTR, W.LPCWSTR)
GetWindowLongPtrW = _bind(user32, "GetWindowLongPtrW", C.c_ssize_t, W.HWND, C.c_int)
SetWindowLongPtrW = _bind(user32, "SetWindowLongPtrW", C.c_ssize_t, W.HWND, C.c_int, C.c_ssize_t)
SetWindowDisplayAffinity = _bind(user32, "SetWindowDisplayAffinity", W.BOOL, W.HWND, W.DWORD)
AttachThreadInput = _bind(user32, "AttachThreadInput", W.BOOL, W.DWORD, W.DWORD, W.BOOL)
MonitorFromWindow = _bind(user32, "MonitorFromWindow", W.HANDLE, W.HWND, W.DWORD)
MonitorFromPoint = _bind(user32, "MonitorFromPoint", W.HANDLE, W.POINT, W.DWORD)
GetMonitorInfoW = _bind(user32, "GetMonitorInfoW", W.BOOL, W.HANDLE, C.POINTER(MONITORINFO))
IsHungAppWindow = _bind(user32, "IsHungAppWindow", W.BOOL, W.HWND)
DwmGetWindowAttribute = _bind(dwmapi, "DwmGetWindowAttribute", C.c_long, W.HWND, W.DWORD, C.c_void_p, W.DWORD)

RegisterClassW = _bind(user32, "RegisterClassW", W.ATOM, C.POINTER(WNDCLASSW))
CreateWindowExW = _bind(
    user32,
    "CreateWindowExW",
    W.HWND,
    W.DWORD, W.LPCWSTR, W.LPCWSTR, W.DWORD,
    C.c_int, C.c_int, C.c_int, C.c_int,
    W.HWND, W.HMENU, W.HINSTANCE, W.LPVOID,
)  # fmt: skip
DefWindowProcW = _bind(user32, "DefWindowProcW", LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
DestroyWindow = _bind(user32, "DestroyWindow", W.BOOL, W.HWND)
PostQuitMessage = _bind(user32, "PostQuitMessage", None, C.c_int)
GetMessageW = _bind(user32, "GetMessageW", W.BOOL, C.POINTER(W.MSG), W.HWND, W.UINT, W.UINT)
DispatchMessageW = _bind(user32, "DispatchMessageW", LRESULT, C.POINTER(W.MSG))
PostMessageW = _bind(user32, "PostMessageW", W.BOOL, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
SendMessageW = _bind(user32, "SendMessageW", LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
SendMessageTimeoutW = _bind(
    user32, "SendMessageTimeoutW", LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, C.c_void_p
)
SMTO_ABORTIFHUNG = 0x2
RegisterHotKey = _bind(user32, "RegisterHotKey", W.BOOL, W.HWND, C.c_int, W.UINT, W.UINT)
UnregisterHotKey = _bind(user32, "UnregisterHotKey", W.BOOL, W.HWND, C.c_int)
RegisterRawInputDevices = _bind(user32, "RegisterRawInputDevices", W.BOOL, C.POINTER(RAWINPUTDEVICE), W.UINT, W.UINT)
GetRawInputData = _bind(user32, "GetRawInputData", W.UINT, W.HANDLE, W.UINT, C.c_void_p, C.POINTER(W.UINT), W.UINT)

GetModuleHandleW = _bind(kernel32, "GetModuleHandleW", W.HMODULE, W.LPCWSTR)
GetCurrentThreadId = _bind(kernel32, "GetCurrentThreadId", W.DWORD)
OpenProcess = _bind(kernel32, "OpenProcess", W.HANDLE, W.DWORD, W.BOOL, W.DWORD)
CloseHandle = _bind(kernel32, "CloseHandle", W.BOOL, W.HANDLE)
QueryFullProcessImageNameW = _bind(
    kernel32, "QueryFullProcessImageNameW", W.BOOL, W.HANDLE, W.DWORD, W.LPWSTR, C.POINTER(W.DWORD)
)
OpenProcessToken = _bind(advapi32, "OpenProcessToken", W.BOOL, W.HANDLE, W.DWORD, C.POINTER(W.HANDLE))
GetTokenInformation = _bind(
    advapi32, "GetTokenInformation", W.BOOL, W.HANDLE, C.c_int, C.c_void_p, W.DWORD, C.POINTER(W.DWORD)
)
GlobalAlloc = _bind(kernel32, "GlobalAlloc", W.HGLOBAL, W.UINT, C.c_size_t)
GlobalLock = _bind(kernel32, "GlobalLock", C.c_void_p, W.HGLOBAL)
GlobalUnlock = _bind(kernel32, "GlobalUnlock", W.BOOL, W.HGLOBAL)
GlobalFree = _bind(kernel32, "GlobalFree", W.HGLOBAL, W.HGLOBAL)
OpenClipboard = _bind(user32, "OpenClipboard", W.BOOL, W.HWND)
CloseClipboard = _bind(user32, "CloseClipboard", W.BOOL)
EmptyClipboard = _bind(user32, "EmptyClipboard", W.BOOL)
GetClipboardData = _bind(user32, "GetClipboardData", W.HANDLE, W.UINT)
SetClipboardData = _bind(user32, "SetClipboardData", W.HANDLE, W.UINT, W.HANDLE)
CountClipboardFormats = _bind(user32, "CountClipboardFormats", C.c_int)

ShellExecuteW = _bind(
    shell32, "ShellExecuteW", W.HINSTANCE, W.HWND, W.LPCWSTR, W.LPCWSTR, W.LPCWSTR, W.LPCWSTR, C.c_int
)
SHGetKnownFolderPath = _bind(
    shell32, "SHGetKnownFolderPath", C.c_long, C.c_char_p, W.DWORD, W.HANDLE, C.POINTER(W.LPWSTR)
)
CoTaskMemFree = _bind(C.WinDLL("ole32"), "CoTaskMemFree", None, C.c_void_p)
timeBeginPeriod = _bind(winmm, "timeBeginPeriod", W.UINT, W.UINT)


def make_dpi_aware() -> None:
    """Work in real pixels on every monitor. Harmless if the process is already DPI aware."""
    try:
        fn = _bind(user32, "SetProcessDpiAwarenessContext", W.BOOL, C.c_void_p)
        if fn(C.c_void_p(-4)):  # DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
            return
    except AttributeError:
        pass
    user32.SetProcessDPIAware()
