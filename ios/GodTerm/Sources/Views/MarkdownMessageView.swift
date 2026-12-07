import SwiftUI
import UIKit

enum MarkdownCalloutKind: String, Equatable {
    case note, tip, important, warning, caution

    var label: String {
        switch self {
        case .note: return "Note"
        case .tip: return "Tip"
        case .important: return "Important"
        case .warning: return "Warning"
        case .caution: return "Caution"
        }
    }

    var icon: String {
        switch self {
        case .note: return "info.circle.fill"
        case .tip: return "lightbulb.fill"
        case .important: return "exclamationmark.bubble.fill"
        case .warning: return "exclamationmark.triangle.fill"
        case .caution: return "octagon.fill"
        }
    }

    var color: Color {
        switch self {
        case .note: return Color(red: 0.38, green: 0.65, blue: 0.98)
        case .tip: return GodTermTheme.sage
        case .important: return GodTermTheme.mauve
        case .warning: return GodTermTheme.sand
        case .caution: return GodTermTheme.coral
        }
    }
}

struct MarkdownListItem: Equatable {
    let text: String
    let indent: Int
    let checked: Bool? // nil = normal bullet, false = [ ], true = [x]
}

struct MarkdownOrderedItem: Equatable {
    let number: Int
    let text: String
    let indent: Int
}

enum MarkdownBlock: Equatable, Identifiable {
    case heading(id: String, level: Int, text: String)
    case paragraph(id: String, text: String)
    case code(id: String, language: String, code: String)
    case bulletList(id: String, items: [MarkdownListItem])
    case orderedList(id: String, items: [MarkdownOrderedItem])
    case quote(id: String, text: String)
    case callout(id: String, kind: MarkdownCalloutKind, text: String)
    case divider(id: String)
    case table(id: String, headers: [String], rows: [[String]])

    var id: String {
        switch self {
        case .heading(let id, _, _),
             .paragraph(let id, _),
             .code(let id, _, _),
             .bulletList(let id, _),
             .orderedList(let id, _),
             .quote(let id, _),
             .callout(let id, _, _),
             .divider(let id),
             .table(let id, _, _):
            return id
        }
    }
}

private final class ParsedMarkdownBox: NSObject {
    let blocks: [MarkdownBlock]
    init(_ blocks: [MarkdownBlock]) { self.blocks = blocks }
}

enum MarkdownParser {
    private static let cache: NSCache<NSString, ParsedMarkdownBox> = {
        let c = NSCache<NSString, ParsedMarkdownBox>()
        c.countLimit = 96
        return c
    }()

    static func clearCache() {
        cache.removeAllObjects()
    }

    static func parseCached(_ source: String) -> [MarkdownBlock] {
        let key = source as NSString
        if let hit = cache.object(forKey: key) {
            return hit.blocks
        }
        let parsed = parse(source)
        cache.setObject(ParsedMarkdownBox(parsed), forKey: key)
        return parsed
    }

    static func parse(_ source: String) -> [MarkdownBlock] {
        let lines = source
            .replacingOccurrences(of: "\r\n", with: "\n")
            .components(separatedBy: "\n")
        var blocks: [MarkdownBlock] = []
        var i = 0
        var blockIdx = 0

        func nextId(_ prefix: String) -> String {
            defer { blockIdx += 1 }
            return "\(prefix)-\(blockIdx)"
        }

        while i < lines.count {
            let line = lines[i]
            let trimmed = line.trimmingCharacters(in: .whitespaces)

            if trimmed.isEmpty {
                i += 1
                continue
            }

            // Fenced code block (``` or ```` or ~~~)
            if let (fenceChar, fenceCount, lang) = parseFenceStart(trimmed) {
                let fence = String(repeating: fenceChar, count: fenceCount)
                i += 1
                var codeLines: [String] = []
                while i < lines.count {
                    let candidate = lines[i].trimmingCharacters(in: .whitespaces)
                    if candidate.hasPrefix(fence) && candidate.dropFirst(fenceCount).trimmingCharacters(in: .whitespaces).isEmpty {
                        i += 1
                        break
                    }
                    codeLines.append(lines[i])
                    i += 1
                }
                blocks.append(.code(id: nextId("code"), language: lang, code: codeLines.joined(separator: "\n")))
                continue
            }

            // Horizontal rule
            if isHorizontalRule(trimmed) {
                blocks.append(.divider(id: nextId("hr")))
                i += 1
                continue
            }

            // Heading (# .. ######)
            if let (level, text) = parseHeading(trimmed) {
                blocks.append(.heading(id: nextId("h"), level: level, text: text))
                i += 1
                continue
            }

            // Pipe table (header + separator row)
            if trimmed.contains("|"), i + 1 < lines.count, isTableSeparator(lines[i + 1]) {
                let headers = splitTableRow(trimmed)
                i += 2
                var rows: [[String]] = []
                while i < lines.count {
                    let rowTrimmed = lines[i].trimmingCharacters(in: .whitespaces)
                    if rowTrimmed.isEmpty || !rowTrimmed.contains("|") { break }
                    rows.append(splitTableRow(rowTrimmed))
                    i += 1
                }
                blocks.append(.table(id: nextId("tbl"), headers: headers, rows: rows))
                continue
            }

            // Blockquote or GitHub/Obsidian Callout Alert (`> [!WARNING] ...`)
            if trimmed.hasPrefix(">") {
                var qLines: [String] = []
                while i < lines.count {
                    let t = lines[i].trimmingCharacters(in: .whitespaces)
                    guard t.hasPrefix(">") else { break }
                    let stripped = String(t.dropFirst()).trimmingCharacters(in: .whitespaces)
                    qLines.append(stripped)
                    i += 1
                }
                if let first = qLines.first, let (kind, restFirst) = parseCalloutPrefix(first) {
                    var bodyLines: [String] = []
                    if !restFirst.isEmpty { bodyLines.append(restFirst) }
                    bodyLines.append(contentsOf: qLines.dropFirst())
                    let body = bodyLines.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
                    blocks.append(.callout(id: nextId("call"), kind: kind, text: body))
                } else {
                    blocks.append(.quote(id: nextId("q"), text: qLines.joined(separator: "\n")))
                }
                continue
            }

            // Bullet / Task-checkbox list (with nested indent support)
            if let firstItem = parseBulletItem(line) {
                var items: [MarkdownListItem] = [firstItem]
                i += 1
                while i < lines.count {
                    let rawNext = lines[i]
                    let t = rawNext.trimmingCharacters(in: .whitespaces)
                    if let next = parseBulletItem(rawNext) {
                        items.append(next)
                        i += 1
                    } else if !t.isEmpty && rawNext.hasPrefix("  ") && !isBlockBoundary(rawNext) {
                        let prev = items[items.count - 1]
                        items[items.count - 1] = MarkdownListItem(
                            text: prev.text + " " + t,
                            indent: prev.indent,
                            checked: prev.checked
                        )
                        i += 1
                    } else {
                        break
                    }
                }
                blocks.append(.bulletList(id: nextId("ul"), items: items))
                continue
            }

            // Ordered list (with nested indent support)
            if let firstOrdered = parseOrderedItem(line) {
                var items: [MarkdownOrderedItem] = [firstOrdered]
                i += 1
                while i < lines.count {
                    let rawNext = lines[i]
                    let t = rawNext.trimmingCharacters(in: .whitespaces)
                    if let next = parseOrderedItem(rawNext) {
                        items.append(next)
                        i += 1
                    } else if !t.isEmpty && rawNext.hasPrefix("  ") && !isBlockBoundary(rawNext) {
                        let prev = items[items.count - 1]
                        items[items.count - 1] = MarkdownOrderedItem(
                            number: prev.number,
                            text: prev.text + " " + t,
                            indent: prev.indent
                        )
                        i += 1
                    } else {
                        break
                    }
                }
                blocks.append(.orderedList(id: nextId("ol"), items: items))
                continue
            }

            // Paragraph
            var pLines: [String] = [line]
            i += 1
            while i < lines.count {
                let nextLine = lines[i]
                let t = nextLine.trimmingCharacters(in: .whitespaces)
                if t.isEmpty || isBlockBoundary(nextLine) { break }
                if t.contains("|"), i + 1 < lines.count, isTableSeparator(lines[i + 1]) { break }
                pLines.append(nextLine)
                i += 1
            }
            blocks.append(.paragraph(id: nextId("p"), text: pLines.joined(separator: "\n")))
        }

        return blocks
    }

    private static func parseFenceStart(_ trimmed: String) -> (Character, Int, String)? {
        for ch in [Character("`"), Character("~")] {
            let count = trimmed.prefix { $0 == ch }.count
            if count >= 3 {
                let lang = String(trimmed.dropFirst(count)).trimmingCharacters(in: .whitespaces)
                return (ch, count, lang)
            }
        }
        return nil
    }

    private static func parseCalloutPrefix(_ firstLine: String) -> (MarkdownCalloutKind, String)? {
        let t = firstLine.trimmingCharacters(in: .whitespaces)
        guard t.hasPrefix("[!"), let close = t.firstIndex(of: "]") else { return nil }
        let tag = String(t[t.index(t.startIndex, offsetBy: 2)..<close]).lowercased()
        guard let kind = MarkdownCalloutKind(rawValue: tag) else { return nil }
        let rest = String(t[t.index(after: close)...]).trimmingCharacters(in: .whitespaces)
        return (kind, rest)
    }

    private static func indentLevel(_ rawLine: String) -> Int {
        var spaces = 0
        for ch in rawLine {
            if ch == " " { spaces += 1 }
            else if ch == "\t" { spaces += 2 }
            else { break }
        }
        return min(3, spaces / 2)
    }

    private static func isBlockBoundary(_ rawLine: String) -> Bool {
        let trimmed = rawLine.trimmingCharacters(in: .whitespaces)
        return parseFenceStart(trimmed) != nil
            || trimmed.hasPrefix(">")
            || isHorizontalRule(trimmed)
            || parseHeading(trimmed) != nil
            || parseBulletItem(rawLine) != nil
            || parseOrderedItem(rawLine) != nil
    }

    private static func isHorizontalRule(_ s: String) -> Bool {
        let stripped = s.replacingOccurrences(of: " ", with: "")
        guard stripped.count >= 3 else { return false }
        return stripped.allSatisfy { $0 == "-" }
            || stripped.allSatisfy { $0 == "*" }
            || stripped.allSatisfy { $0 == "_" }
            || stripped.allSatisfy { $0 == "─" }
    }

    private static func parseHeading(_ s: String) -> (Int, String)? {
        let hashes = s.prefix { $0 == "#" }
        guard !hashes.isEmpty, hashes.count <= 6 else { return nil }
        let rest = s.dropFirst(hashes.count)
        guard rest.first == " " else { return nil }
        let title = rest.trimmingCharacters(in: .whitespaces)
        return title.isEmpty ? nil : (hashes.count, title)
    }

    private static func parseBulletItem(_ rawLine: String) -> MarkdownListItem? {
        let indent = indentLevel(rawLine)
        let s = rawLine.trimmingCharacters(in: .whitespaces)
        for prefix in ["- ", "* ", "• ", "+ "] {
            if s.hasPrefix(prefix) {
                var body = String(s.dropFirst(prefix.count)).trimmingCharacters(in: .whitespaces)
                var checked: Bool? = nil
                if body.hasPrefix("[ ] ") {
                    checked = false
                    body = String(body.dropFirst(4)).trimmingCharacters(in: .whitespaces)
                } else if body.hasPrefix("[x] ") || body.hasPrefix("[X] ") {
                    checked = true
                    body = String(body.dropFirst(4)).trimmingCharacters(in: .whitespaces)
                }
                return MarkdownListItem(text: body, indent: indent, checked: checked)
            }
        }
        return nil
    }

    private static func parseOrderedItem(_ rawLine: String) -> MarkdownOrderedItem? {
        let indent = indentLevel(rawLine)
        let s = rawLine.trimmingCharacters(in: .whitespaces)
        let digits = s.prefix { $0.isNumber }
        guard !digits.isEmpty, let num = Int(digits) else { return nil }
        let after = s.dropFirst(digits.count)
        guard after.hasPrefix(". ") || after.hasPrefix(") ") else { return nil }
        let text = String(after.dropFirst(2)).trimmingCharacters(in: .whitespaces)
        return text.isEmpty ? nil : MarkdownOrderedItem(number: num, text: text, indent: indent)
    }

    private static func isTableSeparator(_ line: String) -> Bool {
        let t = line.trimmingCharacters(in: .whitespaces)
        guard t.contains("-") && t.contains("|") else { return false }
        let allowed = CharacterSet(charactersIn: "|-: ")
        return t.unicodeScalars.allSatisfy { allowed.contains($0) }
    }

    private static func splitTableRow(_ line: String) -> [String] {
        var s = line.trimmingCharacters(in: .whitespaces)
        if s.hasPrefix("|") { s.removeFirst() }
        if s.hasSuffix("|") { s.removeLast() }
        return s.split(separator: "|", omittingEmptySubsequences: false)
            .map { $0.trimmingCharacters(in: .whitespaces) }
    }
}

struct MarkdownMessageView: View, Equatable {
    let text: String
    var fontSize: CGFloat = 16

    private var blocks: [MarkdownBlock] {
        MarkdownParser.parseCached(text)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 11) {
            ForEach(blocks) { block in
                switch block {
                case .heading(_, let level, let content):
                    inlineText(content)
                        .font(.system(size: headingSize(level), weight: .semibold))
                        .foregroundStyle(GodTermTheme.fg)
                        .padding(.top, level <= 2 ? 6 : 3)
                        .frame(maxWidth: .infinity, alignment: .leading)

                case .paragraph(_, let content):
                    inlineText(content)
                        .font(.system(size: fontSize, weight: .regular))
                        .lineSpacing(5)
                        .foregroundStyle(GodTermTheme.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)

                case .code(_, let language, let code):
                    MarkdownCodeBlockView(language: language, code: code)

                case .bulletList(_, let items):
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                            HStack(alignment: .top, spacing: 8) {
                                if let checked = item.checked {
                                    Image(systemName: checked ? "checkmark.square.fill" : "square")
                                        .font(.system(size: fontSize - 1, weight: .semibold))
                                        .foregroundStyle(checked ? GodTermTheme.sage : GodTermTheme.dim)
                                        .padding(.top, 2)
                                } else {
                                    Text(bulletGlyph(item.indent))
                                        .font(.system(size: fontSize, weight: .bold))
                                        .foregroundStyle(GodTermTheme.dim)
                                }
                                inlineText(item.text)
                                    .font(.system(size: fontSize, weight: .regular))
                                    .lineSpacing(4)
                                    .strikethrough(item.checked == true, color: GodTermTheme.dim)
                                    .foregroundStyle(item.checked == true ? GodTermTheme.dim : GodTermTheme.fg)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .padding(.leading, CGFloat(item.indent) * 16)
                        }
                    }

                case .orderedList(_, let items):
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                            HStack(alignment: .top, spacing: 8) {
                                Text("\(item.number).")
                                    .font(.system(size: fontSize - 1, weight: .semibold, design: .monospaced))
                                    .foregroundStyle(GodTermTheme.dim)
                                    .frame(minWidth: 20, alignment: .trailing)
                                inlineText(item.text)
                                    .font(.system(size: fontSize, weight: .regular))
                                    .lineSpacing(4)
                                    .foregroundStyle(GodTermTheme.fg)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            .padding(.leading, CGFloat(item.indent) * 16)
                        }
                    }

                case .quote(_, let content):
                    HStack(alignment: .top, spacing: 10) {
                        RoundedRectangle(cornerRadius: 2)
                            .fill(GodTermTheme.mauve.opacity(0.65))
                            .frame(width: 3)
                        inlineText(content)
                            .font(.system(size: fontSize - 1, weight: .regular))
                            .lineSpacing(4)
                            .foregroundStyle(GodTermTheme.dim)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.vertical, 2)

                case .callout(_, let kind, let content):
                    HStack(alignment: .top, spacing: 10) {
                        RoundedRectangle(cornerRadius: 2)
                            .fill(kind.color)
                            .frame(width: 3)
                        VStack(alignment: .leading, spacing: 4) {
                            HStack(spacing: 5) {
                                Image(systemName: kind.icon)
                                    .font(.caption.weight(.bold))
                                    .foregroundStyle(kind.color)
                                Text(kind.label)
                                    .font(.caption.weight(.bold))
                                    .foregroundStyle(kind.color)
                            }
                            if !content.isEmpty {
                                inlineText(content)
                                    .font(.system(size: fontSize - 1.5, weight: .regular))
                                    .lineSpacing(4)
                                    .foregroundStyle(GodTermTheme.fg.opacity(0.92))
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                    }
                    .padding(11)
                    .background(kind.color.opacity(0.10), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(kind.color.opacity(0.32), lineWidth: 1))

                case .divider:
                    Divider()
                        .overlay(GodTermTheme.border)
                        .padding(.vertical, 4)

                case .table(_, let headers, let rows):
                    ScrollView(.horizontal, showsIndicators: false) {
                        VStack(alignment: .leading, spacing: 0) {
                            HStack(spacing: 0) {
                                ForEach(Array(headers.enumerated()), id: \.offset) { _, cell in
                                    inlineText(cell)
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(GodTermTheme.fg)
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 7)
                                        .frame(minWidth: 96, alignment: .leading)
                                }
                            }
                            .background(GodTermTheme.surfaceElevated)

                            ForEach(Array(rows.enumerated()), id: \.offset) { rIdx, row in
                                Divider().overlay(GodTermTheme.borderSubtle)
                                HStack(spacing: 0) {
                                    ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                                        inlineText(cell)
                                            .font(.caption)
                                            .foregroundStyle(GodTermTheme.fg.opacity(0.92))
                                            .padding(.horizontal, 10)
                                            .padding(.vertical, 7)
                                            .frame(minWidth: 96, alignment: .leading)
                                    }
                                }
                                .background(rIdx.isMultiple(of: 2) ? GodTermTheme.surface : GodTermTheme.surface.opacity(0.65))
                            }
                        }
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
                    }
                }
            }
        }
        .textSelection(.enabled)
    }

    private func bulletGlyph(_ indent: Int) -> String {
        switch indent {
        case 0: return "•"
        case 1: return "◦"
        default: return "▪"
        }
    }

    private func headingSize(_ level: Int) -> CGFloat {
        switch level {
        case 1: return fontSize + 5
        case 2: return fontSize + 3
        case 3: return fontSize + 1.5
        default: return fontSize
        }
    }

    private func inlineText(_ raw: String) -> Text {
        if var attr = try? AttributedString(
            markdown: raw,
            options: AttributedString.MarkdownParsingOptions(
                interpretedSyntax: .inlineOnlyPreservingWhitespace
            )
        ) {
            for run in attr.runs {
                if let intent = run.inlinePresentationIntent, intent.contains(.code) {
                    attr[run.range].font = .system(size: max(12.5, fontSize - 2), design: .monospaced)
                    attr[run.range].foregroundColor = Color(red: 0.78, green: 0.68, blue: 0.99)
                    attr[run.range].backgroundColor = Color.white.opacity(0.08)
                }
                if run.link != nil {
                    attr[run.range].foregroundColor = Color(red: 0.45, green: 0.72, blue: 1.0)
                    attr[run.range].underlineStyle = .single
                }
            }
            return Text(attr)
        }
        return Text(raw)
    }
}

private struct MarkdownCodeBlockView: View {
    let language: String
    let code: String
    @State private var copied = false

    private var isDiff: Bool {
        let lang = language.lowercased()
        if lang == "diff" || lang == "patch" { return true }
        let lines = code.split(separator: "\n", maxSplits: 6, omittingEmptySubsequences: true)
        return lines.contains { $0.hasPrefix("@@ ") }
            || (lines.contains { $0.hasPrefix("+++ ") } && lines.contains { $0.hasPrefix("--- ") })
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Text(language.isEmpty ? (isDiff ? "diff" : "code") : language.lowercased())
                    .font(.caption2.weight(.semibold).monospaced())
                    .foregroundStyle(isDiff ? GodTermTheme.mauve : GodTermTheme.dim)
                Spacer()
                Button {
                    Haptics.light()
                    UIPasteboard.general.string = code
                    copied = true
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
                        copied = false
                    }
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: copied ? "checkmark" : "doc.on.doc")
                            .font(.system(size: 11, weight: .semibold))
                        Text(copied ? "Copied" : "Copy")
                            .font(.caption2.weight(.semibold))
                    }
                    .foregroundStyle(copied ? GodTermTheme.sage : GodTermTheme.dim)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(GodTermTheme.surfaceElevated, in: Capsule())
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 7)
            .background(GodTermTheme.surfaceElevated.opacity(0.85))

            Divider().overlay(GodTermTheme.borderSubtle)

            ScrollView(.horizontal, showsIndicators: true) {
                if isDiff {
                    VStack(alignment: .leading, spacing: 1) {
                        let lines = code.components(separatedBy: "\n")
                        ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
                            Text(line.isEmpty ? " " : line)
                                .font(.system(size: 12.5, weight: .regular, design: .monospaced))
                                .foregroundStyle(diffTextColor(line))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 1)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .background(diffBgColor(line))
                        }
                    }
                    .padding(.vertical, 8)
                } else {
                    Text(code)
                        .font(.system(size: 12.5, weight: .regular, design: .monospaced))
                        .foregroundStyle(GodTermTheme.fg.opacity(0.95))
                        .lineSpacing(3)
                        .padding(12)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .background(Color(red: 0.055, green: 0.06, blue: 0.07), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func diffTextColor(_ line: String) -> Color {
        if line.hasPrefix("@@") { return Color(red: 0.52, green: 0.78, blue: 0.99) }
        if line.hasPrefix("+") && !line.hasPrefix("+++") { return GodTermTheme.sage }
        if line.hasPrefix("-") && !line.hasPrefix("---") { return GodTermTheme.coral }
        if line.hasPrefix("+++") || line.hasPrefix("---") { return GodTermTheme.dim }
        return GodTermTheme.fg.opacity(0.9)
    }

    private func diffBgColor(_ line: String) -> Color {
        if line.hasPrefix("@@") { return Color(red: 0.35, green: 0.55, blue: 0.85).opacity(0.14) }
        if line.hasPrefix("+") && !line.hasPrefix("+++") { return GodTermTheme.sage.opacity(0.12) }
        if line.hasPrefix("-") && !line.hasPrefix("---") { return GodTermTheme.coral.opacity(0.12) }
        return .clear
    }
}
