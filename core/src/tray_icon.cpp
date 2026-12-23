#include "tray_icon.h"

#include <psapi.h>
#include <shellapi.h>

#include <cstdio>
#include <cstring>

namespace drop {

namespace {

constexpr UINT kTrayIconId = 1;

} // namespace

TrayIcon::~TrayIcon() {
    Shutdown();
}

bool TrayIcon::Initialize(HWND ownerHwnd, CommandCallback onCommand) {
    ownerHwnd_ = ownerHwnd;
    onCommand_ = std::move(onCommand);
    icon_ = CreateDropTrayIcon();
    return Recreate();
}

void TrayIcon::Shutdown() {
    if (added_ && ownerHwnd_ != nullptr) {
        NOTIFYICONDATAW nid{};
        nid.cbSize = sizeof(nid);
        nid.hWnd = ownerHwnd_;
        nid.uID = kTrayIconId;
        Shell_NotifyIconW(NIM_DELETE, &nid);
        added_ = false;
    }

    if (icon_ != nullptr) {
        DestroyIcon(icon_);
        icon_ = nullptr;
    }

    ownerHwnd_ = nullptr;
}

bool TrayIcon::Recreate() {
    if (ownerHwnd_ == nullptr) {
        return false;
    }

    NOTIFYICONDATAW nid{};
    nid.cbSize = sizeof(nid);
    nid.hWnd = ownerHwnd_;
    nid.uID = kTrayIconId;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = kTrayCallbackMessage;
    nid.hIcon = icon_;
    std::swprintf(nid.szTip, std::size(nid.szTip), L"Drop — Live Wallpapers");

    if (!Shell_NotifyIconW(NIM_ADD, &nid)) {
        OutputDebugStringW(L"[TrayIcon] Shell_NotifyIconW(NIM_ADD) failed.\n");
        added_ = false;
        return false;
    }

    added_ = true;
    RefreshTooltip();
    return true;
}

void TrayIcon::UpdateState(const TrayState& state) {
    state_ = state;
    RefreshTooltip();
}

void TrayIcon::ShowInfoBalloon(const wchar_t* title, const wchar_t* message) {
    if (!added_ || ownerHwnd_ == nullptr) {
        return;
    }

    NOTIFYICONDATAW nid{};
    nid.cbSize = sizeof(nid);
    nid.hWnd = ownerHwnd_;
    nid.uID = kTrayIconId;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_NONE | NIIF_NOSOUND;
    wcsncpy_s(nid.szInfoTitle, std::size(nid.szInfoTitle), title, _TRUNCATE);
    wcsncpy_s(nid.szInfo, std::size(nid.szInfo), message, _TRUNCATE);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

void TrayIcon::HandleTrayMessage(LPARAM lParam) {
    const UINT evt = LOWORD(lParam);
    if (evt == WM_RBUTTONUP || evt == WM_CONTEXTMENU) {
        ShowContextMenu();
    } else if (evt == WM_LBUTTONDBLCLK) {
        if (onCommand_) {
            onCommand_(Command::OpenStudio);
        }
    }
}

bool TrayIcon::HandleMenuCommand(WORD cmdId) {
    switch (static_cast<Command>(cmdId)) {
        case Command::TogglePause:
        case Command::ToggleLockWidgets:
        case Command::TogglePauseOnBattery:
        case Command::OpenStudio:
        case Command::Quit:
            if (onCommand_) {
                onCommand_(static_cast<Command>(cmdId));
            }
            return true;
        default:
            return false;
    }
}

double TrayIcon::GetWorkingSetMb() {
    PROCESS_MEMORY_COUNTERS_EX pmc{};
    pmc.cb = sizeof(pmc);
    if (!GetProcessMemoryInfo(GetCurrentProcess(), reinterpret_cast<PROCESS_MEMORY_COUNTERS*>(&pmc), sizeof(pmc))) {
        return 0.0;
    }
    return static_cast<double>(pmc.WorkingSetSize) / (1024.0 * 1024.0);
}

HICON TrayIcon::CreateDropTrayIcon() {
    constexpr int kSize = 32;
    BITMAPV5HEADER bi{};
    bi.bV5Size = sizeof(bi);
    bi.bV5Width = kSize;
    bi.bV5Height = -kSize;
    bi.bV5Planes = 1;
    bi.bV5BitCount = 32;
    bi.bV5Compression = BI_BITFIELDS;
    bi.bV5RedMask = 0x00FF0000;
    bi.bV5GreenMask = 0x0000FF00;
    bi.bV5BlueMask = 0x000000FF;
    bi.bV5AlphaMask = 0xFF000000;

    void* bits = nullptr;
    HDC screenDc = GetDC(nullptr);
    HBITMAP colorBmp = CreateDIBSection(
        screenDc,
        reinterpret_cast<const BITMAPINFO*>(&bi),
        DIB_RGB_COLORS,
        &bits,
        nullptr,
        0
    );
    ReleaseDC(nullptr, screenDc);

    if (colorBmp == nullptr || bits == nullptr) {
        if (colorBmp != nullptr) {
            DeleteObject(colorBmp);
        }
        return LoadIconW(nullptr, IDI_APPLICATION);
    }

    auto* pixels = static_cast<UINT32*>(bits);
    for (int y = 0; y < kSize; ++y) {
        for (int x = 0; x < kSize; ++x) {
            UINT32 px = 0x00000000; // Transparent
            const bool inOuter = (x >= 3 && x <= 28 && y >= 3 && y <= 28);
            const bool onOuterBorder = inOuter && (x <= 4 || x >= 27 || y <= 4 || y >= 27);
            const bool inInnerMark = (x >= 11 && x <= 20 && y >= 11 && y <= 20);

            if (onOuterBorder || inInnerMark) {
                px = 0xFFFFFFFF; // Pure white square mark
            } else if (inOuter) {
                px = 0xFF0D0D0F; // Obsidian fill
            }
            pixels[y * kSize + x] = px;
        }
    }

    HBITMAP maskBmp = CreateBitmap(kSize, kSize, 1, 1, nullptr);
    ICONINFO ii{};
    ii.fIcon = TRUE;
    ii.hbmMask = maskBmp;
    ii.hbmColor = colorBmp;

    HICON icon = CreateIconIndirect(&ii);
    DeleteObject(colorBmp);
    if (maskBmp != nullptr) {
        DeleteObject(maskBmp);
    }

    return icon != nullptr ? icon : LoadIconW(nullptr, IDI_APPLICATION);
}

void TrayIcon::ShowContextMenu() {
    if (ownerHwnd_ == nullptr) {
        return;
    }

    HMENU menu = CreatePopupMenu();
    if (menu == nullptr) {
        return;
    }

    const double ramMb = GetWorkingSetMb();
    wchar_t statusLine[96]{};
    std::swprintf(
        statusLine,
        std::size(statusLine),
        L"Drop  ·  %ls  ·  %.0f MB",
        state_.paused ? L"Paused (0% GPU)" : L"Active",
        ramMb
    );
    AppendMenuW(menu, MF_STRING | MF_DISABLED | MF_GRAYED, 0, statusLine);
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);

    AppendMenuW(
        menu,
        MF_STRING,
        static_cast<UINT_PTR>(Command::TogglePause),
        state_.manualPaused ? L"Resume Wallpaper" : L"Pause Wallpaper"
    );

    AppendMenuW(
        menu,
        MF_STRING | (state_.widgetsLocked ? MF_CHECKED : MF_UNCHECKED),
        static_cast<UINT_PTR>(Command::ToggleLockWidgets),
        L"Lock Widgets"
    );

    AppendMenuW(
        menu,
        MF_STRING | (state_.pauseOnBattery ? MF_CHECKED : MF_UNCHECKED),
        static_cast<UINT_PTR>(Command::TogglePauseOnBattery),
        L"Pause on Battery"
    );

    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, static_cast<UINT_PTR>(Command::OpenStudio), L"Open Studio");
    AppendMenuW(menu, MF_STRING, static_cast<UINT_PTR>(Command::Quit), L"Quit");

    POINT pt{};
    GetCursorPos(&pt);

    SetForegroundWindow(ownerHwnd_);
    TrackPopupMenuEx(menu, TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_LEFTBUTTON, pt.x, pt.y, ownerHwnd_, nullptr);
    PostMessageW(ownerHwnd_, WM_NULL, 0, 0);
    DestroyMenu(menu);
}

void TrayIcon::RefreshTooltip() {
    if (!added_ || ownerHwnd_ == nullptr) {
        return;
    }

    NOTIFYICONDATAW nid{};
    nid.cbSize = sizeof(nid);
    nid.hWnd = ownerHwnd_;
    nid.uID = kTrayIconId;
    nid.uFlags = NIF_TIP;

    const double ramMb = state_.workingSetMb > 0.0 ? state_.workingSetMb : GetWorkingSetMb();
    std::swprintf(
        nid.szTip,
        std::size(nid.szTip),
        L"Drop — %ls (%.0f MB)",
        state_.paused ? L"Paused (0% GPU)" : L"Active",
        ramMb
    );

    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

} // namespace drop
