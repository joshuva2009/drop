$ErrorActionPreference = 'Stop'

$coreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
$testVideo = 'q:\drop\test_loop.mp4'
$testImage = 'q:\drop\.tmp_sprint1_still.png'

if (-not (Test-Path $coreExe)) { throw "drop_core.exe not found at $coreExe" }
if (-not (Test-Path $testVideo)) { throw "test_loop.mp4 not found at $testVideo" }

& cmd /c "ffmpeg -y -f lavfi -i color=c=#0D0D12:s=1920x1080 -frames:v 1 `"$testImage`" >nul 2>&1"
if (-not (Test-Path $testImage)) { throw 'Failed generating test PNG' }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$backupCfg = if (Test-Path $configPath) { Get-Content $configPath -Raw } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }

Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

function Invoke-DropIpc($cmd, $payload = $null) {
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
        $resp = $respLine | ConvertFrom-Json
        if (-not $resp.ok) { throw "IPC '$cmd' failed: $($resp.error)" }
        return $resp.data
    } finally {
        $p.Dispose()
    }
}

$proc = Start-Process -FilePath $coreExe -ArgumentList '--silent' -PassThru
try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    # 1. Idle stats verification
    $idle = Invoke-DropIpc 'get_stats'
    if ($idle.monitors.Count -lt 1) { throw 'Expected at least 1 enumerated monitor' }
    if ($idle.media_kind -ne 'none') { throw "Expected media_kind='none', got '$($idle.media_kind)'" }
    if ([math]::Abs([double]$idle.playback_rate - 1.0) -gt 0.01) { throw "Expected playback_rate=1.0, got '$($idle.playback_rate)'" }
    if (-not $idle.hotkeys_enabled) { throw 'Expected hotkeys_enabled=true' }
    if ([int]$idle.cold_pause_sec -ne 5) { throw "Expected cold_pause_sec=5, got '$($idle.cold_pause_sec)'" }

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }

    # 2. Load 1080p MP4 + test playback_rate + monitor_mode
    $null = Invoke-DropIpc 'set_wallpaper' @{ path = $testVideo; scaling = 'fill'; fps = 60; muted = $true }
    Start-Sleep -Milliseconds 1500
    $mp4Stats = Invoke-DropIpc 'get_stats'
    if ($mp4Stats.media_kind -ne 'video') { throw "Expected media_kind='video', got '$($mp4Stats.media_kind)'" }

    $null = Invoke-DropIpc 'set_playback_rate' @{ rate = 0.75 }
    $r75 = Invoke-DropIpc 'get_stats'
    if ([math]::Abs([double]$r75.playback_rate - 0.75) -gt 0.02) { throw "Expected playback_rate=0.75, got '$($r75.playback_rate)'" }
    $null = Invoke-DropIpc 'set_playback_rate' @{ rate = 1.0 }

    $null = Invoke-DropIpc 'set_monitor_mode' @{ mode = 'clone' }
    $cloneStats = Invoke-DropIpc 'get_stats'
    if ($cloneStats.monitor_mode -ne 'clone') { throw "Expected monitor_mode='clone', got '$($cloneStats.monitor_mode)'" }
    $null = Invoke-DropIpc 'set_monitor_mode' @{ mode = 'per_monitor' }

    # 3. Load Static Image (.png) and verify decoder released (media_kind == 'image')
    $null = Invoke-DropIpc 'set_wallpaper' @{ path = $testImage; scaling = 'fill' }
    Start-Sleep -Milliseconds 1500
    $imgStats = Invoke-DropIpc 'get_stats'
    if ($imgStats.media_kind -ne 'image') { throw "Expected media_kind='image', got '$($imgStats.media_kind)'" }
    if ($imgStats.video_width -ne 1920 -or $imgStats.video_height -ne 1080) {
        throw "Expected image 1920x1080, got $($imgStats.video_width)x$($imgStats.video_height)"
    }

    # 4. Test Playlist + next_wallpaper
    $null = Invoke-DropIpc 'set_playlist' @{
        enabled          = $true
        interval_minutes = 15
        shuffle          = $false
        items            = @($testVideo, $testImage)
        current_index    = 0
    }
    $n1 = Invoke-DropIpc 'next_wallpaper'
    Start-Sleep -Milliseconds 700
    $s1 = Invoke-DropIpc 'get_stats'
    $n2 = Invoke-DropIpc 'next_wallpaper'
    Start-Sleep -Milliseconds 1200
    $s2 = Invoke-DropIpc 'get_stats'

    if ($s1.media_kind -ne 'image' -or $s2.media_kind -ne 'video') {
        throw "Playlist rotation failed: s1=$($s1.media_kind), s2=$($s2.media_kind)"
    }

    # 5. Shutdown cleanly
    $null = Invoke-DropIpc 'shutdown'
    $exited = $proc.WaitForExit(5000)
    if (-not $exited) {
        $proc.Kill()
        throw 'drop_core.exe did not exit cleanly on shutdown'
    }

    Write-Output '=== Sprint 1 IPC & Feature Verification ==='
    Write-Output ("Monitors Detected: {0} (Primary: {1} {2}x{3})" -f $idle.monitors.Count, $idle.monitors[0].id, $idle.monitors[0].width, $idle.monitors[0].height)
    Write-Output ("Idle: state={0} media_kind={1} rate={2} hotkeys={3} cold_pause_sec={4} privMB={5}" -f $idle.state, $idle.media_kind, $idle.playback_rate, $idle.hotkeys_enabled, $idle.cold_pause_sec, $idle.private_mb)
    Write-Output ("1080p MP4: state={0} media_kind={1} res={2}x{3} privMB={4} wsMB={5}" -f $mp4Stats.state, $mp4Stats.media_kind, $mp4Stats.video_width, $mp4Stats.video_height, $mp4Stats.private_mb, $mp4Stats.ram_mb)
    Write-Output ("Static PNG: state={0} media_kind={1} res={2}x{3} privMB={4} wsMB={5}" -f $imgStats.state, $imgStats.media_kind, $imgStats.video_width, $imgStats.video_height, $imgStats.private_mb, $imgStats.ram_mb)
    Write-Output ("Playlist Next: step1={0}({1}) -> step2={2}({3}) | CleanExit={4}" -f $n1.current_index, $s1.media_kind, $n2.current_index, $s2.media_kind, $exited)
}
finally {
    if (-not $proc.HasExited) { $proc.Kill() }
    Remove-Item $testImage -Force -ErrorAction SilentlyContinue
    if ($null -ne $backupCfg) { Set-Content -Path $configPath -Value $backupCfg -NoNewline }
    elseif (Test-Path $configPath) { Remove-Item $configPath -Force }
}
