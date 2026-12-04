# GodTerm for iOS — App Store Connect Submission Metadata

## App Information
- **App Name (max 30 chars):** `GodTerm` (7 chars)
- **Subtitle (max 30 chars):** `AI Agent Terminal Companion` (27 chars)
- **Bundle ID:** `dev.godterm.ios`
- **SKU:** `godterm-ios-1`
- **Primary Language:** English (U.S.)
- **Primary Category:** Developer Tools
- **Secondary Category:** Productivity
- **Content Rights:** Does not contain third-party content
- **Age Rating:** 4+ (None across all content categories)
- **Price:** Free

## Version 1.0 Metadata
- **Promotional Text (max 170 chars):**
  `Control Claude, Codex, Gemini, and Grok coding agents running on your Mac from anywhere—with zero-lag native typing, live transcripts, and 1-tap approvals.` (155 chars)

- **Keywords (max 100 chars, comma-separated):**
  `terminal,ai coding,claude,codex,developer,ssh,remote,agents,devtools,tailscale,cli,prompt` (89 chars)

- **Support URL:** `https://godterm.com/support`
- **Marketing URL:** `https://godterm.com`
- **Privacy Policy URL:** `https://godterm.com/privacy`
- **Copyright:** `© 2026 GodTerm`

## App Description
```
Command all of your AI coding agents running on your Mac—right from your iPhone or iPad.

GodTerm for iOS is the official companion app for GodTerm on macOS (godterm.com). Monitor parallel Claude, Codex, Gemini, Grok, and shell sessions across all your repositories, answer tool permission prompts in one tap, and send follow-up instructions with zero typing lag.

ZERO-LAG NATIVE MOBILE TYPING
• Compose prompts locally in a native iOS input bar with full autocorrect, swipe typing, and iOS dictation—no waiting for every keystroke to round-trip over cellular or VPN.
• Prompts dispatch atomically on send with bracketed paste, plus a quick-key strip for Esc, Tab, Ctrl+C, arrow keys, and Enter.
• Per-tab draft persistence keeps your message safe if you switch tabs.

SMART BATCH APPROVALS INBOX
• Never leave a coding agent blocked while you step away from your desk.
• Review every pending command and tool call with Safe / Review risk indicators.
• Approve safe read-only test suites in a single tap with "Approve All Safe", or approve, always-allow, or deny individual requests with haptic confirmation.

MULTI-AGENT WORKSPACE DASHBOARD
• View all open Mac agent tabs grouped by Project, Account, or Status.
• Instantly filter by Needs You, Working, Ready, or Pinned, and see live git branches, dirty file counts, and latest activity previews.
• Switch seamlessly between structured Chat transcripts (with collapsible tool call traces) and a full live interactive Terminal view.

CROSS-TAB GODTERM ASSISTANT
• Ask the built-in Assistant for status summaries across all active tabs or coordinate multi-repo tasks from one thread.

PRIVATE & DIRECT BY DESIGN
• Connects directly to your own Mac over Tailscale HTTPS or your private local network.
• Pair in one second by scanning the QR code in GodTerm on Mac—credentials are stored locally in the iOS Keychain and never sent to third-party servers.
• Includes a built-in Interactive Demo mode so you can explore every screen immediately without pairing a Mac.
```

## App Review Information
- **Sign-in Required:** No (Interactive Demo mode works out of the box with 1 tap; live Mac pairing is optional for users running GodTerm on macOS)
- **Review Notes:**
  ```
  GodTerm for iOS is the official mobile companion app for GodTerm on macOS (https://godterm.com), a multi-agent AI coding terminal.

  HOW TO TEST IMMEDIATELY (NO MAC REQUIRED):
  1. Launch the app and tap "Try Interactive Demo" on the welcome screen.
  2. Explore the Tabs dashboard (grouped by Project, Account, or Status, with search and filter chips).
  3. Tap any tab (such as "Checkout API Refactor") to view the structured Chat transcript, switch to the Terminal view, type in the zero-lag native composer bar (messages reply immediately in Demo mode), or tap Esc/Tab/Ctrl+C quick keys.
  4. Open the Approvals tab to test "Approve All Safe" and individual Approve / Always / Deny actions.
  5. Open the Assistant tab to send a message and see live status responses, and Settings to view connected accounts and preferences.

  PRIVACY & PERMISSIONS:
  - Camera access is used strictly on-device when scanning a pairing QR code displayed by GodTerm on the user's own Mac. No video or images are stored or uploaded.
  - Local Network access is used strictly to connect directly to the user's own Mac running GodTerm on LAN or Tailscale.
  - No third-party tracking, analytics, or advertising SDKs are included.
  ```

## App Privacy Declarations (App Store Connect)
- **Data Not Collected** (All host URLs and pairing tokens are stored strictly locally in the user's iOS Keychain; no data is collected by the developer or sent to third-party servers.)
- **Export Compliance:** Uses standard HTTPS/TLS encryption only (`ITSAppUsesNonExemptEncryption = false` — exempt).
