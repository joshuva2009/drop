#pragma once

#include <windows.h>
#include <functional>

namespace drop {

enum class DesktopParentMode {
    None = 0,
    RaisedProgman24H2,
    ClassicWorkerW
};

class DesktopHost {
public:
    using ResizeCallback = std::function<void(UINT width, UINT height)>;

    DesktopHost() = default;
    ~DesktopHost();

    DesktopHost(const DesktopHost&) = delete;
    DesktopHost& operator=(const DesktopHost&) = delete;

    bool Initialize(HINSTANCE instance, ResizeCallback onResize);
    void Shutdown();

    bool Reattach();
    void UpdateLayout();

    HWND Hwnd() const { return hostHwnd_; }
    HWND ParentHwnd() const { return parentHwnd_; }
    DesktopParentMode Mode() const { return mode_; }
    UINT Width() const { return width_; }
    UINT Height() const { return height_; }
    HMONITOR TargetMonitor() const { return targetMonitor_; }

    static bool IsDesktopShellWindow(HWND hwnd);

private:
    static LRESULT CALLBACK HostWndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam);

    bool ResolveDesktopParent(HWND& outParent, HWND& outInsertAfter, DesktopParentMode& outMode);
    bool CreateOrReparentHost(HWND parent, HWND insertAfter, DesktopParentMode mode);
    RECT ComputeTargetClientRect(HWND parent) const;

    HINSTANCE instance_ = nullptr;
    HWND hostHwnd_ = nullptr;
    HWND parentHwnd_ = nullptr;
    HMONITOR targetMonitor_ = nullptr;
    DesktopParentMode mode_ = DesktopParentMode::None;
    UINT width_ = 0;
    UINT height_ = 0;
    ResizeCallback onResize_;
    bool classRegistered_ = false;
};

} // namespace drop
