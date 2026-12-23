#include <windows.h>
#include <ocidl.h>
#include <oaidl.h>
#include <oleauto.h>
#include <xamlOM.h>
#include <wrl/client.h>

#ifdef GetCurrentTime
#undef GetCurrentTime
#endif

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.UI.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Shapes.h>

#include <atomic>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <mutex>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

using Microsoft::WRL::ComPtr;
namespace Wux = winrt::Windows::UI::Xaml;
namespace WuxControls = winrt::Windows::UI::Xaml::Controls;
namespace WuxCore = winrt::Windows::UI::Core;
namespace WuxMedia = winrt::Windows::UI::Xaml::Media;
namespace WuxShapes = winrt::Windows::UI::Xaml::Shapes;

namespace {

thread_local bool tls_applying = false;

// {7B8A9C10-4D2E-4F11-9A22-8C11D0B02026}
constexpr CLSID CLSID_DropTbTap = {
    0x7b8a9c10, 0x4d2e, 0x4f11, { 0x9a, 0x22, 0x8c, 0x11, 0xd0, 0xb0, 0x20, 0x26 }
};

constexpr wchar_t SHARED_MAP_NAME[] = L"Local\\DropTbTapShared_v9";
constexpr wchar_t MSG_WINDOW_CLASS[] = L"DropTbTapMessageWindow";
constexpr wchar_t SHELL_PROP_HWND[] = L"DropTbTapMsgHwnd";
constexpr wchar_t SHELL_PROP_VER[] = L"DropTbTapVer";
constexpr ULONG_PTR DROP_TAP_VERSION = 9;
constexpr uint32_t SHARED_MAGIC = 0x44544231u; // 'DTB1'

constexpr UINT WM_TAP_APPLY = WM_APP + 10;
constexpr UINT WM_TAP_RESTORE = WM_APP + 11;
constexpr UINT_PTR TIMER_RETRY_DOCK = 42;

#pragma pack(push, 4)
struct DropTbTapShared {
    uint32_t magic;
    uint32_t seq;
    uint64_t tap_hwnd;
    uint32_t active;
    uint32_t clear_bg;
    uint32_t custom_fill;
    uint32_t fill_argb;
    uint32_t hide_border;
    uint32_t stroke_argb;
    uint32_t apply_count;
    uint32_t rounded_active;
    uint32_t corner_radius;
    uint32_t margin_x;
    uint32_t margin_top;
    uint32_t margin_bottom;
    uint32_t pill_border_argb;
    uint32_t brush_kind;   // 0=default/restore, 1=clear, 2=solid, 3=acrylic
    uint32_t rounded_mode; // 0=full bar pill, 1=compact dock around icons
    uint32_t owner_pid;
};
#pragma pack(pop)

std::atomic<LONG> g_moduleObjects{ 0 };
HINSTANCE g_hInstance = nullptr;

void LogHr(const wchar_t* prefix, HRESULT hr) noexcept {
    wchar_t buf[256];
    swprintf_s(buf, L"[drop_tb_tap] %ls hr=0x%08X\n", prefix, static_cast<unsigned int>(hr));
    ::OutputDebugStringW(buf);
}

void AppendTapLog(const char* line) noexcept {
    static std::mutex s_logMutex;
    static int s_linesWritten = 0;
    std::lock_guard<std::mutex> lock(s_logMutex);
    if (s_linesWritten >= 220) {
        return;
    }
    wchar_t localApp[MAX_PATH] = {};
    DWORD len = ::GetEnvironmentVariableW(L"LOCALAPPDATA", localApp, MAX_PATH);
    if (len == 0 || len >= MAX_PATH) {
        return;
    }
    std::wstring dir = std::wstring(localApp) + L"\\Drop\\logs";
    ::CreateDirectoryW((std::wstring(localApp) + L"\\Drop").c_str(), nullptr);
    ::CreateDirectoryW(dir.c_str(), nullptr);
    std::wstring path = dir + L"\\tb_tap.log";

    FILE* fp = nullptr;
    const wchar_t* mode = (s_linesWritten == 0) ? L"w" : L"a";
    if (_wfopen_s(&fp, path.c_str(), mode) == 0 && fp) {
        std::fputs(line, fp);
        std::fputc('\n', fp);
        std::fclose(fp);
        ++s_linesWritten;
    }
}

std::string WideToUtf8(const wchar_t* ws) {
    if (!ws || !*ws) {
        return {};
    }
    int bytes = ::WideCharToMultiByte(CP_UTF8, 0, ws, -1, nullptr, 0, nullptr, nullptr);
    if (bytes <= 1) {
        return {};
    }
    std::string out(static_cast<size_t>(bytes - 1), '\0');
    ::WideCharToMultiByte(CP_UTF8, 0, ws, -1, out.data(), bytes, nullptr, nullptr);
    return out;
}

winrt::Windows::UI::Color ArgbToColor(uint32_t argb) noexcept {
    winrt::Windows::UI::Color c{};
    c.A = static_cast<uint8_t>((argb >> 24) & 0xFFu);
    c.R = static_cast<uint8_t>((argb >> 16) & 0xFFu);
    c.G = static_cast<uint8_t>((argb >> 8) & 0xFFu);
    c.B = static_cast<uint8_t>(argb & 0xFFu);
    return c;
}

class DropVisualTreeWatcher final : public IObjectWithSite, public IVisualTreeServiceCallback2 {
public:
    DropVisualTreeWatcher() noexcept {
        g_moduleObjects.fetch_add(1, std::memory_order_relaxed);
    }

    ~DropVisualTreeWatcher() noexcept {
        Teardown();
        g_moduleObjects.fetch_sub(1, std::memory_order_relaxed);
    }

    // IUnknown
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) noexcept override {
        if (!ppv) {
            return E_POINTER;
        }
        *ppv = nullptr;
        if (riid == IID_IUnknown || riid == IID_IObjectWithSite) {
            *ppv = static_cast<IObjectWithSite*>(this);
        } else if (riid == __uuidof(IVisualTreeServiceCallback) ||
                   riid == __uuidof(IVisualTreeServiceCallback2)) {
            *ppv = static_cast<IVisualTreeServiceCallback2*>(this);
        } else {
            return E_NOINTERFACE;
        }
        AddRef();
        return S_OK;
    }

    ULONG STDMETHODCALLTYPE AddRef() noexcept override {
        return static_cast<ULONG>(::InterlockedIncrement(&m_refCount));
    }

    ULONG STDMETHODCALLTYPE Release() noexcept override {
        LONG c = ::InterlockedDecrement(&m_refCount);
        if (c == 0) {
            delete this;
            return 0;
        }
        return static_cast<ULONG>(c);
    }

    // IObjectWithSite
    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* pUnkSite) noexcept override {
        if (!pUnkSite) {
            Teardown();
            return S_OK;
        }

        m_site = pUnkSite;
        HRESULT hr = pUnkSite->QueryInterface(IID_PPV_ARGS(&m_diag));
        if (FAILED(hr) || !m_diag) {
            LogHr(L"QI IXamlDiagnostics failed", hr);
            return hr;
        }
        hr = m_diag.As(&m_tree);
        if (FAILED(hr) || !m_tree) {
            LogHr(L"QI IVisualTreeService3 failed", hr);
            return hr;
        }

        AppendTapLog("DropVisualTreeWatcher SetSite attached cleanly");

        hr = m_tree->AdviseVisualTreeChange(this);
        if (FAILED(hr)) {
            LogHr(L"AdviseVisualTreeChange failed", hr);
            return hr;
        }
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetSite(REFIID riid, void** ppvSite) noexcept override {
        if (!ppvSite) {
            return E_POINTER;
        }
        if (!m_site) {
            *ppvSite = nullptr;
            return E_FAIL;
        }
        return m_site.CopyTo(riid, ppvSite);
    }

    // IVisualTreeServiceCallback
    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(
        ParentChildRelation relation,
        VisualElement element,
        VisualMutationType mutationType) noexcept override {
        if (m_torndown.load(std::memory_order_acquire)) {
            return S_OK;
        }
        if (mutationType == Add) {
            const wchar_t* typeStr = element.Type ? element.Type : L"";
            const wchar_t* nameStr = element.Name ? element.Name : L"";

            bool isMainBgRoot = (std::wcscmp(nameStr, L"BackgroundControl") == 0) ||
                                (std::wcsstr(typeStr, L"TaskbarFrame") != nullptr);
            bool isFlyoutRoot = (std::wcscmp(nameStr, L"HoverFlyoutBackgroundControl") == 0) ||
                                (std::wcsstr(typeStr, L"FlyoutFrame") != nullptr);

            bool shouldTrackFill = false;
            bool shouldTrackStroke = false;
            bool buttonChanged = false;
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                if (relation.Parent != 0) {
                    m_parents[element.Handle] = relation.Parent;
                }
                if (isMainBgRoot) {
                    m_taskbarFrames.insert(element.Handle);
                }
                if (isFlyoutRoot) {
                    m_flyoutRoots.insert(element.Handle);
                }
                if ((std::wcscmp(typeStr, L"Taskbar.TaskListButton") == 0 ||
                     std::wcscmp(typeStr, L"Taskbar.ExperienceToggleButton") == 0) &&
                    !IsFlyoutChildLocked(element.Handle)) {
                    m_taskbarButtons.insert(element.Handle);
                    buttonChanged = true;
                }
                if (std::wcscmp(nameStr, L"BackgroundFill") == 0 && IsMainTaskbarChildLocked(element.Handle)) {
                    m_bgFills.insert(element.Handle);
                    shouldTrackFill = true;
                } else if (std::wcscmp(nameStr, L"BackgroundStroke") == 0 && IsMainTaskbarChildLocked(element.Handle)) {
                    m_bgStrokes.insert(element.Handle);
                    shouldTrackStroke = true;
                }
            }

            if (isMainBgRoot || shouldTrackFill || shouldTrackStroke || buttonChanged) {
                EnsureMessageWindow();
            }

            if (std::wcsstr(typeStr, L"Taskbar") != nullptr ||
                std::wcscmp(nameStr, L"BackgroundFill") == 0 ||
                std::wcscmp(nameStr, L"BackgroundStroke") == 0) {
                char buf[512];
                sprintf_s(
                    buf,
                    "ADD tid=%lu h=%llu p=%llu type=%s name=%s",
                    static_cast<unsigned long>(::GetCurrentThreadId()),
                    static_cast<unsigned long long>(element.Handle),
                    static_cast<unsigned long long>(relation.Parent),
                    WideToUtf8(typeStr).c_str(),
                    WideToUtf8(nameStr).c_str()
                );
                AppendTapLog(buf);
            }

            if (shouldTrackFill) {
                ApplySingleHandle(element.Handle, true);
            } else if (shouldTrackStroke) {
                ApplySingleHandle(element.Handle, false);
            } else if (buttonChanged || std::wcsstr(typeStr, L"TaskbarFrame") != nullptr) {
                HWND hw = m_msgHwnd.load(std::memory_order_acquire);
                if (hw) {
                    ::PostMessageW(hw, WM_TAP_APPLY, 0, 0);
                }
            }
        } else {
            bool wasButton = false;
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                wasButton = (m_taskbarButtons.erase(element.Handle) > 0);
            }
            RemoveTrackedHandle(element.Handle);
            if (wasButton) {
                HWND hw = m_msgHwnd.load(std::memory_order_acquire);
                if (hw) {
                    ::PostMessageW(hw, WM_TAP_APPLY, 0, 0);
                }
            }
        }
        return S_OK;
    }

    // IVisualTreeServiceCallback2
    HRESULT STDMETHODCALLTYPE OnElementStateChanged(
        InstanceHandle element,
        VisualElementState elementState,
        LPCWSTR context) noexcept override {
        (void)elementState;
        (void)context;
        bool isFill = false;
        bool isStroke = false;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            isFill = m_bgFills.count(element) != 0;
            isStroke = m_bgStrokes.count(element) != 0;
        }
        if (isFill) {
            ApplySingleHandle(element, true);
        } else if (isStroke) {
            ApplySingleHandle(element, false);
        }
        return S_OK;
    }

    void ApplyAllFromShared() noexcept {
        if (m_torndown.load(std::memory_order_acquire)) {
            return;
        }
        DropTbTapShared cfg{};
        if (!ReadShared(cfg)) {
            return;
        }
        EnsureOwnerWatch(cfg.owner_pid);
        if (!cfg.active) {
            RestoreAll();
            return;
        }
        std::vector<InstanceHandle> fills;
        std::vector<InstanceHandle> strokes;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            fills.assign(m_bgFills.begin(), m_bgFills.end());
            strokes.assign(m_bgStrokes.begin(), m_bgStrokes.end());
        }
        for (InstanceHandle h : fills) {
            ApplyFillHandle(h, cfg);
        }
        for (InstanceHandle h : strokes) {
            ApplyStrokeHandle(h, cfg);
        }
        BumpSharedApplyCount();
    }

    void RestoreAll() noexcept {
        std::vector<InstanceHandle> allHandles;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            allHandles.reserve(m_bgFills.size() + m_bgStrokes.size());
            allHandles.insert(allHandles.end(), m_bgFills.begin(), m_bgFills.end());
            allHandles.insert(allHandles.end(), m_bgStrokes.begin(), m_bgStrokes.end());
        }
        for (InstanceHandle h : allHandles) {
            RestoreShapeFill(h);
        }
    }

private:
    struct GuardEntry {
        WuxShapes::Shape shape{ nullptr };
        int64_t fillToken{ 0 };
        bool modified{ false };
        bool snapshotTaken{ false };
        WuxMedia::Brush origFill{ nullptr };
        WuxMedia::Brush origStroke{ nullptr };
        double origStrokeThickness{ 0.0 };
        double origRadiusX{ 0.0 };
        double origRadiusY{ 0.0 };
        Wux::Thickness origMargin{};
        double origWidth{ std::numeric_limits<double>::quiet_NaN() };
        Wux::HorizontalAlignment origHAlign{ Wux::HorizontalAlignment::Stretch };
        double origOpacity{ 1.0 };
        Wux::Visibility origVisibility{ Wux::Visibility::Visible };
    };

    bool IsFlyoutChildLocked(InstanceHandle h) const noexcept {
        InstanceHandle cur = h;
        for (int depth = 0; depth < 16; ++depth) {
            if (m_flyoutRoots.count(cur)) {
                return true;
            }
            auto it = m_parents.find(cur);
            if (it == m_parents.end()) {
                break;
            }
            cur = it->second;
        }
        return false;
    }

    bool MeasureIconSpanInVisual(const Wux::UIElement& target, double& outMinX, double& outMaxX) noexcept {
        std::vector<InstanceHandle> btnHandles;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            btnHandles.assign(m_taskbarButtons.begin(), m_taskbarButtons.end());
        }
        if (btnHandles.empty() || !m_diag) {
            return false;
        }
        double minX = 1e9;
        double maxX = -1e9;
        int count = 0;
        for (InstanceHandle bh : btnHandles) {
            ComPtr<IInspectable> raw;
            if (FAILED(m_diag->GetIInspectableFromHandle(bh, &raw)) || !raw) {
                continue;
            }
            try {
                winrt::Windows::Foundation::IInspectable insp;
                winrt::copy_from_abi(insp, raw.Get());
                auto fe = insp.try_as<Wux::FrameworkElement>();
                if (!fe || fe.Visibility() != Wux::Visibility::Visible) {
                    continue;
                }
                double w = fe.ActualWidth();
                if (w < 4.0) {
                    continue;
                }
                auto tx = fe.TransformToVisual(target);
                auto pt = tx.TransformPoint(winrt::Windows::Foundation::Point{ 0.0f, 0.0f });
                double x0 = static_cast<double>(pt.X);
                double x1 = x0 + w;
                if (x0 >= -40.0 && x1 <= 8192.0) {
                    if (x0 < minX) minX = x0;
                    if (x1 > maxX) maxX = x1;
                    ++count;
                }
            } catch (...) {}
        }
        if (count > 0 && maxX > minX + 16.0) {
            outMinX = minX;
            outMaxX = maxX;
            return true;
        }
        return false;
    }

    struct DockEntry {
        WuxControls::Panel panel{ nullptr };
        bool modified{ false };
        bool snapshotTaken{ false };
        WuxMedia::Brush origBackground{ nullptr };
        Wux::CornerRadius origCornerRadius{};
        Wux::Thickness origPadding{};
        Wux::Thickness origMargin{};
        WuxMedia::Brush origBorderBrush{ nullptr };
        Wux::Thickness origBorderThickness{};
        Wux::HorizontalAlignment origHAlign{ Wux::HorizontalAlignment::Stretch };
    };

    static WuxMedia::Brush BuildConfiguredBrush(const DropTbTapShared& cfg) noexcept {
        if (cfg.brush_kind == 1 || cfg.clear_bg) {
            return WuxMedia::SolidColorBrush(ArgbToColor(0x00000000u));
        }
        if (cfg.brush_kind == 3) {
            auto col = ArgbToColor(cfg.fill_argb);
            try {
                // Use Backdrop (TranslucentTB technique) instead of HostBackdrop so
                // acrylic remains frosted even when another window is focused.
                WuxMedia::AcrylicBrush ab{};
                ab.BackgroundSource(WuxMedia::AcrylicBackgroundSource::Backdrop);
                ab.TintColor(winrt::Windows::UI::Color{ 255, col.R, col.G, col.B });
                ab.TintOpacity(static_cast<double>(col.A) / 255.0);
                try {
                    double lum = 0.35 + (static_cast<double>(col.A) / 255.0) * 0.45;
                    ab.TintLuminosityOpacity(lum);
                } catch (...) {}
                ab.FallbackColor(col);
                return ab;
            } catch (...) {
                return WuxMedia::SolidColorBrush(col);
            }
        }
        if (cfg.brush_kind == 2 || cfg.custom_fill) {
            return WuxMedia::SolidColorBrush(ArgbToColor(cfg.fill_argb));
        }
        return nullptr;
    }

    static VOID CALLBACK OwnerProcessDiedCallback(PVOID param, BOOLEAN) noexcept {
        auto* self = static_cast<DropVisualTreeWatcher*>(param);
        if (!self || self->m_torndown.load(std::memory_order_acquire)) {
            return;
        }
        HWND hw = self->m_msgHwnd.load(std::memory_order_acquire);
        if (hw) {
            ::PostMessageW(hw, WM_TAP_RESTORE, 0, 0);
        }
    }

    void EnsureOwnerWatch(DWORD pid) noexcept {
        if (pid == 0) {
            return;
        }
        std::lock_guard<std::mutex> lock(m_watchMutex);
        if (m_watchedPid == pid && m_ownerWait) {
            return;
        }
        if (m_ownerWait) {
            ::UnregisterWaitEx(m_ownerWait, nullptr);
            m_ownerWait = nullptr;
        }
        if (m_ownerProc) {
            ::CloseHandle(m_ownerProc);
            m_ownerProc = nullptr;
        }
        HANDLE h = ::OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, FALSE, pid);
        if (!h) {
            return;
        }
        HANDLE waitH = nullptr;
        if (::RegisterWaitForSingleObject(&waitH, h, OwnerProcessDiedCallback, this, INFINITE, WT_EXECUTEONLYONCE)) {
            m_ownerProc = h;
            m_ownerWait = waitH;
            m_watchedPid = pid;
            AppendTapLog("OK Owner process death watch registered");
        } else {
            ::CloseHandle(h);
        }
    }

    WuxControls::Panel ResolvePanel(InstanceHandle handle) noexcept {
        if (!m_diag) {
            return nullptr;
        }
        ComPtr<IInspectable> raw;
        if (FAILED(m_diag->GetIInspectableFromHandle(handle, &raw)) || !raw) {
            return nullptr;
        }
        try {
            winrt::Windows::Foundation::IInspectable insp;
            winrt::copy_from_abi(insp, raw.Get());
            return insp.try_as<WuxControls::Panel>();
        } catch (...) {
            return nullptr;
        }
    }

    void ApplyDockContainerHandle(InstanceHandle handle, const DropTbTapShared& cfg) noexcept {
        if (!cfg.rounded_active || cfg.rounded_mode != 1) {
            RestoreDockContainer(handle);
            return;
        }
        WuxControls::Panel panel{ nullptr };
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto it = m_dockGuards.find(handle);
            if (it != m_dockGuards.end() && it->second.panel) {
                panel = it->second.panel;
            }
        }
        if (!panel) {
            panel = ResolvePanel(handle);
            if (!panel) {
                return;
            }
            std::lock_guard<std::mutex> lock(m_mutex);
            m_dockGuards[handle].panel = panel;
        }
        try {
            auto disp = panel.Dispatcher();
            auto run = [this, handle, panel, cfg]() {
                if (m_torndown.load(std::memory_order_acquire)) {
                    return;
                }
                {
                    std::lock_guard<std::mutex> lock(m_mutex);
                    auto& e = m_dockGuards[handle];
                    if (!e.snapshotTaken) {
                        try {
                            e.origBackground = panel.Background();
                            e.origMargin = panel.Margin();
                            e.origHAlign = panel.HorizontalAlignment();
                            if (auto g = panel.try_as<WuxControls::Grid>()) {
                                e.origCornerRadius = g.CornerRadius();
                                e.origPadding = g.Padding();
                                e.origBorderBrush = g.BorderBrush();
                                e.origBorderThickness = g.BorderThickness();
                            } else if (auto sp = panel.try_as<WuxControls::StackPanel>()) {
                                e.origCornerRadius = sp.CornerRadius();
                                e.origPadding = sp.Padding();
                                e.origBorderBrush = sp.BorderBrush();
                                e.origBorderThickness = sp.BorderThickness();
                            }
                        } catch (...) {}
                        e.snapshotTaken = true;
                    }
                }
                try {
                    auto br = BuildConfiguredBrush(cfg);
                    if (!br) {
                        WuxMedia::AcrylicBrush ab{};
                        ab.BackgroundSource(WuxMedia::AcrylicBackgroundSource::HostBackdrop);
                        ab.TintColor(winrt::Windows::UI::Color{ 255, 22, 22, 26 });
                        ab.TintOpacity(0.72);
                        ab.FallbackColor(winrt::Windows::UI::Color{ 210, 22, 22, 26 });
                        br = ab;
                    }
                    panel.HorizontalAlignment(Wux::HorizontalAlignment::Center);
                    panel.Background(br);
                    Wux::Thickness m{};
                    m.Left = 0.0;
                    m.Right = 0.0;
                    m.Top = static_cast<double>(cfg.margin_top);
                    m.Bottom = static_cast<double>(cfg.margin_bottom);
                    panel.Margin(m);
                    double rad = static_cast<double>(cfg.corner_radius);
                    Wux::Thickness pad{};
                    pad.Left = static_cast<double>(cfg.margin_x);
                    pad.Right = static_cast<double>(cfg.margin_x);
                    pad.Top = 0.0;
                    pad.Bottom = 0.0;
                    const char* kindStr = "panel";
                    if (auto g = panel.try_as<WuxControls::Grid>()) {
                        kindStr = "grid";
                        g.CornerRadius(Wux::CornerRadiusHelper::FromUniformRadius(rad));
                        g.Padding(pad);
                        if (cfg.pill_border_argb != 0) {
                            g.BorderBrush(WuxMedia::SolidColorBrush(ArgbToColor(cfg.pill_border_argb)));
                            g.BorderThickness(Wux::Thickness{ 1.0, 1.0, 1.0, 1.0 });
                        } else {
                            g.BorderBrush(nullptr);
                            g.BorderThickness(Wux::Thickness{ 0.0, 0.0, 0.0, 0.0 });
                        }
                    } else if (auto sp = panel.try_as<WuxControls::StackPanel>()) {
                        kindStr = "stackpanel";
                        sp.CornerRadius(Wux::CornerRadiusHelper::FromUniformRadius(rad));
                        sp.Padding(pad);
                        if (cfg.pill_border_argb != 0) {
                            sp.BorderBrush(WuxMedia::SolidColorBrush(ArgbToColor(cfg.pill_border_argb)));
                            sp.BorderThickness(Wux::Thickness{ 1.0, 1.0, 1.0, 1.0 });
                        } else {
                            sp.BorderBrush(nullptr);
                            sp.BorderThickness(Wux::Thickness{ 0.0, 0.0, 0.0, 0.0 });
                        }
                    }
                    char logb[160];
                    auto cname = winrt::get_class_name(panel);
                    sprintf_s(logb, "OK DockContainer(%s) cls=%s w=%.0f r=%.0f",
                        kindStr,
                        WideToUtf8(cname.c_str()).c_str(),
                        panel.ActualWidth(),
                        rad);
                    std::lock_guard<std::mutex> lock(m_mutex);
                    m_dockGuards[handle].modified = true;
                    AppendTapLog(logb);
                } catch (const winrt::hresult_error& e) {
                    char eb[96];
                    sprintf_s(eb, "ERR ApplyDockContainer hr=0x%08X", static_cast<unsigned int>(e.code().value));
                    AppendTapLog(eb);
                } catch (...) {}
            };
            if (!disp || disp.HasThreadAccess()) {
                run();
            } else {
                auto op = disp.RunAsync(WuxCore::CoreDispatcherPriority::Normal, run);
                (void)op;
            }
        } catch (...) {}
    }

    void RestoreDockContainer(InstanceHandle handle) noexcept {
        DockEntry snap{};
        bool mod = false;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto it = m_dockGuards.find(handle);
            if (it != m_dockGuards.end() && it->second.panel && it->second.modified) {
                snap = it->second;
                mod = true;
                it->second.modified = false;
            }
        }
        if (!snap.panel || !mod) {
            return;
        }
        try {
            auto disp = snap.panel.Dispatcher();
            auto run = [snap]() {
                try {
                    snap.panel.HorizontalAlignment(snap.origHAlign);
                    snap.panel.Background(snap.origBackground);
                    snap.panel.Margin(snap.origMargin);
                    if (auto g = snap.panel.try_as<WuxControls::Grid>()) {
                        g.CornerRadius(snap.origCornerRadius);
                        g.Padding(snap.origPadding);
                        g.BorderBrush(snap.origBorderBrush);
                        g.BorderThickness(snap.origBorderThickness);
                    } else if (auto sp = snap.panel.try_as<WuxControls::StackPanel>()) {
                        sp.CornerRadius(snap.origCornerRadius);
                        sp.Padding(snap.origPadding);
                        sp.BorderBrush(snap.origBorderBrush);
                        sp.BorderThickness(snap.origBorderThickness);
                    }
                    AppendTapLog("OK DockContainer -> restored original");
                } catch (...) {}
            };
            if (!disp || disp.HasThreadAccess()) {
                run();
            } else {
                auto op = disp.RunAsync(WuxCore::CoreDispatcherPriority::Normal, run);
                (void)op;
            }
        } catch (...) {}
    }

    void EnsureSnapshotOnUiThread(InstanceHandle handle, const WuxShapes::Shape& sh, bool isFill) noexcept {
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto& map = isFill ? m_fillGuards : m_strokeGuards;
            auto it = map.find(handle);
            if (it != map.end() && it->second.snapshotTaken) {
                return;
            }
        }
        WuxMedia::Brush origFill{ nullptr };
        WuxMedia::Brush origStroke{ nullptr };
        double origStrokeThickness = 0.0;
        double origRadiusX = 0.0;
        double origRadiusY = 0.0;
        Wux::Thickness origMargin{};
        double origOpacity = 1.0;
        Wux::Visibility origVisibility = Wux::Visibility::Visible;
        double origWidth = std::numeric_limits<double>::quiet_NaN();
        Wux::HorizontalAlignment origHAlign = Wux::HorizontalAlignment::Stretch;
        try {
            origFill = sh.Fill();
            origStroke = sh.Stroke();
            origStrokeThickness = sh.StrokeThickness();
            origOpacity = sh.Opacity();
            origVisibility = sh.Visibility();
            origWidth = sh.Width();
            origHAlign = sh.HorizontalAlignment();
            if (auto rect = sh.try_as<WuxShapes::Rectangle>()) {
                origRadiusX = rect.RadiusX();
                origRadiusY = rect.RadiusY();
                origMargin = rect.Margin();
            }
        } catch (...) {}
        std::lock_guard<std::mutex> lock(m_mutex);
        auto& map = isFill ? m_fillGuards : m_strokeGuards;
        auto& entry = map[handle];
        if (!entry.snapshotTaken) {
            entry.origFill = origFill;
            entry.origStroke = origStroke;
            entry.origStrokeThickness = origStrokeThickness;
            entry.origRadiusX = origRadiusX;
            entry.origRadiusY = origRadiusY;
            entry.origMargin = origMargin;
            entry.origWidth = origWidth;
            entry.origHAlign = origHAlign;
            entry.origOpacity = origOpacity;
            entry.origVisibility = origVisibility;
            entry.snapshotTaken = true;
        } else if (!entry.origFill && origFill && !entry.modified) {
            // TranslucentTB safeguard: capture originalFill once Explorer finishes initializing it.
            entry.origFill = origFill;
        }
    }

    bool IsMainTaskbarChildLocked(InstanceHandle h) const noexcept {
        InstanceHandle cur = h;
        for (int depth = 0; depth < 16; ++depth) {
            if (m_flyoutRoots.count(cur)) {
                return false;
            }
            if (m_taskbarFrames.count(cur)) {
                return true;
            }
            auto it = m_parents.find(cur);
            if (it == m_parents.end()) {
                break;
            }
            cur = it->second;
        }
        return false;
    }

    void RemoveTrackedHandle(InstanceHandle h) noexcept {
        WuxShapes::Shape fillShape{ nullptr };
        int64_t fillTok = 0;
        WuxShapes::Shape strokeShape{ nullptr };
        int64_t strokeTok = 0;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto popGuard = [&](std::unordered_map<InstanceHandle, GuardEntry>& map, WuxShapes::Shape& outSh, int64_t& outTok) {
                auto it = map.find(h);
                if (it != map.end()) {
                    outSh = it->second.shape;
                    outTok = it->second.fillToken;
                    map.erase(it);
                }
            };
            popGuard(m_fillGuards, fillShape, fillTok);
            popGuard(m_strokeGuards, strokeShape, strokeTok);
            m_parents.erase(h);
            m_taskbarFrames.erase(h);
            m_flyoutRoots.erase(h);
            m_bgFills.erase(h);
            m_bgStrokes.erase(h);
        }
        auto unreg = [](const WuxShapes::Shape& sh, int64_t tok) {
            if (!sh || tok == 0) {
                return;
            }
            try {
                auto disp = sh.Dispatcher();
                if (!disp || disp.HasThreadAccess()) {
                    sh.UnregisterPropertyChangedCallback(WuxShapes::Shape::FillProperty(), tok);
                } else {
                    auto op = disp.RunAsync(WuxCore::CoreDispatcherPriority::Normal, [sh, tok]() {
                        try {
                            sh.UnregisterPropertyChangedCallback(WuxShapes::Shape::FillProperty(), tok);
                        } catch (...) {}
                    });
                    (void)op;
                }
            } catch (...) {}
        };
        unreg(fillShape, fillTok);
        unreg(strokeShape, strokeTok);
    }

    WuxShapes::Shape ResolveShape(InstanceHandle handle) noexcept {
        if (!m_diag) {
            return nullptr;
        }
        ComPtr<IInspectable> raw;
        HRESULT hr = m_diag->GetIInspectableFromHandle(handle, &raw);
        if (FAILED(hr) || !raw) {
            LogHr(L"GetIInspectableFromHandle failed", hr);
            return nullptr;
        }
        try {
            winrt::Windows::Foundation::IInspectable insp;
            winrt::copy_from_abi(insp, raw.Get());
            return insp.try_as<WuxShapes::Shape>();
        } catch (...) {
            return nullptr;
        }
    }

    template <typename Fn>
    void DispatchToShape(const WuxShapes::Shape& shape, Fn fn) noexcept {
        if (!shape || m_torndown.load(std::memory_order_acquire)) {
            return;
        }
        try {
            auto disp = shape.Dispatcher();
            if (!disp || disp.HasThreadAccess()) {
                fn(shape);
                return;
            }
            ComPtr<DropVisualTreeWatcher> selfRef(this);
            auto op = disp.RunAsync(
                WuxCore::CoreDispatcherPriority::Normal,
                [selfRef, shape, fn = std::move(fn)]() mutable {
                    if (selfRef->m_torndown.load(std::memory_order_acquire)) {
                        return;
                    }
                    fn(shape);
                }
            );
            (void)op;
        } catch (...) {
            try {
                fn(shape);
            } catch (...) {}
        }
    }

    WuxShapes::Shape GetOrResolveShape(InstanceHandle handle, bool isFill) noexcept {
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto& map = isFill ? m_fillGuards : m_strokeGuards;
            auto it = map.find(handle);
            if (it != map.end() && it->second.shape) {
                return it->second.shape;
            }
        }
        WuxShapes::Shape shape = ResolveShape(handle);
        if (!shape) {
            return nullptr;
        }
        std::lock_guard<std::mutex> lock(m_mutex);
        auto& map = isFill ? m_fillGuards : m_strokeGuards;
        auto& entry = map[handle];
        if (!entry.shape) {
            entry.shape = shape;
        }
        return entry.shape;
    }

    void EnsureGuardRegisteredOnUiThread(InstanceHandle handle, const WuxShapes::Shape& shape, bool isFill) noexcept {
        bool alreadyRegistered = false;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto& map = isFill ? m_fillGuards : m_strokeGuards;
            auto it = map.find(handle);
            if (it != map.end() && it->second.fillToken != 0) {
                alreadyRegistered = true;
            }
        }
        if (alreadyRegistered) {
            return;
        }
        int64_t token = 0;
        try {
            ComPtr<DropVisualTreeWatcher> selfRef(this);
            token = shape.RegisterPropertyChangedCallback(
                WuxShapes::Shape::FillProperty(),
                [selfRef, handle, isFill](const Wux::DependencyObject&, const Wux::DependencyProperty&) {
                    if (!tls_applying && !selfRef->m_torndown.load(std::memory_order_acquire)) {
                        selfRef->ApplySingleHandle(handle, isFill);
                    }
                }
            );
        } catch (...) {
            token = 0;
        }
        if (token != 0) {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto& map = isFill ? m_fillGuards : m_strokeGuards;
            auto& entry = map[handle];
            entry.shape = shape;
            entry.fillToken = token;
        }
    }

    void ApplySingleHandle(InstanceHandle h, bool isFill) noexcept {
        DropTbTapShared cfg{};
        if (!ReadShared(cfg) || !cfg.active) {
            return;
        }
        if (isFill) {
            ApplyFillHandle(h, cfg);
        } else {
            ApplyStrokeHandle(h, cfg);
        }
        BumpSharedApplyCount();
    }

    void ApplyFillHandle(InstanceHandle handle, const DropTbTapShared& cfg) noexcept {
        WuxShapes::Shape shape = GetOrResolveShape(handle, true);
        if (!shape) {
            return;
        }
        DispatchToShape(shape, [this, handle, cfg](const WuxShapes::Shape& sh) {
            EnsureSnapshotOnUiThread(handle, sh, true);
            EnsureGuardRegisteredOnUiThread(handle, sh, true);
            bool modifiedBefore = false;
            GuardEntry snap{};
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                auto it = m_fillGuards.find(handle);
                if (it != m_fillGuards.end()) {
                    modifiedBefore = it->second.modified;
                    snap = it->second;
                }
            }
            tls_applying = true;
            bool modifiedAfter = modifiedBefore;
            try {
                sh.Opacity(snap.snapshotTaken ? snap.origOpacity : 1.0);
                sh.Visibility(Wux::Visibility::Visible);
                if (cfg.brush_kind == 1 || cfg.clear_bg) {
                    WuxMedia::SolidColorBrush br(ArgbToColor(0x00000000u));
                    sh.Fill(br);
                    modifiedAfter = true;
                    AppendTapLog("OK BackgroundFill -> #00000000");
                } else if (cfg.brush_kind == 3) {
                    auto br = BuildConfiguredBrush(cfg);
                    if (br) {
                        sh.Fill(br);
                    }
                    modifiedAfter = true;
                    char b[80];
                    sprintf_s(b, "OK BackgroundFill -> Acrylic #%08X", cfg.fill_argb);
                    AppendTapLog(b);
                } else if (cfg.brush_kind == 2 || cfg.custom_fill) {
                    WuxMedia::SolidColorBrush br(ArgbToColor(cfg.fill_argb));
                    sh.Fill(br);
                    modifiedAfter = true;
                    char b[64];
                    sprintf_s(b, "OK BackgroundFill -> #%08X", cfg.fill_argb);
                    AppendTapLog(b);
                } else if (modifiedBefore) {
                    if (snap.snapshotTaken && snap.origFill) {
                        sh.Fill(snap.origFill);
                    } else {
                        sh.ClearValue(WuxShapes::Shape::FillProperty());
                    }
                    modifiedAfter = false;
                    AppendTapLog("OK BackgroundFill -> restored original");
                }

                if (auto rect = sh.try_as<WuxShapes::Rectangle>()) {
                    if (cfg.rounded_active && cfg.rounded_mode == 1) {
                        // Compact Dock: hug ONLY the visible Start + TaskListButton icons!
                        double minX = 0.0;
                        double maxX = 0.0;
                        auto parentEl = rect.Parent().try_as<Wux::UIElement>();
                        bool gotSpan = parentEl && MeasureIconSpanInVisual(parentEl, minX, maxX);
                        if (gotSpan) {
                            double padX = static_cast<double>(cfg.margin_x);
                            double left = (minX - padX > 0.0) ? (minX - padX) : 0.0;
                            double pillW = (maxX - minX) + padX * 2.0;
                            if (pillW < 64.0) pillW = 64.0;
                            double rad = static_cast<double>(cfg.corner_radius);
                            rect.HorizontalAlignment(Wux::HorizontalAlignment::Left);
                            rect.Width(pillW);
                            rect.Margin(Wux::Thickness{
                                left,
                                static_cast<double>(cfg.margin_top),
                                0.0,
                                static_cast<double>(cfg.margin_bottom),
                            });
                            rect.RadiusX(rad);
                            rect.RadiusY(rad);
                            if (cfg.pill_border_argb != 0) {
                                sh.Stroke(WuxMedia::SolidColorBrush(ArgbToColor(cfg.pill_border_argb)));
                                sh.StrokeThickness(1.0);
                            } else if (snap.snapshotTaken) {
                                sh.Stroke(snap.origStroke);
                                sh.StrokeThickness(snap.origStrokeThickness);
                            }
                            char db[128];
                            sprintf_s(db, "OK CompactDock left=%.0f w=%.0f r=%.0f (icons %.0f..%.0f)", left, pillW, rad, minX, maxX);
                            AppendTapLog(db);
                        } else {
                            // Fallback cleanly to full pill if button span not measured yet
                            double rad = static_cast<double>(cfg.corner_radius);
                            rect.HorizontalAlignment(snap.snapshotTaken ? snap.origHAlign : Wux::HorizontalAlignment::Stretch);
                            rect.Width(std::numeric_limits<double>::quiet_NaN());
                            rect.RadiusX(rad);
                            rect.RadiusY(rad);
                            rect.Margin(Wux::Thickness{
                                static_cast<double>(cfg.margin_x),
                                static_cast<double>(cfg.margin_top),
                                static_cast<double>(cfg.margin_x),
                                static_cast<double>(cfg.margin_bottom),
                            });
                            AppendTapLog("OK CompactDock fallback -> waiting for icon span");
                            HWND hw = m_msgHwnd.load(std::memory_order_acquire);
                            if (hw) {
                                ::SetTimer(hw, TIMER_RETRY_DOCK, 200, nullptr);
                            }
                        }
                        modifiedAfter = true;
                    } else if (cfg.rounded_active && cfg.rounded_mode == 0) {
                        double rad = static_cast<double>(cfg.corner_radius);
                        rect.HorizontalAlignment(snap.snapshotTaken ? snap.origHAlign : Wux::HorizontalAlignment::Stretch);
                        rect.Width(std::numeric_limits<double>::quiet_NaN());
                        rect.RadiusX(rad);
                        rect.RadiusY(rad);
                        Wux::Thickness m{};
                        m.Left = static_cast<double>(cfg.margin_x);
                        m.Right = static_cast<double>(cfg.margin_x);
                        m.Top = static_cast<double>(cfg.margin_top);
                        m.Bottom = static_cast<double>(cfg.margin_bottom);
                        rect.Margin(m);
                        if (cfg.pill_border_argb != 0) {
                            WuxMedia::SolidColorBrush sbr(ArgbToColor(cfg.pill_border_argb));
                            sh.Stroke(sbr);
                            sh.StrokeThickness(1.0);
                        } else if (snap.snapshotTaken) {
                            sh.Stroke(snap.origStroke);
                            sh.StrokeThickness(snap.origStrokeThickness);
                        } else {
                            sh.ClearValue(WuxShapes::Shape::StrokeProperty());
                            sh.ClearValue(WuxShapes::Shape::StrokeThicknessProperty());
                        }
                        modifiedAfter = true;
                    } else if (modifiedBefore && snap.snapshotTaken) {
                        rect.HorizontalAlignment(snap.origHAlign);
                        rect.Width(snap.origWidth);
                        rect.RadiusX(snap.origRadiusX);
                        rect.RadiusY(snap.origRadiusY);
                        rect.Margin(snap.origMargin);
                        sh.Stroke(snap.origStroke);
                        sh.StrokeThickness(snap.origStrokeThickness);
                    } else if (modifiedBefore) {
                        rect.ClearValue(Wux::FrameworkElement::HorizontalAlignmentProperty());
                        rect.ClearValue(Wux::FrameworkElement::WidthProperty());
                        rect.ClearValue(WuxShapes::Rectangle::RadiusXProperty());
                        rect.ClearValue(WuxShapes::Rectangle::RadiusYProperty());
                        rect.ClearValue(Wux::FrameworkElement::MarginProperty());
                        sh.ClearValue(WuxShapes::Shape::StrokeProperty());
                        sh.ClearValue(WuxShapes::Shape::StrokeThicknessProperty());
                    }
                }
            } catch (const winrt::hresult_error& e) {
                char eb[96];
                sprintf_s(eb, "ERR ApplyFillHandle tid=%lu hr=0x%08X", static_cast<unsigned long>(::GetCurrentThreadId()), static_cast<unsigned int>(e.code().value));
                AppendTapLog(eb);
            } catch (...) {
                AppendTapLog("ERR Exception in ApplyFillHandle");
            }
            tls_applying = false;
            std::lock_guard<std::mutex> lock(m_mutex);
            auto it = m_fillGuards.find(handle);
            if (it != m_fillGuards.end()) {
                it->second.modified = modifiedAfter;
            }
        });
    }

    void ApplyStrokeHandle(InstanceHandle handle, const DropTbTapShared& cfg) noexcept {
        WuxShapes::Shape shape = GetOrResolveShape(handle, false);
        if (!shape) {
            return;
        }
        DispatchToShape(shape, [this, handle, cfg](const WuxShapes::Shape& sh) {
            EnsureSnapshotOnUiThread(handle, sh, false);
            EnsureGuardRegisteredOnUiThread(handle, sh, false);
            bool modifiedBefore = false;
            GuardEntry snap{};
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                auto it = m_strokeGuards.find(handle);
                if (it != m_strokeGuards.end()) {
                    modifiedBefore = it->second.modified;
                    snap = it->second;
                }
            }
            tls_applying = true;
            bool modifiedAfter = modifiedBefore;
            try {
                if (cfg.hide_border || cfg.rounded_active) {
                    WuxMedia::SolidColorBrush br(ArgbToColor(0x00000000u));
                    sh.Fill(br);
                    sh.Opacity(0.0);
                    sh.Visibility(Wux::Visibility::Collapsed);
                    modifiedAfter = true;
                    AppendTapLog("OK BackgroundStroke -> collapsed");
                } else if (cfg.stroke_argb != 0) {
                    sh.Visibility(Wux::Visibility::Visible);
                    sh.Opacity(snap.snapshotTaken ? snap.origOpacity : 1.0);
                    WuxMedia::SolidColorBrush br(ArgbToColor(cfg.stroke_argb));
                    sh.Fill(br);
                    modifiedAfter = true;
                } else if (modifiedBefore) {
                    sh.Visibility(snap.snapshotTaken ? snap.origVisibility : Wux::Visibility::Visible);
                    sh.Opacity(snap.snapshotTaken ? snap.origOpacity : 1.0);
                    if (snap.snapshotTaken && snap.origFill) {
                        sh.Fill(snap.origFill);
                    } else {
                        sh.ClearValue(WuxShapes::Shape::FillProperty());
                    }
                    modifiedAfter = false;
                    AppendTapLog("OK BackgroundStroke -> restored original");
                }
            } catch (const winrt::hresult_error& e) {
                char eb[96];
                sprintf_s(eb, "ERR ApplyStrokeHandle tid=%lu hr=0x%08X", static_cast<unsigned long>(::GetCurrentThreadId()), static_cast<unsigned int>(e.code().value));
                AppendTapLog(eb);
            } catch (...) {
                AppendTapLog("ERR Exception in ApplyStrokeHandle");
            }
            tls_applying = false;
            std::lock_guard<std::mutex> lock(m_mutex);
            auto it = m_strokeGuards.find(handle);
            if (it != m_strokeGuards.end()) {
                it->second.modified = modifiedAfter;
            }
        });
    }

    void RestoreShapeFill(InstanceHandle handle) noexcept {
        auto restoreOne = [&](std::unordered_map<InstanceHandle, GuardEntry>& map, InstanceHandle h) {
            GuardEntry snap{};
            bool mod = false;
            {
                std::lock_guard<std::mutex> lock(m_mutex);
                auto it = map.find(h);
                if (it != map.end() && it->second.shape && it->second.modified) {
                    snap = it->second;
                    mod = true;
                    it->second.modified = false;
                }
            }
            if (snap.shape && mod) {
                DispatchToShape(snap.shape, [snap](const WuxShapes::Shape& s) {
                    tls_applying = true;
                    try {
                        if (snap.snapshotTaken) {
                            s.Visibility(snap.origVisibility);
                            s.Opacity(snap.origOpacity);
                            if (snap.origFill) {
                                s.Fill(snap.origFill);
                            } else {
                                s.ClearValue(WuxShapes::Shape::FillProperty());
                            }
                            s.Stroke(snap.origStroke);
                            s.StrokeThickness(snap.origStrokeThickness);
                            if (auto rect = s.try_as<WuxShapes::Rectangle>()) {
                                rect.HorizontalAlignment(snap.origHAlign);
                                rect.Width(snap.origWidth);
                                rect.RadiusX(snap.origRadiusX);
                                rect.RadiusY(snap.origRadiusY);
                                rect.Margin(snap.origMargin);
                            }
                        } else {
                            s.ClearValue(WuxShapes::Shape::FillProperty());
                            s.ClearValue(WuxShapes::Shape::StrokeProperty());
                            s.ClearValue(WuxShapes::Shape::StrokeThicknessProperty());
                            if (auto rect = s.try_as<WuxShapes::Rectangle>()) {
                                rect.ClearValue(WuxShapes::Rectangle::RadiusXProperty());
                                rect.ClearValue(WuxShapes::Rectangle::RadiusYProperty());
                                rect.ClearValue(Wux::FrameworkElement::MarginProperty());
                            }
                        }
                        AppendTapLog("OK RestoreShapeFill -> original restored");
                    } catch (...) {}
                    tls_applying = false;
                });
            }
        };
        restoreOne(m_fillGuards, handle);
        restoreOne(m_strokeGuards, handle);
    }

    static bool ReadShared(DropTbTapShared& out) noexcept {
        HANDLE hMap = ::OpenFileMappingW(FILE_MAP_READ, FALSE, SHARED_MAP_NAME);
        if (!hMap) {
            return false;
        }
        void* view = ::MapViewOfFile(hMap, FILE_MAP_READ, 0, 0, sizeof(DropTbTapShared));
        bool ok = false;
        if (view) {
            std::memcpy(&out, view, sizeof(DropTbTapShared));
            ok = (out.magic == SHARED_MAGIC);
            ::UnmapViewOfFile(view);
        }
        ::CloseHandle(hMap);
        return ok;
    }

    static void UpdateSharedHwnd(uint64_t hwndVal) noexcept {
        HANDLE hMap = ::OpenFileMappingW(FILE_MAP_WRITE, FALSE, SHARED_MAP_NAME);
        if (!hMap) {
            return;
        }
        void* view = ::MapViewOfFile(hMap, FILE_MAP_WRITE, 0, 0, sizeof(DropTbTapShared));
        if (view) {
            auto* sh = static_cast<DropTbTapShared*>(view);
            if (sh->magic == SHARED_MAGIC) {
                sh->tap_hwnd = hwndVal;
            }
            ::UnmapViewOfFile(view);
        }
        ::CloseHandle(hMap);
    }

    static void BumpSharedApplyCount() noexcept {
        HANDLE hMap = ::OpenFileMappingW(FILE_MAP_WRITE, FALSE, SHARED_MAP_NAME);
        if (!hMap) {
            return;
        }
        void* view = ::MapViewOfFile(hMap, FILE_MAP_WRITE, 0, 0, sizeof(DropTbTapShared));
        if (view) {
            auto* sh = static_cast<DropTbTapShared*>(view);
            if (sh->magic == SHARED_MAGIC) {
                sh->apply_count += 1;
            }
            ::UnmapViewOfFile(view);
        }
        ::CloseHandle(hMap);
    }

    void EnsureMessageWindow() noexcept {
        if (m_msgHwnd.load(std::memory_order_acquire)) {
            return;
        }
        std::lock_guard<std::mutex> lock(m_msgMutex);
        if (m_msgHwnd.load(std::memory_order_relaxed)) {
            return;
        }
        WNDCLASSEXW wc{};
        wc.cbSize = sizeof(wc);
        wc.lpfnWndProc = MsgWndProc;
        wc.hInstance = g_hInstance;
        wc.lpszClassName = MSG_WINDOW_CLASS;
        ::RegisterClassExW(&wc);
        HWND hw = ::CreateWindowExW(
            0, MSG_WINDOW_CLASS, L"DropTbTapMsg", 0, 0, 0, 0, 0,
            HWND_MESSAGE, nullptr, g_hInstance, this
        );
        m_msgHwnd.store(hw, std::memory_order_release);
        m_msgThreadId.store(::GetCurrentThreadId(), std::memory_order_release);
        UpdateSharedHwnd(reinterpret_cast<uint64_t>(hw));
        if (HWND shellTb = ::FindWindowW(L"Shell_TrayWnd", nullptr)) {
            ::SetPropW(shellTb, SHELL_PROP_VER, reinterpret_cast<HANDLE>(DROP_TAP_VERSION));
            ::SetPropW(shellTb, SHELL_PROP_HWND, reinterpret_cast<HANDLE>(hw));
        }
    }

    void Teardown() noexcept {
        m_torndown.store(true, std::memory_order_release);
        {
            std::lock_guard<std::mutex> lock(m_watchMutex);
            if (m_ownerWait) {
                ::UnregisterWaitEx(m_ownerWait, INVALID_HANDLE_VALUE);
                m_ownerWait = nullptr;
            }
            if (m_ownerProc) {
                ::CloseHandle(m_ownerProc);
                m_ownerProc = nullptr;
            }
            m_watchedPid = 0;
        }
        HWND hwPrev = m_msgHwnd.load(std::memory_order_acquire);
        UpdateSharedHwnd(0);
        if (HWND shellTb = ::FindWindowW(L"Shell_TrayWnd", nullptr)) {
            if (!hwPrev || ::GetPropW(shellTb, SHELL_PROP_HWND) == reinterpret_cast<HANDLE>(hwPrev)) {
                ::RemovePropW(shellTb, SHELL_PROP_HWND);
                ::RemovePropW(shellTb, SHELL_PROP_VER);
            }
        }
        RestoreAll();
        std::vector<std::pair<WuxShapes::Shape, int64_t>> toUnreg;
        {
            std::lock_guard<std::mutex> lock(m_mutex);
            auto collect = [&](std::unordered_map<InstanceHandle, GuardEntry>& map) {
                for (auto& kv : map) {
                    if (kv.second.shape && kv.second.fillToken != 0) {
                        toUnreg.emplace_back(kv.second.shape, kv.second.fillToken);
                    }
                }
                map.clear();
            };
            collect(m_fillGuards);
            collect(m_strokeGuards);
            m_dockGuards.clear();
            m_iconContainers.clear();
            m_taskbarButtons.clear();
            m_parents.clear();
            m_taskbarFrames.clear();
            m_flyoutRoots.clear();
            m_bgFills.clear();
            m_bgStrokes.clear();
        }
        for (auto& item : toUnreg) {
            try {
                auto disp = item.first.Dispatcher();
                if (!disp || disp.HasThreadAccess()) {
                    item.first.UnregisterPropertyChangedCallback(
                        WuxShapes::Shape::FillProperty(), item.second);
                } else {
                    auto sh = item.first;
                    auto tok = item.second;
                    auto op = disp.RunAsync(WuxCore::CoreDispatcherPriority::Normal, [sh, tok]() {
                        try {
                            sh.UnregisterPropertyChangedCallback(
                                WuxShapes::Shape::FillProperty(), tok);
                        } catch (...) {}
                    });
                    (void)op;
                }
            } catch (...) {}
        }

        if (m_tree) {
            HRESULT hr = m_tree->UnadviseVisualTreeChange(this);
            if (FAILED(hr) && hr != E_FAIL) {
                LogHr(L"UnadviseVisualTreeChange failed", hr);
            }
        }
        HWND hw = m_msgHwnd.exchange(nullptr, std::memory_order_acq_rel);
        if (hw) {
            if (::GetCurrentThreadId() == m_msgThreadId.load(std::memory_order_acquire)) {
                ::DestroyWindow(hw);
            } else {
                ::PostMessageW(hw, WM_CLOSE, 0, 0);
            }
        }
        m_tree.Reset();
        m_diag.Reset();
        m_site.Reset();
    }

    static LRESULT CALLBACK MsgWndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam) noexcept {
        if (msg == WM_NCCREATE) {
            auto* cs = reinterpret_cast<CREATESTRUCTW*>(lParam);
            ::SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
            return TRUE;
        }
        auto* self = reinterpret_cast<DropVisualTreeWatcher*>(::GetWindowLongPtrW(hwnd, GWLP_USERDATA));
        if (self) {
            if (msg == WM_TAP_APPLY) {
                self->ApplyAllFromShared();
                return 0;
            }
            if (msg == WM_TAP_RESTORE) {
                ::KillTimer(hwnd, TIMER_RETRY_DOCK);
                self->RestoreAll();
                return 0;
            }
            if (msg == WM_TIMER && wParam == TIMER_RETRY_DOCK) {
                ::KillTimer(hwnd, TIMER_RETRY_DOCK);
                self->ApplyAllFromShared();
                return 0;
            }
        }
        return ::DefWindowProcW(hwnd, msg, wParam, lParam);
    }

    LONG m_refCount{ 1 };
    std::atomic<bool> m_torndown{ false };
    std::atomic<HWND> m_msgHwnd{ nullptr };
    std::atomic<DWORD> m_msgThreadId{ 0 };
    std::mutex m_msgMutex;
    std::mutex m_watchMutex;
    std::mutex m_mutex;
    HANDLE m_ownerProc{ nullptr };
    HANDLE m_ownerWait{ nullptr };
    DWORD m_watchedPid{ 0 };
    ComPtr<IUnknown> m_site;
    ComPtr<IXamlDiagnostics> m_diag;
    ComPtr<IVisualTreeService3> m_tree;
    std::unordered_map<InstanceHandle, InstanceHandle> m_parents;
    std::unordered_set<InstanceHandle> m_taskbarFrames;
    std::unordered_set<InstanceHandle> m_flyoutRoots;
    std::unordered_set<InstanceHandle> m_bgFills;
    std::unordered_set<InstanceHandle> m_bgStrokes;
    std::unordered_set<InstanceHandle> m_iconContainers;
    std::unordered_set<InstanceHandle> m_taskbarButtons;
    std::unordered_map<InstanceHandle, GuardEntry> m_fillGuards;
    std::unordered_map<InstanceHandle, GuardEntry> m_strokeGuards;
    std::unordered_map<InstanceHandle, DockEntry> m_dockGuards;
};

class DropTapClassFactory final : public IClassFactory {
public:
    DropTapClassFactory() noexcept {
        g_moduleObjects.fetch_add(1, std::memory_order_relaxed);
    }
    ~DropTapClassFactory() noexcept {
        g_moduleObjects.fetch_sub(1, std::memory_order_relaxed);
    }

    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) noexcept override {
        if (!ppv) {
            return E_POINTER;
        }
        *ppv = nullptr;
        if (riid == IID_IUnknown || riid == IID_IClassFactory) {
            *ppv = static_cast<IClassFactory*>(this);
            AddRef();
            return S_OK;
        }
        return E_NOINTERFACE;
    }

    ULONG STDMETHODCALLTYPE AddRef() noexcept override {
        return static_cast<ULONG>(::InterlockedIncrement(&m_refCount));
    }

    ULONG STDMETHODCALLTYPE Release() noexcept override {
        LONG c = ::InterlockedDecrement(&m_refCount);
        if (c == 0) {
            delete this;
            return 0;
        }
        return static_cast<ULONG>(c);
    }

    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* pUnkOuter, REFIID riid, void** ppvObject) noexcept override {
        if (!ppvObject) {
            return E_POINTER;
        }
        *ppvObject = nullptr;
        if (pUnkOuter != nullptr) {
            return CLASS_E_NOAGGREGATION;
        }
        auto* watcher = new (std::nothrow) DropVisualTreeWatcher();
        if (!watcher) {
            return E_OUTOFMEMORY;
        }
        HRESULT hr = watcher->QueryInterface(riid, ppvObject);
        watcher->Release();
        return hr;
    }

    HRESULT STDMETHODCALLTYPE LockServer(BOOL fLock) noexcept override {
        if (fLock) {
            g_moduleObjects.fetch_add(1, std::memory_order_relaxed);
        } else {
            g_moduleObjects.fetch_sub(1, std::memory_order_relaxed);
        }
        return S_OK;
    }

private:
    LONG m_refCount{ 1 };
};

} // namespace

BOOL APIENTRY DllMain(HMODULE hModule, DWORD ul_reason_for_call, LPVOID lpReserved) noexcept {
    (void)lpReserved;
    if (ul_reason_for_call == DLL_PROCESS_ATTACH) {
        g_hInstance = hModule;
        ::DisableThreadLibraryCalls(hModule);
    }
    return TRUE;
}

STDAPI DllGetClassObject(REFCLSID rclsid, REFIID riid, LPVOID* ppv) {
    if (!ppv) {
        return E_POINTER;
    }
    *ppv = nullptr;
    if (!::IsEqualCLSID(rclsid, CLSID_DropTbTap)) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    auto* factory = new (std::nothrow) DropTapClassFactory();
    if (!factory) {
        return E_OUTOFMEMORY;
    }
    HRESULT hr = factory->QueryInterface(riid, ppv);
    factory->Release();
    return hr;
}

STDAPI DllCanUnloadNow() {
    return g_moduleObjects.load(std::memory_order_relaxed) == 0 ? S_OK : S_FALSE;
}
