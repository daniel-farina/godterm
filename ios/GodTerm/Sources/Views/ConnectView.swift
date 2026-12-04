import SwiftUI

struct ConnectView: View {
    @EnvironmentObject private var client: GodTermClient
    @State private var showScanner = false
    @State private var showManual = false
    @State private var manualInput = ""
    @State private var manualName = ""
    @State private var manualToken = ""
    @State private var parseError: String?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 24) {
                    heroHeader

                    if case .failed(let message) = client.status {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(alignment: .top, spacing: 10) {
                                Image(systemName: "exclamationmark.triangle.fill")
                                    .foregroundStyle(GodTermTheme.coral)
                                Text(message)
                                    .font(.footnote)
                                    .foregroundStyle(GodTermTheme.fg)
                                Spacer(minLength: 0)
                            }
                            if let host = client.activeHost {
                                Button {
                                    client.connect(to: host)
                                } label: {
                                    Label("Retry \(host.name)", systemImage: "arrow.clockwise")
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(GodTermTheme.fg)
                                        .padding(.horizontal, 12)
                                        .padding(.vertical, 7)
                                        .background(GodTermTheme.surfaceElevated, in: Capsule())
                                }
                            }
                        }
                        .padding(14)
                        .background(GodTermTheme.coral.opacity(0.14), in: RoundedRectangle(cornerRadius: 14))
                        .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.coral.opacity(0.35), lineWidth: 1))
                    }

                    VStack(spacing: 12) {
                        Button {
                            Haptics.medium()
                            showScanner = true
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: "qrcode.viewfinder")
                                    .font(.title3.weight(.semibold))
                                Text("Scan Pairing QR Code")
                                    .font(.headline)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 16)
                            .foregroundStyle(GodTermTheme.bg)
                            .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 16))
                        }

                        Button {
                            withAnimation(.easeInOut(duration: 0.2)) {
                                showManual.toggle()
                            }
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: "link")
                                Text(showManual ? "Hide Manual Connection" : "Enter Host URL Manually")
                                    .font(.subheadline.weight(.semibold))
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 14)
                            .foregroundStyle(GodTermTheme.fg)
                            .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16))
                            .overlay(RoundedRectangle(cornerRadius: 16).stroke(GodTermTheme.border, lineWidth: 1))
                        }

                        Button {
                            client.startDemoMode()
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: "sparkles")
                                Text("Try Interactive Demo")
                                    .font(.subheadline.weight(.semibold))
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 13)
                            .foregroundStyle(GodTermTheme.sand)
                            .background(GodTermTheme.sand.opacity(0.10), in: RoundedRectangle(cornerRadius: 16))
                            .overlay(RoundedRectangle(cornerRadius: 16).stroke(GodTermTheme.sand.opacity(0.28), lineWidth: 1))
                        }
                    }

                    if showManual {
                        manualCard
                    }

                    if !client.savedHosts.isEmpty {
                        savedHostsSection
                    }

                    featureHighlights
                }
                .padding(.horizontal, 20)
                .padding(.top, 28)
                .padding(.bottom, 40)
            }
            .background(GodTermTheme.bg.ignoresSafeArea())
            .sheet(isPresented: $showScanner) {
                QRScannerSheet { scanned in
                    showScanner = false
                    handlePairingInput(scanned, customName: "")
                }
            }
            .overlay {
                if client.status == .connecting {
                    ZStack {
                        Color.black.opacity(0.55).ignoresSafeArea()
                        VStack(spacing: 14) {
                            ProgressView()
                                .tint(GodTermTheme.sage)
                                .scaleEffect(1.2)
                            Text("Connecting to \(client.activeHost?.name ?? "Mac")…")
                                .font(.subheadline.weight(.medium))
                                .foregroundStyle(GodTermTheme.fg)
                            Button("Cancel") {
                                client.disconnect()
                            }
                            .font(.footnote.weight(.semibold))
                            .foregroundStyle(GodTermTheme.dim)
                            .padding(.top, 4)
                        }
                        .padding(24)
                        .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 20))
                        .overlay(RoundedRectangle(cornerRadius: 20).stroke(GodTermTheme.border, lineWidth: 1))
                    }
                }
            }
        }
    }

    private var heroHeader: some View {
        VStack(spacing: 14) {
            ZStack {
                RoundedRectangle(cornerRadius: 22, style: .continuous)
                    .fill(
                        LinearGradient(
                            colors: [GodTermTheme.surfaceElevated, GodTermTheme.surface],
                            startPoint: .topLeading,
                            endPoint: .bottomTrailing
                        )
                    )
                    .frame(width: 78, height: 78)
                    .overlay(
                        RoundedRectangle(cornerRadius: 22, style: .continuous)
                            .stroke(GodTermTheme.sage.opacity(0.45), lineWidth: 1.5)
                    )
                Image(systemName: "terminal.fill")
                    .font(.system(size: 34, weight: .semibold))
                    .foregroundStyle(GodTermTheme.sage)
            }

            VStack(spacing: 6) {
                Text("GodTerm")
                    .font(.system(size: 32, weight: .bold, design: .rounded))
                    .foregroundStyle(GodTermTheme.fg)
                Text("Multi-agent coding command center for your Mac — with zero-lag mobile typing, native voice mode, and instant approvals.")
                    .font(.subheadline)
                    .foregroundStyle(GodTermTheme.dim)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 12)
            }
        }
    }

    private var manualCard: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Pair with GodTerm on Mac")
                .font(.headline)
                .foregroundStyle(GodTermTheme.fg)

            Text("Paste your `godterm web-url` link (`/?t=...`), QR pairing link (`/auth/pair?c=...`), or Tailscale Serve address (`https://my-mac.ts.net:7878`).")
                .font(.caption)
                .foregroundStyle(GodTermTheme.dim)

            VStack(alignment: .leading, spacing: 6) {
                Text("Server URL or Pairing Link")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(GodTermTheme.dim)
                TextField("https://my-mac.ts.net:7878", text: $manualInput)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .padding(12)
                    .background(GodTermTheme.bg, in: RoundedRectangle(cornerRadius: 12))
                    .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))
            }

            VStack(alignment: .leading, spacing: 6) {
                Text("Display Name (optional)")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(GodTermTheme.dim)
                TextField("Mac Studio", text: $manualName)
                    .padding(12)
                    .background(GodTermTheme.bg, in: RoundedRectangle(cornerRadius: 12))
                    .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))
            }

            VStack(alignment: .leading, spacing: 6) {
                Text("Access Token (optional if in URL or Tailscale Serve)")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(GodTermTheme.dim)
                SecureField("Optional token", text: $manualToken)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .padding(12)
                    .background(GodTermTheme.bg, in: RoundedRectangle(cornerRadius: 12))
                    .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))
            }

            if let parseError {
                Text(parseError)
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.coral)
            }

            Button {
                handlePairingInput(manualInput, customName: manualName, extraToken: manualToken)
            } label: {
                Text("Connect")
                    .font(.subheadline.weight(.semibold))
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 13)
                    .foregroundStyle(GodTermTheme.bg)
                    .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 12))
            }
            .disabled(manualInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
        }
        .padding(16)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 18))
        .overlay(RoundedRectangle(cornerRadius: 18).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private var savedHostsSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Saved Macs")
                .font(.caption.weight(.semibold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .padding(.horizontal, 4)

            VStack(spacing: 8) {
                ForEach(client.savedHosts) { host in
                    HStack(spacing: 12) {
                        Image(systemName: "laptopcomputer")
                            .font(.title3)
                            .foregroundStyle(GodTermTheme.sage)
                            .frame(width: 36, height: 36)
                            .background(GodTermTheme.sage.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))

                        VStack(alignment: .leading, spacing: 2) {
                            Text(host.name)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(GodTermTheme.fg)
                            Text(host.displayHost)
                                .font(.caption)
                                .foregroundStyle(GodTermTheme.dim)
                                .lineLimit(1)
                        }

                        Spacer()

                        Button {
                            client.connect(to: host)
                        } label: {
                            Text("Connect")
                                .font(.caption.weight(.semibold))
                                .padding(.horizontal, 12)
                                .padding(.vertical, 7)
                                .foregroundStyle(GodTermTheme.bg)
                                .background(GodTermTheme.sage, in: Capsule())
                        }
                    }
                    .padding(12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14))
                    .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
                    .contextMenu {
                        Button(role: .destructive) {
                            client.removeHost(host)
                        } label: {
                            Label("Remove Host", systemImage: "trash")
                        }
                    }
                }
            }
        }
    }

    private var featureHighlights: some View {
        VStack(alignment: .leading, spacing: 12) {
            highlightRow(
                icon: "bolt.fill",
                color: GodTermTheme.sage,
                title: "Zero-Lag Native Composer",
                subtitle: "Type locally with full iOS autocorrect, swipe, photo attach, and voice dictation — dispatched atomically."
            )
            highlightRow(
                icon: "mic.fill",
                color: GodTermTheme.mauve,
                title: "Hands-Free iPhone Voice Mode",
                subtitle: "Speak to GodTerm Assistant or dictate directly into any coding tab with optional spoken replies."
            )
            highlightRow(
                icon: "checkmark.shield.fill",
                color: GodTermTheme.sand,
                title: "Smart Batch Approvals",
                subtitle: "Review tool permissions with Safe/Review badges and approve safe runs in one tap."
            )
            highlightRow(
                icon: "square.stack.3d.up.fill",
                color: GodTermTheme.slate,
                title: "All Agents in One Place",
                subtitle: "Monitor Claude, Codex, Antigravity, Grok, Cursor, OpenCode, and Qwen4 with live quota rings."
            )
        }
        .padding(16)
        .background(GodTermTheme.surface.opacity(0.65), in: RoundedRectangle(cornerRadius: 18))
        .overlay(RoundedRectangle(cornerRadius: 18).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func highlightRow(icon: String, color: Color, title: String, subtitle: String) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: icon)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(color)
                .frame(width: 28, height: 28)
                .background(color.opacity(0.14), in: RoundedRectangle(cornerRadius: 8))
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                Text(subtitle)
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.dim)
            }
        }
    }

    private func handlePairingInput(_ raw: String, customName: String, extraToken: String = "") {
        parseError = nil
        guard let parsed = GodTermClient.parsePairingString(raw) else {
            parseError = "Enter a valid http:// or https:// host URL."
            return
        }
        let finalToken = parsed.token.isEmpty ? extraToken.trimmingCharacters(in: .whitespacesAndNewlines) : parsed.token
        let host = client.upsertHost(
            name: customName.isEmpty ? parsed.suggestedName : customName,
            baseURL: parsed.baseURL,
            token: finalToken
        )
        client.connect(to: host)
    }
}
