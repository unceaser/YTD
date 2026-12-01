# Generates the UVD logo (a little dragon, front view) for both apps:
#   assets\uvd.ico, ui\icons\app.svg, "Claude outputs\uvd.png"           (desktop)
#   android\app\src\main\res\drawable\ic_dragon.xml, ic_launcher_foreground.xml   (Android)
# The artwork is defined once as path data (M/L/C/Z, absolute, 256x256 box) and
# rasterised with GDI+, so every copy of the logo matches.
#   powershell -ExecutionPolicy Bypass -File tools\make_logo.ps1
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$gradTop = "#7B6CFF"
$gradBottom = "#3FB8FF"
$ink = "#4A55D8"      # eyes, nostrils and scales (cut into the white silhouette)
$white = "#FFFFFF"

# Circle as four Bezier segments (the path parser only knows M/L/C/Z).
function Circle([double]$cx, [double]$cy, [double]$r) {
    $k = [math]::Round($r * 0.5523, 2)
    "M $($cx - $r) $cy C $($cx - $r) $($cy - $k) $($cx - $k) $($cy - $r) $cx $($cy - $r) " +
    "C $($cx + $k) $($cy - $r) $($cx + $r) $($cy - $k) $($cx + $r) $cy " +
    "C $($cx + $r) $($cy + $k) $($cx + $k) $($cy + $r) $cx $($cy + $r) " +
    "C $($cx - $k) $($cy + $r) $($cx - $r) $($cy + $k) $($cx - $r) $cy Z"
}

# Mirror a path about the vertical line x = 128.
function Mirror([string]$d) {
    $tokens = $d.Trim() -split "\s+"
    $out = @(); $isX = $true
    foreach ($t in $tokens) {
        if ($t -match "^[MLCZ]$") { $out += $t; $isX = $true }
        elseif ($isX) { $out += [string](256 - [double]$t); $isX = $false }
        else { $out += $t; $isX = $true }
    }
    $out -join " "
}

$horn = "M 74 92 C 50 80 30 52 38 14 C 48 42 76 60 108 72 Z"
$fin = "M 54 112 L 20 100 L 32 126 L 14 140 L 36 148 L 26 168 L 56 162 Z"
$eye = "M 68 122 C 86 114 108 124 118 146 C 100 154 78 146 68 122 Z"
$pupil = "M 95 124 C 99 131 99 141 95 148 C 91 141 91 131 95 124 Z"
$cheek1 = "M 64 166 L 84 171 L 71 182 Z"
$cheek2 = "M 76 188 L 93 189 L 85 201 Z"
$scale = "M 104 72 L 114 94 L 100 90 Z"
$tooth = "M 104 207 L 110 219 L 116 209 Z"

# Dragon face, front view, symmetric about x = 128.
$shapes = @(
    # horns and side fins
    @{ fill = $white; d = $horn },
    @{ fill = $white; d = (Mirror $horn) },
    @{ fill = $white; d = $fin },
    @{ fill = $white; d = (Mirror $fin) },
    # head: wide brow, narrower snout
    @{ fill = $white; d = "M 128 62 C 158 62 188 74 202 100 C 214 124 210 150 198 170 C 192 182 186 196 176 206 C 164 218 146 224 128 224 C 110 224 92 218 80 206 C 70 196 64 182 58 170 C 46 150 42 124 54 100 C 68 74 98 62 128 62 Z" },
    # crest and forehead scales
    @{ fill = $ink; d = "M 128 64 L 139 92 L 128 114 L 117 92 Z" },
    @{ fill = $ink; d = $scale },
    @{ fill = $ink; d = (Mirror $scale) },
    # cheek scales
    @{ fill = $ink; d = $cheek1 },
    @{ fill = $ink; d = (Mirror $cheek1) },
    @{ fill = $ink; d = $cheek2 },
    @{ fill = $ink; d = (Mirror $cheek2) },
    # eyes with slit pupils
    @{ fill = $ink; d = $eye },
    @{ fill = $ink; d = (Mirror $eye) },
    @{ fill = $white; d = $pupil },
    @{ fill = $white; d = (Mirror $pupil) },
    # nostrils
    @{ fill = $ink; d = "M 108 176 C 112 172 119 174 120 181 C 116 186 110 184 108 176 Z" },
    @{ fill = $ink; d = "M 148 176 C 144 172 137 174 136 181 C 140 186 146 184 148 176 Z" },
    # smile with two small teeth
    @{ fill = $ink; d = "M 94 196 C 108 207 148 207 162 196 L 165 201 C 150 214 106 214 91 201 Z" },
    @{ fill = $ink; d = $tooth },
    @{ fill = $ink; d = (Mirror $tooth) }
)

function ConvertTo-GraphicsPath([string]$d, [single]$scale) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $tokens = $d.Trim() -split "\s+"
    $i = 0
    $cur = $null
    while ($i -lt $tokens.Count) {
        $cmd = $tokens[$i]; $i++
        switch ($cmd) {
            "M" {
                $path.StartFigure()
                $cur = New-Object System.Drawing.PointF ([single]([double]$tokens[$i] * $scale)), ([single]([double]$tokens[$i + 1] * $scale))
                $i += 2
            }
            "L" {
                $p = New-Object System.Drawing.PointF ([single]([double]$tokens[$i] * $scale)), ([single]([double]$tokens[$i + 1] * $scale))
                $path.AddLine($cur, $p); $cur = $p; $i += 2
            }
            "C" {
                $a = New-Object System.Drawing.PointF ([single]([double]$tokens[$i] * $scale)), ([single]([double]$tokens[$i + 1] * $scale))
                $b = New-Object System.Drawing.PointF ([single]([double]$tokens[$i + 2] * $scale)), ([single]([double]$tokens[$i + 3] * $scale))
                $p = New-Object System.Drawing.PointF ([single]([double]$tokens[$i + 4] * $scale)), ([single]([double]$tokens[$i + 5] * $scale))
                $path.AddBezier($cur, $a, $b, $p); $cur = $p; $i += 6
            }
            "Z" { $path.CloseFigure() }
        }
    }
    return ,$path
}

function New-LogoPng([int]$size) {
    $scale = [single]($size / 256.0)
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    # rounded-square background
    $r = [single](58 * $scale); $d = [single]($r * 2); $w = [single]$size
    $bg = New-Object System.Drawing.Drawing2D.GraphicsPath
    $bg.AddArc(0, 0, $d, $d, 180, 90)
    $bg.AddArc($w - $d, 0, $d, $d, 270, 90)
    $bg.AddArc($w - $d, $w - $d, $d, $d, 0, 90)
    $bg.AddArc(0, $w - $d, $d, $d, 90, 90)
    $bg.CloseFigure()
    $rect = New-Object System.Drawing.RectangleF 0, 0, $w, $w
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush $rect, ([System.Drawing.ColorTranslator]::FromHtml($gradTop)), ([System.Drawing.ColorTranslator]::FromHtml($gradBottom)), 45
    $g.FillPath($brush, $bg)

    foreach ($shape in $shapes) {
        $path = ConvertTo-GraphicsPath $shape.d $scale
        $fill = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml($shape.fill))
        $g.FillPath($fill, $path)
    }
    $g.Dispose()

    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return ,$ms.ToArray()
}

$utf8 = New-Object System.Text.UTF8Encoding $false

# ---- desktop: PNG preview + ICO
$sizes = 16, 24, 32, 48, 64, 128, 256
$images = @{}
foreach ($s in $sizes) { $images[$s] = New-LogoPng $s }
New-Item -ItemType Directory -Force (Join-Path $root "Claude outputs") | Out-Null
[System.IO.File]::WriteAllBytes((Join-Path $root "Claude outputs\uvd.png"), (New-LogoPng 512))

$out = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter $out
$bw.Write([uint16]0); $bw.Write([uint16]1); $bw.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
foreach ($s in $sizes) {
    $b = if ($s -ge 256) { 0 } else { $s }
    $bw.Write([byte]$b); $bw.Write([byte]$b); $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32)
    $bw.Write([uint32]$images[$s].Length); $bw.Write([uint32]$offset)
    $offset += $images[$s].Length
}
foreach ($s in $sizes) { $bw.Write([byte[]]$images[$s]) }
$bw.Flush()
[System.IO.File]::WriteAllBytes((Join-Path $root "assets\uvd.ico"), $out.ToArray())

# ---- desktop: SVG for the window and the header
$svg = @("<svg xmlns=`"http://www.w3.org/2000/svg`" width=`"64`" height=`"64`" viewBox=`"0 0 256 256`">",
    "<defs><linearGradient id=`"bg`" x1=`"0`" y1=`"0`" x2=`"1`" y2=`"1`"><stop offset=`"0`" stop-color=`"$gradTop`"/><stop offset=`"1`" stop-color=`"$gradBottom`"/></linearGradient></defs>",
    "<rect width=`"256`" height=`"256`" rx=`"58`" fill=`"url(#bg)`"/>")
foreach ($shape in $shapes) { $svg += "<path fill=`"$($shape.fill)`" d=`"$($shape.d)`"/>" }
$svg += "</svg>"
[System.IO.File]::WriteAllText((Join-Path $root "ui\icons\app.svg"), ($svg -join "`n"), $utf8)

# ---- Android: vector drawables
$res = Join-Path $root "android\app\src\main\res\drawable"
function VectorPaths([string]$indent) {
    ($shapes | ForEach-Object { "$indent<path android:fillColor=`"#FF$($_.fill.TrimStart('#'))`" android:pathData=`"$($_.d)`" />" }) -join "`n"
}
$tile = @"
<?xml version="1.0" encoding="utf-8"?>
<!-- The UVD dragon on its gradient tile (in-app logo). Written by tools/make_logo.ps1. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"
    android:width="64dp"
    android:height="64dp"
    android:viewportWidth="256"
    android:viewportHeight="256">
    <path android:pathData="M 58 0 L 198 0 C 230 0 256 26 256 58 L 256 198 C 256 230 230 256 198 256 L 58 256 C 26 256 0 230 0 198 L 0 58 C 0 26 26 0 58 0 Z">
        <aapt:attr name="android:fillColor">
            <gradient android:startX="0" android:startY="0" android:endX="256" android:endY="256" android:type="linear">
                <item android:offset="0" android:color="#FF$($gradTop.TrimStart('#'))" />
                <item android:offset="1" android:color="#FF$($gradBottom.TrimStart('#'))" />
            </gradient>
        </aapt:attr>
    </path>
$(VectorPaths '    ')
</vector>
"@
[System.IO.File]::WriteAllText((Join-Path $res "ic_dragon.xml"), $tile.Replace("`r`n", "`n") + "`n", $utf8)

# The launcher icon is an "adaptive icon": a 108 x 108 canvas of which only the middle is always
# visible, so the dragon is scaled to 64 and centred.
$fg = @"
<?xml version="1.0" encoding="utf-8"?>
<!-- The dragon, scaled into the safe zone of an adaptive icon. Written by tools/make_logo.ps1. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group android:translateX="22" android:translateY="22" android:scaleX="0.25" android:scaleY="0.25">
$(VectorPaths '        ')
    </group>
</vector>
"@
[System.IO.File]::WriteAllText((Join-Path $res "ic_launcher_foreground.xml"), $fg.Replace("`r`n", "`n") + "`n", $utf8)

"logo written: assets\uvd.ico, ui\icons\app.svg, Claude outputs\uvd.png, android drawables"
