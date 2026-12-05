// Draws the DiskMark app icon and writes an .iconset folder.
// Usage: swift scripts/make-icon.swift <output.iconset> [preview.png]
// Then:  iconutil -c icns <output.iconset>
//
// Design: a speedometer (green to yellow to red scale with a white needle pointing high)
// on a dark blue rounded square, with a small disk platter as the gauge's hub. Generated
// from code so the repository holds no binary artwork.

import AppKit

private func color(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(
        srgbRed: CGFloat((hex >> 16) & 0xFF) / 255,
        green: CGFloat((hex >> 8) & 0xFF) / 255,
        blue: CGFloat(hex & 0xFF) / 255,
        alpha: alpha
    )
}

private func gradient(_ colors: [CGColor]) -> CGGradient {
    CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: colors as CFArray, locations: nil)!
}

func drawIcon(in ctx: CGContext, size: CGFloat) {
    let s = size / 1024
    ctx.scaleBy(x: s, y: s)

    // Rounded square on Apple's 1024 grid (824 pt body, 100 pt margin).
    let body = CGRect(x: 100, y: 100, width: 824, height: 824)
    let squircle = CGPath(roundedRect: body, cornerWidth: 185, cornerHeight: 185, transform: nil)
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -10), blur: 24, color: color(0x000000, 0.35))
    ctx.addPath(squircle)
    ctx.setFillColor(color(0x10284F))
    ctx.fillPath()
    ctx.restoreGState()

    ctx.saveGState()
    ctx.addPath(squircle)
    ctx.clip()
    ctx.drawLinearGradient(gradient([color(0x2B5FA8), color(0x0B1E3D)]),
                           start: CGPoint(x: 512, y: 924), end: CGPoint(x: 512, y: 100), options: [])
    ctx.restoreGState()

    // The gauge spans 240° (from 210° down-left, through the top, to -30° down-right).
    let center = CGPoint(x: 512, y: 470)
    let radius: CGFloat = 300
    let start = CGFloat.pi * 210 / 180
    let sweep = CGFloat.pi * 240 / 180

    ctx.setLineCap(.butt)
    ctx.setLineWidth(64)
    ctx.setStrokeColor(color(0xFFFFFF, 0.12))
    ctx.addArc(center: center, radius: radius, startAngle: start, endAngle: start - sweep, clockwise: true)
    ctx.strokePath()

    // Colored scale in segments: green, then yellow, then red.
    let segments: [(CGFloat, CGFloat, UInt32)] = [(0, 0.55, 0x3FBF4A), (0.55, 0.8, 0xF2C230), (0.8, 1, 0xE5483A)]
    for (a, b, hex) in segments {
        ctx.setStrokeColor(color(hex))
        ctx.addArc(center: center, radius: radius, startAngle: start - sweep * a,
                   endAngle: start - sweep * b + 0.01, clockwise: true)
        ctx.strokePath()
    }

    // Tick marks.
    ctx.setStrokeColor(color(0xFFFFFF, 0.85))
    ctx.setLineWidth(10)
    ctx.setLineCap(.round)
    for i in 0...8 {
        let angle = start - sweep * CGFloat(i) / 8
        let inner = radius - 70, outer = radius - 44
        ctx.move(to: CGPoint(x: center.x + cos(angle) * inner, y: center.y + sin(angle) * inner))
        ctx.addLine(to: CGPoint(x: center.x + cos(angle) * outer, y: center.y + sin(angle) * outer))
    }
    ctx.strokePath()

    // Needle at 85 % of the scale.
    let needleAngle = start - sweep * 0.85
    let tip = CGPoint(x: center.x + cos(needleAngle) * (radius - 60), y: center.y + sin(needleAngle) * (radius - 60))
    let side = needleAngle + .pi / 2
    let base: CGFloat = 26
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -6), blur: 12, color: color(0x000000, 0.4))
    ctx.move(to: tip)
    ctx.addLine(to: CGPoint(x: center.x + cos(side) * base, y: center.y + sin(side) * base))
    ctx.addLine(to: CGPoint(x: center.x - cos(side) * base, y: center.y - sin(side) * base))
    ctx.closePath()
    ctx.setFillColor(color(0xFFFFFF))
    ctx.fillPath()
    ctx.restoreGState()

    // Hub: a small silver disk platter with a spindle.
    let hub = CGRect(x: center.x - 70, y: center.y - 70, width: 140, height: 140)
    ctx.saveGState()
    ctx.addEllipse(in: hub)
    ctx.clip()
    ctx.drawLinearGradient(gradient([color(0xF4F6F8), color(0x9AA4AE)]),
                           start: CGPoint(x: hub.minX, y: hub.maxY), end: CGPoint(x: hub.maxX, y: hub.minY), options: [])
    ctx.restoreGState()
    ctx.setFillColor(color(0x10284F))
    ctx.fillEllipse(in: CGRect(x: center.x - 18, y: center.y - 18, width: 36, height: 36))

    // Progress bar under the gauge, like a benchmark result.
    let bar = CGPath(roundedRect: CGRect(x: 302, y: 214, width: 420, height: 46), cornerWidth: 23, cornerHeight: 23, transform: nil)
    ctx.addPath(bar)
    ctx.setFillColor(color(0xFFFFFF, 0.15))
    ctx.fillPath()
    let fill = CGPath(roundedRect: CGRect(x: 302, y: 214, width: 340, height: 46), cornerWidth: 23, cornerHeight: 23, transform: nil)
    ctx.addPath(fill)
    ctx.setFillColor(color(0x3FBF4A))
    ctx.fillPath()
}

func renderPNG(size: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size,
                               bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = ctx
    drawIcon(in: ctx.cgContext, size: CGFloat(size))
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let args = CommandLine.arguments
guard args.count >= 2 else {
    FileHandle.standardError.write("usage: make-icon.swift <output.iconset> [preview.png]\n".data(using: .utf8)!)
    exit(64)
}
let dir = URL(fileURLWithPath: args[1])
try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    try renderPNG(size: base).write(to: dir.appendingPathComponent("icon_\(base)x\(base).png"))
    try renderPNG(size: base * 2).write(to: dir.appendingPathComponent("icon_\(base)x\(base)@2x.png"))
}
if args.count >= 3 {
    try renderPNG(size: 1024).write(to: URL(fileURLWithPath: args[2]))
}
