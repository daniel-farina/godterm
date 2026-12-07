import SwiftUI

/// Native SwiftUI vector brand logos matching GodTerm Web's `HLOGO` / `HCOLOR` in `web/js/avatar.js`.
struct HarnessLogoView: View {
    let harness: String
    var size: CGFloat = 16
    var tinted: Bool = true
    var showClaudeBadge: Bool = false

    private var key: String { harness.lowercased() }
    private var color: Color { tinted ? GodTermTheme.harnessColor(harness) : .primary }

    var body: some View {
        ZStack(alignment: .bottomTrailing) {
            logoMark
                .frame(width: size, height: size)

            if showClaudeBadge || key == "qwen4" || key == "qwen-claude" {
                Circle()
                    .fill(GodTermTheme.bg)
                    .frame(width: size * 0.48, height: size * 0.48)
                    .overlay(
                        ClaudeStarShape()
                            .fill(GodTermTheme.harnessColor("claude"))
                            .padding(size * 0.06)
                    )
                    .offset(x: size * 0.14, y: size * 0.14)
            }
        }
    }

    @ViewBuilder
    private var logoMark: some View {
        switch key {
        case "claude":
            ClaudeStarShape()
                .fill(color)
        case "codex", "openai":
            CodexBlossomShape()
                .stroke(color, style: StrokeStyle(lineWidth: max(1.3, size * 0.105), lineCap: .round, lineJoin: .round))
        case "grok":
            GrokOrbitShape()
                .stroke(color, style: StrokeStyle(lineWidth: max(1.5, size * 0.13), lineCap: .round, lineJoin: .round))
        case "gemini":
            GeminiSparkShape()
                .fill(color)
        case "antigravity":
            AntigravityArchShape()
                .fill(color)
        case "cursor":
            CursorCubeShape()
                .fill(color, style: FillStyle(eoFill: true))
        case "opencode":
            ZStack {
                OpenCodeOuterShape()
                    .fill(color, style: FillStyle(eoFill: true))
                OpenCodeInnerShape()
                    .fill(color.opacity(0.45))
            }
        case "qwen", "qwen4", "qwen-claude":
            QwenPrismShape()
                .fill(color, style: FillStyle(eoFill: true))
        default:
            Image(systemName: "terminal.fill")
                .resizable()
                .scaledToFit()
                .foregroundStyle(color)
        }
    }
}

/// Framed badge version used on tab rows, account rows, and chat headers.
struct HarnessBadgeView: View {
    let harness: String
    var boxSize: CGFloat = 26
    var cornerRadius: CGFloat = 7
    var showClaudeBadge: Bool = false

    private var color: Color { GodTermTheme.harnessColor(harness) }

    var body: some View {
        HarnessLogoView(
            harness: harness,
            size: boxSize * 0.58,
            tinted: true,
            showClaudeBadge: showClaudeBadge
        )
        .frame(width: boxSize, height: boxSize)
        .background(color.opacity(0.15), in: RoundedRectangle(cornerRadius: cornerRadius, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                .stroke(color.opacity(0.24), lineWidth: 0.75)
        )
    }
}

/// Horizontal circular harness filter ring bar matching GodTerm Web's `#side-dock`.
struct HarnessFilterRingBar: View {
    struct HarnessRingItem: Identifiable {
        let id: String
        let harness: String
        let tabCount: Int
        let bestLeftPct: Int?
        let isWorking: Bool
        let needsAttention: Bool
        var isInactive: Bool = false
    }

    let items: [HarnessRingItem]
    let totalTabs: Int
    let anyNeedsAttention: Bool
    @Binding var selectedHarness: String?
    var onTapInactive: ((String) -> Void)? = nil

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 10) {
                if items.count > 1 {
                    allRingButton
                }
                ForEach(items) { item in
                    harnessRingButton(item)
                }
            }
            .padding(.horizontal, 2)
            .padding(.vertical, 2)
        }
    }

    private var allRingButton: some View {
        let active = selectedHarness == nil
        return Button {
            Haptics.light()
            withAnimation(.easeInOut(duration: 0.16)) {
                selectedHarness = nil
            }
        } label: {
            VStack(spacing: 4) {
                ZStack(alignment: .topTrailing) {
                    ZStack {
                        Circle()
                            .stroke(active ? GodTermTheme.sage : GodTermTheme.border, lineWidth: active ? 2.5 : 1.5)
                            .frame(width: 42, height: 42)
                        Circle()
                            .fill(active ? GodTermTheme.sage.opacity(0.16) : GodTermTheme.surface)
                            .frame(width: 36, height: 36)
                        Image(systemName: "square.grid.2x2.fill")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(active ? GodTermTheme.sage : GodTermTheme.fg)
                    }
                    if anyNeedsAttention && !active {
                        Circle()
                            .fill(GodTermTheme.sand)
                            .frame(width: 9, height: 9)
                            .overlay(Circle().stroke(GodTermTheme.bg, lineWidth: 1.5))
                            .offset(x: 1, y: -1)
                    }
                }
                Text("All (\(totalTabs))")
                    .font(.system(size: 10, weight: active ? .bold : .medium))
                    .foregroundStyle(active ? GodTermTheme.fg : GodTermTheme.dim)
                    .lineLimit(1)
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel("All providers, \(totalTabs) tabs")
    }

    private func harnessRingButton(_ item: HarnessRingItem) -> some View {
        let active = selectedHarness == item.harness && !item.isInactive
        let dimmed = (selectedHarness != nil && !active) || item.isInactive
        let brand = GodTermTheme.harnessColor(item.harness)
        let pct = Double(max(0, min(100, item.bestLeftPct ?? 100))) / 100.0
        let arcColor: Color = {
            if item.isInactive { return GodTermTheme.border }
            if let left = item.bestLeftPct, left <= 15 { return GodTermTheme.coral }
            return brand
        }()

        return Button {
            Haptics.light()
            if item.isInactive {
                onTapInactive?(item.harness)
                return
            }
            withAnimation(.easeInOut(duration: 0.16)) {
                if selectedHarness == item.harness {
                    selectedHarness = nil
                } else {
                    selectedHarness = item.harness
                }
            }
        } label: {
            VStack(spacing: 4) {
                ZStack(alignment: .topTrailing) {
                    ZStack {
                        if item.isInactive {
                            Circle()
                                .stroke(GodTermTheme.border, style: StrokeStyle(lineWidth: 1.5, dash: [3.5, 3]))
                                .frame(width: 42, height: 42)
                        } else {
                            Circle()
                                .stroke(brand.opacity(0.18), lineWidth: 2.5)
                                .frame(width: 42, height: 42)

                            Circle()
                                .trim(from: 0, to: pct)
                                .stroke(
                                    arcColor,
                                    style: StrokeStyle(lineWidth: active ? 3.0 : 2.4, lineCap: .round)
                                )
                                .rotationEffect(.degrees(-90))
                                .frame(width: 42, height: 42)
                        }

                        Circle()
                            .fill(active ? brand.opacity(0.22) : GodTermTheme.surface)
                            .frame(width: 35, height: 35)

                        HarnessLogoView(harness: item.harness, size: 17)
                            .saturation(item.isInactive ? 0.12 : 1.0)
                    }

                    if item.isInactive {
                        Image(systemName: "plus.circle.fill")
                            .font(.system(size: 12, weight: .bold))
                            .foregroundStyle(GodTermTheme.dim, GodTermTheme.bg)
                            .offset(x: 2, y: -2)
                    } else if item.needsAttention {
                        Circle()
                            .fill(GodTermTheme.sand)
                            .frame(width: 9, height: 9)
                            .overlay(Circle().stroke(GodTermTheme.bg, lineWidth: 1.5))
                            .offset(x: 1, y: -1)
                    } else if item.isWorking {
                        Circle()
                            .fill(GodTermTheme.sage)
                            .frame(width: 8, height: 8)
                            .overlay(Circle().stroke(GodTermTheme.bg, lineWidth: 1.5))
                            .offset(x: 1, y: -1)
                    }
                }

                HStack(spacing: 2) {
                    Text(GodTermTheme.harnessDisplayName(item.harness))
                        .font(.system(size: 10, weight: active ? .bold : .medium))
                        .foregroundStyle(item.isInactive ? GodTermTheme.faint : (active ? GodTermTheme.fg : GodTermTheme.dim))
                        .lineLimit(1)
                }
            }
            .opacity(item.isInactive ? 0.56 : (dimmed ? 0.48 : 1.0))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(
            item.isInactive
                ? "\(GodTermTheme.harnessDisplayName(item.harness)), not signed in, tap to add or sign in"
                : "\(GodTermTheme.harnessDisplayName(item.harness)), \(item.tabCount) tabs"
        )
        .accessibilityIdentifier("harnessRing_\(item.harness)")
    }
}

/// Compact quota remaining meter bar (green/amber/red fill) matching GodTerm Web.
struct QuotaMeterBar: View {
    let leftPct: Int
    var width: CGFloat? = nil
    var height: CGFloat = 5

    private var clamped: Double {
        Double(max(0, min(100, leftPct))) / 100.0
    }

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule()
                    .fill(Color.white.opacity(0.09))
                Capsule()
                    .fill(GodTermTheme.quotaColor(leftPct: leftPct))
                    .frame(width: max(height, geo.size.width * clamped))
            }
        }
        .frame(width: width, height: height)
    }
}

// MARK: - Native Vector Brand Shapes

/// Anthropic Claude asymmetric multi-ray starburst
private struct ClaudeStarShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        let cx = rect.midX
        let cy = rect.midY
        let rOuter = min(rect.width, rect.height) * 0.49
        let rInner = rOuter * 0.22
        let rayCount = 12
        let angles: [Double] = (0..<rayCount).map { i in
            (Double(i) / Double(rayCount)) * .pi * 2.0 - .pi / 2.0
        }
        for (idx, angle) in angles.enumerated() {
            let lengthFactor: Double = (idx % 2 == 0) ? 1.0 : 0.86
            let tipR = rOuter * lengthFactor
            let halfSpread = 0.145
            let baseA1 = angle - halfSpread
            let baseA2 = angle + halfSpread
            let tipSpread = 0.055

            let p1 = CGPoint(x: cx + cos(baseA1) * rInner, y: cy + sin(baseA1) * rInner)
            let p2 = CGPoint(x: cx + cos(angle - tipSpread) * tipR, y: cy + sin(angle - tipSpread) * tipR)
            let p3 = CGPoint(x: cx + cos(angle + tipSpread) * tipR, y: cy + sin(angle + tipSpread) * tipR)
            let p4 = CGPoint(x: cx + cos(baseA2) * rInner, y: cy + sin(baseA2) * rInner)

            path.move(to: p1)
            path.addLine(to: p2)
            path.addLine(to: p3)
            path.addLine(to: p4)
            path.closeSubpath()
        }
        path.addEllipse(in: CGRect(x: cx - rInner * 1.1, y: cy - rInner * 1.1, width: rInner * 2.2, height: rInner * 2.2))
        return path
    }
}

/// OpenAI / Codex 6-petal intertwined hexagonal blossom
private struct CodexBlossomShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        let cx = rect.midX
        let cy = rect.midY
        let r = min(rect.width, rect.height) * 0.44
        let hexR = r * 0.34

        // Inner hexagon
        for i in 0..<6 {
            let a = Double(i) * .pi / 3.0 - .pi / 6.0
            let pt = CGPoint(x: cx + cos(a) * hexR, y: cy + sin(a) * hexR)
            if i == 0 { path.move(to: pt) } else { path.addLine(to: pt) }
        }
        path.closeSubpath()

        // 6 intertwined outer loops
        for i in 0..<6 {
            let a1 = Double(i) * .pi / 3.0 - .pi / 6.0
            let a2 = a1 + .pi / 3.0
            let mid = (a1 + a2) / 2.0
            let start = CGPoint(x: cx + cos(a1) * hexR, y: cy + sin(a1) * hexR)
            let end = CGPoint(x: cx + cos(a2) * hexR, y: cy + sin(a2) * hexR)
            let c1 = CGPoint(x: cx + cos(a1 - 0.18) * r * 1.05, y: cy + sin(a1 - 0.18) * r * 1.05)
            let c2 = CGPoint(x: cx + cos(mid + 0.28) * r * 1.08, y: cy + sin(mid + 0.28) * r * 1.08)
            path.move(to: start)
            path.addCurve(to: end, control1: c1, control2: c2)
        }
        return path
    }
}

/// xAI Grok orbital slash mark
private struct GrokOrbitShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        let w = rect.width
        let h = rect.height
        let cx = rect.midX
        let cy = rect.midY
        let r = min(w, h) * 0.35

        // Diagonal slash from bottom-left to top-right
        path.move(to: CGPoint(x: rect.minX + w * 0.14, y: rect.maxY - h * 0.14))
        path.addLine(to: CGPoint(x: rect.maxX - w * 0.14, y: rect.minY + h * 0.14))

        // Upper-left crescent arc
        path.addArc(
            center: CGPoint(x: cx, y: cy),
            radius: r,
            startAngle: .degrees(165),
            endAngle: .degrees(290),
            clockwise: false
        )

        // Lower-right crescent arc
        path.move(to: CGPoint(x: cx + cos(Angle.degrees(-15).radians) * r, y: cy + sin(Angle.degrees(-15).radians) * r))
        path.addArc(
            center: CGPoint(x: cx, y: cy),
            radius: r,
            startAngle: .degrees(-15),
            endAngle: .degrees(115),
            clockwise: false
        )
        return path
    }
}

/// Google Gemini 4-point smooth star
private struct GeminiSparkShape: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        let cx = rect.midX
        let cy = rect.midY
        let rx = rect.width * 0.48
        let ry = rect.height * 0.48
        let ctrl: CGFloat = 0.12

        path.move(to: CGPoint(x: cx, y: cy - ry))
        path.addQuadCurve(to: CGPoint(x: cx + rx, y: cy), control: CGPoint(x: cx + rx * ctrl, y: cy - ry * ctrl))
        path.addQuadCurve(to: CGPoint(x: cx, y: cy + ry), control: CGPoint(x: cx + rx * ctrl, y: cy + ry * ctrl))
        path.addQuadCurve(to: CGPoint(x: cx - rx, y: cy), control: CGPoint(x: cx - rx * ctrl, y: cy + ry * ctrl))
        path.addQuadCurve(to: CGPoint(x: cx, y: cy - ry), control: CGPoint(x: cx - rx * ctrl, y: cy - ry * ctrl))
        path.closeSubpath()
        return path
    }
}

/// Antigravity smooth levitating arch (faithful to HLOGO.antigravity)
private struct AntigravityArchShape: Shape {
    func path(in rect: CGRect) -> Path {
        let sx = rect.width / 94.0
        let sy = rect.height / 94.0
        func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            // Original path in viewBox="22 22 94 94" with transform="translate(12 10)"
            CGPoint(x: rect.minX + (x + 12 - 22) * sx, y: rect.minY + (y + 10 - 22) * sy)
        }
        var p = Path()
        p.move(to: pt(89.70, 93.70))
        p.addCurve(to: pt(94.95, 88.45), control1: pt(94.37, 97.20), control2: pt(101.37, 94.86))
        p.addCurve(to: pt(55.87, 18.45), control1: pt(75.70, 69.78), control2: pt(79.78, 18.45))
        p.addCurve(to: pt(16.78, 88.45), control1: pt(31.95, 18.45), control2: pt(36.03, 69.78))
        p.addCurve(to: pt(22.03, 93.70), control1: pt(9.78, 95.45), control2: pt(17.37, 97.20))
        p.addCurve(to: pt(55.87, 59.86), control1: pt(40.12, 81.45), control2: pt(38.95, 59.86))
        p.addCurve(to: pt(89.70, 93.70), control1: pt(72.78, 59.86), control2: pt(71.62, 81.45))
        p.closeSubpath()
        return p
    }
}

/// Cursor isometric hexagon + play-arrow cutout (faithful to HLOGO.cursor)
private struct CursorCubeShape: Shape {
    func path(in rect: CGRect) -> Path {
        var p = Path()
        let cx = rect.midX
        let cy = rect.midY
        let rx = rect.width * 0.44
        let ry = rect.height * 0.48

        // Outer hexagon
        p.move(to: CGPoint(x: cx, y: cy - ry))
        p.addLine(to: CGPoint(x: cx + rx, y: cy - ry * 0.5))
        p.addLine(to: CGPoint(x: cx + rx, y: cy + ry * 0.5))
        p.addLine(to: CGPoint(x: cx, y: cy + ry))
        p.addLine(to: CGPoint(x: cx - rx, y: cy + ry * 0.5))
        p.addLine(to: CGPoint(x: cx - rx, y: cy - ry * 0.5))
        p.closeSubpath()

        // Inner cursor wedge cutout
        p.move(to: CGPoint(x: cx + rx * 0.86, y: cy - ry * 0.42))
        p.addLine(to: CGPoint(x: cx, y: cy + ry * 0.88))
        p.addLine(to: CGPoint(x: cx, y: cy))
        p.addLine(to: CGPoint(x: cx - rx * 0.86, y: cy - ry * 0.42))
        p.closeSubpath()
        return p
    }
}

/// OpenCode outer hollow frame (faithful to HLOGO.opencode)
private struct OpenCodeOuterShape: Shape {
    func path(in rect: CGRect) -> Path {
        var p = Path()
        let outer = rect.insetBy(dx: rect.width * 0.10, dy: rect.height * 0.04)
        let inner = CGRect(
            x: rect.minX + rect.width * 0.28,
            y: rect.minY + rect.height * 0.20,
            width: rect.width * 0.44,
            height: rect.height * 0.56
        )
        p.addRect(outer)
        p.addRect(inner)
        return p
    }
}

private struct OpenCodeInnerShape: Shape {
    func path(in rect: CGRect) -> Path {
        var p = Path()
        let inner = CGRect(
            x: rect.minX + rect.width * 0.28,
            y: rect.minY + rect.height * 0.40,
            width: rect.width * 0.44,
            height: rect.height * 0.36
        )
        p.addRect(inner)
        return p
    }
}

/// Qwen4 geometric prism emblem
private struct QwenPrismShape: Shape {
    func path(in rect: CGRect) -> Path {
        var p = Path()
        let cx = rect.midX
        let cy = rect.midY
        let r = min(rect.width, rect.height) * 0.44
        let innerR = r * 0.46

        // 6-sided jewel outer
        for i in 0..<6 {
            let a = Double(i) * .pi / 3.0 - .pi / 2.0
            let pt = CGPoint(x: cx + cos(a) * r, y: cy + sin(a) * r)
            if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
        }
        p.closeSubpath()

        // Inner triangular/hexagonal cutout
        for i in 0..<6 {
            let a = Double(i) * .pi / 3.0 - .pi / 2.0
            let pt = CGPoint(x: cx + cos(a) * innerR, y: cy + sin(a) * innerR)
            if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
        }
        p.closeSubpath()

        // Q tail
        let tail = CGRect(x: cx + r * 0.14, y: cy + r * 0.18, width: r * 0.65, height: r * 0.26)
        p.addRoundedRect(in: tail, cornerSize: CGSize(width: 2, height: 2))
        return p
    }
}
