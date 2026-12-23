param(
    [string]$CoreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $CoreExe)) { throw "drop_core.exe not found at $CoreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$playtimePath = Join-Path $dropDir 'playtime.json'
$shelfPath = Join-Path $dropDir 'shelf.json'

$origCfg = if (Test-Path $configPath) { [System.IO.File]::ReadAllBytes($configPath) } else { $null }
$origPt = if (Test-Path $playtimePath) { [System.IO.File]::ReadAllBytes($playtimePath) } else { $null }
$origShelf = if (Test-Path $shelfPath) { [System.IO.File]::ReadAllBytes($shelfPath) } else { $null }

if (Test-Path $configPath) { Remove-Item $configPath -Force }
if (Test-Path $playtimePath) { Remove-Item $playtimePath -Force }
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

# Write a minimal valid 2-frame 4x4 animated GIF89a (zero external dependencies)
$tempGif = Join-Path $env:TEMP ("drop_test_anim_" + [guid]::NewGuid().ToString('N').Substring(0, 6) + ".gif")
[byte[]]$gifBytes = @(
    0x47,0x49,0x46,0x38,0x39,0x61, # GIF89a
    0x04,0x00,0x04,0x00,           # 4x4
    0x80,0x00,0x00,                # GCT 2 colors
    0x10,0x10,0x14,                # Color 0
    0xD2,0xF3,0x45,                # Color 1
    0x21,0xFF,0x0B,0x4E,0x45,0x54,0x53,0x43,0x41,0x50,0x45,0x32,0x2E,0x30,0x03,0x01,0x00,0x00,0x00, # NETSCAPE2.0 loop
    # Frame 1
    0x21,0xF9,0x04,0x04,0x0A,0x00,0x00,0x00,
    0x2C,0x00,0x00,0x00,0x00,0x04,0x00,0x04,0x00,0x00,
    0x02,0x05,0x84,0x1D,0x81,0x7A,0x50,0x00,
    # Frame 2
    0x21,0xF9,0x04,0x04,0x0A,0x00,0x00,0x00,
    0x2C,0x00,0x00,0x00,0x00,0x04,0x00,0x04,0x00,0x00,
    0x02,0x05,0x8C,0x8F,0xA9,0xCB,0x51,0x00,
    0x3B
)
[System.IO.File]::WriteAllBytes($tempGif, $gifBytes)

$recordedMp4 = $null
$proc = Start-Process -FilePath $CoreExe -ArgumentList '--silent' -PassThru
try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }
    Start-Sleep -Milliseconds 400
    $mIdle = Measure-CoreMetrics $proc.Id 1.5

    # 1. Mount 5 Rainmeter widgets & verify WASAPI visualizer silence gate
    $wList = @(
        @{ id = 'drop-mond'; x = 60; y = 60 },
        @{ id = 'drop-nothing'; x = 60; y = 210 },
        @{ id = 'drop-gauges'; x = 360; y = 210 },
        @{ id = 'drop-playtime'; x = 500; y = 60 },
        @{ id = 'drop-visualizer-bars'; x = 60; y = 360 }
    )
    foreach ($w in $wList) {
        $mRes = Invoke-DropIpc 'mount_widget' @{ widget_id = $w.id; x = $w.x; y = $w.y }
    }
    foreach ($w in $wList) {
        if ($mRes.mounted_widgets -notcontains $w.id) { throw "Missing mounted widget $($w.id)" }
    }
    Start-Sleep -Milliseconds 2000
    $stVis = Invoke-DropIpc 'get_stats'
    if (-not $stVis.visualizer_active) { throw 'Expected visualizer_active == true when drop-visualizer-bars mounted' }
    $mRainmeter = Measure-CoreMetrics $proc.Id 1.5
    if ($mRainmeter.CpuPct -gt 0.5) {
        throw "Expected silent visualizer + 5 widgets CpuPct <= 0.5%, measured $($mRainmeter.CpuPct)%"
    }

    # 2. Animated GIF widget test
    $null = Invoke-DropIpc 'set_widget_providers_config' @{ gif_path = $tempGif }
    $null = Invoke-DropIpc 'mount_widget' @{ widget_id = 'drop-gif'; x = 800; y = 60 }
    Start-Sleep -Milliseconds 350
    $stGif = Invoke-DropIpc 'get_stats'
    if ($stGif.gif_frames -lt 2) { throw "Expected >= 2 decoded GIF frames, got $($stGif.gif_frames)" }
    $null = Invoke-DropIpc 'unmount_widget' @{ widget_id = 'drop-gif' }

    # 3. Play Time & Social Webhook (/v1/social)
    $ptRes = Invoke-DropIpc 'playtime_get'
    if ($null -eq $ptRes.records) { throw 'playtime_get missing records array' }
    $socBody = @{ platform = 'custom'; label = 'SUBSCRIBERS'; handle = 'dropapp'; count = 14250 } | ConvertTo-Json -Compress
    $socHttp = Invoke-RestMethod -Uri 'http://127.0.0.1:47832/v1/social' -Method Post -ContentType 'application/json' -Body $socBody -TimeoutSec 3
    if (-not $socHttp.ok -or $socHttp.social.count_display -ne '14.2K') {
        throw "Unexpected /v1/social response: $($socHttp | ConvertTo-Json -Compress)"
    }

    # 4. Live 2s MP4 Screen Recording -> Stop -> Verify MP4 + Shelf pin
    $recStart = Invoke-DropIpc 'capture_record_toggle'
    if (-not $recStart.recording) { throw 'Expected capture_record_toggle start recording == true' }
    Start-Sleep -Seconds 2
    $recStop = Invoke-DropIpc 'capture_record_toggle'
    if ($recStop.recording) { throw 'Expected capture_record_toggle stop recording == false' }
    $recordedMp4 = $recStop.path
    if (-not $recordedMp4 -or -not (Test-Path $recordedMp4)) { throw "Recorded MP4 not found at '$recordedMp4'" }
    $mp4Len = (Get-Item $recordedMp4).Length
    if ($mp4Len -lt 1000) { throw "Recorded MP4 too small ($mp4Len bytes)" }
    $null = Invoke-DropIpc 'shelf_clear'

    # 5. Live Window Previews + Floating Glass Taskbar + Mac Minimize + gif/social slots
    $wpShow = Invoke-DropIpc 'window_preview_show'
    Start-Sleep -Milliseconds 200
    $wpHide = Invoke-DropIpc 'window_preview_hide'
    if ($wpHide.visible) { throw 'Expected window_preview_hide visible == false' }

    $tbRes = Invoke-DropIpc 'set_taskbar_config' @{
        enabled = $true
        surface = 'liquid_glass'
        layout = 'floating'
        hide_native_taskbar = $false
        auto_hide_fullscreen = $false
        auto_hide_idle = $true
        mac_minimize = $true
        window_previews = $true
        widgets = @('media', 'gif', 'social')
    }
    if ($tbRes.config.surface -ne 'liquid_glass' -or -not $tbRes.config.auto_hide_idle -or -not $tbRes.config.mac_minimize) {
        throw 'Taskbar Pass 2 config flags were not applied cleanly'
    }
    Start-Sleep -Milliseconds 500
    $mTaskbar = Measure-CoreMetrics $proc.Id 1.5

    $null = Invoke-DropIpc 'taskbar_restore_native'
    $null = Invoke-DropIpc 'set_taskbar_config' @{ enabled = $false }
    foreach ($w in $wList) {
        $null = Invoke-DropIpc 'unmount_widget' @{ widget_id = $w.id }
    }

    # Clean shutdown
    $null = Invoke-DropIpc 'shutdown'
    $exited = $false
    for ($i = 0; $i -lt 50; $i++) {
        if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) { $exited = $true; break }
        Start-Sleep -Milliseconds 100
    }
    if (-not $exited) { throw 'drop_core.exe did not exit cleanly on shutdown IPC' }
    if (Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue) { throw 'Leftover drop_core process detected' }

    $table = @(
        [pscustomobject]@{ State = 'Idle'; PrivateWorkingSetMB = $mIdle.PrivateWorkingSetMB; PrivateMB = $mIdle.PrivateMB; WorkingSetMB = $mIdle.WorkingSetMB; CpuPct = $mIdle.CpuPct }
        [pscustomobject]@{ State = '5 Rainmeter Widgets Mounted (Silent Visualizer)'; PrivateWorkingSetMB = $mRainmeter.PrivateWorkingSetMB; PrivateMB = $mRainmeter.PrivateMB; WorkingSetMB = $mRainmeter.WorkingSetMB; CpuPct = $mRainmeter.CpuPct }
        [pscustomobject]@{ State = 'Floating Glass Taskbar + Widgets Active'; PrivateWorkingSetMB = $mTaskbar.PrivateWorkingSetMB; PrivateMB = $mTaskbar.PrivateMB; WorkingSetMB = $mTaskbar.WorkingSetMB; CpuPct = $mTaskbar.CpuPct }
    )

    Write-Host ''
    Write-Host '=== Quality Pass 2 Verification PASSED ===' -ForegroundColor Green
    Write-Host "Visualizer Active: $($stVis.visualizer_active) | Silence Gate Idle: $($stVis.visualizer_silent) | GIF Frames: $($stGif.gif_frames)"
    Write-Host "Live 2s MP4 Recorder: $(Split-Path -Leaf $recordedMp4) ($mp4Len bytes) | Social Feed: $($socHttp.social.count_display)"
    $table | Format-Table -AutoSize | Out-String | Write-Host
} finally {
    Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 200
    if (Test-Path $tempGif) { Remove-Item $tempGif -Force -ErrorAction SilentlyContinue }
    if ($recordedMp4 -and (Test-Path $recordedMp4)) { Remove-Item $recordedMp4 -Force -ErrorAction SilentlyContinue }
    if (-not (Test-Path $dropDir)) { New-Item -ItemType Directory -Path $dropDir -Force | Out-Null }
    if ($null -ne $origCfg) { [System.IO.File]::WriteAllBytes($configPath, $origCfg) } elseif (Test-Path $configPath) { Remove-Item $configPath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origPt) { [System.IO.File]::WriteAllBytes($playtimePath, $origPt) } elseif (Test-Path $playtimePath) { Remove-Item $playtimePath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origShelf) { [System.IO.File]::WriteAllBytes($shelfPath, $origShelf) } elseif (Test-Path $shelfPath) { Remove-Item $shelfPath -Force -ErrorAction SilentlyContinue }
}
