$ErrorActionPreference = 'Stop'

$coreExe = 'q:\drop\core-rs\target\release\drop_core.exe'
if (-not (Test-Path $coreExe)) { throw "drop_core.exe not found at $coreExe" }

$dropDir = Join-Path $env:LOCALAPPDATA 'Drop'
$configPath = Join-Path $dropDir 'config.json'
$origCfg = if (Test-Path $configPath) { Get-Content $configPath -Raw } else { $null }
if (Test-Path $configPath) { Remove-Item $configPath -Force }

Add-Type @"
using System;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

public class MockObsWs {
    private TcpListener _listener;
    private CancellationTokenSource _cts;
    public int Port { get; private set; }
    public bool Identified { get; private set; }

    public void Start() {
        _listener = new TcpListener(IPAddress.Loopback, 0);
        _listener.Start();
        Port = ((IPEndPoint)_listener.LocalEndpoint).Port;
        _cts = new CancellationTokenSource();
        Task.Run(() => Serve(_cts.Token));
    }

    private void SendWsText(NetworkStream ns, string json) {
        byte[] payload = Encoding.UTF8.GetBytes(json);
        byte[] hdr = new byte[payload.Length < 126 ? 2 : 4];
        hdr[0] = 0x81;
        if (payload.Length < 126) {
            hdr[1] = (byte)payload.Length;
        } else {
            hdr[1] = 126;
            hdr[2] = (byte)(payload.Length >> 8);
            hdr[3] = (byte)(payload.Length & 0xFF);
        }
        ns.Write(hdr, 0, hdr.Length);
        ns.Write(payload, 0, payload.Length);
        ns.Flush();
    }

    private string ReadWsText(NetworkStream ns) {
        byte[] hdr = new byte[2];
        int n = ns.Read(hdr, 0, 2);
        if (n < 2) return null;
        int len = hdr[1] & 0x7F;
        if (len == 126) {
            byte[] ext = new byte[2];
            ns.Read(ext, 0, 2);
            len = (ext[0] << 8) | ext[1];
        }
        bool masked = (hdr[1] & 0x80) != 0;
        byte[] mask = new byte[4];
        if (masked) ns.Read(mask, 0, 4);
        byte[] buf = new byte[len];
        int off = 0;
        while (off < len) {
            int r = ns.Read(buf, off, len - off);
            if (r <= 0) break;
            off += r;
        }
        if (masked) {
            for (int i = 0; i < buf.Length; i++) buf[i] ^= mask[i % 4];
        }
        return Encoding.UTF8.GetString(buf);
    }

    private void Serve(CancellationToken ct) {
        try {
            while (!ct.IsCancellationRequested) {
                if (!_listener.Pending()) { Thread.Sleep(30); continue; }
                using (TcpClient c = _listener.AcceptTcpClient())
                using (NetworkStream ns = c.GetStream()) {
                    ns.ReadTimeout = 2000;
                    var sr = new StreamReader(ns, Encoding.ASCII, false, 1024, true);
                    string key = "";
                    while (true) {
                        string line = sr.ReadLine();
                        if (string.IsNullOrEmpty(line)) break;
                        if (line.StartsWith("Sec-WebSocket-Key:", StringComparison.OrdinalIgnoreCase)) {
                            key = line.Substring(18).Trim();
                        }
                    }
                    string acc = Convert.ToBase64String(SHA1.Create().ComputeHash(Encoding.ASCII.GetBytes(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11")));
                    string resp = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " + acc + "\r\n\r\n";
                    byte[] rb = Encoding.ASCII.GetBytes(resp);
                    ns.Write(rb, 0, rb.Length);
                    ns.Flush();

                    SendWsText(ns, "{\"op\":0,\"d\":{\"obsWebSocketVersion\":\"5.4.0\",\"rpcVersion\":1}}");
                    string idMsg = ReadWsText(ns);
                    if (idMsg != null && idMsg.Contains("\"op\":1")) {
                        Identified = true;
                        SendWsText(ns, "{\"op\":2,\"d\":{\"negotiatedRpcVersion\":1}}");
                        SendWsText(ns, "{\"op\":5,\"d\":{\"eventType\":\"RecordStateChanged\",\"eventIntent\":64,\"eventData\":{\"outputActive\":true,\"outputState\":\"OBS_WEBSOCKET_OUTPUT_STARTED\"}}}");
                    }
                    for (int i = 0; i < 30 && !ct.IsCancellationRequested; i++) Thread.Sleep(50);
                }
            }
        } catch { }
    }

    public void Stop() {
        try { if (_cts != null) _cts.Cancel(); } catch { }
        try { if (_listener != null) _listener.Stop(); } catch { }
    }
}
"@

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

$mockObs = $null
$proc = Start-Process -FilePath $coreExe -ArgumentList '--silent' -PassThru
try {
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        try { $null = Invoke-DropIpc 'get_stats'; $ready = $true; break } catch { Start-Sleep -Milliseconds 150 }
    }
    if (-not $ready) { throw 'Timed out waiting for drop_core_ipc' }

    $null = Invoke-DropIpc 'set_auto_pause' @{ fullscreen_or_maximized = $false; battery = $false }
    $null = Invoke-DropIpc 'set_island_config' @{ enabled = $true; style = 'notch'; theme = 'obsidian'; hide_on_fullscreen = $false }
    $null = Invoke-DropIpc 'set_notifications_config' @{ enabled = $true; island_toasts = $true; observe_os_toasts = $false }
    Start-Sleep -Seconds 2

    # 0. Phase D Idle Resting baseline
    $mIdle = Measure-CoreMetrics $proc.Id 1.5

    # 1. Notifications Mirror via localhost HTTP
    $n1 = @{ app = 'Discord'; title = 'Alex sent a message'; body = 'Check the new loop' } | ConvertTo-Json -Compress
    $n2 = @{ app = 'Slack'; title = 'Deploy succeeded'; body = 'Release build ready' } | ConvertTo-Json -Compress
    $nr1 = Invoke-RestMethod -Uri 'http://127.0.0.1:47832/v1/notify' -Method Post -ContentType 'application/json' -Body $n1
    $nr2 = Invoke-RestMethod -Uri 'http://127.0.0.1:47832/v1/notify' -Method Post -ContentType 'application/json' -Body $n2
    if (-not $nr1.ok -or -not $nr2.ok) { throw 'POST /v1/notify failed' }

    Start-Sleep -Milliseconds 300
    $nList = Invoke-DropIpc 'notify_list'
    if ($nList.items.Count -ne 2 -or $nList.unread_count -ne 2) {
        throw "Expected 2 notifications & 2 unread, got count=$($nList.items.Count) unread=$($nList.unread_count)"
    }
    $firstId = $nList.items[0].id
    $nDis = Invoke-DropIpc 'notify_dismiss' @{ id = $firstId }
    if (-not $nDis.dismissed -or $nDis.items.Count -ne 1) {
        throw 'notify_dismiss failed'
    }

    # 2. Export Progress Pill via localhost HTTP
    $pRun = @{ id = 'exp-1'; app = 'FFmpeg'; label = '4K Studio Render'; progress = 0.45; eta = '00:18'; status = 'running' } | ConvertTo-Json -Compress
    $pr1 = Invoke-RestMethod -Uri 'http://127.0.0.1:47832/v1/progress' -Method Post -ContentType 'application/json' -Body $pRun
    if (-not $pr1.ok) { throw 'POST /v1/progress failed' }
    Start-Sleep -Milliseconds 300
    $stProg = Invoke-DropIpc 'get_stats'
    if ($stProg.stream_tools.active_export.status -ne 'running' -or [math]::Abs([double]$stProg.stream_tools.active_export.progress - 0.45) -gt 0.01) {
        throw 'Export progress 0.45 running mismatch'
    }

    $mNotifProg = Measure-CoreMetrics $proc.Id 1.5

    $pDone = @{ id = 'exp-1'; app = 'FFmpeg'; label = '4K Studio Render'; progress = 1.0; eta = '00:00'; status = 'done' } | ConvertTo-Json -Compress
    $null = Invoke-RestMethod -Uri 'http://127.0.0.1:47832/v1/progress' -Method Post -ContentType 'application/json' -Body $pDone
    Start-Sleep -Milliseconds 250
    $stDone = Invoke-DropIpc 'get_stats'
    if ($stDone.stream_tools.active_export.status -ne 'done') { throw 'Expected export status=done' }
    $null = Invoke-DropIpc 'progress_clear' @{}
    $null = Invoke-DropIpc 'notify_clear'
    $nAfter = Invoke-DropIpc 'notify_list'
    if ($nAfter.items.Count -ne 0) { throw 'notify_clear failed' }

    # 3. OBS WebSocket v5 Mock + Standby Test
    $mockObs = [MockObsWs]::new()
    $mockObs.Start()
    $null = Invoke-DropIpc 'set_stream_tools_config' @{
        obs_enabled = $true
        obs_host = '127.0.0.1'
        obs_port = $mockObs.Port
        obs_password = ''
        watch_exports = $false
        twitch_enabled = $false
    }
    $obsConnected = $false
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 150
        $stObs = Invoke-DropIpc 'get_stats'
        if ($stObs.stream_tools.obs_connected -and $stObs.stream_tools.recording) {
            $obsConnected = $true
            break
        }
    }
    if (-not $obsConnected -or -not $mockObs.Identified) {
        throw 'OBS WebSocket v5 mock handshake / RecordStateChanged failed'
    }
    $mockObs.Stop()
    $mockObs = $null

    # Wait briefly for OBS reconnect standby state, then measure OBS Standby
    Start-Sleep -Milliseconds 600
    $stStandby = Invoke-DropIpc 'get_stats'
    $mObsStandby = Measure-CoreMetrics $proc.Id 1.5
    $null = Invoke-DropIpc 'set_stream_tools_config' @{ obs_enabled = $false }

    # 4. Web Drawer URL Safety Guard
    $badJs = Invoke-DropIpcRaw 'web_drawer_open' @{ url = 'javascript:alert(1)' }
    if ($badJs.ok) { throw 'web_drawer_open should reject javascript: scheme' }
    $badFile = Invoke-DropIpcRaw 'web_drawer_open' @{ url = 'file:///C:/Windows/win.ini' }
    if ($badFile.ok) { throw 'web_drawer_open should reject file: scheme' }
    $closeRes = Invoke-DropIpc 'web_drawer_close'
    if ($closeRes.open) { throw 'web_drawer_close should report open=false' }

    # Clean shutdown check
    $null = Invoke-DropIpc 'shutdown'
    $exited = $proc.WaitForExit(5000)
    if (-not $exited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        throw 'drop_core.exe did not exit within 5s after shutdown IPC'
    }
    Start-Sleep -Milliseconds 300
    if (Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue) {
        throw 'Leftover drop_core process detected'
    }

    Write-Host ''
    Write-Host '=== Phase D Functional Checks ===' -ForegroundColor Cyan
    Write-Host 'Notifications Mirror : PASS (2 pushed via /v1/notify, unread=2, dismiss -> 1, clear -> 0)'
    Write-Host 'Export Progress Pill : PASS (0.45 running -> 1.0 done -> cleared cleanly)'
    Write-Host ("OBS WebSocket v5     : PASS (Identify + RecordStateChanged=true verified; post-stop status={0})" -f $stStandby.stream_tools.obs_status)
    Write-Host 'Web Drawer Guard     : PASS (rejected javascript: & file://; web_drawer_close OK)'
    Write-Host 'Clean Shutdown       : PASS (0 leftover processes)'

    Write-Host ''
    Write-Host '=== Phase D Memory & CPU Benchmark ===' -ForegroundColor Cyan
    @(
        [pscustomobject]@{ State = 'Island Resting (Phase D Idle)'; PrivateWorkingSetMB = $mIdle.PrivateWorkingSetMB; PrivateMB = $mIdle.PrivateMB; WorkingSetMB = $mIdle.WorkingSetMB; CpuPct = $mIdle.CpuPct }
        [pscustomobject]@{ State = 'Notifications + Progress Active'; PrivateWorkingSetMB = $mNotifProg.PrivateWorkingSetMB; PrivateMB = $mNotifProg.PrivateMB; WorkingSetMB = $mNotifProg.WorkingSetMB; CpuPct = $mNotifProg.CpuPct }
        [pscustomobject]@{ State = 'Stream Tools Enabled (OBS Standby)'; PrivateWorkingSetMB = $mObsStandby.PrivateWorkingSetMB; PrivateMB = $mObsStandby.PrivateMB; WorkingSetMB = $mObsStandby.WorkingSetMB; CpuPct = $mObsStandby.CpuPct }
    ) | Format-Table -AutoSize
} finally {
    if ($mockObs) { $mockObs.Stop() }
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $origCfg) {
        [System.IO.File]::WriteAllText($configPath, $origCfg)
    } elseif (Test-Path $configPath) {
        Remove-Item $configPath -Force -ErrorAction SilentlyContinue
    }
}
