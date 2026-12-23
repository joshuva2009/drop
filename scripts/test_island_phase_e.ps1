param(
    [string]$CoreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
)

$ErrorActionPreference = 'Stop'

$coreExe = $CoreExe
if (-not (Test-Path $coreExe)) { throw "drop_core.exe not found at $coreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$origCfg = if (Test-Path $configPath) { Get-Content $configPath -Raw } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }

Add-Type @"
using System;
using System.Runtime.InteropServices;

public static class Win32TaskbarProbe {
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
}
"@

Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

function Invoke-DropIpcRaw($cmd, $payload = $null) {
    $req = @{ id = [guid]::NewGuid().ToString('N').Substring(0, 8); cmd = $cmd }
    if ($null -ne $payload) { $req.payload = $payload }
    $line = $req | ConvertTo-Json -Depth 10 -Compress
    $p = [System.IO.Pipes.NamedPipeClientStream]::new('.', 'drop_core_ipc', [System.IO.Pipes.PipeDirection]::InOut)
    try {
        $p.Connect(3000)
        $enc = [System.Text.UTF8Encoding]::new($false)
        $w = [System.IO.StreamWriter]::new($p, $enc, 4096, $true)
        $w.WriteLine($line); $w.Flush()
        $r = [System.IO.StreamReader]::new($p, $enc, $false, 4096, $true)
        $respLine = $r.ReadLine()
        return ($respLine | ConvertFrom-Json)
    } finally {
        $p.Dispose()
    }
}

function Invoke-DropIpc($cmd, $payload = $null) {
    $resp = Invoke-DropIpcRaw $cmd $payload
    if (-not $resp.ok) { throw "IPC '$cmd' failed: $($resp.error)" }
    return $resp.data
}

function Measure-CoreMetrics($procId, $sampleSec = 1.5) {
    $p1 = Get-Process -Id $procId
    $cpu1 = $p1.TotalProcessorTime.TotalSeconds
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Milliseconds ([int]($sampleSec * 1000))
    $sw.Stop()
    $p2 = Get-Process -Id $procId
    $cpu2 = $p2.TotalProcessorTime.TotalSeconds

    $cpuPct = [math]::Round((($cpu2 - $cpu1) / ($sw.Elapsed.TotalSeconds * [Environment]::ProcessorCount)) * 100.0, 2)
    $privMb = [math]::Round($p2.PrivateMemorySize64 / 1MB, 2)
    $wsMb = [math]::Round($p2.WorkingSet64 / 1MB, 2)

    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $procId" -ErrorAction SilentlyContinue
    $privWsMb = if ($perf -and $null -ne $perf.WorkingSetPrivate) {
        [math]::Round([double]$perf.WorkingSetPrivate / 1MB, 2)
    } else {
        $privMb
    }

    return [pscustomobject]@{
        PrivateWorkingSetMB = $privWsMb
        PrivateMB = $privMb
        WorkingSetMB = $wsMb
        CpuPct = $cpuPct
    }
}

$proc = Start-Process -FilePath $coreExe -ArgumentList '--silent' -PassThru
try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }
    Start-Sleep -Milliseconds 500

    # 1. Confirm taskbar is OFF by default (0 taskbar windows) & cold_pause_sec == 5
    $st0 = Invoke-DropIpc 'get_stats'
    if ($st0.taskbar.config.enabled) { throw 'Expected taskbar.config.enabled == false by default' }
    if ($st0.taskbar.window_count -ne 0) { throw "Expected 0 taskbar windows by default, got $($st0.taskbar.window_count)" }
    if ($st0.cold_pause_sec -ne 5) { throw "Expected cold_pause_sec == 5 by default, got $($st0.cold_pause_sec)" }
    $dockOffHwnd = [Win32TaskbarProbe]::FindWindowW('DropTaskbarDockWindow', $null)
    if ($dockOffHwnd -ne [IntPtr]::Zero) { throw 'Unexpected DropTaskbarDockWindow HWND when taskbar disabled' }

    $mIdle = Measure-CoreMetrics $proc.Id 1.5

    # 2. Enable Drop Taskbar (floating + magnification + 3 widgets)
    $tbRes = Invoke-DropIpc 'set_taskbar_config' @{
        enabled = $true
        hide_native_taskbar = $false
        layout = 'floating'
        position = 'bottom'
        magnification = $true
        multi_monitor = $true
        widgets = @('media', 'clock', 'battery')
    }
    if (-not $tbRes.config.enabled) { throw 'Failed to enable taskbar' }
    if ($tbRes.window_count -lt 1) { throw "Expected window_count >= 1, got $($tbRes.window_count)" }
    Start-Sleep -Milliseconds 400
    $dockOnHwnd = [Win32TaskbarProbe]::FindWindowW('DropTaskbarDockWindow', $null)
    if ($dockOnHwnd -eq [IntPtr]::Zero) { throw 'Expected DropTaskbarDockWindow HWND when enabled' }

    # Cycle positions: bottom -> left -> right -> bottom
    foreach ($pos in @('left', 'right', 'bottom')) {
        $posRes = Invoke-DropIpc 'set_taskbar_config' @{ position = $pos }
        if ($posRes.config.position -ne $pos) { throw "Position switch failed for $pos" }
        if ($posRes.window_count -lt 1) { throw "Dock lost on position $pos" }
    }
    Start-Sleep -Seconds 1
    $mTaskbar = Measure-CoreMetrics $proc.Id 1.5

    # 3. Test hide_native_taskbar = true -> taskbar_restore_native fail-safe
    $null = Invoke-DropIpc 'set_taskbar_config' @{ hide_native_taskbar = $true }
    Start-Sleep -Milliseconds 250
    $restRes = Invoke-DropIpc 'taskbar_restore_native'
    if ($restRes.config.hide_native_taskbar) { throw 'Expected hide_native_taskbar == false after taskbar_restore_native' }
    $shellTray = [Win32TaskbarProbe]::FindWindowW('Shell_TrayWnd', $null)
    if ($shellTray -ne [IntPtr]::Zero) {
        if (-not [Win32TaskbarProbe]::IsWindowVisible($shellTray)) {
            throw 'Shell_TrayWnd was not restored to visible'
        }
    }

    # 4. Test pin / unpin app
    $notepadPath = Join-Path $env:WINDIR 'System32\notepad.exe'
    $pinRes = Invoke-DropIpc 'taskbar_pin_app' @{ exe_path = $notepadPath; name = 'Notepad' }
    $matchedPinned = @($pinRes.pinned_apps | Where-Object { $_.exe_path -ieq $notepadPath })
    if ($matchedPinned.Count -ne 1) {
        throw "Pinned Notepad missing from pinned_apps: $($pinRes | ConvertTo-Json -Depth 6 -Compress)"
    }
    $matchedApps = @($pinRes.apps | Where-Object { $_.exe_path -ieq $notepadPath -and $_.pinned })
    if ($matchedApps.Count -lt 1) {
        throw "Pinned Notepad missing from taskbar apps list: $($pinRes.apps | ConvertTo-Json -Depth 6 -Compress)"
    }
    $unpinRes = Invoke-DropIpc 'taskbar_unpin_app' @{ exe_path = $notepadPath }
    $afterUnpin = @($unpinRes.pinned_apps | Where-Object { $_.exe_path -ieq $notepadPath })
    if (-not $unpinRes.removed -or $afterUnpin.Count -ne 0) {
        throw 'Failed to unpin Notepad'
    }

    # 5. Test start_search across categories
    $s1 = Invoke-DropIpc 'start_search' @{ query = 'settings' }
    if ($s1.settings.Count -lt 1) { throw 'start_search("settings") returned 0 settings matches' }
    $s2 = Invoke-DropIpc 'start_search' @{ query = 'drop' }
    if ($s2.actions.Count -lt 1) { throw 'start_search("drop") returned 0 Drop action matches' }
    $s3 = Invoke-DropIpc 'start_search' @{ query = 'notepad' }
    if ($s3.apps.Count -lt 1) { throw 'start_search("notepad") returned 0 app matches' }

    # 6. Test Start Menu toggle open -> measure -> close
    $smOpen = Invoke-DropIpc 'start_menu_toggle' @{ open = $true }
    if (-not $smOpen.open) { throw 'start_menu_toggle open=true failed' }
    $stOpen = Invoke-DropIpc 'get_stats'
    if (-not $stOpen.start_menu_open) { throw 'get_stats.start_menu_open should be true' }
    $mStartOpen = Measure-CoreMetrics $proc.Id 1.5

    $smClose = Invoke-DropIpc 'start_menu_toggle' @{ open = $false }
    if ($smClose.open) { throw 'start_menu_toggle open=false failed' }

    # 7. Disable taskbar -> verify 0 windows -> measure
    $offRes = Invoke-DropIpc 'set_taskbar_config' @{ enabled = $false }
    if ($offRes.window_count -ne 0) { throw "Expected 0 taskbar windows after disable, got $($offRes.window_count)" }
    Start-Sleep -Milliseconds 300
    $mOffAgain = Measure-CoreMetrics $proc.Id 1.5

    # Clean shutdown
    $null = Invoke-DropIpc 'shutdown'
    $exited = $false
    for ($i = 0; $i -lt 50; $i++) {
        if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) { $exited = $true; break }
        Start-Sleep -Milliseconds 100
    }
    if (-not $exited) { throw 'drop_core.exe did not exit after shutdown IPC' }
    $leftover = Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue
    if ($leftover) { throw 'Leftover drop_core process found' }

    $table = @(
        [pscustomobject]@{ State = 'Taskbar Off (Phase E Idle)'; PrivateWorkingSetMB = $mIdle.PrivateWorkingSetMB; PrivateMB = $mIdle.PrivateMB; WorkingSetMB = $mIdle.WorkingSetMB; CpuPct = $mIdle.CpuPct }
        [pscustomobject]@{ State = 'Drop Taskbar Active (Floating + 3 Widgets)'; PrivateWorkingSetMB = $mTaskbar.PrivateWorkingSetMB; PrivateMB = $mTaskbar.PrivateMB; WorkingSetMB = $mTaskbar.WorkingSetMB; CpuPct = $mTaskbar.CpuPct }
        [pscustomobject]@{ State = 'Start Launcher Open'; PrivateWorkingSetMB = $mStartOpen.PrivateWorkingSetMB; PrivateMB = $mStartOpen.PrivateMB; WorkingSetMB = $mStartOpen.WorkingSetMB; CpuPct = $mStartOpen.CpuPct }
        [pscustomobject]@{ State = 'Taskbar Disabled Again'; PrivateWorkingSetMB = $mOffAgain.PrivateWorkingSetMB; PrivateMB = $mOffAgain.PrivateMB; WorkingSetMB = $mOffAgain.WorkingSetMB; CpuPct = $mOffAgain.CpuPct }
    )

    Write-Host ''
    Write-Host '=== Phase E Verification PASSED ===' -ForegroundColor Green
    Write-Host "Taskbar Default Window Count: $($st0.taskbar.window_count) | Enabled Window Count: $($tbRes.window_count) | Shell_TrayWnd Found: $($shellTray -ne [IntPtr]::Zero)"
    Write-Host "start_search Matches -> settings: $($s1.settings.Count) | drop actions: $($s2.actions.Count) | notepad apps: $($s3.apps.Count)"
    $table | Format-Table -AutoSize | Out-String | Write-Host
} finally {
    Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    if ($null -ne $origCfg) {
        if (-not (Test-Path $dropDir)) { New-Item -ItemType Directory -Path $dropDir -Force | Out-Null }
        Set-Content -Path $configPath -Value $origCfg -Encoding UTF8
    } elseif (Test-Path $configPath) {
        Remove-Item $configPath -Force -ErrorAction SilentlyContinue
    }
}
