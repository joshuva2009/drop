#pragma once

#include <windows.h>

#include <functional>
#include <string>

namespace drop {

struct TrayState {
    bool paused = false;
    bool manualPaused = false;
    bool widgetsLocked = false;
    bool pauseOnBattery = true;
    double workingSetMb = 0.0;
};

class TrayIcon {
public:
    static constexpr UINT kTrayCallbackMessage = WM_APP + 102;

    enum class Command : UINT {
        TogglePause = 40001,
        ToggleLockWidgets = 40002,
        TogglePauseOnBattery = 40003,
        OpenStudio = 40004,
        Quit = 40005
    };

    using CommandCallback = std::function<void(Command)>;

    TrayIcon() = default;
    ~TrayIcon();

    TrayIcon(const TrayIcon&) = delete;
    TrayIcon& operator=(const TrayIcon&) = delete;

    bool Initialize(HWND ownerHwnd, CommandCallback onCommand);
    void Shutdown();

    bool Recreate();
    void UpdateState(const TrayState& state);
    void ShowInfoBalloon(const wchar_t* title, const wchar_t* message);

    void HandleTrayMessage(LPARAM lParam);
    bool HandleMenuCommand(WORD cmdId);

    static double GetWorkingSetMb();

private:
    HICON CreateDropTrayIcon();
    void ShowContextMenu();
    void RefreshTooltip();

    HWND ownerHwnd_ = nullptr;
    HICON icon_ = nullptr;
    bool added_ = false;
    TrayState state_{};
    CommandCallback onCommand_;
};

} // namespace drop
