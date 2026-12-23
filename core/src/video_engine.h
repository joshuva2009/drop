#pragma once

#include <windows.h>
#include <d3d11_4.h>
#include <dcomp.h>
#include <mfapi.h>
#include <mfmediaengine.h>
#include <wrl/client.h>

#include <cstdint>
#include <string>

namespace drop {

enum class ScalingMode {
    Fill = 0,
    Fit = 1
};

class VideoEngine {
public:
    static constexpr UINT kMediaEventMessage = WM_APP + 101;

    VideoEngine() = default;
    ~VideoEngine();

    VideoEngine(const VideoEngine&) = delete;
    VideoEngine& operator=(const VideoEngine&) = delete;

    bool Initialize(HWND controllerHwnd, HWND hostHwnd, UINT width, UINT height);
    void Shutdown();

    bool RebindHostWindow(HWND hostHwnd, UINT width, UINT height);
    bool LoadVideo(const std::wstring& path);
    void UnloadVideo();

    void Pause();
    void Resume();
    void Resize(UINT width, UINT height);
    void SetScalingMode(ScalingMode mode);
    void SetMuted(bool muted);
    void SetTargetFps(uint32_t fps);

    void HandleMediaEventMessage(WPARAM wParam, LPARAM lParam);

    bool IsPaused() const { return paused_; }
    bool HasVideo() const { return !currentSource_.empty(); }
    const std::wstring& CurrentSource() const { return currentSource_; }
    uint32_t TargetFps() const { return targetFps_; }

private:
    bool InitD3DAndMediaManager();
    bool InitDirectComposition(HWND hostHwnd);
    bool RecreateMediaEngine();
    void TeardownMediaEngine();
    void UpdateVideoStreamAndBindSurface();

    HWND controllerHwnd_ = nullptr;
    HWND hostHwnd_ = nullptr;
    UINT hostWidth_ = 1;
    UINT hostHeight_ = 1;
    DWORD videoWidth_ = 0;
    DWORD videoHeight_ = 0;

    ScalingMode scalingMode_ = ScalingMode::Fill;
    bool muted_ = true;
    bool paused_ = false;
    bool canPlay_ = false;
    uint32_t targetFps_ = 30;
    std::wstring currentSource_;

    Microsoft::WRL::ComPtr<ID3D11Device> d3dDevice_;
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> d3dContext_;
    Microsoft::WRL::ComPtr<IMFDXGIDeviceManager> dxgiManager_;
    UINT dxgiResetToken_ = 0;

    Microsoft::WRL::ComPtr<IDCompositionDevice> dcompDevice_;
    Microsoft::WRL::ComPtr<IDCompositionTarget> dcompTarget_;
    Microsoft::WRL::ComPtr<IDCompositionVisual> dcompVisual_;
    Microsoft::WRL::ComPtr<IUnknown> dcompSurface_;
    HANDLE boundSwapchainHandle_ = nullptr;

    Microsoft::WRL::ComPtr<IMFMediaEngineNotify> notifyCallback_;
    Microsoft::WRL::ComPtr<IMFMediaEngine> mediaEngine_;
    Microsoft::WRL::ComPtr<IMFMediaEngineEx> mediaEngineEx_;
};

} // namespace drop
