$ErrorActionPreference = 'SilentlyContinue'

try {
    $pipe = [System.IO.Pipes.NamedPipeClientStream]::new('.', 'drop_core_ipc', [System.IO.Pipes.PipeDirection]::InOut)
    $pipe.Connect(500)
    $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
    $writer = [System.IO.StreamWriter]::new($pipe, $utf8NoBom, 1024, $true)
    $writer.WriteLine('{"id":"nsis","cmd":"shutdown"}')
    $writer.Flush()
    $reader = [System.IO.StreamReader]::new($pipe, $utf8NoBom, $false, 1024, $true)
    $null = $reader.ReadLine()
}
catch {
    # Pipe absent or already closed — continue quietly
}
finally {
    if ($null -ne $pipe) {
        $pipe.Dispose()
    }
}

for ($i = 0; $i -lt 20; $i++) {
    if (-not (Get-Process -Name 'drop_core' -ErrorAction SilentlyContinue)) {
        break
    }
    Start-Sleep -Milliseconds 100
}

Get-Process -Name 'drop_core', 'drop_studio' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
exit 0
