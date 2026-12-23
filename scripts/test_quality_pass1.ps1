param(
    [string]$CoreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $CoreExe)) { throw "drop_core.exe not found at $CoreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$clipPath = Join-Path $dropDir 'clipboard.dat'
$shelfPath = Join-Path $dropDir 'shelf.json'

$origCfg = if (Test-Path $configPath) { [System.IO.File]::ReadAllBytes($configPath) } else { $null }
$origClip = if (Test-Path $clipPath) { [System.IO.File]::ReadAllBytes($clipPath) } else { $null }
$origShelf = if (Test-Path $shelfPath) { [System.IO.File]::ReadAllBytes($shelfPath) } else { $null }

if (Test-Path $configPath) { Remove-Item $configPath -Force }
if (Test-Path $clipPath) { Remove-Item $clipPath -Force }
if (Test-Path $shelfPath) { Remove-Item $shelfPath -Force }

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

$origPowerMode = $null
$createdShot = $null
$proc = Start-Process -FilePath $CoreExe -ArgumentList '--silent' -PassThru
try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }
    $st0 = Invoke-DropIpc 'get_stats'
    $origPowerMode = if ($st0.power_mode) { $st0.power_mode } else { 'balanced' }

    # 1. Surface themes, accent_hex, scrubber_style cycling
    foreach ($surf in @('obsidian', 'liquid_glass', 'sakura', 'rose', 'peach')) {
        $r = Invoke-DropIpc 'set_island_config' @{ theme = $surf }
        if ($r.island.theme -ne $surf) { throw "Expected theme '$surf', got '$($r.island.theme)'" }
    }
    foreach ($sc in @('bar', 'waveform', 'dots')) {
        $r = Invoke-DropIpc 'set_island_config' @{ scrubber_style = $sc }
        if ($r.island.scrubber_style -ne $sc) { throw "Expected scrubber '$sc', got '$($r.island.scrubber_style)'" }
    }
    $rTheme = Invoke-DropIpc 'set_island_config' @{
        theme = 'liquid_glass'
        accent_hex = '#10B981'
        scrubber_style = 'waveform'
    }
    if ($rTheme.island.accent_hex -ne '#10B981') { throw 'Failed setting accent_hex' }

    # 2. Power Mode switching & Audio Device enumeration
    $pmRes = Invoke-DropIpc 'power_mode_set' @{ mode = 'battery' }
    if ($pmRes.power_mode -ne 'battery') { throw "Expected power_mode 'battery', got '$($pmRes.power_mode)'" }
    $stPm = Invoke-DropIpc 'get_stats'
    if ($stPm.power_mode -ne 'battery') { throw 'get_stats.power_mode did not reflect battery' }
    $null = Invoke-DropIpc 'power_mode_set' @{ mode = $origPowerMode }

    $aud = Invoke-DropIpc 'audio_list_devices'
    if ($null -eq $aud.render -or $null -eq $aud.capture) { throw 'audio_list_devices missing render/capture arrays' }

    # 3. Quick App slots set + remove
    $qaSet = Invoke-DropIpc 'island_set_quick_app' @{ slot = 0; name = 'Notepad'; exe_path = 'C:\Windows\System32\notepad.exe'; args = '' }
    if ($qaSet.quick_apps.Count -lt 1 -or $qaSet.quick_apps[0].name -ne 'Notepad') { throw 'island_set_quick_app failed' }
    $qaRem = Invoke-DropIpc 'island_remove_quick_app' @{ slot = 0 }
    if ($qaRem.quick_apps.Count -ne 0) { throw 'island_remove_quick_app did not clear trailing slot' }

    # 4. Clipboard Snippets + DPAPI verification
    $secretToken = 'QP1_DPAPI_CANARY_982173'
    $snip = Invoke-DropIpc 'clipboard_add_snippet' @{ title = 'QA Canary'; text = "echo $secretToken" }
    if (-not $snip.item -or $snip.item.kind -ne 'snippets') { throw 'clipboard_add_snippet did not return snippets item' }
    if (-not (Test-Path $clipPath)) { throw 'clipboard.dat not written after adding snippet' }
    $clipRawText = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($clipPath))
    if ($clipRawText.Contains($secretToken)) { throw 'SECURITY FAIL: clipboard.dat contained plaintext snippet secret!' }
    $delSnip = Invoke-DropIpc 'clipboard_delete_snippet' @{ id = $snip.item.id }
    if (-not $delSnip.deleted) { throw 'clipboard_delete_snippet returned false' }

    # 5. Screenshot Capture -> Shelf Pin
    $shotRes = Invoke-DropIpc 'capture_screenshot'
    $createdShot = $shotRes.path
    if (-not $createdShot -or -not (Test-Path $createdShot)) { throw "capture_screenshot did not create PNG at '$createdShot'" }
    if ($shotRes.shelf_count -lt 1) { throw 'capture_screenshot did not pin file to Shelf' }
    $null = Invoke-DropIpc 'shelf_clear'

    # 6. Bento Drag-Off Widget Mounting
    $bentoRes = Invoke-DropIpc 'bento_drag_mount' @{ card = 'weather'; x = 240; y = 220 }
    if ($bentoRes.mounted_widget -ne 'drop-weather') { throw "Unexpected bento_drag_mount id: $($bentoRes.mounted_widget)" }
    if ($bentoRes.mounted_widgets -notcontains 'drop-weather') { throw 'drop-weather not in mounted_widgets after bento_drag_mount' }
    $null = Invoke-DropIpc 'unmount_widget' @{ widget_id = 'drop-weather' }

    # 7. Memory & CPU measurements across states
    $null = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $false }
    Start-Sleep -Milliseconds 900
    $mResting = Measure-CoreMetrics $proc.Id 1.5
    if ($mResting.CpuPct -gt 0.1) { throw "Expected 0% resting CPU (<=0.1%), measured $($mResting.CpuPct)%" }

    $null = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $true; tab = 'controls' }
    Start-Sleep -Milliseconds 600
    $mControls = Measure-CoreMetrics $proc.Id 1.5

    $null = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $true; tab = 'bento' }
    Start-Sleep -Milliseconds 600
    $mBento = Measure-CoreMetrics $proc.Id 1.5

    $null = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $false }
    Start-Sleep -Milliseconds 400

    # Clean shutdown
    $null = Invoke-DropIpc 'shutdown'
    $exited = $false
    for ($i = 0; $i -lt 50; $i++) {
        if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) { $exited = $true; break }
        Start-Sleep -Milliseconds 100
    }
    if (-not $exited) { throw 'drop_core.exe did not exit cleanly on shutdown IPC' }
    $leftover = Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue
    if ($leftover) { throw 'Leftover drop_core process detected' }

    $table = @(
        [pscustomobject]@{ State = 'Resting (Liquid Glass)'; PrivateWorkingSetMB = $mResting.PrivateWorkingSetMB; PrivateMB = $mResting.PrivateMB; WorkingSetMB = $mResting.WorkingSetMB; CpuPct = $mResting.CpuPct }
        [pscustomobject]@{ State = 'Expanded (Control Center)'; PrivateWorkingSetMB = $mControls.PrivateWorkingSetMB; PrivateMB = $mControls.PrivateMB; WorkingSetMB = $mControls.WorkingSetMB; CpuPct = $mControls.CpuPct }
        [pscustomobject]@{ State = 'Expanded (Bento Deck)'; PrivateWorkingSetMB = $mBento.PrivateWorkingSetMB; PrivateMB = $mBento.PrivateMB; WorkingSetMB = $mBento.WorkingSetMB; CpuPct = $mBento.CpuPct }
    )

    Write-Host ''
    Write-Host '=== Quality Pass 1 Verification PASSED ===' -ForegroundColor Green
    Write-Host "Power Mode Restored: $origPowerMode | Render Devices: $($aud.render.Count) | Capture Devices: $($aud.capture.Count) | Camera Present: $($aud.has_camera)"
    Write-Host "Screenshot Verified: $(Split-Path -Leaf $createdShot) | DPAPI Clipboard Ciphertext Verified | Bento Drag-Off -> drop-weather OK"
    $table | Format-Table -AutoSize | Out-String | Write-Host
} finally {
    if ($origPowerMode) {
        try {
            $null = Invoke-DropIpcRaw 'power_mode_set' @{ mode = $origPowerMode }
        } catch {}
    }
    Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 200
    if ($createdShot -and (Test-Path $createdShot)) {
        Remove-Item $createdShot -Force -ErrorAction SilentlyContinue
    }
    if (-not (Test-Path $dropDir)) { New-Item -ItemType Directory -Path $dropDir -Force | Out-Null }
    if ($null -ne $origCfg) { [System.IO.File]::WriteAllBytes($configPath, $origCfg) } elseif (Test-Path $configPath) { Remove-Item $configPath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origClip) { [System.IO.File]::WriteAllBytes($clipPath, $origClip) } elseif (Test-Path $clipPath) { Remove-Item $clipPath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origShelf) { [System.IO.File]::WriteAllBytes($shelfPath, $origShelf) } elseif (Test-Path $shelfPath) { Remove-Item $shelfPath -Force -ErrorAction SilentlyContinue }
}
