# Generates assets/timehud.ico from the same geometry the app uses at runtime.
# Classic 32-bit DIB entries (no PNG compression) so every Windows tool reads it.
# Run from the repository root: powershell -File scripts/make-icon.ps1

Add-Type -AssemblyName System.Drawing

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$tile = [System.Drawing.Color]::FromArgb(255, 21, 24, 30)
$glyph = [System.Drawing.Color]::FromArgb(255, 233, 237, 243)

function New-RoundedPath([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $r * 2
    $path.AddArc($x, $y, $d, $d, 180, 90)
    $path.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $path.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $path.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function New-IconBitmap([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::Transparent)

    $radius = [Math]::Max(1.0, $size * 0.23)
    $path = New-RoundedPath 0 0 $size $size $radius
    $brush = New-Object System.Drawing.SolidBrush($tile)
    $g.FillPath($brush, $path)
    $brush.Dispose(); $path.Dispose()

    $c = ($size - 1) / 2.0
    $ringRadius = $size * 0.315
    $ringWidth = [Math]::Max(1.0, $size * 0.058)

    $pen = New-Object System.Drawing.Pen($glyph, [float]$ringWidth)
    $g.DrawEllipse($pen, [float]($c - $ringRadius), [float]($c - $ringRadius), [float]($ringRadius * 2), [float]($ringRadius * 2))
    $pen.Dispose()

    $handPen = New-Object System.Drawing.Pen($glyph, [float]([Math]::Max(1.0, $size * 0.05)))
    $handPen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $handPen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    foreach ($h in @(@{ angle = -2.62; len = 0.52 }, @{ angle = -0.52; len = 0.78 })) {
        $len = $ringRadius * $h.len
        $x = $c + [Math]::Cos($h.angle) * $len
        $y = $c + [Math]::Sin($h.angle) * $len
        $g.DrawLine($handPen, [float]$c, [float]$c, [float]$x, [float]$y)
    }
    $handPen.Dispose()
    $g.Dispose()
    return $bmp
}

function ConvertTo-DibEntry([System.Drawing.Bitmap]$bmp) {
    $size = $bmp.Width
    $rect = New-Object System.Drawing.Rectangle(0, 0, $size, $size)
    $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $stride = $data.Stride
    $pixels = New-Object byte[] ($stride * $size)
    [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $pixels, 0, $pixels.Length)
    $bmp.UnlockBits($data)

    $maskStride = [int]([Math]::Floor(($size + 31) / 32) * 4)
    $imageSize = 40 + $size * $size * 4 + $maskStride * $size
    $ms = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter($ms)

    $bw.Write([UInt32]40)
    $bw.Write([Int32]$size)
    $bw.Write([Int32]($size * 2))
    $bw.Write([UInt16]1)
    $bw.Write([UInt16]32)
    $bw.Write([UInt32]0)
    $bw.Write([UInt32]0)
    $bw.Write([Int32]0)
    $bw.Write([Int32]0)
    $bw.Write([UInt32]0)
    $bw.Write([UInt32]0)

    for ($y = $size - 1; $y -ge 0; $y--) {
        $bw.Write($pixels, $y * $stride, $size * 4)
    }

    for ($y = $size - 1; $y -ge 0; $y--) {
        $row = New-Object byte[] $maskStride
        for ($x = 0; $x -lt $size; $x++) {
            $alpha = $pixels[$y * $stride + $x * 4 + 3]
            if ($alpha -lt 8) {
                $row[[int][Math]::Floor($x / 8)] = $row[[int][Math]::Floor($x / 8)] -bor (0x80 -shr ($x % 8))
            }
        }
        $bw.Write($row)
    }

    $bw.Flush()
    $bytes = $ms.ToArray()
    $bw.Close()
    $ms.Close()
    return @{ bytes = $bytes; imageSize = $imageSize }
}

$entries = @()
foreach ($size in $sizes) {
    $bmp = New-IconBitmap $size
    $entries += , @{ size = $size; dib = (ConvertTo-DibEntry $bmp) }
    $bmp.Dispose()
}

$outDir = Join-Path $PSScriptRoot "..\assets"
if (-not (Test-Path $outDir)) { New-Item -ItemType Directory -Path $outDir | Out-Null }
$outPath = Join-Path $outDir "timehud.ico"

$fs = [System.IO.File]::Create($outPath)
$bw = New-Object System.IO.BinaryWriter($fs)
$bw.Write([UInt16]0)
$bw.Write([UInt16]1)
$bw.Write([UInt16]$entries.Count)

$offset = 6 + 16 * $entries.Count
foreach ($e in $entries) {
    $dim = if ($e.size -ge 256) { 0 } else { $e.size }
    $bw.Write([byte]$dim)
    $bw.Write([byte]$dim)
    $bw.Write([byte]0)
    $bw.Write([byte]0)
    $bw.Write([UInt16]1)
    $bw.Write([UInt16]32)
    $bw.Write([UInt32]$e.dib.imageSize)
    $bw.Write([UInt32]$offset)
    $offset += $e.dib.bytes.Length
}
foreach ($e in $entries) { $bw.Write($e.dib.bytes) }

$bw.Flush()
$bw.Close()
$fs.Close()

Write-Output "wrote $outPath ($((Get-Item $outPath).Length) bytes)"
