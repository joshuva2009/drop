#include "desktop_host.h"
#include "pause_monitor.h"
#include "tray_icon.h"
#include "video_engine.h"

#include <windows.h>
#include <mfapi.h>
#include <objbase.h>
#include <shellapi.h>

#include <cstdio>
#include <string>
#include <vector>

namespace {

constexpr wchar_t kMutexName[] = L"Local\\DropCoreSingleInstance";
constexpr wchar_t kControllerClassName[] = L"DropCoreControllerWindow";
constexpr UINT_PTR kWatchdogTimerId = 2001;

struct AppContext {
    HINSTANCE instance = nullptr;
    HWND controllerHwnd = nullptr;
    UINT taskbarCreatedMsg = 0;

    wchar_t originalWallpaper[MAX_PATH]{};
    bool hasOriginalWallpaper = false;
    bool silentMode = false;
    bool widgetsLocked = false;
    std::wstring cliVideoPath;

    drop::DesktopHost desktopHost;
    drop::VideoEngine videoEngine;
    drop::PauseMonitor pauseMonitor;
    drop::TrayIcon trayIcon;
};

void SnapshotOriginalWallpaper(AppContext& app) {
    if (SystemParametersInfoW(SPI_GETDESKWALLPAPER, MAX_PATH, app.originalWallpaper, 0)) {
        app.hasOriginalWallpaper = true;
    }
}

void RestoreOriginalWallpaper(const AppContext& app) {
    if (app.hasOriginalWallpaper) {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            const_cast<wchar_t*>(app.originalWallpaper),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE
        );
    }
}

void SyncTrayState(AppContext& app) {
    drop::TrayState state{};
    state.paused = app.pauseMonitor.IsPaused();
    state.manualPaused = app.pauseMonitor.IsManualPaused();
    state.widgetsLocked = app.widgetsLocked;
    state.pauseOnBattery = app.pauseMonitor.IsPauseOnBatteryEnabled();
    state.workingSetMb = drop::TrayIcon::GetWorkingSetMb();
    app.trayIcon.UpdateState(state);
}

void LaunchStudioOrNotify(AppContext& app) {
    wchar_t exePath[MAX_PATH]{};
    if (GetModuleFileNameW(nullptr, exePath, MAX_PATH) > 0) {
        std::wstring dir(exePath);
        const size_t slash = dir.find_last_of(L"\\/");
        if (slash != std::wstring::npos) {
            std::wstring studioPath = dir.substr(0, slash + 1) + L"drop_studio.exe";
            if (GetFileAttributesW(studioPath.c_str()) != INVALID_FILE_ATTRIBUTES) {
                ShellExecuteW(nullptr, L"open", studioPath.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
                return;
            }
        }
    }

    app.trayIcon.ShowInfoBalloon(
        L"Drop Studio",
        L"drop_studio.exe is not installed in this folder yet (Phase 3)."
    );
}

void ParseCommandLine(AppContext& app) {
    int argc = 0;
    LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (argv == nullptr) {
        return;
    }

    for (int i = 1; i < argc; ++i) {
        const std::wstring arg(argv[i]);
        if (arg == L"--silent") {
            app.silentMode = true;
        } else if (!arg.empty() && arg[0] != L'-' && app.cliVideoPath.empty()) {
            app.cliVideoPath = arg;
        }
    }

    LocalFree(argv);
}

LRESULT CALLBACK ControllerWndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) {
    auto* app = reinterpret_cast<AppContext*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));

    if (msg == WM_NCCREATE) {
        auto* cs = reinterpret_cast<CREATESTRUCTW*>(lParam);
        app = static_cast<AppContext*>(cs->lpCreateParams);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(app));
        return TRUE;
    }

    if (app == nullptr) {
        return DefWindowProcW(hwnd, msg, wParam, lParam);
    }

    if (app->taskbarCreatedMsg != 0 && msg == app->taskbarCreatedMsg) {
        OutputDebugStringW(L"[DropCore] TaskbarCreated received; recreating tray & reattaching wallpaper.\n");
        app->trayIcon.Recreate();
        if (app->desktopHost.Reattach()) {
            app->videoEngine.RebindHostWindow(
                app->desktopHost.Hwnd(),
                app->desktopHost.Width(),
                app->desktopHost.Height()
            );
        }
        SyncTrayState(*app);
        return 0;
    }

    switch (msg) {
        case drop::VideoEngine::kMediaEventMessage:
            app->videoEngine.HandleMediaEventMessage(wParam, lParam);
            return 0;

        case drop::TrayIcon::kTrayCallbackMessage:
            app->trayIcon.HandleTrayMessage(lParam);
            return 0;

        case WM_COMMAND:
            if (app->trayIcon.HandleMenuCommand(LOWORD(wParam))) {
                return 0;
            }
            break;

        case WM_TIMER:
            if (wParam == drop::PauseMonitor::kOcclusionTimerId) {
                app->pauseMonitor.OnTimer(wParam);
                return 0;
            }
            if (wParam == kWatchdogTimerId) {
                if (!IsWindow(app->desktopHost.Hwnd()) || !IsWindow(app->desktopHost.ParentHwnd())) {
                    if (app->desktopHost.Reattach()) {
                        app->videoEngine.RebindHostWindow(
                            app->desktopHost.Hwnd(),
                            app->desktopHost.Width(),
                            app->desktopHost.Height()
                        );
                    }
                }
                SyncTrayState(*app);
                return 0;
            }
            break;

        case WM_DISPLAYCHANGE:
        case WM_DPICHANGED:
            app->desktopHost.UpdateLayout();
            app->pauseMonitor.EvaluateAll();
            return 0;

        case WM_WTSSESSION_CHANGE:
            app->pauseMonitor.OnSessionChange(wParam);
            return 0;

        case WM_POWERBROADCAST:
            app->pauseMonitor.OnPowerBroadcast(wParam);
            if (wParam == PBT_APMRESUMEAUTOMATIC || wParam == PBT_APMRESUMESUSPEND) {
                if (app->desktopHost.Reattach()) {
                    app->videoEngine.RebindHostWindow(
                        app->desktopHost.Hwnd(),
                        app->desktopHost.Width(),
                        app->desktopHost.Height()
                    );
                }
            }
            return TRUE;

        case WM_CLOSE:
            DestroyWindow(hwnd);
            return 0;

        case WM_DESTROY:
            KillTimer(hwnd, kWatchdogTimerId);
            PostQuitMessage(0);
            return 0;

        default:
            break;
    }

    return DefWindowProcW(hwnd, msg, wParam, lParam);
}

} // namespace

int WINAPI wWinMain(HINSTANCE hInstance, HINSTANCE hPrevInstance, PWSTR pCmdLine, int nCmdShow) {
    (void)hPrevInstance;
    (void)pCmdLine;
    (void)nCmdShow;

    HANDLE singleInstanceMutex = CreateMutexW(nullptr, TRUE, kMutexName);
    if (singleInstanceMutex == nullptr) {
        return 1;
    }
    if (GetLastError() == ERROR_ALREADY_EXISTS) {
        CloseHandle(singleInstanceMutex);
        return 0;
    }

    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

    const HRESULT comHr = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    if (FAILED(comHr)) {
        CloseHandle(singleInstanceMutex);
        return 1;
    }

    const HRESULT mfHr = MFStartup(MF_VERSION);
    if (FAILED(mfHr)) {
        CoUninitialize();
        CloseHandle(singleInstanceMutex);
        return 1;
    }

    AppContext app{};
    app.instance = hInstance;
    app.taskbarCreatedMsg = RegisterWindowMessageW(L"TaskbarCreated");

    SnapshotOriginalWallpaper(app);
    ParseCommandLine(app);

    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.lpfnWndProc = ControllerWndProc;
    wc.hInstance = hInstance;
    wc.lpszClassName = kControllerClassName;
    if (RegisterClassExW(&wc) == 0) {
        MFShutdown();
        CoUninitialize();
        CloseHandle(singleInstanceMutex);
        return 1;
    }

    // Hidden top-level window (not HWND_MESSAGE) so TaskbarCreated, WM_DISPLAYCHANGE,
    // and WM_POWERBROADCAST broadcasts are reliably delivered.
    app.controllerHwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        kControllerClassName,
        L"DropCoreController",
        WS_OVERLAPPED,
        0,
        0,
        0,
        0,
        nullptr,
        nullptr,
        hInstance,
        &app
    );

    if (app.controllerHwnd == nullptr) {
        UnregisterClassW(kControllerClassName, hInstance);
        MFShutdown();
        CoUninitialize();
        CloseHandle(singleInstanceMutex);
        return 1;
    }

    if (!app.desktopHost.Initialize(hInstance, [&app](UINT w, UINT h) {
            app.videoEngine.Resize(w, h);
        })) {
        OutputDebugStringW(L"[DropCore] DesktopHost initialization failed.\n");
    }

    if (app.desktopHost.Hwnd() != nullptr) {
        if (!app.videoEngine.Initialize(
                app.controllerHwnd,
                app.desktopHost.Hwnd(),
                app.desktopHost.Width(),
                app.desktopHost.Height())) {
            OutputDebugStringW(L"[DropCore] VideoEngine initialization failed.\n");
        }
    }

    app.pauseMonitor.Initialize(app.controllerHwnd, [&app](bool shouldPause, uint32_t flags) {
        (void)flags;
        if (shouldPause) {
            app.videoEngine.Pause();
        } else {
            app.videoEngine.Resume();
        }
        SyncTrayState(app);
    });

    app.trayIcon.Initialize(app.controllerHwnd, [&app](drop::TrayIcon::Command cmd) {
        switch (cmd) {
            case drop::TrayIcon::Command::TogglePause:
                app.pauseMonitor.SetManualPaused(!app.pauseMonitor.IsManualPaused());
                SyncTrayState(app);
                break;
            case drop::TrayIcon::Command::ToggleLockWidgets:
                app.widgetsLocked = !app.widgetsLocked;
                SyncTrayState(app);
                break;
            case drop::TrayIcon::Command::TogglePauseOnBattery:
                app.pauseMonitor.SetPauseOnBatteryEnabled(!app.pauseMonitor.IsPauseOnBatteryEnabled());
                SyncTrayState(app);
                break;
            case drop::TrayIcon::Command::OpenStudio:
                LaunchStudioOrNotify(app);
                break;
            case drop::TrayIcon::Command::Quit:
                PostMessageW(app.controllerHwnd, WM_CLOSE, 0, 0);
                break;
        }
    });

    if (!app.cliVideoPath.empty()) {
        app.videoEngine.LoadVideo(app.cliVideoPath);
    }

    SyncTrayState(app);
    SetTimer(app.controllerHwnd, kWatchdogTimerId, 2000, nullptr);

    MSG msg{};
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    app.trayIcon.Shutdown();
    app.pauseMonitor.Shutdown();
    app.videoEngine.Shutdown();
    app.desktopHost.Shutdown();
    RestoreOriginalWallpaper(app);

    UnregisterClassW(kControllerClassName, hInstance);
    MFShutdown();
    CoUninitialize();
    CloseHandle(singleInstanceMutex);
    return 0;
}
