#include "pause_monitor.h"
#include "desktop_host.h"

#include <dwmapi.h>
#include <wtsapi32.h>

#include <algorithm>
#include <cwchar>

namespace drop {

PauseMonitor* PauseMonitor::s_instance = nullptr;

namespace {

struct OcclusionEnumContext {
    HMONITOR primaryMonitor = nullptr;
    RECT monitorRect{};
    DWORD selfPid = 0;
    bool occluded = false;
};

bool IsWindowCloaked(HWND hwnd) {
    BOOL cloaked = FALSE;
    const HRESULT hr = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &cloaked, sizeof(cloaked));
    return SUCCEEDED(hr) && cloaked != FALSE;
}

RECT GetEffectiveWindowRect(HWND hwnd) {
    RECT rc{};
    if (FAILED(DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &rc, sizeof(rc)))) {
        GetWindowRect(hwnd, &rc);
    }
    return rc;
}

BOOL CALLBACK OcclusionEnumProc(HWND hwnd, LPARAM lParam) {
    auto* ctx = reinterpret_cast<OcclusionEnumContext*>(lParam);

    if (!IsWindowVisible(hwnd) || IsIconic(hwnd)) {
        return TRUE;
    }

    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid == ctx->selfPid) {
        return TRUE;
    }

    if (DesktopHost::IsDesktopShellWindow(hwnd)) {
        return TRUE;
    }

    const LONG_PTR exStyle = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    if ((exStyle & WS_EX_TOOLWINDOW) != 0) {
        return TRUE;
    }
    if ((exStyle & WS_EX_TRANSPARENT) != 0 && (exStyle & WS_EX_LAYERED) != 0) {
        return TRUE;
    }

    if (IsWindowCloaked(hwnd)) {
        return TRUE;
    }

    // Ignore invisible/empty-sized helper windows
    const RECT rc = GetEffectiveWindowRect(hwnd);
    if ((rc.right - rc.left) <= 0 || (rc.bottom - rc.top) <= 0) {
        return TRUE;
    }

    const HMONITOR winMon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL);
    if (winMon != ctx->primaryMonitor) {
        return TRUE;
    }

    if (IsZoomed(hwnd)) {
        ctx->occluded = true;
        return FALSE;
    }

    constexpr LONG kTolerance = 2;
    const bool coversMonitor =
        rc.left <= ctx->monitorRect.left + kTolerance &&
        rc.top <= ctx->monitorRect.top + kTolerance &&
        rc.right >= ctx->monitorRect.right - kTolerance &&
        rc.bottom >= ctx->monitorRect.bottom - kTolerance;

    if (coversMonitor) {
        // Guard against full-screen transparent Windows shell overlay classes
        wchar_t cls[64]{};
        if (GetClassNameW(hwnd, cls, static_cast<int>(std::size(cls))) > 0) {
            if (std::wcscmp(cls, L"Windows.UI.Core.CoreWindow") == 0 && GetForegroundWindow() != hwnd) {
                return TRUE;
            }
        }
        ctx->occluded = true;
        return FALSE;
    }

    return TRUE;
}

} // namespace

PauseMonitor::~PauseMonitor() {
    Shutdown();
}

bool PauseMonitor::Initialize(HWND controllerHwnd, PauseCallback onStateChanged) {
    controllerHwnd_ = controllerHwnd;
    onStateChanged_ = std::move(onStateChanged);
    s_instance = this;

    if (WTSRegisterSessionNotification(controllerHwnd_, NOTIFY_FOR_THIS_SESSION)) {
        wtsRegistered_ = true;
    } else {
        OutputDebugStringW(L"[PauseMonitor] WTSRegisterSessionNotification failed.\n");
    }

    foregroundHook_ = SetWinEventHook(
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_FOREGROUND,
        nullptr,
        WinEventProc,
        0,
        0,
        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS
    );

    locationHook_ = SetWinEventHook(
        EVENT_OBJECT_LOCATIONCHANGE,
        EVENT_OBJECT_LOCATIONCHANGE,
        nullptr,
        WinEventProc,
        0,
        0,
        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS
    );

    SetTimer(controllerHwnd_, kOcclusionTimerId, 500, nullptr);
    EvaluateAll();
    return true;
}

void PauseMonitor::Shutdown() {
    if (controllerHwnd_ != nullptr) {
        KillTimer(controllerHwnd_, kOcclusionTimerId);
        if (wtsRegistered_) {
            WTSUnRegisterSessionNotification(controllerHwnd_);
            wtsRegistered_ = false;
        }
    }

    if (foregroundHook_ != nullptr) {
        UnhookWinEvent(foregroundHook_);
        foregroundHook_ = nullptr;
    }
    if (locationHook_ != nullptr) {
        UnhookWinEvent(locationHook_);
        locationHook_ = nullptr;
    }

    if (s_instance == this) {
        s_instance = nullptr;
    }
    controllerHwnd_ = nullptr;
}

void PauseMonitor::SetManualPaused(bool paused) {
    SetFlag(PauseFlags::Manual, paused);
}

void PauseMonitor::SetPauseOnBatteryEnabled(bool enabled) {
    pauseOnBatteryEnabled_ = enabled;
    EvaluateBattery();
}

void PauseMonitor::SetPauseOnFullscreenEnabled(bool enabled) {
    pauseOnFullscreenEnabled_ = enabled;
    EvaluateOcclusion();
}

void PauseMonitor::OnTimer(UINT_PTR timerId) {
    if (timerId == kOcclusionTimerId) {
        EvaluateOcclusion();
    }
}

void PauseMonitor::OnSessionChange(WPARAM wParam) {
    if (wParam == WTS_SESSION_LOCK) {
        SetFlag(PauseFlags::SessionLocked, true);
    } else if (wParam == WTS_SESSION_UNLOCK) {
        SetFlag(PauseFlags::SessionLocked, false);
        EvaluateAll();
    }
}

void PauseMonitor::OnPowerBroadcast(WPARAM wParam) {
    if (wParam == PBT_APMPOWERSTATUSCHANGE) {
        EvaluateBattery();
    } else if (wParam == PBT_APMSUSPEND) {
        SetFlag(PauseFlags::SessionLocked, true);
    } else if (wParam == PBT_APMRESUMEAUTOMATIC || wParam == PBT_APMRESUMESUSPEND) {
        SetFlag(PauseFlags::SessionLocked, false);
        EvaluateAll();
    }
}

void PauseMonitor::EvaluateAll() {
    EvaluateBattery();
    EvaluateOcclusion();
}

void CALLBACK PauseMonitor::WinEventProc(
    HWINEVENTHOOK hook,
    DWORD event,
    HWND hwnd,
    LONG idObject,
    LONG idChild,
    DWORD idEventThread,
    DWORD eventTime
) {
    (void)hook;
    (void)hwnd;
    (void)idEventThread;
    (void)eventTime;

    if (s_instance == nullptr) {
        return;
    }

    if (event == EVENT_SYSTEM_FOREGROUND ||
        (event == EVENT_OBJECT_LOCATIONCHANGE && idObject == OBJID_WINDOW && idChild == CHILDID_SELF)) {
        s_instance->EvaluateOcclusion();
    }
}

void PauseMonitor::SetFlag(PauseFlags flag, bool active) {
    const uint32_t bit = static_cast<uint32_t>(flag);
    const uint32_t nextFlags = active ? (flags_ | bit) : (flags_ & ~bit);

    if (nextFlags == flags_) {
        return;
    }

    flags_ = nextFlags;
    const bool nowPaused = (flags_ != 0);
    if (nowPaused != lastPaused_) {
        lastPaused_ = nowPaused;
        if (onStateChanged_) {
            onStateChanged_(nowPaused, flags_);
        }
    }
}

bool PauseMonitor::HasFlag(PauseFlags flag) const {
    return (flags_ & static_cast<uint32_t>(flag)) != 0;
}

void PauseMonitor::EvaluateOcclusion() {
    if (!pauseOnFullscreenEnabled_) {
        SetFlag(PauseFlags::FullscreenOrMaximized, false);
        return;
    }

    HMONITOR primaryMon = MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
    MONITORINFO mi{};
    mi.cbSize = sizeof(mi);
    if (!GetMonitorInfoW(primaryMon, &mi)) {
        return;
    }

    OcclusionEnumContext ctx{};
    ctx.primaryMonitor = primaryMon;
    ctx.monitorRect = mi.rcMonitor;
    ctx.selfPid = GetCurrentProcessId();
    ctx.occluded = false;

    EnumWindows(OcclusionEnumProc, reinterpret_cast<LPARAM>(&ctx));
    SetFlag(PauseFlags::FullscreenOrMaximized, ctx.occluded);
}

void PauseMonitor::EvaluateBattery() {
    if (!pauseOnBatteryEnabled_) {
        SetFlag(PauseFlags::Battery, false);
        return;
    }

    SYSTEM_POWER_STATUS sps{};
    if (!GetSystemPowerStatus(&sps)) {
        return;
    }

    const bool hasBattery = (sps.BatteryFlag & 128) == 0 && sps.BatteryFlag != 255;
    const bool onBattery = hasBattery && (sps.ACLineStatus == 0);
    SetFlag(PauseFlags::Battery, onBattery);
}

} // namespace drop
