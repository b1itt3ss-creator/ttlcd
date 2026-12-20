# Builds the Windows installer: dist/ttlcd-<ver>-windows-x64-setup.exe
# Needs Inno Setup 6 (winget install JRSoftware.InnoSetup) and vendor/windows/{ffmpeg.exe,sensores/}.
# Pass -NoBuild to skip `cargo build --release`.
param([switch]$NoBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$ver = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

foreach ($f in "$root\vendor\windows\ffmpeg.exe", "$root\vendor\windows\sensores\LibreHardwareMonitor.exe") {
  if (-not (Test-Path $f)) { throw "missing $f (copy it from a ttlcd windows-x64.zip release)" }
}
if (-not $NoBuild) {
  Push-Location $root
  try { cargo build --release; if ($LASTEXITCODE) { throw "cargo build failed" } } finally { Pop-Location }
}

$iscc = @(
  (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
  "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
  "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
  "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 not found (winget install JRSoftware.InnoSetup)" }

& $iscc /Q "/DAppVersion=$ver" "$PSScriptRoot\windows\ttlcd.iss"
if ($LASTEXITCODE) { throw "ISCC failed" }

$out = Get-Item "$root\dist\ttlcd-$ver-windows-x64-setup.exe"
"{0}  {1:N1} MB  sha256 {2}" -f $out.Name, ($out.Length / 1MB), (Get-FileHash $out.FullName -Algorithm SHA256).Hash.ToLower()
