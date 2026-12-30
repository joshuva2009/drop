$ErrorActionPreference = 'Stop'

$root = 'q:\drop'
$distDir = Join-Path $root 'dist'
$vsDev = 'C:\Program Files\Microsoft Visual Studio\18\Community\Common7\Tools\VsDevCmd.bat'
$vsCmake = 'C:\Program Files\Microsoft Visual Studio\18\Community\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
if (-not (Test-Path $vsCmake)) { $vsCmake = 'cmake' }

Write-Output '==> [1/5] Building drop_tb_tap.dll (C++20 XAML TAP Release)...'
& 'C:\Windows\System32\cmd.exe' /s /c "`"$vsDev`" -arch=x64 -host_arch=x64 >nul && `"$vsCmake`" -S $root\tb-tap -B $root\tb-tap\build_tap -A x64 && `"$vsCmake`" --build $root\tb-tap\build_tap --config Release"
if ($LASTEXITCODE -ne 0) { throw 'drop_tb_tap.dll release build failed' }

Write-Output '==> [2/5] Building drop_core.exe (Release)...'
& 'C:\Windows\System32\cmd.exe' /s /c "`"$vsDev`" -arch=x64 -host_arch=x64 >nul && cd /d $root\core-rs && cargo build --release"
if ($LASTEXITCODE -ne 0) { throw 'core-rs release build failed' }

Write-Output '==> [3/5] Building drop_studio.exe (Tauri Release --no-bundle)...'
& 'C:\Windows\System32\cmd.exe' /s /c "`"$vsDev`" -arch=x64 -host_arch=x64 >nul && cd /d $root\studio && npm run tauri build -- --no-bundle"
if ($LASTEXITCODE -ne 0) { throw 'studio release build failed' }

Write-Output '==> [4/5] Staging binaries to q:\drop\dist\...'
New-Item -ItemType Directory -Path $distDir -Force | Out-Null

$tapBin = Join-Path $root 'tb-tap\build_tap\Release\drop_tb_tap.dll'
$coreBin = Join-Path $root 'core-rs\target\release\drop_core.exe'
$studioBin = Join-Path $root 'studio\src-tauri\target\release\drop_studio.exe'

Copy-Item $tapBin (Join-Path $root 'core-rs\target\release\drop_tb_tap.dll') -Force
Copy-Item $tapBin (Join-Path $distDir 'drop_tb_tap.dll') -Force
Copy-Item $coreBin (Join-Path $distDir 'drop_core.exe') -Force
Copy-Item $studioBin (Join-Path $distDir 'drop_studio.exe') -Force

Get-Item (Join-Path $distDir 'drop_*') | ForEach-Object {
    $mb = [math]::Round($_.Length / (1024 * 1024), 2)
    Write-Output ("    Staged {0}: {1} MB ({2} bytes)" -f $_.Name, $mb, $_.Length)
}

Write-Output '==> [5/5] Checking NSIS (makensis)...'
$makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $makensis) {
    $fallbackNsis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    if (Test-Path $fallbackNsis) { $makensis = $fallbackNsis }
}

if ($makensis) {
    & $makensis (Join-Path $root 'scripts\installer.nsi')
    if ($LASTEXITCODE -ne 0) { throw 'NSIS installer build failed' }
    Get-FileHash (Join-Path $distDir 'Drop-Setup.exe'), (Join-Path $distDir 'drop_studio.exe'), (Join-Path $distDir 'drop_core.exe'), (Join-Path $distDir 'drop_tb_tap.dll') -Algorithm SHA256 |
        ForEach-Object { "{0}  {1}" -f $_.Hash.ToLowerInvariant(), (Split-Path $_.Path -Leaf) } |
        Set-Content -Path (Join-Path $distDir 'SHA256SUMS.txt') -Encoding Ascii
    Write-Output 'Installer and SHA256SUMS.txt created cleanly inside q:\drop\dist\'
}
else {
    Write-Warning 'makensis.exe not found. Binaries are staged in q:\drop\dist\. Install NSIS (winget install NSIS.NSIS) and re-run to build Drop-Setup.exe.'
}
