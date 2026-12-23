$ErrorActionPreference = 'Stop'

$coreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
$testVideo1080 = 'q:\drop\test_loop.mp4'
$testVideoUltra = 'q:\drop\test_loop_ultra.mp4'

if (-not (Test-Path $coreExe)) {
    throw "drop_core.exe not found at $coreExe"
}
if (-not (Test-Path $testVideoUltra)) {
    throw "test_loop_ultra.mp4 not found at $testVideoUltra"
}

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$backupConfig = $null
if (Test-Path $configPath) {
    $backupConfig = Get-Content $configPath -Raw
    Remove-Item $configPath -Force
}

Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

function Invoke-DropIpc {
    param(
        [Parameter(Mandatory = $true)][string]$Cmd,
        [hashtable]$Payload = $null
    )

    $req = @{
        id  = [guid]::NewGuid().ToString('N').Substring(0, 8)
        cmd = $Cmd
    }
    if ($null -ne $Payload) {
        $req.payload = $Payload
    }

    $jsonLine = ($req | ConvertTo-Json -Depth 10 -Compress)
    $pipe = [System.IO.Pipes.NamedPipeClientStream]::new('.', 'drop_core_ipc', [System.IO.Pipes.PipeDirection]::InOut)
    try {
        $pipe.Connect(3000)
        $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
        $writer = [System.IO.StreamWriter]::new($pipe, $utf8NoBom, 4096, $true)
        $writer.WriteLine($jsonLine)
        $writer.Flush()
        $reader = [System.IO.StreamReader]::new($pipe, $utf8NoBom, $false, 4096, $true)
        $respLine = $reader.ReadLine()
        if ([string]::IsNullOrWhiteSpace($respLine)) {
            throw "Empty IPC response for '$Cmd'"
        }
        $resp = $respLine | ConvertFrom-Json
        if (-not $resp.ok) {
            throw "IPC '$Cmd' failed: $($resp.error)"
        }
        return $resp.data
    }
    finally {
        $pipe.Dispose()
    }
}

function Sample-Stage {
    param(
        [Parameter(Mandatory = $true)][string]$Stage,
        [Parameter(Mandatory = $true)][System.Diagnostics.Process]$Proc
    )

    $Proc.Refresh()
    $cpuStart = $Proc.TotalProcessorTime
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Milliseconds 1000
    $Proc.Refresh()
    $sw.Stop()
    $cpuEnd = $Proc.TotalProcessorTime

    $cpuPct = (($cpuEnd - $cpuStart).TotalSeconds / ($sw.Elapsed.TotalSeconds * [Environment]::ProcessorCount)) * 100.0
    $stats = Invoke-DropIpc -Cmd 'get_stats'

    return [pscustomobject]@{
        Stage        = $Stage
        State        = $stats.state
        Resolution   = "$($stats.video_width)x$($stats.video_height)"
        PrivateMB    = [math]::Round([double]$stats.private_mb, 2)
        WorkingSetMB = [math]::Round([double]$stats.ram_mb, 2)
        CpuPct       = [math]::Round($cpuPct, 2)
        GpuAdapter   = $stats.gpu_adapter
        Codecs       = ($stats.supported_codecs -join ', ')
    }
}

$proc = Start-Process -FilePath $coreExe -ArgumentList '--silent' -PassThru
$results = @()

try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try {
            $null = Invoke-DropIpc -Cmd 'get_stats'
            $ready = $true
            break
        }
        catch {
            Start-Sleep -Milliseconds 150
        }
    }
    if (-not $ready) {
        throw 'Timed out waiting for drop_core_ipc'
    }

    # 1. Idle (no wallpaper, no widgets)
    $idleRow = Sample-Stage -Stage '1. Idle (No Wallpaper)' -Proc $proc
    if ($idleRow.State -ne 'idle') {
        throw "Expected idle state='idle', got '$($idleRow.State)'"
    }
    $results += $idleRow

    $null = Invoke-DropIpc -Cmd 'set_auto_pause' -Payload @{
        fullscreen_or_maximized = $false
        battery                 = $false
        cold_pause_sec          = 2
    }
    $null = Invoke-DropIpc -Cmd 'set_pack_context' -Payload @{
        pack_id         = 'solitude'
        title           = 'Solitude'
        accent_color    = '#D2F345'
        quotes          = @('Clarity comes from removing everything unnecessary.')
        countdown_label = 'LAUNCH'
        countdown_date  = '2026-12-31'
    }

    # Verify 1080p path briefly if present
    if (Test-Path $testVideo1080) {
        $null = Invoke-DropIpc -Cmd 'set_wallpaper' -Payload @{
            path    = $testVideo1080
            scaling = 'fill'
            fps     = 30
            muted   = $true
        }
        Start-Sleep -Milliseconds 900
    }

    # 2. Active 4K 60fps MP4 Only
    $null = Invoke-DropIpc -Cmd 'set_wallpaper' -Payload @{
        path    = $testVideoUltra
        scaling = 'fill'
        fps     = 60
        muted   = $true
    }
    Start-Sleep -Milliseconds 1800
    $play4kRow = Sample-Stage -Stage '2. Playing 4K60' -Proc $proc
    if ($play4kRow.Resolution -ne '3840x2160') {
        throw "Expected 4K native resolution 3840x2160, got '$($play4kRow.Resolution)'"
    }
    $results += $play4kRow

    # 3. Active 4K60 + 3 Mounted Widgets
    $null = Invoke-DropIpc -Cmd 'mount_widget' -Payload @{
        widget_id = 'drop-clock'; x = 64; y = 64; skin = 'mono'; surface = 'obsidian'
    }
    $null = Invoke-DropIpc -Cmd 'mount_widget' -Payload @{
        widget_id = 'drop-quote'; x = 64; y = 208; skin = 'mono'; surface = 'smoke'
    }
    $null = Invoke-DropIpc -Cmd 'mount_widget' -Payload @{
        widget_id = 'drop-countdown'; x = 64; y = 344; skin = 'play'; palette = 'acid-lime'; shape = 'scallop'
    }
    $null = Invoke-DropIpc -Cmd 'reload_widget' -Payload @{ widget_id = 'drop-clock' }
    $null = Invoke-DropIpc -Cmd 'set_widgets_locked' -Payload @{ locked = $true }
    $null = Invoke-DropIpc -Cmd 'set_widgets_locked' -Payload @{ locked = $false }
    Start-Sleep -Milliseconds 1200
    $results += Sample-Stage -Stage '3. Playing 4K60 + 3 Widgets' -Proc $proc

    # 4. Immediate Stage 1 Pause (paused_manual)
    $null = Invoke-DropIpc -Cmd 'pause'
    Start-Sleep -Milliseconds 200
    $pausedManualStats = Invoke-DropIpc -Cmd 'get_stats'
    $results += [pscustomobject]@{
        Stage        = '4. Paused Manual'
        State        = $pausedManualStats.state
        Resolution   = "$($pausedManualStats.video_width)x$($pausedManualStats.video_height)"
        PrivateMB    = [math]::Round([double]$pausedManualStats.private_mb, 2)
        WorkingSetMB = [math]::Round([double]$pausedManualStats.ram_mb, 2)
        CpuPct       = 0
        GpuAdapter   = $pausedManualStats.gpu_adapter
        Codecs       = ($pausedManualStats.supported_codecs -join ', ')
    }

    # 5. Stage 2 Cold Pause (after 2s timer -> wait 3.5s)
    Start-Sleep -Milliseconds 3500
    $coldRow = Sample-Stage -Stage '5. Cold Pause' -Proc $proc
    if ($coldRow.State -ne 'paused_cold') {
        throw "Expected cold pause state='paused_cold', got '$($coldRow.State)'"
    }
    $results += $coldRow

    # Resume and verify recovery
    $null = Invoke-DropIpc -Cmd 'resume'
    Start-Sleep -Milliseconds 1400
    $resumedStats = Invoke-DropIpc -Cmd 'get_stats'
    if ($resumedStats.state -ne 'playing') {
        throw "Expected resumed state='playing', got '$($resumedStats.state)'"
    }

    # 6. 20x Rapid 4K60 Wallpaper Swap Leak Test (Swap #2 -> Swap #20 delta < 5 MB)
    $swap2Private = 0.0
    $swap20Private = 0.0
    for ($k = 1; $k -le 20; $k++) {
        $null = Invoke-DropIpc -Cmd 'set_wallpaper' -Payload @{
            path    = $testVideoUltra
            scaling = 'fill'
            fps     = 60
            muted   = $true
        }
        Start-Sleep -Milliseconds 250
        if ($k -eq 2) {
            Start-Sleep -Milliseconds 800
            $swap2Private = [double](Invoke-DropIpc -Cmd 'get_stats').private_mb
        }
        if ($k -eq 20) {
            Start-Sleep -Milliseconds 1400
            $swap20Private = [double](Invoke-DropIpc -Cmd 'get_stats').private_mb
        }
    }

    $swapDeltaMb = [math]::Round(($swap20Private - $swap2Private), 2)
    $results += Sample-Stage -Stage '6. Post-20x 4K60 Swap' -Proc $proc

    # Shutdown cleanly
    $null = Invoke-DropIpc -Cmd 'shutdown'
    $exited = $proc.WaitForExit(5000)
    if (-not $exited) {
        $proc.Kill()
        throw 'drop_core.exe did not exit cleanly on shutdown command'
    }

    Write-Output '=== Drop Core 4K60 Quality & Resource Benchmark ==='
    Write-Output "GPU Adapter: $($results[0].GpuAdapter)"
    Write-Output "Supported Codecs: $($results[0].Codecs)"
    Write-Output ("Swap #2 PrivateMB: {0:N2} MB | Swap #20 PrivateMB: {1:N2} MB | Delta: {2:N2} MB" -f $swap2Private, $swap20Private, $swapDeltaMb)
    $results | Select-Object Stage, State, Resolution, PrivateMB, WorkingSetMB, CpuPct | Format-Table -AutoSize

    if ($swapDeltaMb -ge 5.0) {
        throw "Swap leak check failed: Swap #2 -> #20 delta was $swapDeltaMb MB (>= 5 MB)"
    }
}
finally {
    if (-not $proc.HasExited) {
        $proc.Kill()
    }
    if ($null -ne $backupConfig) {
        Set-Content -Path $configPath -Value $backupConfig -NoNewline
    }
    elseif (Test-Path $configPath) {
        Remove-Item $configPath -Force
    }
}
