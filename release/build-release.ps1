param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
  $version = [regex]::Match([IO.File]::ReadAllText((Join-Path $root 'Cargo.toml')), '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
  if (!$version) { throw 'A numeric major.minor.patch package version is required' }
  if (!$SkipBuild) {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
  }
  $compiler = Join-Path $root 'target/tools/nsis-3.13/Bin/makensis.exe'
  if (!(Test-Path -LiteralPath $compiler)) {
    $zip = Join-Path $root 'target/tools/nsis-3.13.zip'
    New-Item -ItemType Directory -Force -Path (Split-Path $zip) | Out-Null
    Invoke-WebRequest 'https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip' -OutFile $zip
    if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne 'BA63DFFC4410EE89193E1CB5A41989991BD77C61068DA17E3156D136B7B0B3D8') { throw 'NSIS archive hash mismatch' }
    [IO.Compression.ZipFile]::ExtractToDirectory($zip,(Split-Path $zip),$true)
  }
  $dist = Join-Path $root "target/dist/$version"
  New-Item -ItemType Directory -Force -Path $dist | Out-Null
  $payload = Join-Path $root 'target/release/SideStage.exe'
  python release/check-binary.py $payload
  if ($LASTEXITCODE -ne 0) { throw 'Release binary validation failed' }
  if ((Get-Item -LiteralPath $payload).VersionInfo.ProductVersion -ne $version) { throw 'Executable version does not match package version' }
  Copy-Item -LiteralPath $payload -Destination (Join-Path $dist 'stage-manager-prototype.exe')
  Copy-Item -LiteralPath $payload -Destination (Join-Path $dist 'SideStage.exe')
  if ((Get-FileHash $payload).Hash -ne (Get-FileHash (Join-Path $dist 'stage-manager-prototype.exe')).Hash) { throw 'Legacy updater alias differs' }
  $installer = Join-Path $dist "SideStage-$version-windows-x86_64-setup.exe"
  & $compiler /V2 "/DVERSION=$version" "/DPAYLOAD=$payload" "/DOUTPUT=$installer" release/installer.nsi
  if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
  $portable = Join-Path $dist "SideStage-$version-windows-x86_64-portable.zip"
  if (Test-Path -LiteralPath $portable) { Remove-Item -LiteralPath $portable }
  Compress-Archive -LiteralPath @($payload,(Join-Path $root "LICENSE")) -DestinationPath $portable
  Write-Output "Packaged $version into $dist"
} finally { Pop-Location }
