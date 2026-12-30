# Builds ref.exe from the original C++ and writes its renders, for `cargo test -- --ignored`.
#   tools\cpp-ref\build.ps1 -Source <clone>\firing-order.cpp [-Out local\ref] [-Engines 1,2]
param(
    [Parameter(Mandatory)][string]$Source,
    [string]$Out = "$PSScriptRoot\..\..\local\ref",
    [int[]]$Engines = 1..34,
    [int]$Seconds = 48   # long enough for every gear; even, so that it is whole blocks
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$src = (Resolve-Path $Source).Path -replace '\\', '/'
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
# /MD: the same C runtime as Rust, so exp, sin and pow give the same bits.
@"
@echo off
call "$vs\VC\Auxiliary\Build\vcvars64.bat" >nul 2>nul
cd /d "$Out"
cl /nologo /O2 /Ob2 /MD /std:c++17 /EHsc /utf-8 /D_CRT_SECURE_NO_WARNINGS "/DFIRING_ORDER_SRC=\"$src\"" "$PSScriptRoot\ref.cpp" /Fe"ref.exe" /Fo"ref.obj"
"@ | Out-File "$Out\build.bat" -Encoding ascii
& "$Out\build.bat"
if ($LASTEXITCODE -ne 0) { throw 'The C++ reference did not compile' }
# Every engine and microphone in parallel, a few at a time.
$jobs = foreach ($n in $Engines) { foreach ($m in 0..2) { "auto $n $m $Seconds auto_${n}_$m.f32"; "hold $n $m hold_${n}_$m.f32" } }
$limit = [Math]::Max(1, [Environment]::ProcessorCount / 2)
$running = @()
foreach ($j in $jobs) {
    while (@($running | Where-Object { -not $_.HasExited }).Count -ge $limit) { Start-Sleep -Milliseconds 50 }
    $running += Start-Process "$Out\ref.exe" $j -WorkingDirectory $Out -PassThru -WindowStyle Hidden
}
$running | ForEach-Object { $_.WaitForExit() }
"$($jobs.Count) renders in $Out"
