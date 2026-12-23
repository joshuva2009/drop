$ErrorActionPreference = 'Stop'

$coreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
if (-not (Test-Path $coreExe)) { throw "drop_core.exe not found at $coreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$shelfPath = Join-Path $dropDir 'shelf.json'
$beamDownloadsDir = Join-Path $env:USERPROFILE 'Downloads\Drop Beam'
$tmpShelfFile = 'q:\drop\.tmp_phase_b_shelf.txt'
$tmpUploadFileName = 'phase_b_beam_test_unique_9912.txt'

$origCfg = if (Test-Path $configPath) { Get-Content $configPath -Raw } else { $null }
$origShelf = if (Test-Path $shelfPath) { Get-Content $shelfPath -Raw } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }
if (Test-Path $shelfPath) { Remove-Item $shelfPath -Force }

[System.IO.File]::WriteAllText($tmpShelfFile, "Drop Phase B OLE Shelf Reference Test")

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

$uploadedSavedPath = $null
$proc = Start-Process -FilePath $coreExe -ArgumentList '--silent' -PassThru
try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }
    $null = Invoke-DropIpc 'set_island_config' @{ enabled = $true; style = 'notch'; theme = 'obsidian'; hide_on_fullscreen = $false }
    Start-Sleep -Seconds 2

    # Metric 1: Island Resting (Beam Off)
    $mBeamOff = Measure-CoreMetrics $proc.Id 1.5

    # 1. File Shelf checks
    $added = Invoke-DropIpc 'shelf_add_file' @{ path = $tmpShelfFile }
    $shelfId = $added.item.id
    $list1 = Invoke-DropIpc 'shelf_list'
    if ($list1.items.Count -lt 1) { throw 'shelf_list empty after shelf_add_file' }
    if (-not (Test-Path $shelfPath)) { throw "Expected shelf persistence at $shelfPath" }
    $rem = Invoke-DropIpc 'shelf_remove' @{ id = $shelfId }
    if (-not $rem.removed) { throw 'shelf_remove returned false' }

    # 2. Drop Beam Security + E2E Wi-Fi Upload + Stop
    $beam = Invoke-DropIpc 'beam_start'
    if (-not $beam.active -or $beam.port -le 0 -or $beam.pin.Length -ne 6 -or $beam.qr_size -le 0) {
        throw 'beam_start did not return valid URL, port, 6-digit PIN, and QR matrix'
    }
    $baseUrl = "http://127.0.0.1:$($beam.port)"

    # Security check: unauthenticated upload MUST return 401
    $got401 = $false
    try {
        $null = Invoke-WebRequest -Uri "$baseUrl/api/upload" -Method Post -Body 'unauth' -Headers @{ 'X-Drop-Filename' = $tmpUploadFileName } -UseBasicParsing
    } catch {
        if ($_.Exception.Response -and [int]$_.Exception.Response.StatusCode -eq 401) {
            $got401 = $true
        }
    }
    if (-not $got401) { throw 'SECURITY FAILURE: Unauthenticated POST /api/upload did not return 401!' }

    # Pair with PIN + approve via IPC
    $pairBody = @{ pin = $beam.pin; device = 'PhaseBTestPhone' } | ConvertTo-Json -Compress
    $pairResp = Invoke-RestMethod -Uri "$baseUrl/api/pair" -Method Post -Body $pairBody -ContentType 'application/json'
    if (-not $pairResp.request_id) { throw 'POST /api/pair missing request_id' }
    $null = Invoke-DropIpc 'beam_approve' @{ request_id = $pairResp.request_id }
    $stResp = Invoke-RestMethod -Uri "$baseUrl/api/pair/status?id=$($pairResp.request_id)" -Method Get
    if ($stResp.status -ne 'approved' -or -not $stResp.token) {
        throw 'Pair approval did not issue Bearer token'
    }
    $tok = $stResp.token

    # Metric 2: Drop Beam Active
    $mBeamOn = Measure-CoreMetrics $proc.Id 1.5

    # Authenticated Upload + verify Downloads\Drop Beam\ + shelf_list + PC Deck status
    $payloadBytes = [System.Text.Encoding]::UTF8.GetBytes("Drop Beam E2E File Content 2026")
    $upResp = Invoke-RestMethod -Uri "$baseUrl/api/upload" -Method Post -Headers @{
        'Authorization' = "Bearer $tok"
        'X-Drop-Filename' = $tmpUploadFileName
    } -Body $payloadBytes
    if (-not $upResp.ok -or -not (Test-Path $upResp.path)) {
        throw "Upload failed or file missing at $($upResp.path)"
    }
    $uploadedSavedPath = $upResp.path
    if (-not $uploadedSavedPath.StartsWith($beamDownloadsDir, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Uploaded file saved outside Downloads\Drop Beam: $uploadedSavedPath"
    }

    Start-Sleep -Milliseconds 350
    $shelfAfterBeam = Invoke-DropIpc 'shelf_list'
    if (-not ($shelfAfterBeam.items | Where-Object { $_.name -eq (Split-Path $uploadedSavedPath -Leaf) })) {
        throw 'Beam uploaded file did not auto-pin to File Shelf'
    }

    $deckStatus = Invoke-RestMethod -Uri "$baseUrl/api/status" -Method Get -Headers @{ 'Authorization' = "Bearer $tok" }
    if ($null -eq $deckStatus.media) { throw 'PC Deck /api/status missing media object' }

    # Clear shelf test entry + stop Beam -> confirm port unreachable
    $null = Invoke-DropIpc 'shelf_clear'
    $null = Invoke-DropIpc 'beam_stop'
    Start-Sleep -Milliseconds 400
    $portClosed = $false
    try {
        $null = Invoke-WebRequest -Uri "$baseUrl/" -TimeoutSec 2 -UseBasicParsing
    } catch {
        $portClosed = $true
    }
    if (-not $portClosed) { throw 'Drop Beam port remained reachable after beam_stop!' }

    $mBeamStopped = Measure-CoreMetrics $proc.Id 1.5

    # 3. Reminders + Pomodoro + Stopwatch
    $remAdd = Invoke-DropIpc 'reminder_add' @{ title = 'Phase B Due Test'; in_seconds = 2; repeat = 'none' }
    $remId = $remAdd.reminder.id
    Start-Sleep -Milliseconds 2500
    $remStats = Invoke-DropIpc 'get_stats'
    if (-not $remStats.focus.active_reminder_alert -or $remStats.focus.active_reminder_alert.id -ne $remId) {
        throw 'Due reminder did not fire Island alert!'
    }
    $null = Invoke-DropIpc 'reminder_snooze' @{ id = $remId; minutes = 10 }
    $afterSnz = Invoke-DropIpc 'get_stats'
    if ($null -ne $afterSnz.focus.active_reminder_alert) { throw 'Snooze did not clear active alert' }
    $null = Invoke-DropIpc 'reminder_complete' @{ id = $remId }
    $null = Invoke-DropIpc 'reminder_delete' @{ id = $remId }

    $t1 = Invoke-DropIpc 'timer_action' @{ action = 'start' }
    $rem1 = [int]$t1.focus.remaining_sec
    Start-Sleep -Milliseconds 2200
    $t2 = Invoke-DropIpc 'get_stats'
    if ([int]$t2.focus.remaining_sec -ge $rem1) {
        throw "Pomodoro did not tick down ($rem1 -> $($t2.focus.remaining_sec))"
    }
    $null = Invoke-DropIpc 'timer_action' @{ action = 'reset' }

    $null = Invoke-DropIpc 'stopwatch_action' @{ action = 'start' }
    Start-Sleep -Milliseconds 350
    $swLap = Invoke-DropIpc 'stopwatch_action' @{ action = 'lap' }
    $swStop = Invoke-DropIpc 'stopwatch_action' @{ action = 'stop' }
    if ($swLap.focus.laps.Count -ne 1 -or [int64]$swStop.focus.stopwatch_ms -lt 200) {
        throw 'Stopwatch did not record lap or elapsed ms'
    }
    $null = Invoke-DropIpc 'stopwatch_action' @{ action = 'reset' }

    # Shutdown & verify zero leftovers
    $null = Invoke-DropIpc 'shutdown'
    $null = $proc.WaitForExit(5000)
    Start-Sleep -Milliseconds 300
    $leftover = Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue
    if ($leftover) { throw 'drop_core.exe left running after shutdown' }

    Write-Output '=== Phase B Memory & CPU Benchmark ==='
    @(
        [pscustomobject]@{ State = 'Island Resting (Beam Off)'; PrivateWorkingSetMB = $mBeamOff.PrivateWorkingSetMB; PrivateMB = $mBeamOff.PrivateMB; WorkingSetMB = $mBeamOff.WorkingSetMB; CpuPct = $mBeamOff.CpuPct },
        [pscustomobject]@{ State = 'Drop Beam Active (HTTP/WS Live)'; PrivateWorkingSetMB = $mBeamOn.PrivateWorkingSetMB; PrivateMB = $mBeamOn.PrivateMB; WorkingSetMB = $mBeamOn.WorkingSetMB; CpuPct = $mBeamOn.CpuPct },
        [pscustomobject]@{ State = 'Drop Beam Stopped (Reclaimed)'; PrivateWorkingSetMB = $mBeamStopped.PrivateWorkingSetMB; PrivateMB = $mBeamStopped.PrivateMB; WorkingSetMB = $mBeamStopped.WorkingSetMB; CpuPct = $mBeamStopped.CpuPct }
    ) | Format-Table -AutoSize | Out-String | Write-Output

    Write-Output "OLE_SHELF=PASS (add/list/persist/remove)"
    Write-Output "DROP_BEAM=PASS (401_guard=$got401, qr_size=$($beam.qr_size), pin=$($beam.pin), upload=PASS, port_closed=$portClosed)"
    Write-Output "FOCUS_HUB=PASS (reminder_alert=PASS, snooze_complete=PASS, pomodoro_tick=$rem1->$($t2.focus.remaining_sec), stopwatch_laps=$($swLap.focus.laps.Count))"
    Write-Output "CLEAN_SHUTDOWN=PASS (leftover=$([bool]$leftover))"
}
finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    if (Test-Path $tmpShelfFile) { Remove-Item $tmpShelfFile -Force -ErrorAction SilentlyContinue }
    if ($uploadedSavedPath -and (Test-Path $uploadedSavedPath)) { Remove-Item $uploadedSavedPath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origCfg) { Set-Content -Path $configPath -Value $origCfg -NoNewline }
    elseif (Test-Path $configPath) { Remove-Item $configPath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origShelf) { Set-Content -Path $shelfPath -Value $origShelf -NoNewline }
    elseif (Test-Path $shelfPath) { Remove-Item $shelfPath -Force -ErrorAction SilentlyContinue }
}
