#pragma once

#include <windows.h>

#include <cstdint>
#include <functional>

namespace drop {

enum class PauseFlags : uint32_t {
    None                  = 0,
    Manual                = 1u << 0,
    FullscreenOrMaximized = 1u << 1,
    Battery               = 1u << 2,
    SessionLocked         = 1u << 3
};

inline constexpr PauseFlags operator|(PauseFlags a, PauseFlags b) {
    return static_cast<PauseFlags>(static_cast<uint32_t>(a) | static_cast<uint32_t>(b));
}

inline constexpr PauseFlags operator&(PauseFlags a, PauseFlags b) {
    return static_cast<PauseFlags>(static_cast<uint32_t>(a) & static_cast<uint32_t>(b));
}

class PauseMonitor {
public:
    static constexpr UINT_PTR kOcclusionTimerId = 1001;
    using PauseCallback = std::function<void(bool shouldPause, uint32_t flags)>;

    PauseMonitor() = default;
    ~PauseMonitor();

    PauseMonitor(const PauseMonitor&) = delete;
    PauseMonitor& operator=(const PauseMonitor&) = delete;

    bool Initialize(HWND controllerHwnd, PauseCallback onStateChanged);
    void Shutdown();

    void SetManualPaused(bool paused);
    void SetPauseOnBatteryEnabled(bool enabled);
    void SetPauseOnFullscreenEnabled(bool enabled);

    bool IsManualPaused() const { return HasFlag(PauseFlags::Manual); }
    bool IsPauseOnBatteryEnabled() const { return pauseOnBatteryEnabled_; }
    bool IsPauseOnFullscreenEnabled() const { return pauseOnFullscreenEnabled_; }
    bool IsPaused() const { return flags_ != 0; }
    uint32_t Flags() const { return flags_; }

    void OnTimer(UINT_PTR timerId);
    void OnSessionChange(WPARAM wParam);
    void OnPowerBroadcast(WPARAM wParam);
    void EvaluateAll();

private:
    static void CALLBACK WinEventProc(
        HWINEVENTHOOK hook,
        DWORD event,
        HWND hwnd,
        LONG idObject,
        LONG idChild,
        DWORD idEventThread,
        DWORD eventTime
    );

    void SetFlag(PauseFlags flag, bool active);
    bool HasFlag(PauseFlags flag) const;
    void EvaluateOcclusion();
    void EvaluateBattery();

    static PauseMonitor* s_instance;

    HWND controllerHwnd_ = nullptr;
    HWINEVENTHOOK foregroundHook_ = nullptr;
    HWINEVENTHOOK locationHook_ = nullptr;
    PauseCallback onStateChanged_;

    uint32_t flags_ = 0;
    bool lastPaused_ = false;
    bool pauseOnBatteryEnabled_ = true;
    bool pauseOnFullscreenEnabled_ = true;
    bool wtsRegistered_ = false;
};

} // namespace drop
