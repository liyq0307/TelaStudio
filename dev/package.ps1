# Assemble the portable package under dist/: TelaStudio.exe + bundled data folders.
# Usage: powershell -ExecutionPolicy Bypass -File dev\package.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'src-tauri\target\release\tela-studio.exe'
if (-not (Test-Path -LiteralPath $exe)) {
    throw "找不到 $exe，请先在 src-tauri 下执行 cargo build --release"
}
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item -LiteralPath $exe -Destination (Join-Path $dist 'TelaStudio.exe') -Force

foreach ($name in 'tela', 'examples', 'models', 'outputs', 'cache', 'logs') {
    $from = Join-Path $root $name
    if (-not (Test-Path -LiteralPath $from)) { continue }
    $to = Join-Path $dist $name
    New-Item -ItemType Directory -Force -Path $to | Out-Null
    # robocopy mirrors contents, keeps empty dirs (.keep) and merges into existing target.
    & robocopy $from $to /E /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "复制 $name 失败（robocopy 退出码 $LASTEXITCODE）" }
}
Write-Host "已生成 $dist"
Get-ChildItem -LiteralPath $dist | Select-Object Name, Length | Format-Table -AutoSize

# robocopy returns 1 when files were copied successfully. PowerShell propagates the last
# native command's exit code, so CI would see exit 1 and mark the step failed. Real errors
# (>=8) are already thrown above; force a clean success exit here.
$global:LASTEXITCODE = 0
exit 0
