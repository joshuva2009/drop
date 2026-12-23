param(
    [string]$CoreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $CoreExe)) { throw "drop_core.exe not found at $CoreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$widgetsDir = Join-Path $dropDir 'widgets'
$origCfg = if (Test-Path $configPath) { [System.IO.File]::ReadAllBytes($configPath) } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }

& powershell -NoProfile -ExecutionPolicy Bypass -File 'q:\drop\scripts\shutdown_drop.ps1' | Out-Null
Get-Process drop_core -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class WidgetHwndProbe {
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassNameW(IntPtr hWnd, System.Text.StringBuilder buf, int maxCount);
}
'@ -ErrorAction SilentlyContinue

function Invoke-DropIpc($cmd, $payload = $null) {
    $req = @{ id = [guid]::NewGuid().ToString('N').Substring(0, 8); cmd = $cmd }
    if ($null -ne $payload) { $req.payload = $payload }
    $p = New-Object System.IO.Pipes.NamedPipeClientStream('.', 'drop_core_ipc', [System.IO.Pipes.PipeDirection]::InOut)
    try {
        $p.Connect(4000)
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

$proc = Start-Process -FilePath $CoreExe -ArgumentList '--silent' -PassThru
$tempIcs = Join-Path $env:TEMP "drop_widget_qa_$([guid]::NewGuid().ToString('N').Substring(0,6)).ics"

try {
    $ready = $false
    for ($i = 0; $i -lt 40; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    Write-Host '=== [1/7] Catalog Verification (27 Widgets) ===' -ForegroundColor Cyan
    $cat = (Invoke-DropIpc 'widgets_catalog').catalog
    if ($cat.Count -ne 27) { throw "Expected 27 catalog widgets, got $($cat.Count)" }
    foreach ($item in $cat) {
        if (-not $item.kind -or -not $item.supported_sizes -or $item.supported_sizes.Count -eq 0) {
            throw "Invalid catalog metadata for $($item.kind)"
        }
    }
    Write-Host "Catalog OK: $($cat.Count) widgets validated." -ForegroundColor Green

    Write-Host '=== [2/7] 27-Widget Spawn, Resize, Material & Destroy Smoke ===' -ForegroundColor Cyan
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'clean_slate' }
    foreach ($item in $cat) {
        $addRes = Invoke-DropIpc 'widget_add' @{ kind = $item.kind }
        $inst = $addRes.instance
        if (-not $inst -or $inst.hwnd -eq 0) { throw "Failed spawning HWND for $($item.kind)" }
        $sb = New-Object System.Text.StringBuilder 64
        $null = [WidgetHwndProbe]::GetClassNameW([IntPtr]$inst.hwnd, $sb, 64)
        if ($sb.ToString() -ne 'DropWidgetWindow') { throw "Unexpected HWND class '$($sb.ToString())' for $($item.kind)" }
        foreach ($sz in $item.supported_sizes) {
            $null = Invoke-DropIpc 'widget_update' @{ instance_id = $inst.instance_id; size = $sz }
        }
        $null = Invoke-DropIpc 'widget_update' @{ instance_id = $inst.instance_id; material = 'obsidian' }
        $null = Invoke-DropIpc 'widget_update' @{ instance_id = $inst.instance_id; material = 'liquid_glass' }
        $null = Invoke-DropIpc 'widget_remove' @{ instance_id = $inst.instance_id }
    }
    $afterSmoke = Invoke-DropIpc 'widgets_list'
    if ($afterSmoke.instances.Count -ne 0) { throw "Expected 0 instances after smoke teardown, got $($afterSmoke.instances.Count)" }
    Write-Host '24-widget spawn/resize/material/destroy smoke passed!' -ForegroundColor Green

    Write-Host '=== [3/7] Data & Persistence Tests (Tasks, Habits, Pomodoro, ICS, Notes) ===' -ForegroundColor Cyan
    $tAdd = Invoke-DropIpc 'widgets_data_action' @{ target = 'tasks'; action = 'add'; text = 'QA Automated Task' }
    $tid = ($tAdd.item).id
    if (-not $tid) { throw 'Failed adding task via widgets_data_action' }
    $tTog = Invoke-DropIpc 'widgets_data_action' @{ target = 'tasks'; action = 'toggle'; id = $tid }
    if (-not $tTog.toggled) { throw 'Task toggle returned false' }
    $tasksDisk = Get-Content (Join-Path $widgetsDir 'tasks.json') -Raw | ConvertFrom-Json
    if (-not ($tasksDisk.lists.default | Where-Object { $_.id -eq $tid -and $_.done })) {
        throw 'Task done state did not persist cleanly in tasks.json'
    }
    $null = Invoke-DropIpc 'widgets_data_action' @{ target = 'tasks'; action = 'delete'; id = $tid }

    $hRes = Invoke-DropIpc 'widgets_data_action' @{ target = 'habits'; action = 'toggle_today'; habit_id = 'build' }
    if ($null -eq $hRes.streak) { throw 'Habits streak missing' }

    $null = Invoke-DropIpc 'widget_add' @{ kind = 'pomodoro-focus' }
    $null = Invoke-DropIpc 'timer_action' @{ action = 'reset' }
    $null = Invoke-DropIpc 'timer_action' @{ action = 'start' }
    Start-Sleep -Milliseconds 1350
    $stPomo = Invoke-DropIpc 'get_stats'
    if (-not $stPomo.focus.pomodoro_running) { throw 'Pomodoro failed to start' }
    if ($stPomo.focus.remaining_sec -ge ($stPomo.focus.focus_min * 60)) {
        throw "Pomodoro countdown did not tick down (remaining=$($stPomo.focus.remaining_sec))"
    }
    $null = Invoke-DropIpc 'timer_action' @{ action = 'reset' }

    $nRes = Invoke-DropIpc 'widgets_data_action' @{ target = 'notes'; action = 'update'; title = 'QA'; content = '# QA Note' }
    if ($nRes.note.title -ne 'QA') { throw 'Note persistence failed' }

    $evStartUtc = ([DateTime]::UtcNow.AddMinutes(45)).ToString('yyyyMMddTHHmmssZ')
    $evEndUtc = ([DateTime]::UtcNow.AddMinutes(75)).ToString('yyyyMMddTHHmmssZ')
@"
BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
SUMMARY:Drop QA Sync
DTSTART:$evStartUtc
DTEND:$evEndUtc
URL:https://meet.google.com/qa-drop
END:VEVENT
END:VCALENDAR
"@ | Set-Content -Path $tempIcs -Encoding UTF8
    $null = Invoke-DropIpc 'widget_add' @{ kind = 'calendar-upnext'; settings = @{ ics_path = $tempIcs } }
    Start-Sleep -Milliseconds 600
    $icsRes = Invoke-DropIpc 'widgets_data_action' @{ target = 'calendar'; action = 'list'; ics_path = $tempIcs }
    if (-not ($icsRes.events | Where-Object { $_.title -eq 'Drop QA Sync' })) {
        throw 'Local .ics event was not parsed by calendar_upnext'
    }
    Write-Host 'Data & persistence tests passed.' -ForegroundColor Green

    Write-Host '=== [2b/7] Aesthetic Widgets (6 Clock Styles + Edge Visualizer + Corner Badge) ===' -ForegroundColor Cyan
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'clean_slate' }
    $ca = (Invoke-DropIpc 'widget_add' @{ kind = 'clock-aesthetic' }).instance
    foreach ($style in @('mond_stencil', 'milk_editorial', 'anime_glow', 'nothing_dots', 'vogue_serif', 'tokyo_vertical')) {
        foreach ($ink in @('light', 'dark')) {
            $null = Invoke-DropIpc 'widget_update' @{ instance_id = $ca.instance_id; settings = @{ preset = $style; ink = $ink; glow = ($style -eq 'anime_glow') } }
        }
    }
    $null = Invoke-DropIpc 'widget_remove' @{ instance_id = $ca.instance_id }
    $ve = (Invoke-DropIpc 'widget_add' @{ kind = 'visualizer-edge' }).instance
    foreach ($anc in @('top_hanging', 'bottom_rising', 'center_mirror')) {
        $null = Invoke-DropIpc 'widget_update' @{ instance_id = $ve.instance_id; settings = @{ anchor = $anc; ink = 'light' } }
    }
    $null = Invoke-DropIpc 'widget_remove' @{ instance_id = $ve.instance_id }
    $mb = (Invoke-DropIpc 'widget_add' @{ kind = 'media-badge' }).instance
    $null = Invoke-DropIpc 'widget_update' @{ instance_id = $mb.instance_id; settings = @{ ink = 'dark'; show_controls_on_hover = $true } }
    $null = Invoke-DropIpc 'widget_remove' @{ instance_id = $mb.instance_id }
    Write-Host 'Aesthetic widgets smoke passed (6 clock styles x 2 inks + 3 visualizer anchors + media-badge).' -ForegroundColor Green

    Write-Host '=== [4/7] Presets Layout Overlap Check & Export/Import Round-Trip ===' -ForegroundColor Cyan
    foreach ($presetId in @('apple_minimal', 'developer_cockpit', 'focus_studio', 'aesthetic_music', 'mond_dark', 'milk_manga')) {
        $pRes = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = $presetId }
        $list = $pRes.instances
        if ($list.Count -lt 3) { throw "Preset '$presetId' mounted too few widgets ($($list.Count))" }
        for ($i = 0; $i -lt $list.Count; $i++) {
            $a = $list[$i]
            if ($a.y -lt 56) { throw "Preset '$presetId' widget $($a.kind) violated 56px Island top clearance (y=$($a.y))" }
            for ($j = $i + 1; $j -lt $list.Count; $j++) {
                $b = $list[$j]
                $overlapX = ($a.x -lt ($b.x + $b.width)) -and (($a.x + $a.width) -gt $b.x)
                $overlapY = ($a.y -lt ($b.y + $b.height)) -and (($a.y + $a.height) -gt $b.y)
                if ($overlapX -and $overlapY) {
                    throw "Preset '$presetId' overlap detected between $($a.kind) and $($b.kind)"
                }
            }
        }
    }
    $exported = Invoke-DropIpc 'widgets_export_layout'
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'clean_slate' }
    if ((Invoke-DropIpc 'widgets_list').instances.Count -ne 0) { throw 'clean_slate did not clear all widgets' }
    $imported = Invoke-DropIpc 'widgets_import_layout' @{ bundle = $exported.bundle }
    if ($imported.instances.Count -lt 3) { throw 'Export/Import round-trip lost instances' }
    Write-Host 'All 5 presets + Export/Import round-trip passed with zero overlaps.' -ForegroundColor Green

    Write-Host '=== [5/7] Locking, Desktop Peek & Occlusion Freeze Verification ===' -ForegroundColor Cyan
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'apple_minimal' }
    $null = Invoke-DropIpc 'widgets_set_global' @{ lock_all = $true }
    $pkOn = Invoke-DropIpc 'widgets_toggle_peek' @{ active = $true }
    if (-not $pkOn.desktop_peek_active) { throw 'widgets_toggle_peek failed activating Peek' }
    $pkOff = Invoke-DropIpc 'widgets_toggle_peek' @{ active = $false }
    if ($pkOff.desktop_peek_active) { throw 'widgets_toggle_peek failed deactivating Peek' }
    $null = Invoke-DropIpc 'widgets_set_global' @{ lock_all = $false }

    # Cover primary monitor with an opaque maximized WinForms window to trigger PauseMonitor occlusion
    $cover = New-Object System.Windows.Forms.Form
    $cover.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
    $cover.WindowState = [System.Windows.Forms.FormWindowState]::Maximized
    $cover.BackColor = [System.Drawing.Color]::Black
    $cover.Text = 'DropQA_OccludingCover'
    $cover.Show()
    [System.Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 1200

    $sOcc1 = Invoke-DropIpc 'get_stats'
    $r1 = [uint64]$sOcc1.widget_renders_total
    $mOcc = Measure-CoreMetrics $proc.Id 2.0
    $sOcc2 = Invoke-DropIpc 'get_stats'
    $r2 = [uint64]$sOcc2.widget_renders_total
    $cover.Close()
    $cover.Dispose()

    $deltaRenders = $r2 - $r1
    Write-Host "Occluded delta_widget_renders_2s=$deltaRenders CpuPct=$($mOcc.CpuPct)%" -ForegroundColor Yellow
    if ($deltaRenders -ne 0) { throw "Expected 0 widget renders while occluded, got $deltaRenders" }
    if ($mOcc.CpuPct -gt 0.5) { throw "Expected idle/occluded CPU <= 0.5%, got $($mOcc.CpuPct)%" }

    Write-Host '=== [6/7] Legacy Backward Compatibility (drop-clock / drop-mond / drop-gauges) ===' -ForegroundColor Cyan
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'clean_slate' }
    foreach ($legId in @('drop-clock', 'drop-mond', 'drop-gauges')) {
        $mRes = Invoke-DropIpc 'mount_widget' @{ widget_id = $legId; x = 80; y = 90 }
        if (-not ($mRes.mounted_widgets -contains $legId)) {
            throw "Legacy widget '$legId' failed mounting"
        }
        $null = Invoke-DropIpc 'unmount_widget' @{ widget_id = $legId }
    }
    Write-Host 'Legacy mount/unmount compatibility passed.' -ForegroundColor Green

    Write-Host '=== [7/7] RAM Footprint Check (apple_minimal & clean_slate) ===' -ForegroundColor Cyan
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'apple_minimal' }
    Start-Sleep -Milliseconds 1000
    $mPreset = Measure-CoreMetrics $proc.Id 1.5
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'mond_dark' }
    Start-Sleep -Milliseconds 600
    $mMond = Measure-CoreMetrics $proc.Id 1.2
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'milk_manga' }
    Start-Sleep -Milliseconds 600
    $mMilk = Measure-CoreMetrics $proc.Id 1.2
    $null = Invoke-DropIpc 'widgets_apply_preset' @{ preset_id = 'clean_slate' }
    Start-Sleep -Milliseconds 500
    $mClean = Measure-CoreMetrics $proc.Id 1.0
    Write-Host "apple_minimal: PrivWS=$($mPreset.PrivateWorkingSetMB) MB Priv=$($mPreset.PrivateMB) MB WS=$($mPreset.WorkingSetMB) MB CPU=$($mPreset.CpuPct)%" -ForegroundColor Green
    Write-Host "mond_dark:     PrivWS=$($mMond.PrivateWorkingSetMB) MB Priv=$($mMond.PrivateMB) MB WS=$($mMond.WorkingSetMB) MB CPU=$($mMond.CpuPct)%" -ForegroundColor Green
    Write-Host "milk_manga:    PrivWS=$($mMilk.PrivateWorkingSetMB) MB Priv=$($mMilk.PrivateMB) MB WS=$($mMilk.WorkingSetMB) MB CPU=$($mMilk.CpuPct)%" -ForegroundColor Green
    Write-Host "clean_slate:   PrivWS=$($mClean.PrivateWorkingSetMB) MB Priv=$($mClean.PrivateMB) MB WS=$($mClean.WorkingSetMB) MB CPU=$($mClean.CpuPct)%" -ForegroundColor Green
    if ($mPreset.PrivateWorkingSetMB -ge 25.0 -or $mMond.PrivateWorkingSetMB -ge 25.0 -or $mMilk.PrivateWorkingSetMB -ge 25.0) {
        throw "Preset PrivateWorkingSetMB exceeded 25 MB budget"
    }

    Invoke-DropIpc 'shutdown' | Out-Null
    Write-Host 'ALL 7 WIDGET ECOSYSTEM QA GATES PASSED!' -ForegroundColor Green
} finally {
    if (Test-Path $tempIcs) { Remove-Item $tempIcs -Force -ErrorAction SilentlyContinue }
    if ($proc -and -not $proc.HasExited) {
        $null = $proc.WaitForExit(3000)
        if (-not $proc.HasExited) { $proc.Kill() }
    }
    if (Test-Path $configPath) { Remove-Item $configPath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origCfg) {
        [System.IO.File]::WriteAllBytes($configPath, $origCfg)
    }
}
