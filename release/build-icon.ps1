param([string]$Inkscape = 'C:\Program Files\Inkscape\bin\inkscape.com')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$source = Join-Path $root 'assets/branding/sidestage-b3-editable.svg'
$output = Join-Path $root 'assets/branding/SideStage.ico'
$temporary = Join-Path $root 'target/icon-build'
New-Item -ItemType Directory -Force -Path $temporary | Out-Null
Add-Type -AssemblyName System.Drawing
$sizes = @(16,20,24,32,40,48,64,128,256)
$images = @()
foreach ($size in $sizes) {
  $png = Join-Path $temporary "icon-$size.png"
  & $Inkscape $source --export-type=png "--export-filename=$png" "--export-width=$size" "--export-height=$size"
  if ($LASTEXITCODE -ne 0) { throw 'SVG rendering failed' }
  if ($size -eq 256) { $images += ,([IO.File]::ReadAllBytes($png)); continue }
  $bitmap = [Drawing.Bitmap]::new($png)
  $stream = [IO.MemoryStream]::new()
  $writer = [IO.BinaryWriter]::new($stream)
  try {
    $maskStride = [int]([Math]::Ceiling($size / 32.0) * 4)
    $mask = [byte[]]::new($maskStride * $size)
    # 32-bit BGRA DIB plus a bottom-up monochrome transparency mask.
    $writer.Write([uint32]40); $writer.Write([int]$size); $writer.Write([int]($size * 2))
    $writer.Write([uint16]1); $writer.Write([uint16]32); $writer.Write([uint32]0)
    $writer.Write([uint32]($size * $size * 4 + $mask.Length))
    1..4 | ForEach-Object { $writer.Write([uint32]0) }
    for ($y = $size - 1; $y -ge 0; $y--) {
      for ($x = 0; $x -lt $size; $x++) {
        $c = $bitmap.GetPixel($x,$y)
        $writer.Write([byte]$c.B); $writer.Write([byte]$c.G); $writer.Write([byte]$c.R); $writer.Write([byte]$c.A)
        if ($c.A -lt 128) {
          $index = ($size - 1 - $y) * $maskStride + [int][Math]::Floor($x / 8)
          $mask[$index] = $mask[$index] -bor (128 -shr ($x % 8))
        }
      }
    }
    $writer.Write($mask)
    $images += ,($stream.ToArray())
  } finally { $writer.Dispose(); $stream.Dispose(); $bitmap.Dispose() }
}
$stream = [IO.MemoryStream]::new()
$writer = [IO.BinaryWriter]::new($stream)
try {
  $writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]$sizes.Count)
  $offset = 6 + 16 * $sizes.Count
  for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dimension = if ($sizes[$i] -eq 256) { 0 } else { $sizes[$i] }
    $writer.Write([byte]$dimension); $writer.Write([byte]$dimension)
    $writer.Write([byte]0); $writer.Write([byte]0)
    $writer.Write([uint16]1); $writer.Write([uint16]32)
    $writer.Write([uint32]$images[$i].Length); $writer.Write([uint32]$offset)
    $offset += $images[$i].Length
  }
  foreach ($bytes in $images) { $writer.Write([byte[]]$bytes) }
  [IO.File]::WriteAllBytes($output,$stream.ToArray())
} finally { $writer.Dispose(); $stream.Dispose() }
Write-Output "Generated $output ($($sizes -join ', ') px)"
