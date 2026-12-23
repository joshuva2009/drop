#include "desktop_host.h"

#include <algorithm>
#include <cwchar>
#include <string>

#ifndef WS_EX_NOREDIRECTIONBITMAP
#define WS_EX_NOREDIRECTIONBITMAP 0x00200000L
#endif

namespace drop {

namespace {

constexpr wchar_t kHostClassName[] = L"DropWallpaperHostWindow";

struct WorkerWSearch {
    HWND defViewParent = nullptr;
    HWND defView = nullptr;
};

BOOL CALLBACK FindDefViewEnumProc(HWND hwnd, LPARAM lParam) {
    auto* search = reinterpret_cast<WorkerWSearch*>(lParam);
    HWND defView = FindWindowExW(hwnd, nullptr, L"SHELLDLL_DefView", nullptr);
    if (defView != nullptr) {
        search->defViewParent = hwnd;
        search->defView = defView;
        return FALSE;
    }
    return TRUE;
}

void LogDebug(const wchar_t* msg) {
    OutputDebugStringW(msg);
    OutputDebugStringW(L"\n");
}

} // namespace

DesktopHost::~DesktopHost() {
    Shutdown();
}

bool DesktopHost::Initialize(HINSTANCE instance, ResizeCallback onResize) {
    instance_ = instance;
    onResize_ = std::move(onResize);

    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = HostWndProc;
    wc.hInstance = instance_;
    wc.lpszClassName = kHostClassName;
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);

    if (RegisterClassExW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) {
        LogDebug(L"[DesktopHost] RegisterClassExW failed.");
        return false;
    }
    classRegistered_ = true;

    return Reattach();
}

void DesktopHost::Shutdown() {
    if (hostHwnd_ != nullptr) {
        DestroyWindow(hostHwnd_);
        hostHwnd_ = nullptr;
    }
    parentHwnd_ = nullptr;
    mode_ = DesktopParentMode::None;

    if (classRegistered_ && instance_ != nullptr) {
        UnregisterClassW(kHostClassName, instance_);
        classRegistered_ = false;
    }
}

bool DesktopHost::Reattach() {
    HWND parent = nullptr;
    HWND insertAfter = nullptr;
    DesktopParentMode mode = DesktopParentMode::None;

    if (!ResolveDesktopParent(parent, insertAfter, mode)) {
        LogDebug(L"[DesktopHost] Failed to resolve desktop parent.");
        return false;
    }

    if (!CreateOrReparentHost(parent, insertAfter, mode)) {
        LogDebug(L"[DesktopHost] Failed to create or reparent host window.");
        return false;
    }

    UpdateLayout();
    return true;
}

void DesktopHost::UpdateLayout() {
    if (hostHwnd_ == nullptr || parentHwnd_ == nullptr || !IsWindow(parentHwnd_)) {
        return;
    }

    targetMonitor_ = MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
    const RECT rc = ComputeTargetClientRect(parentHwnd_);
    const UINT newW = static_cast<UINT>(std::max<LONG>(1L, rc.right - rc.left));
    const UINT newH = static_cast<UINT>(std::max<LONG>(1L, rc.bottom - rc.top));

    HWND insertAfter = HWND_TOP;
    if (mode_ == DesktopParentMode::RaisedProgman24H2) {
        HWND defView = FindWindowExW(parentHwnd_, nullptr, L"SHELLDLL_DefView", nullptr);
        if (defView != nullptr) {
            insertAfter = defView;
        }
    }

    SetWindowPos(
        hostHwnd_,
        insertAfter,
        rc.left,
        rc.top,
        static_cast<int>(newW),
        static_cast<int>(newH),
        SWP_NOACTIVATE | SWP_SHOWWINDOW
    );

    if (newW != width_ || newH != height_) {
        width_ = newW;
        height_ = newH;
        if (onResize_) {
            onResize_(width_, height_);
        }
    }
}

bool DesktopHost::IsDesktopShellWindow(HWND hwnd) {
    if (hwnd == nullptr) {
        return false;
    }

    wchar_t cls[64]{};
    if (GetClassNameW(hwnd, cls, static_cast<int>(std::size(cls))) == 0) {
        return false;
    }

    return std::wcscmp(cls, L"Progman") == 0 ||
           std::wcscmp(cls, L"WorkerW") == 0 ||
           std::wcscmp(cls, L"Shell_TrayWnd") == 0 ||
           std::wcscmp(cls, L"Shell_SecondaryTrayWnd") == 0 ||
           std::wcscmp(cls, L"NotifyIconOverflowWindow") == 0 ||
           std::wcscmp(cls, kHostClassName) == 0;
}

bool DesktopHost::ResolveDesktopParent(HWND& outParent, HWND& outInsertAfter, DesktopParentMode& outMode) {
    HWND progman = FindWindowW(L"Progman", nullptr);
    if (progman == nullptr) {
        return false;
    }

    DWORD_PTR result = 0;
    SendMessageTimeoutW(progman, 0x052C, 0x0D, 0x1, SMTO_NORMAL, 1000, &result);

    const LONG_PTR progmanExStyle = GetWindowLongPtrW(progman, GWL_EXSTYLE);
    const bool isRaisedDesktop = (progmanExStyle & WS_EX_NOREDIRECTIONBITMAP) != 0;
    HWND progmanDefView = FindWindowExW(progman, nullptr, L"SHELLDLL_DefView", nullptr);

    if (isRaisedDesktop && progmanDefView != nullptr) {
        outParent = progman;
        outInsertAfter = progmanDefView;
        outMode = DesktopParentMode::RaisedProgman24H2;
        LogDebug(L"[DesktopHost] Using Win11 24H2+ raised-desktop Progman parenting.");
        return true;
    }

    // Classic WorkerW path (Windows 10 and older Windows 11 builds)
    SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_NORMAL, 1000, &result);

    WorkerWSearch search{};
    EnumWindows(FindDefViewEnumProc, reinterpret_cast<LPARAM>(&search));

    HWND workerW = nullptr;
    if (search.defViewParent != nullptr) {
        workerW = FindWindowExW(nullptr, search.defViewParent, L"WorkerW", nullptr);
    }

    if (workerW == nullptr && progmanDefView != nullptr) {
        // Fallback: if SHELLDLL_DefView remained on Progman and a child WorkerW exists
        workerW = FindWindowExW(progman, nullptr, L"WorkerW", nullptr);
    }

    if (workerW != nullptr) {
        outParent = workerW;
        outInsertAfter = HWND_TOP;
        outMode = DesktopParentMode::ClassicWorkerW;
        LogDebug(L"[DesktopHost] Using classic WorkerW parenting.");
        return true;
    }

    if (progmanDefView != nullptr) {
        outParent = progman;
        outInsertAfter = progmanDefView;
        outMode = DesktopParentMode::RaisedProgman24H2;
        LogDebug(L"[DesktopHost] Fallback to Progman parenting behind SHELLDLL_DefView.");
        return true;
    }

    return false;
}

bool DesktopHost::CreateOrReparentHost(HWND parent, HWND insertAfter, DesktopParentMode mode) {
    const DWORD style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
    DWORD exStyle = WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    if (mode == DesktopParentMode::RaisedProgman24H2) {
        exStyle |= WS_EX_LAYERED;
    }

    targetMonitor_ = MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
    const RECT rc = ComputeTargetClientRect(parent);
    const int w = static_cast<int>(std::max<LONG>(1L, rc.right - rc.left));
    const int h = static_cast<int>(std::max<LONG>(1L, rc.bottom - rc.top));

    if (hostHwnd_ == nullptr) {
        hostHwnd_ = CreateWindowExW(
            exStyle,
            kHostClassName,
            L"DropWallpaperHost",
            style,
            rc.left,
            rc.top,
            w,
            h,
            parent,
            nullptr,
            instance_,
            this
        );
        if (hostHwnd_ == nullptr) {
            return false;
        }
    } else {
        SetWindowLongPtrW(hostHwnd_, GWL_STYLE, static_cast<LONG_PTR>(style));
        SetWindowLongPtrW(hostHwnd_, GWL_EXSTYLE, static_cast<LONG_PTR>(exStyle));
        SetParent(hostHwnd_, parent);
    }

    if (mode == DesktopParentMode::RaisedProgman24H2) {
        SetLayeredWindowAttributes(hostHwnd_, 0, 255, LWA_ALPHA);
    }

    parentHwnd_ = parent;
    mode_ = mode;
    width_ = static_cast<UINT>(w);
    height_ = static_cast<UINT>(h);

    SetWindowPos(
        hostHwnd_,
        insertAfter,
        rc.left,
        rc.top,
        w,
        h,
        SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED
    );

    return true;
}

RECT DesktopHost::ComputeTargetClientRect(HWND parent) const {
    MONITORINFO mi{};
    mi.cbSize = sizeof(mi);
    HMONITOR monitor = MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
    if (!GetMonitorInfoW(monitor, &mi)) {
        return RECT{0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)};
    }

    RECT rc = mi.rcMonitor;
    MapWindowPoints(nullptr, parent, reinterpret_cast<LPPOINT>(&rc), 2);
    return rc;
}

LRESULT CALLBACK DesktopHost::HostWndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    DesktopHost* self = reinterpret_cast<DesktopHost*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));

    if (msg == WM_NCCREATE) {
        auto* cs = reinterpret_cast<CREATESTRUCTW*>(lParam);
        self = static_cast<DesktopHost*>(cs->lpCreateParams);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(self));
        return TRUE;
    }

    switch (msg) {
        case WM_ERASEBKGND:
            return 1;
        case WM_PAINT: {
            PAINTSTRUCT ps{};
            BeginPaint(hwnd, &ps);
            EndPaint(hwnd, &ps);
            return 0;
        }
        case WM_NCHITTEST:
            return HTTRANSPARENT;
        case WM_MOUSEACTIVATE:
            return MA_NOACTIVATE;
        case WM_SIZE:
            if (self != nullptr) {
                const UINT newW = LOWORD(lParam);
                const UINT newH = HIWORD(lParam);
                if (newW > 0 && newH > 0 && (newW != self->width_ || newH != self->height_)) {
                    self->width_ = newW;
                    self->height_ = newH;
                    if (self->onResize_) {
                        self->onResize_(newW, newH);
                    }
                }
            }
            return 0;
        default:
            return DefWindowProcW(hwnd, msg, wParam, lParam);
    }
}

} // namespace drop
