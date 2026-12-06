import SwiftUI
import UIKit

enum MarkdownBlock: Equatable, Identifiable {
    case heading(id: String, level: Int, text: String)
    case paragraph(id: String, text: String)
    case code(id: String, language: String, code: String)
    case bulletList(id: String, items: [String])
    case orderedList(id: String, items: [(Int, String)])
    case quote(id: String, text: String)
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
             .divider(let id),
             .table(let id, _, _):
            return id
        }
    }

    static func == (lhs: MarkdownBlock, rhs: MarkdownBlock) -> Bool {
        switch (lhs, rhs) {
        case (.heading(let a1, let a2, let a3), .heading(let b1, let b2, let b3)):
            return a1 == b1 && a2 == b2 && a3 == b3
        case (.paragraph(let a1, let a2), .paragraph(let b1, let b2)):
            return a1 == b1 && a2 == b2
        case (.code(let a1, let a2, let a3), .code(let b1, let b2, let b3)):
            return a1 == b1 && a2 == b2 && a3 == b3
        case (.bulletList(let a1, let a2), .bulletList(let b1, let b2)):
            return a1 == b1 && a2 == b2
        case (.orderedList(let a1, let a2), .orderedList(let b1, let b2)):
            return a1 == b1 && a2.count == b2.count && zip(a2, b2).allSatisfy { $0.0 == $1.0 && $0.1 == $1.1 }
        case (.quote(let a1, let a2), .quote(let b1, let b2)):
            return a1 == b1 && a2 == b2
        case (.divider(let a1), .divider(let b1)):
            return a1 == b1
        case (.table(let a1, let a2, let a3), .table(let b1, let b2, let b3)):
            return a1 == b1 && a2 == b2 && a3 == b3
        default:
            return false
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

            // Fenced code block (``` or ````)
            if trimmed.hasPrefix("```") {
                let fenceCount = trimmed.prefix { $0 == "`" }.count
                let fence = String(repeating: "`", count: fenceCount)
                let lang = String(trimmed.dropFirst(fenceCount)).trimmingCharacters(in: .whitespaces)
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

            // Heading (# .. ####)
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

            // Blockquote
            if trimmed.hasPrefix(">") {
                var qLines: [String] = []
                while i < lines.count {
                    let t = lines[i].trimmingCharacters(in: .whitespaces)
                    guard t.hasPrefix(">") else { break }
                    let stripped = String(t.dropFirst()).trimmingCharacters(in: .whitespaces)
                    qLines.append(stripped)
                    i += 1
                }
                blocks.append(.quote(id: nextId("q"), text: qLines.joined(separator: "\n")))
                continue
            }

            // Bullet list
            if let firstItem = parseBulletItem(trimmed) {
                var items: [String] = [firstItem]
                i += 1
                while i < lines.count {
                    let t = lines[i].trimmingCharacters(in: .whitespaces)
                    if let next = parseBulletItem(t) {
                        items.append(next)
                        i += 1
                    } else if !t.isEmpty && lines[i].hasPrefix("  ") && !isBlockBoundary(t) {
                        items[items.count - 1] += " " + t
                        i += 1
                    } else {
                        break
                    }
                }
                blocks.append(.bulletList(id: nextId("ul"), items: items))
                continue
            }

            // Ordered list
            if let firstOrdered = parseOrderedItem(trimmed) {
                var items: [(Int, String)] = [firstOrdered]
                i += 1
                while i < lines.count {
                    let t = lines[i].trimmingCharacters(in: .whitespaces)
                    if let next = parseOrderedItem(t) {
                        items.append(next)
                        i += 1
                    } else if !t.isEmpty && lines[i].hasPrefix("  ") && !isBlockBoundary(t) {
                        items[items.count - 1].1 += " " + t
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
                if t.isEmpty || isBlockBoundary(t) { break }
                if t.contains("|"), i + 1 < lines.count, isTableSeparator(lines[i + 1]) { break }
                pLines.append(nextLine)
                i += 1
            }
            blocks.append(.paragraph(id: nextId("p"), text: pLines.joined(separator: "\n")))
        }

        return blocks
    }

    private static func isBlockBoundary(_ trimmed: String) -> Bool {
        trimmed.hasPrefix("```")
            || trimmed.hasPrefix(">")
            || isHorizontalRule(trimmed)
            || parseHeading(trimmed) != nil
            || parseBulletItem(trimmed) != nil
            || parseOrderedItem(trimmed) != nil
    }

    private static func isHorizontalRule(_ s: String) -> Bool {
        let stripped = s.replacingOccurrences(of: " ", with: "")
        guard stripped.count >= 3 else { return false }
        return stripped.allSatisfy { $0 == "-" }
            || stripped.allSatisfy { $0 == "*" }
            || stripped.allSatisfy { $0 == "_" }
    }

    private static func parseHeading(_ s: String) -> (Int, String)? {
        let hashes = s.prefix { $0 == "#" }
        guard !hashes.isEmpty, hashes.count <= 6 else { return nil }
        let rest = s.dropFirst(hashes.count)
        guard rest.first == " " else { return nil }
        let title = rest.trimmingCharacters(in: .whitespaces)
        return title.isEmpty ? nil : (hashes.count, title)
    }

    private static func parseBulletItem(_ s: String) -> String? {
        for prefix in ["- ", "* ", "• "] {
            if s.hasPrefix(prefix) {
                return String(s.dropFirst(prefix.count)).trimmingCharacters(in: .whitespaces)
            }
        }
        return nil
    }

    private static func parseOrderedItem(_ s: String) -> (Int, String)? {
        let digits = s.prefix { $0.isNumber }
        guard !digits.isEmpty, let num = Int(digits) else { return nil }
        let after = s.dropFirst(digits.count)
        guard after.hasPrefix(". ") || after.hasPrefix(") ") else { return nil }
        let text = String(after.dropFirst(2)).trimmingCharacters(in: .whitespaces)
        return text.isEmpty ? nil : (num, text)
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
                            HStack(alignment: .top, spacing: 9) {
                                Text("•")
                                    .font(.system(size: fontSize, weight: .bold))
                                    .foregroundStyle(GodTermTheme.dim)
                                inlineText(item)
                                    .font(.system(size: fontSize, weight: .regular))
                                    .lineSpacing(4)
                                    .foregroundStyle(GodTermTheme.fg)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                    }

                case .orderedList(_, let items):
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(items.enumerated()), id: \.offset) { _, pair in
                            HStack(alignment: .top, spacing: 8) {
                                Text("\(pair.0).")
                                    .font(.system(size: fontSize - 1, weight: .semibold, design: .monospaced))
                                    .foregroundStyle(GodTermTheme.dim)
                                    .frame(minWidth: 20, alignment: .trailing)
                                inlineText(pair.1)
                                    .font(.system(size: fontSize, weight: .regular))
                                    .lineSpacing(4)
                                    .foregroundStyle(GodTermTheme.fg)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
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

    private func headingSize(_ level: Int) -> CGFloat {
        switch level {
        case 1: return fontSize + 5
        case 2: return fontSize + 3
        case 3: return fontSize + 1.5
        default: return fontSize
        }
    }

    private func inlineText(_ raw: String) -> Text {
        if let attr = try? AttributedString(
            markdown: raw,
            options: AttributedString.MarkdownParsingOptions(
                interpretedSyntax: .inlineOnlyPreservingWhitespace
            )
        ) {
            return Text(attr)
        }
        return Text(raw)
    }
}

private struct MarkdownCodeBlockView: View {
    let language: String
    let code: String
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Text(language.isEmpty ? "code" : language.lowercased())
                    .font(.caption2.weight(.semibold).monospaced())
                    .foregroundStyle(GodTermTheme.dim)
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
                Text(code)
                    .font(.system(size: 12.5, weight: .regular, design: .monospaced))
                    .foregroundStyle(GodTermTheme.fg.opacity(0.95))
                    .lineSpacing(3)
                    .padding(12)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .background(Color(red: 0.055, green: 0.06, blue: 0.07), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }
}
