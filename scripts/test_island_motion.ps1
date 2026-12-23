param(
    [string]$CoreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $CoreExe)) { throw "drop_core.exe not found at $CoreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$origCfg = if (Test-Path $configPath) { [System.IO.File]::ReadAllBytes($configPath) } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }

Get-Process drop_core -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300
$proc = Start-Process -FilePath $CoreExe -ArgumentList '--silent' -PassThru

function Invoke-DropIpc($cmd, $payload = $null) {
    $req = @{ id = [guid]::NewGuid().ToString('N').Substring(0, 8); cmd = $cmd }
    if ($null -ne $payload) { $req.payload = $payload }
    $p = New-Object System.IO.Pipes.NamedPipeClientStream('.', 'drop_core_ipc', [System.IO.Pipes.PipeDirection]::InOut)
    try {
        $p.Connect(3000)
        $enc = New-Object System.Text.UTF8Encoding($false)
        $w = New-Object System.IO.StreamWriter($p, $enc, 4096, $true)
        $r = New-Object System.IO.StreamReader($p, $enc, $false, 4096, $true)
        $w.WriteLine(($req | ConvertTo-Json -Depth 10 -Compress))
        $w.Flush()
        $resp = $r.ReadLine() | ConvertFrom-Json
        if (-not $resp.ok) { throw "IPC '$cmd' failed: $($resp.error)" }
        return $resp.data
    } finally {
        $p.Dispose()
    }
}

function Measure-CoreMetrics($procId, $sampleSec = 2.0) {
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
    } else { $privMb }
    return [pscustomobject]@{
        PrivateWorkingSetMB = $privWsMb
        PrivateMB = $privMb
        WorkingSetMB = $wsMb
        CpuPct = $cpuPct
    }
}

try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    $startTime = Get-Date

    # Verify default auto_pause_mode and typography telemetry
    $sInit = Invoke-DropIpc 'get_stats'
    if ($sInit.auto_pause_mode -ne 'any_window') { throw "Expected default auto_pause_mode='any_window', got '$($sInit.auto_pause_mode)'" }
    if ([string]::IsNullOrWhiteSpace($sInit.active_font_name)) { throw 'Expected non-empty active_font_name' }
    Write-Host "=== Defaults: auto_pause_mode=$($sInit.auto_pause_mode) pause_reason=$($sInit.pause_reason) active_font=$($sInit.active_font_name) sf_pro=$($sInit.sf_pro_installed) ===" -ForegroundColor Cyan

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false; cold_pause_sec = 5 }

    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class IslandWinProbe {
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr val);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT pt);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder sb, int max);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint msg, IntPtr w, IntPtr l);
  public static void InitDpi() {
    try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch {}
  }
  public static string ClassAt(int x, int y) {
    POINT pt = new POINT { X = x, Y = y };
    IntPtr h = WindowFromPoint(pt);
    StringBuilder sb = new StringBuilder(128);
    if (h != IntPtr.Zero) { GetClassName(h, sb, 128); }
    return sb.ToString();
  }
}
'@ -ErrorAction SilentlyContinue
    [IslandWinProbe]::InitDpi()

    # Cycle Apple-reference, glass & editorial surfaces & verify 0% resting CPU
    $rows = @()
    foreach ($surf in @('liquid_glass', 'clear_glass', 'textured_glass', 'acrylic', 'aero', 'clear', 'paper', 'obsidian')) {
        $restStyle = if ($surf -eq 'obsidian') { 'waveform' } else { 'vinyl' }
        $cfgResp = Invoke-DropIpc 'set_island_config' @{
            enabled = $true; style = 'notch'; theme = $surf; resting_music_style = $restStyle;
            motion_mode = 'fluid'; hide_on_fullscreen = $false; smart_dodge = $false; lyrics_enabled = $false
        }
        if ($cfgResp.island.theme -ne $surf) { throw "Expected theme '$surf', got '$($cfgResp.island.theme)'" }
        if ($cfgResp.island.resting_music_style -ne $restStyle) { throw "Expected resting_music_style '$restStyle'" }
        Start-Sleep -Milliseconds 300

        $null = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $true; tab = 'music' }
        Start-Sleep -Milliseconds 900
        $sOpen = Invoke-DropIpc 'get_stats'
        $mOpen = Measure-CoreMetrics $proc.Id 1.0

        $null = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $false }
        Start-Sleep -Milliseconds 900
        $s1 = Invoke-DropIpc 'get_stats'
        $rc1 = $s1.island.render_count
        $mRest = Measure-CoreMetrics $proc.Id 2.0
        $s2 = Invoke-DropIpc 'get_stats'
        $rc2 = $s2.island.render_count

        $delta = $rc2 - $rc1
        if (($sOpen.island.w % 2) -ne 0 -or ($s2.island.w % 2) -ne 0) { throw "Uneven Island width on '$surf'" }
        if ($sOpen.island.state -ne 'expanded') { throw "Expected expanded on '$surf', got $($sOpen.island.state)" }
        if ($s2.island.state -ne 'resting') { throw "Expected resting on '$surf', got $($s2.island.state)" }
        if ($s2.island.renderer -ne 'dcomp_gpu') { throw "Expected dcomp_gpu on '$surf', got '$($s2.island.renderer)'" }
        if ($s2.island.render_errors -ne 0) { throw "Expected render_errors=0 on '$surf', got $($s2.island.render_errors)" }
        if (-not $s2.island.visual_visible -or -not $s2.island.input_visible) { throw "Expected both HWNDs visible on '$surf'" }
        if ($delta -ne 0) { throw "Expected delta_renders_2s=0 on '$surf', got $delta" }
        if ($mRest.CpuPct -gt 0.2) { throw "Expected ~0% resting CPU on '$surf', got $($mRest.CpuPct)%" }

        $rows += [pscustomobject]@{
            Surface = $surf
            RestStyle = $restStyle
            Renderer = $s2.island.renderer
            Errors = $s2.island.render_errors
            RestingRect = "$($s2.island.w)x$($s2.island.h)"
            ExpandedRect = "$($sOpen.island.w)x$($sOpen.island.h)"
            DeltaRenders2s = $delta
            RestCpuPct = $mRest.CpuPct
            ExpCpuPct = $mOpen.CpuPct
        }
    }

    # Click-through & center hit-test check on DropIslandVisual / DropIslandWindow
    $null = Invoke-DropIpc 'set_island_config' @{
        enabled = $true; style = 'notch'; theme = 'liquid_glass'; hide_on_fullscreen = $false; smart_dodge = $false
    }
    Start-Sleep -Milliseconds 350
    $sChk = Invoke-DropIpc 'get_stats'
    $vr = $sChk.island.visual_rect
    $ir = $sChk.island.input_rect
    $shadowCls = [IslandWinProbe]::ClassAt($vr[0] + 4, $vr[1] + 4)
    if ($shadowCls -eq 'DropIslandWindow' -or $shadowCls -eq 'DropIslandVisual') {
        throw "Shadow edge ($($vr[0]+4),$($vr[1]+4)) blocked clicks with class '$shadowCls'"
    }
    $inputCls = [IslandWinProbe]::ClassAt($ir[0] + [int]($ir[2] / 2), $ir[1] + [int]($ir[3] / 2))
    if ($inputCls -ne 'DropIslandWindow') {
        throw "Expected InputCenter hit-test to return 'DropIslandWindow', got '$inputCls'"
    }
    Write-Host "=== Hit-Test PASSED: shadow_edge='$shadowCls' input_center='$inputCls' ===" -ForegroundColor Green

    # Auto-Hide when other apps are running (tuck_mode = any_app default)
    $tuckInit = Invoke-DropIpc 'set_island_config' @{
        enabled = $true; style = 'notch'; theme = 'liquid_glass'; hide_on_fullscreen = $false;
        smart_dodge = $true; tuck_mode = 'any_app'
    }
    if ($tuckInit.island.tuck_mode -ne 'any_app') { throw "Expected tuck_mode='any_app', got '$($tuckInit.island.tuck_mode)'" }
    Start-Sleep -Milliseconds 600
    $sTuck = Invoke-DropIpc 'get_stats'
    if ($sTuck.island.tucked) {
        if ($sTuck.island.visual_visible -or $sTuck.island.input_visible) {
            throw "Expected Island completely hidden when another app is active (vis=$($sTuck.island.visual_visible) inp=$($sTuck.island.input_visible))"
        }
        $tr = $sTuck.island.input_rect
        if ($tr[2] -ne 0 -or $tr[3] -ne 0) {
            throw "Expected 0x0 input_rect when hidden over another app, got $($tr -join ',')"
        }
        $tRc1 = $sTuck.island.render_count
        $mTuck = Measure-CoreMetrics $proc.Id 2.0
        $sTuck2 = Invoke-DropIpc 'get_stats'
        $tDelta = $sTuck2.island.render_count - $tRc1
        if ($tDelta -ne 0) { throw "Expected hidden delta_renders_2s=0, got $tDelta" }
        if ($mTuck.CpuPct -gt 0.2) { throw "Expected ~0% hidden CPU, got $($mTuck.CpuPct)%" }
        Write-Host "=== Auto-Hide PASSED: state=$($sTuck.island.state) vis=$($sTuck.island.visual_visible) inp=$($sTuck.island.input_visible) input_rect=$($tr -join ',') delta=$tDelta cpu=$($mTuck.CpuPct)% ===" -ForegroundColor Green
    } else {
        Write-Host "=== Auto-Hide NOTE: state=$($sTuck.island.state) tucked=$($sTuck.island.tucked) (no foreground app detected in session) ===" -ForegroundColor Yellow
    }

    # Smart-dodge toggle check & tuck_mode='off' returns to resting
    $offResp = Invoke-DropIpc 'set_island_config' @{ tuck_mode = 'off' }
    if ($offResp.island.tuck_mode -ne 'off') { throw 'Expected tuck_mode=off after update' }
    Start-Sleep -Milliseconds 600
    $sRestAfter = Invoke-DropIpc 'get_stats'
    if ($sRestAfter.island.state -ne 'resting') { throw "Expected resting when tuck_mode='off', got '$($sRestAfter.island.state)'" }
    $null = Invoke-DropIpc 'set_island_config' @{ smart_dodge = $false; tuck_mode = 'any_app' }

    foreach ($tint in @('midnight', 'titanium', 'forest', 'sunset', 'rose', 'peach', 'sakura', 'play', 'sync')) {
        $tr = Invoke-DropIpc 'set_island_config' @{ theme = $tint }
        if ($tr.island.theme -ne $tint) { throw "Expected theme '$tint'" }
    }
    $null = Invoke-DropIpc 'set_island_config' @{ theme = 'liquid_glass' }

    # TranslucentTB dynamic preset + safe restore
    $ttb1 = Invoke-DropIpc 'translucent_tb_preset' @{ preset = 'clear' }
    if (-not $ttb1.native_tb.enabled) { throw 'Expected native_tb.enabled=true after preset' }
    $ttb2 = Invoke-DropIpc 'translucent_tb_preset' @{ preset = 'acrylic'; alpha = 150; show_line = $false }
    if ($ttb2.native_tb.desktop.mode -ne 'acrylic') { throw "Expected desktop.mode='acrylic', got '$($ttb2.native_tb.desktop.mode)'" }
    $tbRest = Invoke-DropIpc 'taskbar_restore_native'
    if ($tbRest.native_tb_state -ne 'normal') { throw "Expected native_tb_state='normal' after restore, got '$($tbRest.native_tb_state)'" }

    # Calendar add/countdown/remove + Camera Mirror safe off
    $startEp = [int64][DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + 600
    $calAdd = Invoke-DropIpc 'calendar_add_event' @{ title = 'Launch Review'; start_epoch_sec = $startEp; duration_min = 30; meeting_url = 'https://meet.google.com/abc-defg-hij' }
    $evId = $calAdd.added.id
    $calStats = Invoke-DropIpc 'get_stats'
    if ($null -eq $calStats.calendar.next_event -or $calStats.calendar.next_event.title -ne 'Launch Review') {
        throw 'Expected calendar.next_event to reflect Launch Review'
    }
    $calRem = Invoke-DropIpc 'calendar_remove_event' @{ id = $evId }
    if (-not $calRem.removed) { throw 'Expected calendar_remove_event removed=true' }
    $camOff = Invoke-DropIpc 'camera_mirror_toggle' @{ active = $false }
    if ($camOff.active) { throw 'Expected camera mirror inactive when toggled off' }
    Write-Host "=== Extended Surfaces, TranslucentTB, Calendar & Camera checks PASSED ===" -ForegroundColor Green

    # Live RAM verification with test_loop.mp4 + 5s cold pause
    $ramRows = @()
    $mIdle = Measure-CoreMetrics $proc.Id 1.2
    $ramRows += [pscustomobject]@{ State = 'Idle (no wallpaper)'; WorkingSetMB = $mIdle.WorkingSetMB; PrivWsMB = $mIdle.PrivateWorkingSetMB; PrivateMB = $mIdle.PrivateMB; CpuPct = $mIdle.CpuPct }
    if ($mIdle.PrivateWorkingSetMB -ge 50.0) { throw "Expected idle PrivateWorkingSetMB < 50 MB, got $($mIdle.PrivateWorkingSetMB)" }

    $testVideo = 'q:\drop\test_loop.mp4'
    if (-not (Test-Path $testVideo)) { throw "Missing test video at $testVideo" }
    $null = Invoke-DropIpc 'set_wallpaper' @{ path = $testVideo; scaling = 'fill'; fps = 60; muted = $true }
    Start-Sleep -Milliseconds 2400
    $mPlay = Measure-CoreMetrics $proc.Id 1.2
    $ramRows += [pscustomobject]@{ State = 'Playing MP4'; WorkingSetMB = $mPlay.WorkingSetMB; PrivWsMB = $mPlay.PrivateWorkingSetMB; PrivateMB = $mPlay.PrivateMB; CpuPct = $mPlay.CpuPct }

    $null = Invoke-DropIpc 'pause'
    Start-Sleep -Milliseconds 6500
    $stCold = Invoke-DropIpc 'get_stats'
    if ($stCold.state -ne 'paused_cold') { throw "Expected paused_cold after 5s cold pause, got '$($stCold.state)'" }
    $mCold = Measure-CoreMetrics $proc.Id 1.2
    $ramRows += [pscustomobject]@{ State = 'Cold-Paused 5s + Trimmed'; WorkingSetMB = $mCold.WorkingSetMB; PrivWsMB = $mCold.PrivateWorkingSetMB; PrivateMB = $mCold.PrivateMB; CpuPct = $mCold.CpuPct }
    if ($mCold.WorkingSetMB -ge 45.0) { throw "Expected cold-paused WorkingSetMB < 45 MB, got $($mCold.WorkingSetMB)" }

    $null = Invoke-DropIpc 'resume'
    Start-Sleep -Milliseconds 2200
    $stRes = Invoke-DropIpc 'get_stats'
    if ($stRes.media_kind -ne 'video') { throw "Expected video after resume, got '$($stRes.media_kind)'" }
    $mRes = Measure-CoreMetrics $proc.Id 1.2
    $ramRows += [pscustomobject]@{ State = 'Resumed Playing'; WorkingSetMB = $mRes.WorkingSetMB; PrivWsMB = $mRes.PrivateWorkingSetMB; PrivateMB = $mRes.PrivateMB; CpuPct = $mRes.CpuPct }

    $null = Invoke-DropIpc 'shutdown'
    $exited = $false
    for ($i = 0; $i -lt 50; $i++) {
        if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) { $exited = $true; break }
        Start-Sleep -Milliseconds 100
    }
    if (-not $exited) { throw 'drop_core.exe did not exit cleanly on shutdown IPC' }

    $logFile = Get-ChildItem (Join-Path $dropDir 'logs\drop_core_*.log') -ErrorAction SilentlyContinue |
        Where-Object { $_.LastWriteTime -ge $startTime.AddSeconds(-2) } |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($logFile) {
        $gpuWarns = Select-String -Path $logFile.FullName -Pattern 'EndDraw failed|surf\.BeginDraw failed|CreateSurface failed|DComposition Commit failed|CreateBitmapFromDxgiSurface failed|fallback_to_cpu|cpu_ulw_fallback'
        if ($gpuWarns) {
            throw "Found GPU render errors in $($logFile.Name): $($gpuWarns[0].Line)"
        }
    }

    Write-Host ''
    Write-Host '=== Island Glass/Motion/GPU DComp Verification PASSED ===' -ForegroundColor Green
    $rows | Format-Table -AutoSize | Out-String | Write-Host
    Write-Host "=== Live RAM Verification (test_loop.mp4, cold_pause_sec=$($stCold.cold_pause_sec)) ===" -ForegroundColor Green
    $ramRows | Format-Table -AutoSize | Out-String | Write-Host
} finally {
    Get-Process drop_core -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 200
    if ($null -ne $origCfg) { [System.IO.File]::WriteAllBytes($configPath, $origCfg) } elseif (Test-Path $configPath) { Remove-Item $configPath -Force -ErrorAction SilentlyContinue }
}
