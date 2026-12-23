# AGENTS.md — Drop for Windows Engineering Contract

## Product & Binary Identifiers
- **Product:** Drop (`Drop — Live Wallpapers & Widgets`)
- **Wordmark:** `DROP`
- **Binaries:**
  - `drop_core.exe` (`core/`) — Always-on C++20 native wallpaper & declarative widget engine
  - `drop_studio.exe` (`studio/`) — On-demand Tauri v2 Cinematic Studio (0 MB RAM when closed)
- **Named Pipe IPC:** `\\.\pipe\drop_core_ipc` (newline-delimited UTF-8 JSON)
- **Single-Instance Mutex:** `Local\DropCoreSingleInstance`
- **Local AppData Root:** `%LOCALAPPDATA%\Drop\` (`config.json`, `cache\`, `widgets\`, `logs\`)
- **Deep Links:** `drop://pack/<slug>` and `drop://widget/<code>`

## Hard Engineering Guardrails
1. **No Browser Wallpaper/Widget Rendering:** Never render wallpapers or desktop widgets inside WebView2, Electron, or Chromium.
2. **No Third-Party Code Execution in Widgets:** Never execute `.dll`, Lua, or Rainmeter `.ini` files. Widgets are strictly declarative JSON (`manifest.json`) bound to whitelisted C++ Data Providers (`clock.*`, `pack.*`, `countdown.*`, `media.*`, `system.*`).
3. **Dual-Path Desktop Parenting:** Always detect Windows 11 24H2+ raised-desktop `Progman` (`WS_EX_NOREDIRECTIONBITMAP`) and inject behind `SHELLDLL_DefView`, with classic `WorkerW` fallback for Windows 10 and older Windows 11 builds.
4. **COM & Error Hygiene:** Always use `Microsoft::WRL::ComPtr` (zero raw COM pointers) and never swallow `HRESULT` failures (log with `OutputDebugStringW`).
5. **Compiler Baseline:** C++20, MSVC (`/W4 /permissive-`), `UNICODE`, `_WIN32_WINNT=0x0A00`. Build with zero `/W4` warnings.

## 4-Phase Roadmap
- **Phase 1:** Contracts (`shared/`), `drop_core.exe` wallpaper engine, auto-pause state machine, Explorer/display watchdog, System Tray.
- **Phase 2:** `config_store`, Named Pipe `ipc_server`, `scripts/test_ipc.ps1`, native Data Providers, Direct2D Dual-Skin (`Mono`/`Play`) `widget_runtime`.
- **Phase 3:** Supabase SQL/RLS/OTA RPC (`backend/supabase/`), Tauri v2 Rust backend + Cinematic React UI (`studio/`).
- **Phase 4:** Startup registry hook, SEH crash minidumps, Python publishing CLIs (`backend/cli/`), per-user NSIS installer & QA checklist (`scripts/`).
