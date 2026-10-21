# Builds the release archives:
#   dist/ttlcd-<ver>-windows-x64.zip   ttlcd.exe + ffmpeg.exe + sensores/ (LibreHardwareMonitor) + licenses
#   dist/ttlcd-<ver>-linux-x64.tar.gz  ttlcd + ffmpeg + installer files + licenses
# Needs: vendor/windows/{ffmpeg.exe,sensores/}, vendor/linux/ffmpeg, and both binaries already built:
#   cargo build --release
#   cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$ver = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$dist = "$root\dist"
Remove-Item -Recurse -Force $dist -ErrorAction SilentlyContinue
$common = @("$root\README.md", "$root\README.pt-BR.md", "$root\LICENSE", "$root\THIRD-PARTY-NOTICES.md")

# Windows
$w = "$dist\ttlcd-$ver-windows-x64"
New-Item -ItemType Directory -Force "$w\LICENSES", "$w\docs" | Out-Null
Copy-Item "$root\target\release\ttlcd.exe", "$root\vendor\windows\ffmpeg.exe" $w
Copy-Item -Recurse "$root\vendor\windows\sensores" "$w\sensores"
Copy-Item $common $w
Copy-Item "$root\LICENSES\*" "$w\LICENSES"
Copy-Item "$root\docs\PROTOCOL.md", "$root\docs\PROTOCOL.pt-BR.md" "$w\docs"
Compress-Archive -Path "$w\*" -DestinationPath "$dist\ttlcd-$ver-windows-x64.zip" -CompressionLevel Optimal

# Linux
$l = "$dist\ttlcd-$ver-linux-x64"
New-Item -ItemType Directory -Force "$l\LICENSES", "$l\docs" | Out-Null
Copy-Item "$root\target\x86_64-unknown-linux-gnu\release\ttlcd", "$root\vendor\linux\ffmpeg" $l
Copy-Item "$root\packaging\linux\*" $l
Copy-Item $common $l
Copy-Item "$root\LICENSES\*" "$l\LICENSES"
Copy-Item "$root\docs\PROTOCOL.md", "$root\docs\PROTOCOL.pt-BR.md" "$l\docs"
tar -czf "$dist\ttlcd-$ver-linux-x64.tar.gz" -C $dist "ttlcd-$ver-linux-x64"

Get-ChildItem $dist -File | ForEach-Object {
  "{0}  {1:N1} MB  sha256 {2}" -f $_.Name, ($_.Length / 1MB), (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
}
