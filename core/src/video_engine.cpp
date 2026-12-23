#include "video_engine.h"

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdio>

namespace drop {

namespace {

void LogHr(const wchar_t* context, HRESULT hr) {
    wchar_t buf[256]{};
    std::swprintf(buf, std::size(buf), L"[VideoEngine] %ls failed: HRESULT=0x%08X\n", context, static_cast<unsigned int>(hr));
    OutputDebugStringW(buf);
}

void LogInfo(const wchar_t* msg) {
    OutputDebugStringW(msg);
    OutputDebugStringW(L"\n");
}

class MediaEngineNotify final : public IMFMediaEngineNotify {
public:
    MediaEngineNotify(HWND controllerHwnd, UINT msgId)
        : controllerHwnd_(controllerHwnd), msgId_(msgId) {}

    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppvObject) override {
        if (ppvObject == nullptr) {
            return E_POINTER;
        }
        *ppvObject = nullptr;
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IMFMediaEngineNotify)) {
            *ppvObject = static_cast<IMFMediaEngineNotify*>(this);
            AddRef();
            return S_OK;
        }
        return E_NOINTERFACE;
    }

    ULONG STDMETHODCALLTYPE AddRef() override {
        return refCount_.fetch_add(1, std::memory_order_relaxed) + 1;
    }

    ULONG STDMETHODCALLTYPE Release() override {
        const ULONG next = refCount_.fetch_sub(1, std::memory_order_acq_rel) - 1;
        if (next == 0) {
            delete this;
        }
        return next;
    }

    HRESULT STDMETHODCALLTYPE EventNotify(DWORD event, DWORD_PTR param1, DWORD param2) override {
        (void)param2;
        if (controllerHwnd_ != nullptr && IsWindow(controllerHwnd_)) {
            PostMessageW(controllerHwnd_, msgId_, static_cast<WPARAM>(event), static_cast<LPARAM>(param1));
        }
        return S_OK;
    }

    void InvalidateTarget() {
        controllerHwnd_ = nullptr;
    }

private:
    ~MediaEngineNotify() = default;

    std::atomic<ULONG> refCount_{1};
    HWND controllerHwnd_ = nullptr;
    UINT msgId_ = 0;
};

} // namespace

VideoEngine::~VideoEngine() {
    Shutdown();
}

bool VideoEngine::Initialize(HWND controllerHwnd, HWND hostHwnd, UINT width, UINT height) {
    controllerHwnd_ = controllerHwnd;
    hostHwnd_ = hostHwnd;
    hostWidth_ = std::max<UINT>(1U, width);
    hostHeight_ = std::max<UINT>(1U, height);

    if (!InitD3DAndMediaManager()) {
        return false;
    }

    if (!InitDirectComposition(hostHwnd_)) {
        return false;
    }

    return true;
}

void VideoEngine::Shutdown() {
    TeardownMediaEngine();

    if (dcompVisual_) {
        dcompVisual_->SetContent(nullptr);
    }
    if (dcompDevice_) {
        dcompDevice_->Commit();
    }

    dcompSurface_.Reset();
    boundSwapchainHandle_ = nullptr;
    dcompVisual_.Reset();
    dcompTarget_.Reset();
    dcompDevice_.Reset();

    dxgiManager_.Reset();
    d3dContext_.Reset();
    d3dDevice_.Reset();

    controllerHwnd_ = nullptr;
    hostHwnd_ = nullptr;
    currentSource_.clear();
}

bool VideoEngine::RebindHostWindow(HWND hostHwnd, UINT width, UINT height) {
    hostHwnd_ = hostHwnd;
    hostWidth_ = std::max<UINT>(1U, width);
    hostHeight_ = std::max<UINT>(1U, height);

    if (!InitDirectComposition(hostHwnd_)) {
        return false;
    }

    if (mediaEngineEx_) {
        boundSwapchainHandle_ = nullptr;
        UpdateVideoStreamAndBindSurface();
    }
    return true;
}

bool VideoEngine::LoadVideo(const std::wstring& path) {
    if (path.empty()) {
        return false;
    }

    currentSource_ = path;
    videoWidth_ = 0;
    videoHeight_ = 0;
    canPlay_ = false;

    if (!RecreateMediaEngine()) {
        return false;
    }

    BSTR sourceBstr = SysAllocString(path.c_str());
    if (sourceBstr == nullptr) {
        return false;
    }

    const HRESULT hr = mediaEngine_->SetSource(sourceBstr);
    SysFreeString(sourceBstr);

    if (FAILED(hr)) {
        LogHr(L"IMFMediaEngine::SetSource", hr);
        return false;
    }

    return true;
}

void VideoEngine::UnloadVideo() {
    currentSource_.clear();
    canPlay_ = false;
    videoWidth_ = 0;
    videoHeight_ = 0;
    TeardownMediaEngine();
}

void VideoEngine::Pause() {
    paused_ = true;
    if (mediaEngine_) {
        const HRESULT hr = mediaEngine_->Pause();
        if (FAILED(hr)) {
            LogHr(L"IMFMediaEngine::Pause", hr);
        }
    }
}

void VideoEngine::Resume() {
    paused_ = false;
    if (mediaEngine_ && canPlay_) {
        const HRESULT hr = mediaEngine_->Play();
        if (FAILED(hr)) {
            LogHr(L"IMFMediaEngine::Play", hr);
        }
    }
}

void VideoEngine::Resize(UINT width, UINT height) {
    const UINT safeW = std::max<UINT>(1U, width);
    const UINT safeH = std::max<UINT>(1U, height);
    if (safeW == hostWidth_ && safeH == hostHeight_) {
        return;
    }
    hostWidth_ = safeW;
    hostHeight_ = safeH;
    UpdateVideoStreamAndBindSurface();
}

void VideoEngine::SetScalingMode(ScalingMode mode) {
    if (scalingMode_ == mode) {
        return;
    }
    scalingMode_ = mode;
    UpdateVideoStreamAndBindSurface();
}

void VideoEngine::SetMuted(bool muted) {
    muted_ = muted;
    if (mediaEngine_) {
        const HRESULT hr = mediaEngine_->SetMuted(muted_ ? TRUE : FALSE);
        if (FAILED(hr)) {
            LogHr(L"IMFMediaEngine::SetMuted", hr);
        }
    }
}

void VideoEngine::SetTargetFps(uint32_t fps) {
    targetFps_ = (fps == 60U) ? 60U : 30U;
}

void VideoEngine::HandleMediaEventMessage(WPARAM wParam, LPARAM lParam) {
    if (!mediaEngine_) {
        return;
    }

    const DWORD event = static_cast<DWORD>(wParam);
    switch (event) {
        case MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA:
        case MF_MEDIA_ENGINE_EVENT_FORMATCHANGE: {
            DWORD vw = 0;
            DWORD vh = 0;
            if (SUCCEEDED(mediaEngine_->GetNativeVideoSize(&vw, &vh)) && vw > 0 && vh > 0) {
                videoWidth_ = vw;
                videoHeight_ = vh;
            }
            UpdateVideoStreamAndBindSurface();
            break;
        }
        case MF_MEDIA_ENGINE_EVENT_CANPLAY:
        case MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY: {
            canPlay_ = true;
            if (videoWidth_ == 0 || videoHeight_ == 0) {
                DWORD vw = 0;
                DWORD vh = 0;
                if (SUCCEEDED(mediaEngine_->GetNativeVideoSize(&vw, &vh)) && vw > 0 && vh > 0) {
                    videoWidth_ = vw;
                    videoHeight_ = vh;
                }
            }
            UpdateVideoStreamAndBindSurface();
            if (!paused_) {
                const HRESULT hr = mediaEngine_->Play();
                if (FAILED(hr)) {
                    LogHr(L"IMFMediaEngine::Play(CANPLAY)", hr);
                }
            }
            break;
        }
        case MF_MEDIA_ENGINE_EVENT_ERROR: {
            wchar_t errBuf[128]{};
            std::swprintf(errBuf, std::size(errBuf), L"[VideoEngine] MediaEngine error code=%lld\n", static_cast<long long>(lParam));
            OutputDebugStringW(errBuf);
            break;
        }
        default:
            break;
    }
}

bool VideoEngine::InitD3DAndMediaManager() {
    static constexpr D3D_FEATURE_LEVEL kLevels[] = {
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0
    };

    HRESULT hr = D3D11CreateDevice(
        nullptr,
        D3D_DRIVER_TYPE_HARDWARE,
        nullptr,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
        kLevels,
        static_cast<UINT>(std::size(kLevels)),
        D3D11_SDK_VERSION,
        &d3dDevice_,
        nullptr,
        &d3dContext_
    );

    if (FAILED(hr)) {
        LogHr(L"D3D11CreateDevice(VIDEO_SUPPORT) fallback to BGRA_SUPPORT", hr);
        hr = D3D11CreateDevice(
            nullptr,
            D3D_DRIVER_TYPE_HARDWARE,
            nullptr,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            kLevels,
            static_cast<UINT>(std::size(kLevels)),
            D3D11_SDK_VERSION,
            &d3dDevice_,
            nullptr,
            &d3dContext_
        );
        if (FAILED(hr)) {
            LogHr(L"D3D11CreateDevice(BGRA_SUPPORT)", hr);
            return false;
        }
    }

    Microsoft::WRL::ComPtr<ID3D11Multithread> multithread;
    if (SUCCEEDED(d3dDevice_.As(&multithread)) && multithread) {
        multithread->SetMultithreadProtected(TRUE);
    }

    hr = MFCreateDXGIDeviceManager(&dxgiResetToken_, &dxgiManager_);
    if (FAILED(hr)) {
        LogHr(L"MFCreateDXGIDeviceManager", hr);
        return false;
    }

    hr = dxgiManager_->ResetDevice(d3dDevice_.Get(), dxgiResetToken_);
    if (FAILED(hr)) {
        LogHr(L"IMFDXGIDeviceManager::ResetDevice", hr);
        return false;
    }

    return true;
}

bool VideoEngine::InitDirectComposition(HWND hostHwnd) {
    if (hostHwnd == nullptr || !d3dDevice_) {
        return false;
    }

    dcompSurface_.Reset();
    boundSwapchainHandle_ = nullptr;
    dcompVisual_.Reset();
    dcompTarget_.Reset();

    if (!dcompDevice_) {
        Microsoft::WRL::ComPtr<IDXGIDevice> dxgiDevice;
        HRESULT hr = d3dDevice_.As(&dxgiDevice);
        if (FAILED(hr)) {
            LogHr(L"ID3D11Device::As(IDXGIDevice)", hr);
            return false;
        }

        hr = DCompositionCreateDevice(dxgiDevice.Get(), IID_PPV_ARGS(&dcompDevice_));
        if (FAILED(hr)) {
            LogHr(L"DCompositionCreateDevice", hr);
            return false;
        }
    }

    HRESULT hr = dcompDevice_->CreateTargetForHwnd(hostHwnd, TRUE, &dcompTarget_);
    if (FAILED(hr)) {
        LogHr(L"IDCompositionDevice::CreateTargetForHwnd", hr);
        return false;
    }

    hr = dcompDevice_->CreateVisual(&dcompVisual_);
    if (FAILED(hr)) {
        LogHr(L"IDCompositionDevice::CreateVisual", hr);
        return false;
    }

    hr = dcompTarget_->SetRoot(dcompVisual_.Get());
    if (FAILED(hr)) {
        LogHr(L"IDCompositionTarget::SetRoot", hr);
        return false;
    }

    hr = dcompDevice_->Commit();
    if (FAILED(hr)) {
        LogHr(L"IDCompositionDevice::Commit", hr);
        return false;
    }

    return true;
}

bool VideoEngine::RecreateMediaEngine() {
    TeardownMediaEngine();

    Microsoft::WRL::ComPtr<IMFMediaEngineClassFactory> factory;
    HRESULT hr = CoCreateInstance(
        CLSID_MFMediaEngineClassFactory,
        nullptr,
        CLSCTX_INPROC_SERVER,
        IID_PPV_ARGS(&factory)
    );
    if (FAILED(hr)) {
        LogHr(L"CoCreateInstance(CLSID_MFMediaEngineClassFactory)", hr);
        return false;
    }

    auto* rawNotify = new MediaEngineNotify(controllerHwnd_, kMediaEventMessage);
    notifyCallback_.Attach(rawNotify);

    Microsoft::WRL::ComPtr<IMFAttributes> attrs;
    hr = MFCreateAttributes(&attrs, 4);
    if (FAILED(hr)) {
        LogHr(L"MFCreateAttributes", hr);
        return false;
    }

    hr = attrs->SetUnknown(MF_MEDIA_ENGINE_CALLBACK, notifyCallback_.Get());
    if (FAILED(hr)) {
        LogHr(L"SetUnknown(MF_MEDIA_ENGINE_CALLBACK)", hr);
        return false;
    }

    hr = attrs->SetUnknown(MF_MEDIA_ENGINE_DXGI_MANAGER, dxgiManager_.Get());
    if (FAILED(hr)) {
        LogHr(L"SetUnknown(MF_MEDIA_ENGINE_DXGI_MANAGER)", hr);
        return false;
    }

    hr = attrs->SetUINT32(MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM);
    if (FAILED(hr)) {
        LogHr(L"SetUINT32(MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT)", hr);
        return false;
    }

    hr = factory->CreateInstance(0, attrs.Get(), &mediaEngine_);
    if (FAILED(hr)) {
        LogHr(L"IMFMediaEngineClassFactory::CreateInstance", hr);
        return false;
    }

    hr = mediaEngine_.As(&mediaEngineEx_);
    if (FAILED(hr)) {
        LogHr(L"IMFMediaEngine::As(IMFMediaEngineEx)", hr);
        return false;
    }

    hr = mediaEngineEx_->EnableWindowlessSwapchainMode(TRUE);
    if (FAILED(hr)) {
        LogHr(L"IMFMediaEngineEx::EnableWindowlessSwapchainMode", hr);
        return false;
    }

    mediaEngine_->SetLoop(TRUE);
    mediaEngine_->SetMuted(muted_ ? TRUE : FALSE);
    LogInfo(L"[VideoEngine] MediaEngine instance ready.");
    return true;
}

void VideoEngine::TeardownMediaEngine() {
    if (dcompVisual_) {
        dcompVisual_->SetContent(nullptr);
    }
    if (dcompDevice_) {
        dcompDevice_->Commit();
    }
    dcompSurface_.Reset();
    boundSwapchainHandle_ = nullptr;

    if (notifyCallback_) {
        static_cast<MediaEngineNotify*>(notifyCallback_.Get())->InvalidateTarget();
    }

    if (mediaEngine_) {
        mediaEngine_->Shutdown();
    }
    mediaEngineEx_.Reset();
    mediaEngine_.Reset();
    notifyCallback_.Reset();
}

void VideoEngine::UpdateVideoStreamAndBindSurface() {
    if (!mediaEngineEx_ || !dcompDevice_ || !dcompVisual_ || hostWidth_ == 0 || hostHeight_ == 0) {
        return;
    }

    MFVideoNormalizedRect srcRect{0.0f, 0.0f, 1.0f, 1.0f};
    RECT dstRect{0, 0, static_cast<LONG>(hostWidth_), static_cast<LONG>(hostHeight_)};

    if (videoWidth_ > 0 && videoHeight_ > 0) {
        const double videoAspect = static_cast<double>(videoWidth_) / static_cast<double>(videoHeight_);
        const double hostAspect = static_cast<double>(hostWidth_) / static_cast<double>(hostHeight_);

        if (scalingMode_ == ScalingMode::Fill) {
            if (videoAspect > hostAspect) {
                const float visibleW = static_cast<float>(hostAspect / videoAspect);
                const float margin = (1.0f - visibleW) * 0.5f;
                srcRect = {margin, 0.0f, 1.0f - margin, 1.0f};
            } else if (videoAspect < hostAspect) {
                const float visibleH = static_cast<float>(videoAspect / hostAspect);
                const float margin = (1.0f - visibleH) * 0.5f;
                srcRect = {0.0f, margin, 1.0f, 1.0f - margin};
            }
        } else {
            if (videoAspect > hostAspect) {
                const LONG scaledH = std::max<LONG>(1L, static_cast<LONG>(std::lround(static_cast<double>(hostWidth_) / videoAspect)));
                const LONG top = (static_cast<LONG>(hostHeight_) - scaledH) / 2;
                dstRect = {0, top, static_cast<LONG>(hostWidth_), top + scaledH};
            } else if (videoAspect < hostAspect) {
                const LONG scaledW = std::max<LONG>(1L, static_cast<LONG>(std::lround(static_cast<double>(hostHeight_) * videoAspect)));
                const LONG left = (static_cast<LONG>(hostWidth_) - scaledW) / 2;
                dstRect = {left, 0, left + scaledW, static_cast<LONG>(hostHeight_)};
            }
        }
    }

    const MFARGB borderColor{0, 0, 0, 255};
    HRESULT hr = mediaEngineEx_->UpdateVideoStream(&srcRect, &dstRect, &borderColor);
    if (FAILED(hr)) {
        LogHr(L"IMFMediaEngineEx::UpdateVideoStream", hr);
        return;
    }

    HANDLE swapchainHandle = nullptr;
    hr = mediaEngineEx_->GetVideoSwapchainHandle(&swapchainHandle);
    if (SUCCEEDED(hr) && swapchainHandle != nullptr) {
        if (swapchainHandle != boundSwapchainHandle_ || !dcompSurface_) {
            Microsoft::WRL::ComPtr<IUnknown> surface;
            hr = dcompDevice_->CreateSurfaceFromHandle(swapchainHandle, &surface);
            if (SUCCEEDED(hr) && surface) {
                dcompSurface_ = surface;
                boundSwapchainHandle_ = swapchainHandle;
                hr = dcompVisual_->SetContent(dcompSurface_.Get());
                if (FAILED(hr)) {
                    LogHr(L"IDCompositionVisual::SetContent", hr);
                } else {
                    hr = dcompDevice_->Commit();
                    if (FAILED(hr)) {
                        LogHr(L"IDCompositionDevice::Commit", hr);
                    }
                }
            } else {
                LogHr(L"IDCompositionDevice::CreateSurfaceFromHandle", hr);
            }
        } else {
            dcompDevice_->Commit();
        }
    }
}

} // namespace drop
