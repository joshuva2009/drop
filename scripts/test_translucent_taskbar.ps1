param(
    [string]$CoreExe = 'q:\drop\dist\drop_core.exe'
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $CoreExe)) { throw "drop_core.exe not found at $CoreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$tapLogPath = Join-Path $dropDir 'logs\tb_tap.log'
$origCfg = if (Test-Path $configPath) { [System.IO.File]::ReadAllBytes($configPath) } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }
$tapLogOffset = if (Test-Path $tapLogPath) { (Get-Content $tapLogPath).Count } else { 0 }

Get-Process drop_core -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public class TbShellProbe {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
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
$origAlign = $null
$origAutohide = $null

try {
    $ready = $false
    for ($i = 0; $i -lt 35; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    # 1. Confirm custom Drop Dock is completely removed / disabled
    $s0 = Invoke-DropIpc 'get_stats'
    if ($s0.taskbar.config.enabled) { throw 'Custom Drop Dock should always be disabled/removed' }
    if ([TbShellProbe]::FindWindowW('DropTaskbarWindow', $null) -ne [IntPtr]::Zero) {
        throw 'Unexpected custom DropTaskbarWindow HWND exists'
    }
    $origAlign = $s0.taskbar.alignment
    $origAutohide = [bool]$s0.taskbar.autohide
    Write-Host "=== Initial Taskbar: align=$origAlign autohide=$origAutohide backend=$($s0.taskbar.backend) ===" -ForegroundColor Cyan

    # 2. Apply Clear preset and confirm Win11 XAML TAP attaches cleanly on Build 26300
    $clearRes = Invoke-DropIpc 'translucent_tb_preset' @{ preset = 'clear'; enabled = $true }
    Start-Sleep -Milliseconds 700
    $sClear = Invoke-DropIpc 'get_stats'
    if ($sClear.taskbar.backend -ne 'win11_xaml_tap') {
        throw "Expected backend='win11_xaml_tap', got '$($sClear.taskbar.backend)'"
    }
    if (-not $sClear.taskbar.native_tb.enabled) {
        throw 'Expected native_tb.enabled == true after Clear preset'
    }
    Write-Host "    Clear attached: backend=$($sClear.taskbar.backend) state=$($sClear.taskbar.native_tb_state) boost=$($sClear.taskbar.contrast_boost)"

    # 3. Verify newly appended tb_tap.log lines show OK and zero ERR
    if (-not (Test-Path $tapLogPath)) { throw "Expected XAML TAP log at $tapLogPath" }
    $allTapLines = Get-Content $tapLogPath
    $newTapLines = if ($allTapLines.Count -gt $tapLogOffset) {
        $allTapLines[$tapLogOffset..($allTapLines.Count - 1)]
    } else { @() }
    $errLines = @($newTapLines | Where-Object { $_ -match '\bERR\b' })
    if ($errLines.Count -gt 0) {
        throw "tb_tap.log reported ERR lines: $($errLines -join ' | ')"
    }
    $okFill = @($newTapLines | Where-Object { $_ -match 'OK BackgroundFill' })
    if ($okFill.Count -eq 0) {
        throw "Expected 'OK BackgroundFill' in new tb_tap.log lines; got: $($newTapLines -join ' | ')"
    }
    Write-Host "    tb_tap.log OK entries=$($okFill.Count), ERR entries=0"

    # 4. Cycle TranslucentTB presets (Blur, Acrylic, Liquid Glass, Opaque, Paper)
    foreach ($preset in @('blur', 'acrylic', 'liquid_glass', 'opaque', 'paper')) {
        $pRes = Invoke-DropIpc 'translucent_tb_preset' @{ preset = $preset; enabled = $true }
        if (-not $pRes.native_tb.enabled) { throw "Preset '$preset' left native_tb disabled" }
        Start-Sleep -Milliseconds 180
    }
    Write-Host '    Cycled Clear / Blur / Acrylic / Liquid Glass / Opaque / Paper cleanly'

    # 5. Test Smart Auto-Contrast & Sync Pack Tint
    $null = Invoke-DropIpc 'set_pack_context' @{ pack_id = 'test-solaris'; title = 'Solaris Play'; accent_color = '#FF6B4A' }
    $enhRes = Invoke-DropIpc 'set_taskbar_config' @{
        native_tb = @{
            enabled = $true
            auto_contrast = $true
            sync_pack_tint = $true
            desktop = @{ enabled = $true; mode = 'clear'; color_hex = '#0A0A0E'; alpha = 0; show_line = $false }
        }
    }
    if (-not $enhRes.native_tb.auto_contrast -or -not $enhRes.native_tb.sync_pack_tint) {
        throw 'Expected auto_contrast=true and sync_pack_tint=true after set_taskbar_config'
    }
    Start-Sleep -Milliseconds 350

    # 5b. Test Rounded Floating Taskbar (corner_radius, margin_x, pill border) + Restore
    $rndRes = Invoke-DropIpc 'set_taskbar_config' @{
        enabled = $true
        rounded_enabled = $true
        corner_radius = 16
        margin_x = 16
        margin_bottom = 5
        show_pill_border = $true
    }
    if (-not $rndRes.native_tb.rounded_enabled -or $rndRes.native_tb.corner_radius -ne 16) {
        throw 'Expected rounded_enabled=true and corner_radius=16 after set_taskbar_config'
    }
    Start-Sleep -Milliseconds 300
    $rndOff = Invoke-DropIpc 'set_taskbar_config' @{ rounded_enabled = $false }
    if ($rndOff.native_tb.rounded_enabled) {
        throw 'Expected rounded_enabled=false after toggling off'
    }
    Start-Sleep -Milliseconds 200
    Write-Host '    Rounded Floating Taskbar toggle & geometry verified'

    # 6. Round-trip Windows 11 alignment & Auto-Hide controls (restoring original values!)
    $flipAlign = if ($origAlign -eq 'left') { 'center' } else { 'left' }
    $a1 = Invoke-DropIpc 'taskbar_set_alignment' @{ alignment = $flipAlign }
    if (-not $a1.ok -or $a1.alignment -ne $flipAlign) { throw "Alignment switch to $flipAlign failed" }
    Start-Sleep -Milliseconds 250
    $a2 = Invoke-DropIpc 'taskbar_set_alignment' @{ alignment = $origAlign }
    if (-not $a2.ok -or $a2.alignment -ne $origAlign) { throw "Alignment restore to $origAlign failed" }

    $flipAh = -not $origAutohide
    $h1 = Invoke-DropIpc 'taskbar_set_autohide' @{ autohide = $flipAh }
    if (-not $h1.ok -or ([bool]$h1.autohide -ne $flipAh)) { throw "Auto-hide switch to $flipAh failed" }
    Start-Sleep -Milliseconds 200
    $h2 = Invoke-DropIpc 'taskbar_set_autohide' @{ autohide = $origAutohide }
    if (-not $h2.ok -or ([bool]$h2.autohide -ne $origAutohide)) { throw "Auto-hide restore to $origAutohide failed" }
    Write-Host "    Alignment & Auto-Hide round-trip restored cleanly ($origAlign / autohide=$origAutohide)"

    # 7. Verify < 50 MB RAM & ~0% resting CPU
    $m = Measure-CoreMetrics $proc.Id 2.0
    Write-Host "    Metrics: PrivWS=$($m.PrivateWorkingSetMB) MB Priv=$($m.PrivateMB) MB WS=$($m.WorkingSetMB) MB CPU=$($m.CpuPct)%"
    if ($m.PrivateWorkingSetMB -ge 50.0) {
        throw "Expected PrivateWorkingSetMB < 50 MB, got $($m.PrivateWorkingSetMB) MB"
    }
    if ($m.CpuPct -gt 1.5) {
        throw "Expected low resting CPU, got $($m.CpuPct)%"
    }

    # 8. Test fail-safe restore & clean shutdown
    $rest = Invoke-DropIpc 'taskbar_restore_native'
    if ($rest.native_tb.enabled -or $rest.native_tb_state -ne 'normal') {
        throw "Expected restored normal taskbar state, got enabled=$($rest.native_tb.enabled) state=$($rest.native_tb_state)"
    }
    $null = Invoke-DropIpc 'shutdown'
    $null = $proc.WaitForExit(4000)

    $trayHwnd = [TbShellProbe]::FindWindowW('Shell_TrayWnd', $null)
    if ($trayHwnd -eq [IntPtr]::Zero -or -not [TbShellProbe]::IsWindowVisible($trayHwnd)) {
        throw 'Shell_TrayWnd not visible after shutdown restore'
    }
    Write-Host '=== TRANSLUCENT TASKBAR TEST PASSED ===' -ForegroundColor Green
} finally {
    if ($null -ne $origAlign) {
        try { $null = Invoke-DropIpc 'taskbar_set_alignment' @{ alignment = $origAlign } } catch {}
    }
    if ($null -ne $origAutohide) {
        try { $null = Invoke-DropIpc 'taskbar_set_autohide' @{ autohide = $origAutohide } } catch {}
    }
    try {
        if ($proc -and -not $proc.HasExited) {
            $proc.Kill()
        }
    } catch {}
    if ($null -ne $origCfg) {
        [System.IO.File]::WriteAllBytes($configPath, $origCfg)
    } elseif (Test-Path $configPath) {
        Remove-Item $configPath -Force -ErrorAction SilentlyContinue
    }
}
