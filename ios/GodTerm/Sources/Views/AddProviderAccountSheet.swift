import SwiftUI
import UIKit

struct AddProviderAccountSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss

    let provider: GodTermProviderInfo
    var agentStatus: GodTermAgentStatus? = nil
    var onAccountAdded: ((Int) -> Void)? = nil

    @State private var nickname: String = ""
    @State private var selectedColor: String = "sage"
    @State private var folder: String = "~"
    @State private var isSubmitting = false
    @State private var errorMessage: String? = nil
    @State private var createdAccountNumber: Int? = nil
    @State private var copiedInstallHint = false

    private var isInstalled: Bool {
        agentStatus?.installed ?? true
    }

    private var recentFolders: [String] {
        var seen = Set<String>(["~"])
        var out: [String] = ["~"]
        for t in client.tabs where !t.folder.isEmpty {
            if seen.insert(t.folder).inserted {
                out.append(t.folder)
            }
        }
        return Array(out.prefix(6))
    }

    var body: some View {
        Group {
            if let accNum = createdAccountNumber {
                ReloginAccountSheet(
                    accountNumber: accNum,
                    sheetTitle: "Sign In · \(provider.displayName)",
                    onCompleted: {
                        onAccountAdded?(accNum)
                    }
                )
            } else {
                addFormView
            }
        }
        .preferredColorScheme(.dark)
    }

    private var addFormView: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    providerHeaderCard

                    if !isInstalled {
                        notInstalledBanner
                    }

                    nicknameSection
                    accentColorSection
                    startingFolderSection

                    if let err = errorMessage, !err.isEmpty {
                        HStack(spacing: 8) {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .font(.caption)
                                .foregroundStyle(GodTermTheme.coral)
                            Text(err)
                                .font(.caption)
                                .foregroundStyle(GodTermTheme.coral)
                            Spacer(minLength: 0)
                        }
                        .padding(12)
                        .background(GodTermTheme.coral.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.coral.opacity(0.35), lineWidth: 1))
                    }

                    Button {
                        submitAddAccount()
                    } label: {
                        HStack(spacing: 8) {
                            if isSubmitting {
                                ProgressView().tint(GodTermTheme.bg)
                            } else {
                                Image(systemName: "person.badge.plus")
                                    .font(.subheadline.weight(.bold))
                            }
                            Text(isSubmitting ? "Adding Account…" : "Add & Sign In")
                                .font(.headline)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 14)
                        .foregroundStyle(GodTermTheme.bg)
                        .background(
                            isInstalled ? GodTermTheme.sage : GodTermTheme.faint,
                            in: RoundedRectangle(cornerRadius: 14, style: .continuous)
                        )
                    }
                    .buttonStyle(.plain)
                    .disabled(isSubmitting || !isInstalled)
                    .accessibilityIdentifier("addAccountSubmitButton")
                }
                .padding(16)
                .contentShape(Rectangle())
                .onTapGesture {
                    dismissKeyboard()
                }
            }
            .scrollDismissesKeyboard(.interactively)
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Add \(provider.displayName)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
            .onAppear {
                let swatches = GodTermProviderInfo.swatchNames
                selectedColor = swatches[client.accounts.count % swatches.count]
            }
        }
    }

    private var providerHeaderCard: some View {
        HStack(spacing: 12) {
            HarnessBadgeView(harness: provider.id, boxSize: 44, cornerRadius: 12)

            VStack(alignment: .leading, spacing: 3) {
                Text(provider.displayName)
                    .font(.headline)
                    .foregroundStyle(GodTermTheme.fg)
                Text(agentStatus?.sub.isEmpty == false ? agentStatus!.sub : provider.blurb)
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.dim)
                    .lineLimit(2)
            }

            Spacer(minLength: 4)
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(GodTermTheme.harnessColor(provider.id).opacity(0.32), lineWidth: 1)
        )
    }

    private var notInstalledBanner: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Image(systemName: "wrench.and.screwdriver.fill")
                    .font(.subheadline)
                    .foregroundStyle(GodTermTheme.sand)
                Text("\(provider.displayName) CLI is not installed on your host")
                    .font(.caption.weight(.bold))
                    .foregroundStyle(GodTermTheme.fg)
            }
            if let hint = agentStatus?.how, !hint.isEmpty {
                HStack(spacing: 8) {
                    Text(hint)
                        .font(.caption2.monospaced())
                        .foregroundStyle(GodTermTheme.dim)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Button {
                        UIPasteboard.general.string = hint
                        Haptics.light()
                        copiedInstallHint = true
                        client.showToast("Copied install command")
                        DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
                            copiedInstallHint = false
                        }
                    } label: {
                        Text(copiedInstallHint ? "Copied" : "Copy")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(GodTermTheme.sand)
                            .padding(.horizontal, 9)
                            .padding(.vertical, 5)
                            .background(GodTermTheme.sand.opacity(0.16), in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(12)
        .background(GodTermTheme.sand.opacity(0.10), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.sand.opacity(0.35), lineWidth: 1))
    }

    private var nicknameSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Nickname (Optional)")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            TextField("Optional — uses email when signed in", text: $nickname)
                .font(.subheadline)
                .foregroundStyle(GodTermTheme.fg)
                .padding(12)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
                .accessibilityIdentifier("addAccountNicknameField")
        }
    }

    private var accentColorSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Accent Color")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 10) {
                    ForEach(GodTermProviderInfo.swatchNames, id: \.self) { name in
                        let active = selectedColor == name
                        let col = GodTermTheme.swatchColor(name)
                        Button {
                            Haptics.light()
                            selectedColor = name
                        } label: {
                            ZStack {
                                Circle()
                                    .fill(col)
                                    .frame(width: 28, height: 28)
                                if active {
                                    Circle()
                                        .stroke(GodTermTheme.fg, lineWidth: 2.2)
                                        .frame(width: 34, height: 34)
                                    Image(systemName: "checkmark")
                                        .font(.system(size: 11, weight: .bold))
                                        .foregroundStyle(Color.black.opacity(0.85))
                                }
                            }
                            .frame(width: 36, height: 36)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(name.capitalized)
                    }
                }
                .padding(.vertical, 2)
            }
        }
    }

    private var startingFolderSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Starting Folder")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            TextField("~", text: $folder)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .font(.subheadline.monospaced())
                .foregroundStyle(GodTermTheme.fg)
                .padding(12)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
                .accessibilityIdentifier("addAccountFolderField")

            if recentFolders.count > 1 {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(recentFolders, id: \.self) { path in
                            let selected = folder == path
                            let short = path == "~" ? "~ (Home)" : (path.split(separator: "/").last.map(String.init) ?? path)
                            Button {
                                Haptics.light()
                                folder = path
                            } label: {
                                Text(short)
                                    .font(.caption.weight(.medium))
                                    .foregroundStyle(selected ? GodTermTheme.bg : GodTermTheme.fg)
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 6)
                                    .background(selected ? GodTermTheme.sage : GodTermTheme.surfaceElevated, in: Capsule())
                                    .overlay(Capsule().stroke(selected ? Color.clear : GodTermTheme.border, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
        }
    }

    private func submitAddAccount() {
        guard !isSubmitting else { return }
        dismissKeyboard()
        isSubmitting = true
        errorMessage = nil

        Task {
            let res = await client.addAccount(
                harness: provider.id,
                label: nickname,
                color: selectedColor,
                folder: folder
            )
            isSubmitting = false
            if res.ok, let accNum = res.accountNumber {
                onAccountAdded?(accNum)
                createdAccountNumber = accNum
            } else if res.ok {
                dismiss()
            } else {
                errorMessage = res.message
            }
        }
    }
}
