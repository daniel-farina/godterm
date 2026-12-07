import SwiftUI

struct SettingsView: View {
    @EnvironmentObject private var client: GodTermClient
    @EnvironmentObject private var voice: VoiceManager
    @ObservedObject private var notifications = NotificationManager.shared
    @AppStorage("godterm.haptics") private var hapticsEnabled = true
    @AppStorage("godterm.autoReconnect") private var autoReconnect = true
    @State private var showQwenSheet = false
    @State private var reloginAccountNumber: Int? = nil
    @State private var editingAccount: GodTermAccount? = nil
    @State private var nicknameDraft: String = ""

    var body: some View {
        NavigationStack {
            List {
                Section("Connection") {
                    HStack {
                        Label(client.activeHost?.name ?? "None", systemImage: "laptopcomputer")
                        Spacer()
                        Text(client.status.label)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(
                                client.isDemo || client.status.isReconnecting
                                    ? GodTermTheme.sand
                                    : GodTermTheme.sage
                            )
                    }

                    if let host = client.activeHost {
                        HStack {
                            Text("Host")
                                .foregroundStyle(GodTermTheme.dim)
                            Spacer()
                            Text(host.displayHost)
                                .font(.caption.monospaced())
                                .foregroundStyle(GodTermTheme.fg)
                        }
                    }

                    if !client.serverVersion.isEmpty {
                        HStack {
                            Text("Server Version")
                                .foregroundStyle(GodTermTheme.dim)
                            Spacer()
                            Text(client.serverVersion)
                                .font(.caption.monospaced())
                                .foregroundStyle(GodTermTheme.fg)
                        }
                    }

                    if !client.isDemo {
                        Button {
                            client.retryReconnect()
                        } label: {
                            Label("Reconnect Now", systemImage: "arrow.clockwise")
                        }
                    }

                    Button(role: .destructive) {
                        client.disconnect()
                    } label: {
                        Label(client.isDemo ? "Exit Demo & Pair Mac" : "Disconnect Host", systemImage: "rectangle.portrait.and.arrow.right")
                    }
                }

                if !client.accounts.isEmpty {
                    Section("Connected Accounts & Quotas") {
                        ForEach(client.accounts) { acc in
                            VStack(alignment: .leading, spacing: 8) {
                                HStack(spacing: 10) {
                                    HarnessBadgeView(harness: acc.harness, boxSize: 28, cornerRadius: 8)

                                    VStack(alignment: .leading, spacing: 2) {
                                        HStack(spacing: 6) {
                                            Text(acc.displayTitle)
                                                .font(.subheadline.weight(.semibold))
                                                .foregroundStyle(GodTermTheme.fg)
                                                .lineLimit(1)
                                            if acc.isAuthExpired {
                                                Text("Sign in needed")
                                                    .font(.caption2.weight(.semibold))
                                                    .foregroundStyle(GodTermTheme.sand)
                                                    .padding(.horizontal, 6)
                                                    .padding(.vertical, 1)
                                                    .background(GodTermTheme.sand.opacity(0.16), in: Capsule())
                                            }
                                        }
                                        HStack(spacing: 6) {
                                            Text(GodTermTheme.harnessDisplayName(acc.harness))
                                                .font(.caption2.weight(.medium))
                                                .foregroundStyle(GodTermTheme.harnessColor(acc.harness))
                                            if let sub = acc.displaySubtitle {
                                                Text("· \(sub)")
                                                    .font(.caption2)
                                                    .foregroundStyle(GodTermTheme.dim)
                                                    .lineLimit(1)
                                            }
                                        }
                                    }
                                    Spacer()
                                    if acc.isAuthExpired {
                                        Button {
                                            Haptics.medium()
                                            reloginAccountNumber = acc.accountNumber
                                        } label: {
                                            Text("Re-login")
                                                .font(.caption2.weight(.bold))
                                                .foregroundStyle(Color.black)
                                                .padding(.horizontal, 10)
                                                .padding(.vertical, 5)
                                                .background(GodTermTheme.sand, in: Capsule())
                                        }
                                        .buttonStyle(.plain)
                                        .accessibilityIdentifier("settingsReloginButton_\(acc.accountNumber)")
                                    } else {
                                        Text("\(acc.tabsCount) \(acc.tabsCount == 1 ? "tab" : "tabs")")
                                            .font(.caption2.monospacedDigit())
                                            .foregroundStyle(GodTermTheme.faint)
                                    }
                                    Button {
                                        Haptics.light()
                                        editingAccount = acc
                                        nicknameDraft = acc.customNickname ?? ""
                                    } label: {
                                        Image(systemName: "pencil")
                                            .font(.caption.weight(.semibold))
                                            .foregroundStyle(GodTermTheme.dim)
                                            .frame(width: 26, height: 26)
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityLabel("Edit Nickname for \(acc.displayTitle)")
                                    .accessibilityIdentifier("settingsEditNickname_\(acc.accountNumber)")
                                }

                                if let p5 = acc.pct5hLeft {
                                    HStack(spacing: 8) {
                                        Text("5h")
                                            .font(.caption2.monospaced().weight(.semibold))
                                            .foregroundStyle(GodTermTheme.faint)
                                            .frame(width: 22, alignment: .leading)
                                        QuotaMeterBar(leftPct: p5, height: 6)
                                        Text("\(p5)% left")
                                            .font(.caption2.monospacedDigit().weight(.semibold))
                                            .foregroundStyle(GodTermTheme.quotaColor(leftPct: p5))
                                            .frame(width: 54, alignment: .trailing)
                                    }
                                }

                                if let p7 = acc.pct7dLeft {
                                    HStack(spacing: 8) {
                                        Text("7d")
                                            .font(.caption2.monospaced().weight(.semibold))
                                            .foregroundStyle(GodTermTheme.faint)
                                            .frame(width: 22, alignment: .leading)
                                        QuotaMeterBar(leftPct: p7, height: 6)
                                        Text("\(p7)% left")
                                            .font(.caption2.monospacedDigit().weight(.semibold))
                                            .foregroundStyle(GodTermTheme.quotaColor(leftPct: p7))
                                            .frame(width: 54, alignment: .trailing)
                                    }
                                }
                            }
                            .padding(.vertical, 3)
                        }
                    }
                }

                Section("Local MLX / oMLX") {
                    Button {
                        Haptics.light()
                        showQwenSheet = true
                    } label: {
                        HStack(spacing: 10) {
                            HarnessBadgeView(harness: "qwen4", boxSize: 28, cornerRadius: 8)
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Qwen4 & oMLX Options")
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(GodTermTheme.fg)
                                Text("Looped Depth, LoopCD, MTP, TurboQuant KV, Memory Guard")
                                    .font(.caption2)
                                    .foregroundStyle(GodTermTheme.dim)
                                    .lineLimit(1)
                            }
                            Spacer()
                            if let opts = client.qwen4Options {
                                Text(opts.loopBadge)
                                    .font(.caption2.weight(.bold))
                                    .foregroundStyle(opts.restartNeeded ? GodTermTheme.sand : (opts.loopDepth > 1 ? GodTermTheme.mauve : GodTermTheme.dim))
                                    .padding(.horizontal, 7)
                                    .padding(.vertical, 3)
                                    .background(
                                        (opts.restartNeeded ? GodTermTheme.sand : GodTermTheme.mauve).opacity(opts.loopDepth > 1 || opts.restartNeeded ? 0.16 : 0.08),
                                        in: Capsule()
                                    )
                            }
                            Image(systemName: "chevron.right")
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(GodTermTheme.faint)
                        }
                    }
                    .buttonStyle(.plain)
                }

                Section("Preferences") {
                    Toggle("Auto-Reconnect on Launch", isOn: $autoReconnect)
                    Toggle("Completion & Approval Alerts", isOn: $notifications.enabled)
                    Toggle("Speak Assistant Replies", isOn: $voice.speakReplies)
                    Toggle("Haptic Feedback", isOn: $hapticsEnabled)
                }

                Section("About & Legal") {
                    Link(destination: URL(string: "https://godterm.com")!) {
                        Label("GodTerm Website", systemImage: "globe")
                    }
                    Link(destination: URL(string: "https://godterm.com/support")!) {
                        Label("Support & Setup Guide", systemImage: "questionmark.circle")
                    }
                    Link(destination: URL(string: "https://godterm.com/privacy")!) {
                        Label("Privacy Policy", systemImage: "hand.raised.fill")
                    }
                    HStack {
                        Text("App Version")
                            .foregroundStyle(GodTermTheme.dim)
                        Spacer()
                        let ver = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "1.0.0"
                        let build = Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "2"
                        Text("\(ver) (\(build))")
                            .foregroundStyle(GodTermTheme.fg)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Settings")
            .sheet(isPresented: $showQwenSheet) {
                Qwen4OptionsSheet()
            }
            .sheet(isPresented: Binding(
                get: { reloginAccountNumber != nil },
                set: { if !$0 { reloginAccountNumber = nil } }
            )) {
                if let accNum = reloginAccountNumber {
                    ReloginAccountSheet(accountNumber: accNum)
                }
            }
            .alert("Nickname (optional)", isPresented: Binding(
                get: { editingAccount != nil },
                set: { if !$0 { editingAccount = nil } }
            )) {
                TextField("Optional — uses email", text: $nicknameDraft)
                Button("Save") {
                    if let acc = editingAccount {
                        let draft = nicknameDraft
                        Task { _ = await client.renameAccount(accountNumber: acc.accountNumber, nickname: draft) }
                    }
                    editingAccount = nil
                }
                Button("Cancel", role: .cancel) {
                    editingAccount = nil
                }
            } message: {
                if let email = editingAccount?.nonEmptyEmail {
                    Text("Leave blank to display \(email) directly.")
                } else {
                    Text("Give this account an optional short nickname.")
                }
            }
            .task {
                await client.fetchQwen4Options()
            }
        }
    }
}
