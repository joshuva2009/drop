$ErrorActionPreference = 'Stop'

$coreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
if (-not (Test-Path $coreExe)) { throw "drop_core.exe not found at $coreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$tmpPhoto = 'q:\drop\.tmp_phase_c_photo.png'

$origCfg = if (Test-Path $configPath) { Get-Content $configPath -Raw } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }

# Generate minimal 128x128 PNG for drop-photo widget test
Add-Type -AssemblyName System.Drawing
$bmp = New-Object System.Drawing.Bitmap(128, 128)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.Clear([System.Drawing.Color]::FromArgb(255, 24, 24, 27))
$pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 210, 243, 69), 4)
$g.DrawEllipse($pen, 24, 24, 80, 80)
$pen.Dispose()
$g.Dispose()
$bmp.Save($tmpPhoto, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class DropWinCheck {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);
    [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")]
    public static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int nIndex);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassNameW(IntPtr hWnd, System.Text.StringBuilder lpClassName, int nMaxCount);
    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

    public static int[] CheckDropWidgets() {
        IntPtr progman = FindWindowW("Progman", null);
        int total = 0;
        int validFlags = 0;
        int owned = 0;
        long reqEx = 0x08000000L | 0x00080000L | 0x00000080L; // NOACTIVATE | LAYERED | TOOLWINDOW
        EnumWindows((hwnd, _) => {
            var sb = new System.Text.StringBuilder(64);
            GetClassNameW(hwnd, sb, 64);
            if (sb.ToString() == "DropWidgetWindow") {
                total++;
                long ex = GetWindowLongPtr(hwnd, -20).ToInt64(); // GWL_EXSTYLE
                if ((ex & reqEx) == reqEx) validFlags++;
                IntPtr owner = GetWindowLongPtr(hwnd, -8); // GWLP_HWNDPARENT
                if (progman != IntPtr.Zero && owner == progman) owned++;
            }
            return true;
        }, IntPtr.Zero);
        return new int[] { total, validFlags, owned, progman != IntPtr.Zero ? 1 : 0 };
    }
}
"@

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

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }
    $null = Invoke-DropIpc 'set_island_config' @{ enabled = $true; style = 'notch'; theme = 'obsidian'; hide_on_fullscreen = $false }
    $null = Invoke-DropIpc 'set_agent_hub_config' @{ enabled = $true; watch_processes = $false }
    Start-Sleep -Seconds 2

    # 0. Idle Resting baseline
    $mIdle = Measure-CoreMetrics $proc.Id 1.5

    # 1. AI Agent Hub E2E via localhost HTTP hook
    $hookUrl = 'http://127.0.0.1:47832/v1/agent/event'
    $ev1 = @{
        session_id = 'sess-claude-1'
        agent = 'claude-code'
        status = 'running'
        task = 'Refactoring widget runtime'
        progress = 0.45
        tokens_used = 4200
        pid = 0
        hwnd = 0
    } | ConvertTo-Json -Compress
    $ev2 = @{
        session_id = 'sess-gemini-1'
        agent = 'gemini-cli'
        status = 'needs_input'
        task = 'Approve database migration?'
        progress = 0.85
        tokens_used = 8150
        pid = 0
        hwnd = 0
    } | ConvertTo-Json -Compress

    $r1 = Invoke-RestMethod -Uri $hookUrl -Method Post -ContentType 'application/json' -Body $ev1
    $r2 = Invoke-RestMethod -Uri $hookUrl -Method Post -ContentType 'application/json' -Body $ev2
    if (-not $r1.ok -or -not $r2.ok) { throw 'HTTP agent hook did not return ok=true' }

    Start-Sleep -Milliseconds 400
    $agentList = Invoke-DropIpc 'agent_list'
    $statsAgents = Invoke-DropIpc 'get_stats'
    if ($agentList.sessions.Count -ne 2 -or $statsAgents.agent_hub.sessions.Count -ne 2) {
        throw "Expected 2 agent sessions, got $($agentList.sessions.Count)"
    }
    $sClaude = $statsAgents.agent_hub.sessions | Where-Object { $_.session_id -eq 'sess-claude-1' }
    $sGemini = $statsAgents.agent_hub.sessions | Where-Object { $_.session_id -eq 'sess-gemini-1' }
    if ($sClaude.status -ne 'running' -or $sClaude.tokens_used -ne 4200) { throw 'Claude session mismatch' }
    if ($sGemini.status -ne 'needs_input' -or $sGemini.tokens_used -ne 8150) { throw 'Gemini session mismatch' }

    $mAgents = Measure-CoreMetrics $proc.Id 1.5

    $cleared = Invoke-DropIpc 'agent_clear' @{}
    if ($cleared.sessions.Count -ne 0) { throw 'Expected 0 sessions after agent_clear' }

    # 2. Game Strip E2E
    $gsOn = Invoke-DropIpc 'game_strip_toggle' @{ active = $true }
    if (-not $gsOn.game_strip.active) { throw 'Game Strip did not activate' }
    Start-Sleep -Milliseconds 1500
    $statsStrip = Invoke-DropIpc 'get_stats'
    $fpsSrc = $statsStrip.game_strip.fps_source
    if ($fpsSrc -notin @('etw_dxgi', 'dwm_fallback')) {
        throw "Unexpected fps_source: $fpsSrc"
    }
    $mGameStrip = Measure-CoreMetrics $proc.Id 1.5

    $gsOff = Invoke-DropIpc 'game_strip_toggle' @{ active = $false }
    if ($gsOff.game_strip.active) { throw 'Game Strip did not deactivate cleanly' }

    # 3. Widget Upgrade (3 new widgets + scale 1.25 + Win+D Progman owner)
    $null = Invoke-DropIpc 'set_widget_providers_config' @{
        photo_path = $tmpPhoto
        worldclock_label = 'UTC'
        worldclock_offset_hours = 0
        worldclock_label_2 = 'TYO'
        worldclock_offset_hours_2 = 9
    }
    $null = Invoke-DropIpc 'mount_widget' @{ widget_id = 'drop-worldclock'; x = 64; y = 64; scale = 1.25 }
    $null = Invoke-DropIpc 'mount_widget' @{ widget_id = 'drop-batteries'; x = 440; y = 64; scale = 1.0 }
    $null = Invoke-DropIpc 'mount_widget' @{ widget_id = 'drop-photo'; x = 720; y = 64; scale = 1.0 }
    Start-Sleep -Milliseconds 700

    $statsWidgets = Invoke-DropIpc 'get_stats'
    if ([math]::Abs([double]$statsWidgets.mounted_widget_scales.'drop-worldclock' - 1.25) -gt 0.02) {
        throw "Expected drop-worldclock scale 1.25, got $($statsWidgets.mounted_widget_scales.'drop-worldclock')"
    }
    $wCheck = [DropWinCheck]::CheckDropWidgets()
    $wTotal = $wCheck[0]; $wFlags = $wCheck[1]; $ownedCount = $wCheck[2]; $hasProgman = $wCheck[3]
    if ($wTotal -lt 3 -or $wFlags -lt 3) {
        throw "Expected >= 3 DropWidgetWindow HWNDs with WS_EX_LAYERED|TOOLWINDOW|NOACTIVATE, got total=$wTotal validFlags=$wFlags"
    }
    if ($hasProgman -eq 1 -and $ownedCount -lt 3) {
        throw "Expected >= 3 widgets owned by Progman for Win+D survival, got $ownedCount"
    }

    $mWidgets = Measure-CoreMetrics $proc.Id 1.5

    foreach ($wid in @('drop-worldclock', 'drop-batteries', 'drop-photo')) {
        $null = Invoke-DropIpc 'unmount_widget' @{ widget_id = $wid }
    }

    # Shutdown clean check
    $null = Invoke-DropIpc 'shutdown'
    $exited = $proc.WaitForExit(5000)
    if (-not $exited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        throw 'drop_core.exe did not exit within 5s after shutdown IPC'
    }
    Start-Sleep -Milliseconds 300
    $leftovers = Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue
    if ($leftovers) { throw 'Leftover drop_core process detected' }

    Write-Host ''
    Write-Host '=== Phase C Functional Checks ===' -ForegroundColor Cyan
    Write-Host ("AI Agent Hub HTTP + IPC : PASS (claude-code running 4200 tok + gemini-cli needs_input 8150 tok, cleared OK)")
    Write-Host ("Game FPS Strip          : PASS (fps_source={0}, etw_available={1}, fps={2}, frame_ms={3}, cpu_pct={4}%, ram_pct={5}%, vram_mb={6} MB)" -f `
        $statsStrip.game_strip.fps_source, $statsStrip.game_strip.etw_available, $statsStrip.game_strip.fps, `
        $statsStrip.game_strip.frame_ms, $statsStrip.game_strip.cpu_pct, $statsStrip.game_strip.ram_pct, $statsStrip.game_strip.vram_mb)
    $progInfo = if ($hasProgman -eq 1) { "Progman GWLP_HWNDPARENT=$ownedCount/$wTotal" } else { "headless session (no Progman; flags=$wFlags/$wTotal OK)" }
    Write-Host ("Widget Upgrade          : PASS (3 new widgets mounted, scale=1.25 verified, {0})" -f $progInfo)
    Write-Host 'Clean Shutdown          : PASS (0 leftover processes)'

    Write-Host ''
    Write-Host '=== Phase C Memory & CPU Benchmark ===' -ForegroundColor Cyan
    @(
        [pscustomobject]@{ State = 'Island Resting (Phase C Idle)'; PrivateWorkingSetMB = $mIdle.PrivateWorkingSetMB; PrivateMB = $mIdle.PrivateMB; WorkingSetMB = $mIdle.WorkingSetMB; CpuPct = $mIdle.CpuPct }
        [pscustomobject]@{ State = 'Agent Hub Active (2 sessions)'; PrivateWorkingSetMB = $mAgents.PrivateWorkingSetMB; PrivateMB = $mAgents.PrivateMB; WorkingSetMB = $mAgents.WorkingSetMB; CpuPct = $mAgents.CpuPct }
        [pscustomobject]@{ State = 'Game Strip Active'; PrivateWorkingSetMB = $mGameStrip.PrivateWorkingSetMB; PrivateMB = $mGameStrip.PrivateMB; WorkingSetMB = $mGameStrip.WorkingSetMB; CpuPct = $mGameStrip.CpuPct }
        [pscustomobject]@{ State = '3 New Widgets Mounted'; PrivateWorkingSetMB = $mWidgets.PrivateWorkingSetMB; PrivateMB = $mWidgets.PrivateMB; WorkingSetMB = $mWidgets.WorkingSetMB; CpuPct = $mWidgets.CpuPct }
    ) | Format-Table -AutoSize
} finally {
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $origCfg) {
        [System.IO.File]::WriteAllText($configPath, $origCfg)
    } elseif (Test-Path $configPath) {
        Remove-Item $configPath -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path $tmpPhoto) { Remove-Item $tmpPhoto -Force -ErrorAction SilentlyContinue }
}
