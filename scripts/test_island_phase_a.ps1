$ErrorActionPreference = 'Stop'

$coreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
if (-not (Test-Path $coreExe)) { throw "drop_core.exe not found at $coreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$clipPath = Join-Path $dropDir 'clipboard.dat'
$backupPath = 'q:\drop\.tmp_phase_a_backup.json'

$origCfg = if (Test-Path $configPath) { Get-Content $configPath -Raw } else { $null }
$origClip = if (Test-Path $clipPath) { [System.IO.File]::ReadAllBytes($clipPath) } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }
if (Test-Path $clipPath) { Remove-Item $clipPath -Force }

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

$proc = Start-Process -FilePath $coreExe -ArgumentList '--silent' -PassThru
try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    # Disable fullscreen hiding during automated test
    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }

    # Metric 1: Island Off
    $null = Invoke-DropIpc 'set_island_config' @{ enabled = $false; hide_on_fullscreen = $false }
    Start-Sleep -Milliseconds 500
    $mOff = Measure-CoreMetrics $proc.Id 1.5

    # 1. Island styles + expand + alert
    $null = Invoke-DropIpc 'set_island_config' @{ enabled = $true; style = 'notch'; theme = 'obsidian'; hide_on_fullscreen = $false }
    Start-Sleep -Milliseconds 350
    $null = Invoke-DropIpc 'set_island_config' @{ style = 'pill'; theme = 'glass' }
    Start-Sleep -Milliseconds 350
    $null = Invoke-DropIpc 'set_island_config' @{ style = 'line'; theme = 'obsidian' }
    Start-Sleep -Milliseconds 350
    $null = Invoke-DropIpc 'set_island_config' @{ style = 'notch'; theme = 'obsidian' }

    $null = Invoke-DropIpc 'island_alert' @{ title = 'Phase A'; subtitle = 'Alert OK'; accent = '#D2F345' }
    Start-Sleep -Milliseconds 300

    $exp1 = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $true; tab = 'music' }
    if ($exp1.state -ne 'expanded') { throw "Expected state='expanded', got '$($exp1.state)'" }
    Start-Sleep -Milliseconds 300
    $exp2 = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $true; tab = 'controls' }
    if ($exp2.active_tab -ne 'controls') { throw "Expected active_tab='controls', got '$($exp2.active_tab)'" }

    # Metric 3: Island Expanded
    $mExpanded = Measure-CoreMetrics $proc.Id 1.5

    # Collapse back to Resting & wait 3s for spring timers to settle to 0% CPU
    $col = Invoke-DropIpc 'island_toggle_expand' @{ expanded = $false }
    if ($col.state -ne 'resting') { throw "Expected state='resting', got '$($col.state)'" }
    Start-Sleep -Seconds 3

    # Metric 2: Island Resting (settled 3s)
    $mResting = Measure-CoreMetrics $proc.Id 2.0

    # 2. Clipboard DPAPI encryption + Links/Text categorization + pin/clear
    $secretText = 'Phase A DPAPI Secret Test 9981'
    $linkText = 'https://drop.app/test-phase-a'
    Set-Clipboard -Value $secretText
    Start-Sleep -Milliseconds 500
    Set-Clipboard -Value $linkText
    Start-Sleep -Milliseconds 500

    $allHist = Invoke-DropIpc 'get_clipboard_history' @{ filter = 'all' }
    $linkHist = Invoke-DropIpc 'get_clipboard_history' @{ filter = 'links' }
    $textHist = Invoke-DropIpc 'get_clipboard_history' @{ filter = 'text' }

    if ($linkHist.items.Count -lt 1) { throw 'Expected at least 1 Link entry in clipboard history' }
    if ($textHist.items.Count -lt 1) { throw 'Expected at least 1 Text entry in clipboard history' }
    if (-not (Test-Path $clipPath)) { throw "Expected DPAPI clipboard store at $clipPath" }

    $rawBytes = [System.IO.File]::ReadAllBytes($clipPath)
    $rawAscii = [System.Text.Encoding]::UTF8.GetString($rawBytes)
    if ($rawAscii.Contains($secretText) -or $rawAscii.Contains($linkText)) {
        throw 'SECURITY FAILURE: clipboard.dat contains plaintext clipboard contents!'
    }

    $pinTargetId = $linkHist.items[0].id
    $null = Invoke-DropIpc 'clipboard_action' @{ action = 'pin'; id = $pinTargetId }
    $null = Invoke-DropIpc 'clipboard_action' @{ action = 'clear_unpinned' }
    $afterClear = Invoke-DropIpc 'get_clipboard_history' @{ filter = 'all' }
    if ($afterClear.items.Count -ne 1 -or $afterClear.items[0].id -ne $pinTargetId) {
        throw "Expected only pinned item id=$pinTargetId after clear_unpinned, got count=$($afterClear.items.Count)"
    }

    # 3. Global Mic Mute toggle + restore
    $beforeMic = (Invoke-DropIpc 'get_stats').audio.mic_muted
    $toggledMic = Invoke-DropIpc 'toggle_mic_mute'
    if ($toggledMic.mic_muted -eq $beforeMic) { throw 'toggle_mic_mute did not flip state' }
    $restoredMic = Invoke-DropIpc 'toggle_mic_mute' @{ muted = $beforeMic }
    if ($restoredMic.mic_muted -ne $beforeMic) { throw 'Failed restoring original mic mute state' }

    # 4. Profiles + single-file backup
    $null = Invoke-DropIpc 'save_profile' @{
        name = 'PhaseATest'
        bound_apps = @('notepad.exe')
        is_default = $false
    }
    $null = Invoke-DropIpc 'set_island_config' @{ style = 'pill' }
    $null = Invoke-DropIpc 'apply_profile' @{ name = 'PhaseATest' }
    $afterApply = Invoke-DropIpc 'get_stats'
    if ($afterApply.island.style -ne 'notch') {
        throw "Expected apply_profile to restore island.style='notch', got '$($afterApply.island.style)'"
    }
    $null = Invoke-DropIpc 'export_backup' @{ path = $backupPath }
    if (-not (Test-Path $backupPath)) { throw "Backup file missing at $backupPath" }
    $backupJson = Get-Content $backupPath -Raw | ConvertFrom-Json
    if ($backupJson.version -ne 1) { throw 'Invalid backup version' }
    $null = Invoke-DropIpc 'delete_profile' @{ name = 'PhaseATest' }

    # 5. Shutdown
    $null = Invoke-DropIpc 'shutdown'
    $null = $proc.WaitForExit(5000)
    Start-Sleep -Milliseconds 300
    $leftover = Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue
    if ($leftover) { throw 'drop_core.exe left running after shutdown' }

    Write-Output '=== Phase A Memory & CPU Benchmark ==='
    @(
        [pscustomobject]@{ State = 'Island Off'; PrivateWorkingSetMB = $mOff.PrivateWorkingSetMB; PrivateMB = $mOff.PrivateMB; WorkingSetMB = $mOff.WorkingSetMB; CpuPct = $mOff.CpuPct },
        [pscustomobject]@{ State = 'Island Resting (3s settled)'; PrivateWorkingSetMB = $mResting.PrivateWorkingSetMB; PrivateMB = $mResting.PrivateMB; WorkingSetMB = $mResting.WorkingSetMB; CpuPct = $mResting.CpuPct },
        [pscustomobject]@{ State = 'Island Expanded (Music/Controls)'; PrivateWorkingSetMB = $mExpanded.PrivateWorkingSetMB; PrivateMB = $mExpanded.PrivateMB; WorkingSetMB = $mExpanded.WorkingSetMB; CpuPct = $mExpanded.CpuPct }
    ) | Format-Table -AutoSize | Out-String | Write-Output

    Write-Output "DPAPI_ENCRYPTED_CLIPBOARD=PASS (bytes=$($rawBytes.Length), plaintext=False, links=$($linkHist.items.Count), text=$($textHist.items.Count), pin_clear=PASS)"
    Write-Output "MIC_MUTE_TOGGLE=PASS (initial=$beforeMic -> flipped=$($toggledMic.mic_muted) -> restored=$($restoredMic.mic_muted))"
    Write-Output "PROFILES_AND_BACKUP=PASS (restored_style=$($afterApply.island.style), backup_bytes=$((Get-Item $backupPath).Length))"
    Write-Output "CLEAN_SHUTDOWN=PASS (leftover=$([bool]$leftover))"
}
finally {
    if (-not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path $backupPath) { Remove-Item $backupPath -Force -ErrorAction SilentlyContinue }
    if ($null -ne $origCfg) {
        Set-Content -Path $configPath -Value $origCfg -NoNewline
    } elseif (Test-Path $configPath) {
        Remove-Item $configPath -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $origClip) {
        [System.IO.File]::WriteAllBytes($clipPath, $origClip)
    } elseif (Test-Path $clipPath) {
        Remove-Item $clipPath -Force -ErrorAction SilentlyContinue
    }
}
