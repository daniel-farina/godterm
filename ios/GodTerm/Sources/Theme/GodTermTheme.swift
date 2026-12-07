import SwiftUI
import UIKit

enum GodTermTheme {
    // True OLED dark canvas + Liquid-Glass elevated capsules
    static let bg = Color.black
    static let surface = Color(red: 0.082, green: 0.082, blue: 0.094)          // #151518
    static let surfaceElevated = Color(red: 0.118, green: 0.118, blue: 0.133)  // #1E1E22
    static let userBubble = Color(red: 0.098, green: 0.098, blue: 0.110)       // #19191C
    static let glassFill = Color(red: 0.090, green: 0.090, blue: 0.102)        // #17171A
    static let border = Color.white.opacity(0.10)
    static let borderSubtle = Color.white.opacity(0.06)

    static let fg = Color(red: 0.945, green: 0.949, blue: 0.961)
    static let dim = Color(red: 0.596, green: 0.608, blue: 0.643)
    static let faint = Color(red: 0.420, green: 0.431, blue: 0.471)

    static let sage = Color(red: 0.580, green: 0.745, blue: 0.620)
    static let sand = Color(red: 0.875, green: 0.706, blue: 0.475)
    static let slate = Color(red: 0.545, green: 0.659, blue: 0.769)
    static let coral = Color(red: 0.910, green: 0.467, blue: 0.416)
    static let mauve = Color(red: 0.545, green: 0.420, blue: 0.965)
    static let orbFill = Color(red: 0.145, green: 0.173, blue: 0.400)          // Gemini-style deep indigo orb
    static let orbGlow = Color(red: 0.365, green: 0.475, blue: 0.980)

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

    /// Account accent swatch colors matching `src/theme.rs` `SWATCHES`
    static func swatchColor(_ name: String) -> Color {
        switch name.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
        case "sage", "green": return sage
        case "sand", "yellow": return sand
        case "slate", "blue": return slate
        case "clay", "red": return coral
        case "mauve", "purple": return mauve
        case "stone", "gray", "grey": return Color(red: 0.620, green: 0.635, blue: 0.675)
        case "moss": return Color(red: 143.0 / 255.0, green: 154.0 / 255.0, blue: 106.0 / 255.0)
        case "teal": return Color(red: 122.0 / 255.0, green: 156.0 / 255.0, blue: 152.0 / 255.0)
        case "rose": return Color(red: 180.0 / 255.0, green: 140.0 / 255.0, blue: 146.0 / 255.0)
        case "dusk": return Color(red: 138.0 / 255.0, green: 140.0 / 255.0, blue: 174.0 / 255.0)
        default: return sage
        }
    }
}

@MainActor
func dismissKeyboard() {
    UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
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
