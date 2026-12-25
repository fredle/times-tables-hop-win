# Draws this app's icon and writes, next to this script:
#   app.ico              the app icon, multi-size PNG-in-ICO
#   store-logo.png       the Store's 1:1 logo, 1080 px, full-bleed square
#   icon-preview.png     the icon at 256 px, to look at
#   icon-preview-32.png  the icon at 32 px, to check it still reads when small
#   icon-64.rgba         the window icon, read by src/app.rs at compile time
#
#   pwsh -NoProfile -File assets/make-icon.ps1
#
# Owned by Graphics (app-factory). Everything is drawn here: no outside artwork.

Add-Type -AssemblyName System.Drawing

function C([string]$hex) { [System.Drawing.ColorTranslator]::FromHtml($hex) }
function Br([string]$hex) { [System.Drawing.SolidBrush]::new((C $hex)) }
function New-RoundRect([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $d = [math]::Min($r * 2, [math]::Min($w, $h))
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    $p
}
function Fill-Oval($g, [string]$hex, $cx, $cy, $rx, $ry) {
    $b = Br $hex; $g.FillEllipse($b, [single]($cx - $rx), [single]($cy - $ry), [single](2 * $rx), [single](2 * $ry)); $b.Dispose()
}
function Fill-Box($g, [string]$hex, $x, $y, $w, $h, $r) {
    $b = Br $hex; $g.FillPath($b, (New-RoundRect $x $y $w $h $r)); $b.Dispose()
}

# $rounded: an icon for Windows (else the full-bleed Store square).
# $small: 32 px and under, fewer and bigger shapes.
function New-IconBitmap([int]$size, [bool]$rounded, [bool]$small = $false) {
    $bmp = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.PixelOffsetMode = 'HighQuality'
    $g.Clear([System.Drawing.Color]::Transparent)
    # Everything below is laid out on a 1024 x 1024 board.
    $g.ScaleTransform([single]($size / 1024), [single]($size / 1024))
    Draw-Icon $g $rounded $small
    $g.Dispose()
    $bmp
}

# The frog on its way across the road, the same character as the iPhone app,
# with the times sign it is answering.
function Draw-Icon($g, [bool]$rounded, [bool]$small) {
    if ($rounded) { Fill-Box $g '#474B57' 0 0 1024 1024 200; $g.SetClip((New-RoundRect 0 0 1024 1024 200)) }
    else { $g.Clear((C '#474B57')) }
    if (-not $small) {
        foreach ($y in 150, 850) {
            foreach ($x in -60, 190, 440, 690, 940) { Fill-Box $g '#FFFFFF' $x $y 140 30 10 }
        }
    }
    $state = $g.Save()
    if ($small) { $g.TranslateTransform(512, 520); $g.ScaleTransform(1.3, 1.3); $g.TranslateTransform(-512, -500) }
    # Feet and arms behind the body.
    Fill-Oval $g '#2E8B3E' 275 745 125 92
    Fill-Oval $g '#2E8B3E' 749 745 125 92
    Fill-Oval $g '#2E8B3E' 238 398 70 62
    Fill-Oval $g '#2E8B3E' 786 398 70 62
    Fill-Oval $g '#4CC35C' 512 555 290 268
    Fill-Oval $g '#C9F2AE' 512 640 172 138
    foreach ($cx in 394, 630) {
        Fill-Oval $g '#4CC35C' $cx 315 114 114
        Fill-Oval $g '#FFFFFF' $cx 308 82 82
        Fill-Oval $g '#1F2126' $cx 308 (@(42, 54)[[int]$small]) (@(42, 54)[[int]$small])
    }
    $pen = [System.Drawing.Pen]::new((C '#1E6B2C'), [single](@(26, 40)[[int]$small]))
    $pen.StartCap = 'Round'; $pen.EndCap = 'Round'
    $g.DrawArc($pen, 412, 350, 200, 130, 30, 120)
    $pen.Dispose()
    $g.Restore($state)
    if (-not $small) {
        Fill-Oval $g '#FFB400' 820 812 138 138
        $x = [System.Drawing.Pen]::new((C '#1F2126'), 40)
        $x.StartCap = 'Round'; $x.EndCap = 'Round'
        $g.DrawLine($x, 776, 768, 864, 856)
        $g.DrawLine($x, 864, 768, 776, 856)
        $x.Dispose()
    }
}

function Get-Scaled([int]$size) {
    # Draw large and scale down so small sizes stay smooth.
    $big = New-IconBitmap ([math]::Max($size * 4, 256)) $true ($size -le 32)
    $small = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.DrawImage($big, 0, 0, $size, $size)
    $g.Dispose(); $big.Dispose()
    $small
}

function Get-PngBytes($bmp) {
    $ms = [IO.MemoryStream]::new()
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    , $ms.ToArray()
}

$out = $PSScriptRoot
$png = [System.Drawing.Imaging.ImageFormat]::Png

$logo = New-IconBitmap 1080 $false
$logo.Save((Join-Path $out 'store-logo.png'), $png); $logo.Dispose()
foreach ($preview in @(@(256, 'icon-preview.png'), @(32, 'icon-preview-32.png'))) {
    $bmp = Get-Scaled $preview[0]
    $bmp.Save((Join-Path $out $preview[1]), $png); $bmp.Dispose()
}

# The window's own icon (title bar and taskbar), compiled into the exe as raw
# RGBA: 64 x 64, four bytes a pixel.
$win = Get-Scaled 64
$rgba = [byte[]]::new(64 * 64 * 4)
for ($y = 0; $y -lt 64; $y++) {
    for ($x = 0; $x -lt 64; $x++) {
        $c = $win.GetPixel($x, $y); $i = ($y * 64 + $x) * 4
        $rgba[$i] = $c.R; $rgba[$i + 1] = $c.G; $rgba[$i + 2] = $c.B; $rgba[$i + 3] = $c.A
    }
}
$win.Dispose()
[IO.File]::WriteAllBytes((Join-Path $out 'icon-64.rgba'), $rgba)

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$images = foreach ($size in $sizes) {
    $bmp = Get-Scaled $size
    $bytes = Get-PngBytes $bmp
    $bmp.Dispose()
    , $bytes
}
$stream = [IO.MemoryStream]::new()
$w = [IO.BinaryWriter]::new($stream)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$images[$i].Length); $w.Write([uint32]$offset)
    $offset += $images[$i].Length
}
foreach ($bytes in $images) { $w.Write($bytes) }
$w.Flush()
[IO.File]::WriteAllBytes((Join-Path $out 'app.ico'), $stream.ToArray())
Write-Host "Wrote app.ico, store-logo.png, icon-preview.png and icon-preview-32.png to $out"
