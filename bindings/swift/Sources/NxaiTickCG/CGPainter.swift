// A painter for the display list on Core Graphics, for macOS and iOS: one bitmap per layer,
// text with Core Text, and the measurements the core asks for in the same font.

import CoreGraphics
import CoreText
import Foundation
import ImageIO
import NxaiTick
import UniformTypeIdentifiers

public final class CGPainter {
    public let width: Float, height: Float, dpr: Float
    /// The family of font role 0. A monospaced font with tabular digits, so that the width of a
    /// string is the sum of the widths of its pieces (protocol.md, MeasureText).
    public var fontName = "Menlo"
    private var layers: [CGContext] = []
    private var fonts: [Float: CTFont] = [:]

    public init(width: Float, height: Float, dpr: Float = 1) {
        self.width = width; self.height = height; self.dpr = dpr
        let pw = Int((width * dpr).rounded(.up)), ph = Int((height * dpr).rounded(.up))
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        for _ in 0..<3 {
            let ctx = CGContext(data: nil, width: pw, height: ph, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            // CSS pixels, origin at the top left.
            ctx.translateBy(x: 0, y: CGFloat(ph))
            ctx.scaleBy(x: CGFloat(dpr), y: -CGFloat(dpr))
            layers.append(ctx)
        }
    }

    private func font(_ size: Float) -> CTFont {
        if let f = fonts[size] { return f }
        let f = CTFontCreateWithName(fontName as CFString, CGFloat(size), nil)
        fonts[size] = f
        return f
    }

    private func line(_ text: String, size: Float, color: CGColor? = nil) -> CTLine {
        var attrs: [NSAttributedString.Key: Any] = [NSAttributedString.Key(kCTFontAttributeName as String): font(size)]
        if let color { attrs[NSAttributedString.Key(kCTForegroundColorAttributeName as String)] = color }
        return CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attrs))
    }

    /// The answer to a MeasureText: the advance width of `text` in the font of role `font`.
    public func measure(font: UInt32, size: Float, text: String) -> Float {
        Float(CTLineGetTypographicBounds(line(text, size: size), nil, nil, nil))
    }

    private static func color(_ rgba: UInt32) -> CGColor {
        CGColor(srgbRed: CGFloat(rgba >> 24) / 255, green: CGFloat((rgba >> 16) & 0xFF) / 255,
                blue: CGFloat((rgba >> 8) & 0xFF) / 255, alpha: CGFloat(rgba & 0xFF) / 255)
    }

    private static func dash(_ ctx: CGContext, _ dash: UInt32) {
        switch dash {
        case 1: ctx.setLineDash(phase: 0, lengths: [4, 4])
        case 2: ctx.setLineDash(phase: 0, lengths: [1, 3])
        default: ctx.setLineDash(phase: 0, lengths: [])
        }
    }

    /// Paints a frame. The frame is checked first; one that breaks a rule paints nothing.
    public func paint(_ display: [UInt8]) throws {
        let ops = try decodeDisplayList(display)
        var ctx: CGContext? = nil
        var clipped = false
        func endClip() { if clipped { ctx?.restoreGState(); clipped = false } }
        for op in ops {
            if case let .layer(layer, repaint) = op {
                endClip()
                ctx = nil
                if repaint {
                    ctx = layers[Int(layer)]
                    ctx!.clear(CGRect(x: 0, y: 0, width: CGFloat(width) + 1, height: CGFloat(height) + 1))
                }
                continue
            }
            guard let c = ctx else { continue }
            switch op {
            case let .rectBatch(rgba, rects):
                c.setFillColor(Self.color(rgba))
                c.fill(rects.map { CGRect(x: CGFloat($0.x), y: CGFloat($0.y), width: CGFloat($0.width), height: CGFloat($0.height)) })
            case let .lines(rgba, width, dash, segments):
                c.setStrokeColor(Self.color(rgba)); c.setLineWidth(CGFloat(width)); c.setLineCap(.butt); Self.dash(c, dash)
                for s in segments {  // each segment stroked on its own: the dash starts at its first point
                    c.move(to: CGPoint(x: CGFloat(s[0]), y: CGFloat(s[1])))
                    c.addLine(to: CGPoint(x: CGFloat(s[2]), y: CGFloat(s[3])))
                    c.strokePath()
                }
            case let .text(rgba, _, align, baseline, x, y, size, text):
                let l = line(text, size: size, color: Self.color(rgba))
                var ascent: CGFloat = 0, descent: CGFloat = 0
                let w = CTLineGetTypographicBounds(l, &ascent, &descent, nil)
                let f = font(size)
                ascent = CTFontGetAscent(f); descent = CTFontGetDescent(f)
                let left = CGFloat(x) - (align == 1 ? w / 2 : align == 2 ? w : 0)
                let base: CGFloat
                switch baseline {
                case 1: base = CGFloat(y) + (ascent - descent) / 2
                case 2: base = CGFloat(y) + ascent
                case 3: base = CGFloat(y) - descent
                default: base = CGFloat(y)
                }
                c.saveGState()
                c.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
                c.textPosition = CGPoint(x: left, y: base)
                CTLineDraw(l, c)
                c.restoreGState()
            case let .clipSet(r):
                endClip()
                c.saveGState()
                c.clip(to: CGRect(x: CGFloat(r.x), y: CGFloat(r.y), width: CGFloat(r.width), height: CGFloat(r.height)))
                clipped = true
            case .clipClear:
                endClip()
            case let .polyline(rgba, width, dash, points):
                guard points.count >= 2 else { break }
                c.setStrokeColor(Self.color(rgba)); c.setLineWidth(CGFloat(width)); c.setLineJoin(.round); c.setLineCap(.butt)
                Self.dash(c, dash)
                c.addLines(between: points.map { CGPoint(x: CGFloat($0.x), y: CGFloat($0.y)) })
                c.strokePath()
            case let .polygon(rgba, points):
                guard points.count >= 3 else { break }
                c.setFillColor(Self.color(rgba))
                c.addLines(between: points.map { CGPoint(x: CGFloat($0.x), y: CGFloat($0.y)) })
                c.closePath()
                c.fillPath(using: .winding)
            case let .path(fill, stroke, width, dash, verbs, points):
                let path = CGMutablePath()
                var i = 0
                func pt() -> CGPoint { defer { i += 1 }; return CGPoint(x: CGFloat(points[i].x), y: CGFloat(points[i].y)) }
                for v in verbs {
                    switch v {
                    case 0: path.move(to: pt())
                    case 1: path.addLine(to: pt())
                    case 2: let cp = pt(); path.addQuadCurve(to: pt(), control: cp)
                    case 3: let c1 = pt(), c2 = pt(); path.addCurve(to: pt(), control1: c1, control2: c2)
                    default: path.closeSubpath()
                    }
                }
                if fill & 0xFF != 0 {
                    c.addPath(path); c.setFillColor(Self.color(fill)); c.fillPath(using: .winding)
                }
                if stroke & 0xFF != 0 {
                    c.addPath(path); c.setStrokeColor(Self.color(stroke)); c.setLineWidth(CGFloat(width))
                    c.setLineJoin(.round); c.setLineCap(.butt); Self.dash(c, dash); c.strokePath()
                }
            case .layer, .unknown:
                break
            }
        }
        endClip()
    }

    /// The three layers composited, layer 0 at the bottom.
    public func image() -> CGImage {
        let first = layers[0]
        let out = CGContext(data: nil, width: first.width, height: first.height, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let rect = CGRect(x: 0, y: 0, width: first.width, height: first.height)
        for layer in layers { out.draw(layer.makeImage()!, in: rect) }
        return out.makeImage()!
    }

    public func writePNG(to url: URL) throws {
        guard let dest = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else {
            throw CocoaError(.fileWriteUnknown)
        }
        CGImageDestinationAddImage(dest, image(), nil)
        guard CGImageDestinationFinalize(dest) else { throw CocoaError(.fileWriteUnknown) }
    }
}
