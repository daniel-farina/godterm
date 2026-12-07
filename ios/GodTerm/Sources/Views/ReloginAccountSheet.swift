import SwiftUI
import UIKit

struct ReloginAccountSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL

    let accountNumber: Int
    var tab: GodTermTab? = nil
    var sheetTitle: String = "Re-login Account"
    var onSwitchToTerminal: (() -> Void)? = nil
    var onCompleted: (() -> Void)? = nil

    @State private var codeInput: String = ""
    @State private var isStarting = false
    @State private var isSubmittingCode = false
    @State private var isOpeningOnMac = false
    @State private var localError: String? = nil
    @State private var copiedDeviceCode = false
    @State private var didStartFlow = false

    private var account: GodTermAccount? {
        client.accounts.first(where: { $0.accountNumber == accountNumber })
    }

    private var flow: GodTermLoginFlow? {
        account?.authFlow
    }

    private var harnessName: String {
        let h = account?.harness ?? tab?.harness ?? "claude"
        return GodTermTheme.harnessDisplayName(h)
    }

    private var harnessId: String {
        account?.harness ?? tab?.harness ?? "claude"
    }

    private var isDone: Bool {
        flow?.isDone == true
    }

    private var isFailed: Bool {
        flow?.isFailed == true
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    accountHeaderCard
                    stageStatusCard

                    if let flow, !flow.isDone {
                        if let urlStr = flow.url, !urlStr.isEmpty {
                            signInPageSection(urlString: urlStr, openOnMac: flow.openOnMac)
                        }

                        if let userCode = flow.userCode, !userCode.isEmpty {
                            deviceCodeSection(userCode)
                        }

                        if flow.wantsCode {
                            verificationCodeSection
                        }
                    }

                    if isDone {
                        Button {
                            Haptics.success()
                            onCompleted?()
                            dismiss()
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: "checkmark.circle.fill")
                                Text(tab != nil ? "Return to Chat" : "Done")
                                    .font(.headline)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 14)
                            .foregroundStyle(GodTermTheme.bg)
                            .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("reloginReturnToChatButton")
                    } else if isFailed || localError != nil {
                        Button {
                            startRelogin()
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: "arrow.clockwise")
                                Text("Try Again")
                                    .font(.headline)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 13)
                            .foregroundStyle(GodTermTheme.bg)
                            .background(GodTermTheme.sand, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("reloginTryAgainButton")
                    }

                    if let tab, !isDone {
                        cliFallbackSection(tab: tab)
                    }
                }
                .padding(16)
                .padding(.bottom, 12)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle(sheetTitle)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(isDone ? "Done" : "Cancel") {
                        if isDone {
                            onCompleted?()
                        } else if flow?.isActive == true {
                            Task { await client.cancelAccountLogin(accountNumber: accountNumber) }
                        }
                        dismiss()
                    }
                }
            }
            .task {
                client.watchAccounts(true)
                if !didStartFlow {
                    didStartFlow = true
                    if flow == nil || flow?.isDone == true || flow?.isFailed == true {
                        startRelogin()
                    }
                }
            }
            .onDisappear {
                client.watchAccounts(false)
            }
            .onChange(of: flow?.stage) { _, newStage in
                if newStage == "done" {
                    client.markAccountReloginSucceeded(accountNumber: accountNumber)
                }
            }
        }
    }

    private var accountHeaderCard: some View {
        HStack(spacing: 12) {
            HarnessBadgeView(harness: harnessId, boxSize: 40, cornerRadius: 11)

            VStack(alignment: .leading, spacing: 3) {
                Text(account?.displayTitle ?? tab?.displayAccountName(using: client.accounts) ?? "Account \(accountNumber)")
                    .font(.headline)
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(1)

                HStack(spacing: 6) {
                    Text(harnessName)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(GodTermTheme.harnessColor(harnessId))
                    if let sub = account?.displaySubtitle {
                        Text("· \(sub)")
                            .font(.caption)
                            .foregroundStyle(GodTermTheme.dim)
                            .lineLimit(1)
                    }
                }
            }

            Spacer(minLength: 4)

            let badgeColor: Color = isDone ? GodTermTheme.sage : (isFailed ? GodTermTheme.coral : GodTermTheme.sand)
            let badgeText = isDone ? "Signed in" : (isFailed ? "Failed" : "Sign in")
            Text(badgeText)
                .font(.caption2.weight(.bold))
                .foregroundStyle(badgeColor)
                .padding(.horizontal, 9)
                .padding(.vertical, 4)
                .background(badgeColor.opacity(0.16), in: Capsule())
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private var stageStatusCard: some View {
        let accent: Color = isDone ? GodTermTheme.sage : (isFailed || localError != nil ? GodTermTheme.coral : GodTermTheme.sand)
        let title: String = {
            if let flow { return flow.stageTitle }
            if let localError, !localError.isEmpty { return "Could not start sign-in" }
            return "Opening sign-in page…"
        }()
        let detail: String? = {
            if let note = flow?.note, !note.isEmpty { return note }
            if let err = flow?.error, !err.isEmpty { return err }
            if let localError, !localError.isEmpty { return localError }
            switch flow?.stage {
            case "sign_in":
                return "Open the sign-in page in Safari (or on your host computer) to authorize \(harnessName)."
            case "code":
                return "Sign in, copy the code shown in your browser, and tap Paste & Submit Code below."
            case "checking":
                return "Verifying your sign-in code with \(harnessName)…"
            case "done":
                return "Session restored. Your chats and tabs on this account are ready to continue."
            default:
                return "Starting \(harnessName) sign-in flow on your host computer…"
            }
        }()

        return VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                if isDone {
                    Image(systemName: "checkmark.circle.fill")
                        .font(.title3)
                        .foregroundStyle(GodTermTheme.sage)
                } else if isFailed || localError != nil {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .font(.title3)
                        .foregroundStyle(GodTermTheme.coral)
                } else if isStarting || flow == nil || flow?.stage == "starting" || flow?.stage == "checking" {
                    ProgressView()
                        .tint(GodTermTheme.sand)
                } else {
                    Image(systemName: "key.fill")
                        .font(.title3)
                        .foregroundStyle(GodTermTheme.sand)
                }

                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(GodTermTheme.fg)
                    if let detail {
                        Text(detail)
                            .font(.caption)
                            .foregroundStyle(GodTermTheme.dim)
                    }
                }
                Spacer(minLength: 0)
            }

            if let flowErr = flow?.error, !flowErr.isEmpty, !isFailed {
                HStack(spacing: 8) {
                    Image(systemName: "exclamationmark.circle.fill")
                        .font(.caption)
                        .foregroundStyle(GodTermTheme.coral)
                    Text(flowErr)
                        .font(.caption)
                        .foregroundStyle(GodTermTheme.coral)
                    Spacer()
                    if flow?.retry == true {
                        Button("Retry") {
                            Task { await client.retryAccountLogin(accountNumber: accountNumber) }
                        }
                        .font(.caption.weight(.bold))
                        .foregroundStyle(GodTermTheme.sand)
                    }
                }
                .padding(.top, 2)
            }
        }
        .padding(14)
        .background(accent.opacity(0.10), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(accent.opacity(0.32), lineWidth: 1))
        .accessibilityIdentifier("reloginSheetStageCard")
    }

    private func signInPageSection(urlString: String, openOnMac: Bool) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Sign-In Page")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .padding(.horizontal, 4)

            if let url = URL(string: urlString) {
                Button {
                    Haptics.medium()
                    openURL(url)
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "safari.fill")
                            .font(.subheadline.weight(.semibold))
                        Text("Open Sign-In Page")
                            .font(.subheadline.weight(.bold))
                        Spacer()
                        Image(systemName: "arrow.up.right")
                            .font(.caption.weight(.bold))
                    }
                    .foregroundStyle(Color.black)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 14)
                    .background(GodTermTheme.sand, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("reloginOpenSignInButton")
            }

            if openOnMac {
                Button {
                    guard !isOpeningOnMac else { return }
                    isOpeningOnMac = true
                    Task {
                        _ = await client.openAccountLoginOnMac(accountNumber: accountNumber)
                        isOpeningOnMac = false
                    }
                } label: {
                    HStack(spacing: 8) {
                        if isOpeningOnMac {
                            ProgressView().scaleEffect(0.8).tint(GodTermTheme.fg)
                        } else {
                            Image(systemName: "laptopcomputer")
                                .font(.subheadline.weight(.semibold))
                        }
                        Text("Open on Host Computer")
                            .font(.subheadline.weight(.semibold))
                        Spacer()
                    }
                    .foregroundStyle(GodTermTheme.fg)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .disabled(isOpeningOnMac)
                .accessibilityIdentifier("reloginOpenOnMacButton")
            }
        }
    }

    private func deviceCodeSection(_ code: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Device Code")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .padding(.horizontal, 4)

            HStack(spacing: 12) {
                Text(code)
                    .font(.system(.title3, design: .monospaced).weight(.bold))
                    .foregroundStyle(GodTermTheme.fg)
                    .textSelection(.enabled)

                Spacer()

                Button {
                    UIPasteboard.general.string = code
                    Haptics.light()
                    copiedDeviceCode = true
                    client.showToast("Copied device code")
                    DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
                        copiedDeviceCode = false
                    }
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: copiedDeviceCode ? "checkmark" : "doc.on.doc")
                            .font(.caption.weight(.semibold))
                        Text(copiedDeviceCode ? "Copied" : "Copy")
                            .font(.caption.weight(.bold))
                    }
                    .foregroundStyle(copiedDeviceCode ? GodTermTheme.sage : GodTermTheme.fg)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 7)
                    .background(GodTermTheme.surfaceElevated, in: Capsule())
                    .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("reloginCopyDeviceCodeButton")
            }
            .padding(14)
            .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
        }
    }

    private var verificationCodeSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Authentication Code")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .padding(.horizontal, 4)

            HStack(spacing: 8) {
                TextField("Paste sign-in code…", text: $codeInput)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .font(.subheadline.monospaced())
                    .foregroundStyle(GodTermTheme.fg)
                    .accessibilityIdentifier("reloginCodeField")

                Button {
                    if let clip = UIPasteboard.general.string?.trimmingCharacters(in: .whitespacesAndNewlines),
                       !clip.isEmpty {
                        codeInput = clip
                        Haptics.light()
                    }
                } label: {
                    Text("Paste")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(GodTermTheme.sand)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(GodTermTheme.sand.opacity(0.14), in: Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("reloginPasteClipboardButton")
            }
            .padding(12)
            .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))

            Button {
                submitCode()
            } label: {
                HStack(spacing: 8) {
                    if isSubmittingCode {
                        ProgressView().tint(GodTermTheme.bg)
                    } else {
                        Image(systemName: "doc.on.clipboard.fill")
                    }
                    Text(isSubmittingCode ? "Checking Code…" : "Paste & Submit Code")
                        .font(.subheadline.weight(.bold))
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 13)
                .foregroundStyle(GodTermTheme.bg)
                .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
            .buttonStyle(.plain)
            .disabled(isSubmittingCode)
            .accessibilityIdentifier("reloginSubmitCodeButton")
        }
    }

    private func cliFallbackSection(tab: GodTermTab) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Or Use Terminal CLI")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .padding(.horizontal, 4)

            Button {
                client.sendRawKey(to: tab, sequence: "/login\r")
                dismiss()
                onSwitchToTerminal?()
            } label: {
                HStack(spacing: 10) {
                    Image(systemName: "terminal.fill")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(GodTermTheme.slate)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Send /login to Terminal")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(GodTermTheme.fg)
                        Text("Runs /login directly in \(tab.name) and opens Live Terminal")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.dim)
                            .lineLimit(1)
                    }
                    Spacer()
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(GodTermTheme.faint)
                }
                .padding(13)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("reloginSendSlashLoginButton")
        }
    }

    private func startRelogin() {
        guard !isStarting else { return }
        isStarting = true
        localError = nil
        Task {
            let res = await client.startAccountRelogin(accountNumber: accountNumber)
            isStarting = false
            if !res.ok {
                localError = res.error ?? "Could not start sign-in"
            }
        }
    }

    private func submitCode() {
        guard !isSubmittingCode else { return }
        var toSend = codeInput.trimmingCharacters(in: .whitespacesAndNewlines)
        if toSend.isEmpty,
           let clip = UIPasteboard.general.string?.trimmingCharacters(in: .whitespacesAndNewlines),
           !clip.isEmpty {
            codeInput = clip
            toSend = clip
        }
        guard !toSend.isEmpty else {
            localError = "Copy the sign-in code from your browser first, then tap Paste & Submit Code."
            return
        }
        localError = nil
        isSubmittingCode = true
        Task {
            let res = await client.submitAccountLoginCode(accountNumber: accountNumber, code: toSend)
            isSubmittingCode = false
            if res.ok {
                codeInput = ""
            } else {
                localError = res.error ?? "Could not verify code"
            }
        }
    }
}
