import SwiftUI
import UIKit

enum GodTermTheme {
    static let bg = Color(red: 0.082, green: 0.090, blue: 0.102)
    static let surface = Color(red: 0.118, green: 0.129, blue: 0.145)
    static let surfaceElevated = Color(red: 0.157, green: 0.173, blue: 0.196)
    static let border = Color.white.opacity(0.08)

    static let fg = Color(red: 0.925, green: 0.937, blue: 0.953)
    static let dim = Color(red: 0.620, green: 0.651, blue: 0.694)
    static let faint = Color(red: 0.435, green: 0.467, blue: 0.514)

    static let sage = Color(red: 0.612, green: 0.722, blue: 0.620)
    static let sand = Color(red: 0.855, green: 0.686, blue: 0.467)
    static let slate = Color(red: 0.545, green: 0.659, blue: 0.769)
    static let coral = Color(red: 0.878, green: 0.478, blue: 0.420)
    static let mauve = Color(red: 0.718, green: 0.608, blue: 0.776)

    /// Official brand colors matching GodTerm Web's `HCOLOR` in `web/js/avatar.js`
    static func harnessColor(_ harness: String) -> Color {
        switch harness.lowercased() {
        case "claude": return Color(red: 0.851, green: 0.467, blue: 0.341)       // #D97757
        case "codex", "openai": return Color(red: 0.063, green: 0.639, blue: 0.498) // #10A37F
        case "gemini": return Color(red: 0.376, green: 0.647, blue: 0.980)       // #60A5FA
        case "antigravity": return Color(red: 0.376, green: 0.647, blue: 0.980)  // #60A5FA
        case "grok": return Color(red: 0.898, green: 0.906, blue: 0.922)         // #E5E7EB
        case "cursor": return Color(red: 0.655, green: 0.545, blue: 0.980)       // #A78BFA
        case "opencode": return Color(red: 0.133, green: 0.827, blue: 0.933)     // #22D3EE
        case "qwen", "qwen4", "qwen-claude": return Color(red: 0.545, green: 0.361, blue: 0.965) // #8B5CF6
        default: return dim
        }
    }

    static func harnessDisplayName(_ harness: String) -> String {
        switch harness.lowercased() {
        case "claude": return "Claude"
        case "codex", "openai": return "Codex"
        case "gemini": return "Gemini"
        case "grok": return "Grok"
        case "antigravity": return "Antigravity"
        case "cursor": return "Cursor"
        case "opencode": return "OpenCode"
        case "qwen", "qwen4", "qwen-claude": return "Qwen4"
        case "shell": return "Shell"
        default: return harness.isEmpty ? "Agent" : harness.capitalized
        }
    }

    static func harnessIcon(_ harness: String) -> String {
        switch harness.lowercased() {
        case "claude": return "sparkles"
        case "codex", "openai": return "chevron.left.forwardslash.chevron.right"
        case "gemini": return "diamond.fill"
        case "grok": return "bolt.fill"
        case "antigravity": return "atom"
        case "cursor": return "cube.fill"
        case "opencode": return "square.inset.filled"
        case "qwen", "qwen4", "qwen-claude": return "cpu.fill"
        default: return "terminal.fill"
        }
    }

    /// Green / Amber / Red quota color matching GodTerm Web's `pctClass`
    static func quotaColor(leftPct: Int) -> Color {
        if leftPct <= 15 { return coral }
        if leftPct <= 35 { return sand }
        return sage
    }
}

enum Haptics {
    static var enabled: Bool {
        UserDefaults.standard.object(forKey: "godterm.haptics") as? Bool ?? true
    }

    static func light() {
        guard enabled else { return }
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
    }

    static func medium() {
        guard enabled else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
    }

    static func success() {
        guard enabled else { return }
        UINotificationFeedbackGenerator().notificationOccurred(.success)
    }

    static func warning() {
        guard enabled else { return }
        UINotificationFeedbackGenerator().notificationOccurred(.warning)
    }
}
