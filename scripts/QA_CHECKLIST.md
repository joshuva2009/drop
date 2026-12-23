# Drop for Windows — Release QA Verification Checklist

## 1. Windows 10 & Windows 11 (24H2 / 26H2) Desktop Parenting
- [ ] **Win11 24H2/26H2 Raised Progman:** Verify `drop_core.exe` parents behind `SHELLDLL_DefView` cleanly (`WS_EX_NOREDIRECTIONBITMAP` detected in `%LOCALAPPDATA%\Drop\logs\`).
- [ ] **Win10 / Legacy WorkerW:** Verify fallback `WorkerW` parenting behind desktop icons.
- [ ] **Desktop Icon Interaction:** Left-click, right-click, drag-select, and double-click desktop icons directly over an active 1080p loop.
- [ ] **`Win + D` Behavior:** Pressing `Win + D` minimizes app windows while keeping live wallpaper and widgets visible behind icons.

## 2. Fullscreen Gaming, Power & Auto-Pause
- [ ] **Fullscreen DX12 / Vulkan Game:** Launch a fullscreen or borderless-fullscreen game; verify GPU video decode drops to **0%** within 1 second (`state = paused_fullscreen`).
- [ ] **Cold Pause Memory Drop:** Stay paused >30s (`cold_pause_sec = 30`); verify `state = paused_cold` and Private Bytes drop back to idle levels; exit game and confirm seamless playback resume.
- [ ] **Battery Unplug:** Unplug AC power on laptop with `Pause on Battery` enabled; verify immediate pause (`paused_battery`) and resume on plug-in.
- [ ] **Session Lock (`Win + L`):** Lock PC and unlock; verify clean pause/resume without black frames.
- [ ] **Hybrid GPU Check:** Confirm Task Manager / `get_stats.gpu_adapter` selects integrated GPU (`MINIMUM_POWER`), keeping discrete NVIDIA/AMD GPU at 0%.

## 3. Resilience & Explorer Watchdog
- [ ] **`explorer.exe` Restart:** End/restart `explorer.exe` in Task Manager; verify tray icon recreates (`TaskbarCreated`) and live wallpaper re-attaches behind icons.
- [ ] **Sleep / Wake & DPI Change:** Change display scale (e.g. 100% -> 150%) and trigger sleep/wake; verify wallpaper and widgets resize without clipping.

## 4. Declarative Cloud Widgets & Dual-Skin Studio
- [ ] **Cloud Store Install (SHA-256):** Install *Now Playing SMTC Bar* or *System Telemetry Strip* from Studio; verify SHA-256 check, extraction to `%LOCALAPPDATA%\Drop\widgets\<id>\`, and live desktop mount.
- [ ] **Drag, 8px Snap & Lock:** Drag unlocked widgets on desktop, verify 8px grid alignment and `(x, y)` persistence in `config.json` across `drop_core.exe` restarts; toggle **Lock Widgets** (`WS_EX_TRANSPARENT`) and confirm click-through.
- [ ] **Mono / Play Skin Switch:** Switch `Mono` (`Obsidian` / `Smoke` / `Paper`) and `Play` (`Pill` / `Scallop` / `Soft`) + quotes/countdown; verify live update over `\\.\pipe\drop_core_ipc`.
- [ ] **Studio 0 MB Close:** Close `drop_studio.exe` (`×`); confirm `drop_studio.exe` disappears from Task Manager while `drop_core.exe` keeps running.

## 5. Installer, Startup & Clean Uninstall
- [ ] **Per-User NSIS Install:** Run `Drop-Setup.exe`; confirm zero UAC prompt, installs to `%LOCALAPPDATA%\Programs\Drop`.
- [ ] **Silent Boot Toggle:** Enable startup in Settings; confirm `HKCU\...\Run\DropCore` runs `drop_core.exe --silent`.
- [ ] **Clean Uninstall:** Run `Uninstall.exe` while `drop_core.exe` is active; confirm IPC `shutdown` closes `drop_core.exe` cleanly, restores original static Windows wallpaper, and removes `HKCU\...\Run\DropCore` + binaries.
