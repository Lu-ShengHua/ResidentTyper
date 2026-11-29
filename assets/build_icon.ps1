$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$frames = @()
foreach ($size in @(16, 20, 24, 32, 48, 64, 128, 256)) {
    $bitmap = [System.Drawing.Bitmap]::new($size, $size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.ScaleTransform($size / 32.0, $size / 32.0)
    $background = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(34, 102, 204))
    $white = [System.Drawing.Pen]::new([System.Drawing.Color]::White, 1.8)
    $white.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $white.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $white.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $shape = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $shape.AddArc(1, 1, 12, 12, 180, 90)
    $shape.AddArc(19, 1, 12, 12, 270, 90)
    $shape.AddArc(19, 19, 12, 12, 0, 90)
    $shape.AddArc(1, 19, 12, 12, 90, 90)
    $shape.CloseFigure()
    $graphics.FillPath($background, $shape)
    $graphics.DrawLines($white, [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(9, 24), [System.Drawing.PointF]::new(9, 7),
        [System.Drawing.PointF]::new(19, 7), [System.Drawing.PointF]::new(23, 11),
        [System.Drawing.PointF]::new(23, 24)))
    $graphics.DrawLines($white, [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(18, 7), [System.Drawing.PointF]::new(18, 12),
        [System.Drawing.PointF]::new(23, 12)))
    $mint = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(161, 239, 211), 2)
    $mint.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $graphics.DrawLines($mint, [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(5, 20), [System.Drawing.PointF]::new(12, 20),
        [System.Drawing.PointF]::new(15, 16), [System.Drawing.PointF]::new(18, 24),
        [System.Drawing.PointF]::new(21, 20), [System.Drawing.PointF]::new(27, 20)))
    $stream = [System.IO.MemoryStream]::new()
    $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
    $frames += [pscustomobject]@{ Size = $size; Data = $stream.ToArray() }
    $stream.Dispose()
    $mint.Dispose()
    $shape.Dispose()
    $white.Dispose()
    $background.Dispose()
    $graphics.Dispose()
    $bitmap.Dispose()
}
$path = Join-Path $PSScriptRoot 'app_logo.ico'
$file = [System.IO.File]::Create($path)
$writer = [System.IO.BinaryWriter]::new($file)
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$frames.Count)
    $offset = 6 + 16 * $frames.Count
    foreach ($frame in $frames) {
        $dimension = if ($frame.Size -eq 256) { 0 } else { $frame.Size }
        $writer.Write([byte]$dimension)
        $writer.Write([byte]$dimension)
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$frame.Data.Length)
        $writer.Write([uint32]$offset)
        $offset += $frame.Data.Length
    }
    foreach ($frame in $frames) { $writer.Write([byte[]]$frame.Data) }
} finally {
    $writer.Dispose()
    $file.Dispose()
}
