import SwiftUI

struct NewTabSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss

    var presetHarness: String? = nil
    var presetDir: String? = nil
    var onCreated: ((String?) -> Void)? = nil

    @State private var selectedHarness: String = ""
    @State private var selectedQwenBackend: String = "claude" // claude | opencode | qwen_code
    @State private var selectedAccountNumber: Int = 1
    @State private var folderPath: String = ""
    @State private var tabName: String = ""
    @State private var initialPrompt: String = ""
    @State private var useWorktree: Bool = false
    @State private var worktreeBranch: String = ""
    @State private var isCreating: Bool = false
    @State private var addingProvider: GodTermProviderInfo? = nil
    @State private var reloginAccountNumber: Int? = nil
    @State private var showQwenOptions = false

    private var activeProviders: [GodTermProviderEntry] {
        client.sortedProviders.filter(\.isActive)
    }

    private var inactiveProviders: [GodTermProviderEntry] {
        client.sortedProviders.filter(\.isGreyedOut)
    }

    private var availableHarnesses: [String] {
        var out = activeProviders.map(\.info.id)
        // Always keep Qwen4 selectable if already active or in demo/configured accounts
        if !out.contains("qwen") && client.accounts.contains(where: { GodTermProviderInfo.canonicalHarnessId($0.harness) == "qwen" }) {
            out.append("qwen")
        }
        return out.isEmpty ? ["claude"] : out
    }

    private var isQwenSelected: Bool {
        selectedHarness.lowercased().hasPrefix("qwen")
    }

    private var accountsForSelectedHarness: [GodTermAccount] {
        let filtered = client.accounts.filter { $0.harness.lowercased() == selectedHarness.lowercased() }
        return filtered.isEmpty ? client.accounts : filtered
    }

    private var recentFolders: [String] {
        var counts: [String: Int] = [:]
        for t in client.tabs where !t.folder.isEmpty {
            counts[t.folder, default: 0] += 1
        }
        return counts.keys.sorted { lhs, rhs in
            let cl = counts[lhs] ?? 0
            let cr = counts[rhs] ?? 0
            if cl != cr { return cl > cr }
            return lhs.localizedCaseInsensitiveCompare(rhs) == .orderedAscending
        }.prefix(8).map { $0 }
    }

    private var canCreate: Bool {
        !isCreating && (!client.accounts.isEmpty || client.isDemo)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    providerSection
                    if isQwenSelected {
                        qwenBackendSection
                    } else {
                        accountSection
                    }
                    folderSection
                    detailsSection
                    if !inactiveProviders.isEmpty {
                        moreProvidersSection
                    }
                }
                .padding(16)
                .contentShape(Rectangle())
                .onTapGesture {
                    dismissKeyboard()
                }
            }
            .scrollDismissesKeyboard(.interactively)
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("New Tab")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button {
                        createTab()
                    } label: {
                        if isCreating {
                            ProgressView().tint(GodTermTheme.sage)
                        } else {
                            Text("Open")
                                .font(.subheadline.weight(.bold))
                        }
                    }
                    .disabled(!canCreate)
                }
            }
            .onAppear {
                initializeDefaults()
            }
            .sheet(item: $addingProvider) { provider in
                AddProviderAccountSheet(
                    provider: provider,
                    agentStatus: client.agentStatuses.first(where: { $0.id == provider.id })
                ) { accNum in
                    selectedHarness = provider.id
                    selectedAccountNumber = accNum
                }
            }
            .sheet(isPresented: Binding(
                get: { reloginAccountNumber != nil },
                set: { if !$0 { reloginAccountNumber = nil } }
            )) {
                if let accNum = reloginAccountNumber {
                    ReloginAccountSheet(accountNumber: accNum) {
                        if let acc = client.accounts.first(where: { $0.accountNumber == accNum }) {
                            selectedHarness = GodTermProviderInfo.canonicalHarnessId(acc.harness)
                            selectedAccountNumber = accNum
                        }
                    }
                }
            }
            .sheet(isPresented: $showQwenOptions) {
                Qwen4OptionsSheet()
            }
        }
    }

    private var providerSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Provider")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(availableHarnesses, id: \.self) { h in
                        let active = selectedHarness.lowercased() == h.lowercased()
                        let brand = GodTermTheme.harnessColor(h)
                        Button {
                            dismissKeyboard()
                            Haptics.light()
                            selectedHarness = h
                            pickBestAccount(for: h)
                        } label: {
                            HStack(spacing: 8) {
                                HarnessLogoView(harness: h, size: 16)
                                Text(GodTermTheme.harnessDisplayName(h))
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(GodTermTheme.fg)
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 9)
                            .background(
                                active ? brand.opacity(0.20) : GodTermTheme.surface,
                                in: RoundedRectangle(cornerRadius: 12, style: .continuous)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .stroke(active ? brand.opacity(0.65) : GodTermTheme.border, lineWidth: 1.2)
                            )
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("providerPill_\(h.lowercased())")
                    }

                    ForEach(inactiveProviders) { entry in
                        Button {
                            dismissKeyboard()
                            openInactiveProvider(entry)
                        } label: {
                            HStack(spacing: 7) {
                                HarnessLogoView(harness: entry.info.id, size: 15)
                                    .saturation(0.15)
                                Text(GodTermTheme.harnessDisplayName(entry.info.id))
                                    .font(.subheadline.weight(.medium))
                                    .foregroundStyle(GodTermTheme.dim)
                                Image(systemName: "plus.circle")
                                    .font(.caption2.weight(.semibold))
                                    .foregroundStyle(GodTermTheme.faint)
                            }
                            .padding(.horizontal, 11)
                            .padding(.vertical, 9)
                            .background(GodTermTheme.surface.opacity(0.65), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .stroke(GodTermTheme.borderSubtle, style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
                            )
                            .opacity(0.68)
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("providerPill_\(entry.info.id)")
                    }
                }
            }
        }
    }

    private var moreProvidersSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("More Providers (Sign In to Add)")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            VStack(spacing: 8) {
                ForEach(inactiveProviders) { entry in
                    Button {
                        dismissKeyboard()
                        openInactiveProvider(entry)
                    } label: {
                        HStack(spacing: 10) {
                            HarnessBadgeView(harness: entry.info.id, boxSize: 28, cornerRadius: 8)
                                .saturation(0.15)
                                .opacity(0.55)

                            VStack(alignment: .leading, spacing: 2) {
                                Text(entry.info.displayName)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(GodTermTheme.dim)
                                    .lineLimit(1)
                                Text(entry.statusSubtitle)
                                    .font(.caption2)
                                    .foregroundStyle(GodTermTheme.faint)
                                    .lineLimit(1)
                            }

                            Spacer(minLength: 6)

                            Text(entry.hasAnyAccount ? "Sign in" : "Add & Sign In")
                                .font(.caption2.weight(.bold))
                                .foregroundStyle(entry.hasAnyAccount ? Color.black : GodTermTheme.fg)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(
                                    entry.hasAnyAccount ? GodTermTheme.sand : GodTermTheme.surfaceElevated,
                                    in: Capsule()
                                )
                                .overlay(
                                    Capsule().stroke(entry.hasAnyAccount ? Color.clear : GodTermTheme.border, lineWidth: 1)
                                )
                        }
                        .padding(12)
                        .background(GodTermTheme.surface.opacity(0.75), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 14, style: .continuous)
                                .stroke(GodTermTheme.borderSubtle, lineWidth: 1)
                        )
                        .opacity(0.76)
                    }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("newTabInactiveProvider_\(entry.info.id)")
                }
            }
        }
    }

    private func openInactiveProvider(_ entry: GodTermProviderEntry) {
        Haptics.light()
        if entry.info.isLocal {
            showQwenOptions = true
        } else if let loggedOut = entry.firstLoggedOutAccount {
            reloginAccountNumber = loggedOut.accountNumber
        } else {
            addingProvider = entry.info
        }
    }

    private var qwenBackendSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Qwen4 CLI Harness")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            HStack(spacing: 8) {
                ForEach([
                    ("claude", "Claude Code", "Best tools"),
                    ("opencode", "OpenCode", "Native TUI"),
                    ("qwen_code", "Qwen Code", "Official CLI"),
                ], id: \.0) { id, title, sub in
                    let on = selectedQwenBackend == id
                    Button {
                        Haptics.light()
                        selectedQwenBackend = id
                    } label: {
                        VStack(spacing: 2) {
                            Text(title)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(on ? .white : GodTermTheme.fg)
                            Text(sub)
                                .font(.caption2)
                                .foregroundStyle(on ? Color.white.opacity(0.78) : GodTermTheme.faint)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 9)
                        .background(
                            on ? GodTermTheme.mauve.opacity(0.35) : GodTermTheme.surface,
                            in: RoundedRectangle(cornerRadius: 12, style: .continuous)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .stroke(on ? GodTermTheme.mauve : GodTermTheme.border, lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("qwenBackend_\(id)")
                }
            }
        }
    }

    private var accountSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Account")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            VStack(spacing: 8) {
                ForEach(accountsForSelectedHarness) { acc in
                    let active = acc.accountNumber == selectedAccountNumber
                    Button {
                        dismissKeyboard()
                        if acc.isAuthExpired {
                            Haptics.medium()
                            reloginAccountNumber = acc.accountNumber
                            return
                        }
                        guard acc.isUsable else { return }
                        Haptics.light()
                        selectedAccountNumber = acc.accountNumber
                    } label: {
                        HStack(spacing: 10) {
                            HarnessBadgeView(harness: acc.harness, boxSize: 28, cornerRadius: 8)
                                .saturation(acc.isUsable ? 1.0 : 0.2)

                            VStack(alignment: .leading, spacing: 2) {
                                HStack(spacing: 6) {
                                    Text(acc.displayTitle)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(GodTermTheme.fg)
                                        .lineLimit(1)
                                    if acc.recommended && accountsForSelectedHarness.count > 1 {
                                        Text("Best")
                                            .font(.caption2.weight(.bold))
                                            .foregroundStyle(GodTermTheme.sage)
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 1)
                                            .background(GodTermTheme.sage.opacity(0.16), in: Capsule())
                                    }
                                }
                                Text(
                                    acc.isAuthExpired ? "Sign in needed — tap to sign in"
                                        : !acc.available ? "Out of quota"
                                        : (acc.displaySubtitle ?? "Ready")
                                )
                                .font(.caption2)
                                .foregroundStyle(acc.isAuthExpired ? GodTermTheme.sand : GodTermTheme.dim)
                                .lineLimit(1)
                            }

                            Spacer()

                            if acc.isAuthExpired {
                                Text("Sign in")
                                    .font(.caption2.weight(.bold))
                                    .foregroundStyle(Color.black)
                                    .padding(.horizontal, 9)
                                    .padding(.vertical, 4)
                                    .background(GodTermTheme.sand, in: Capsule())
                            } else if let left = acc.bestLeftPct {
                                VStack(alignment: .trailing, spacing: 3) {
                                    Text("\(left)% left")
                                        .font(.caption2.monospacedDigit().weight(.semibold))
                                        .foregroundStyle(GodTermTheme.quotaColor(leftPct: left))
                                    QuotaMeterBar(leftPct: left, width: 52, height: 4)
                                }
                            } else if acc.isUsable {
                                Text("Ready")
                                    .font(.caption2.weight(.medium))
                                    .foregroundStyle(GodTermTheme.sage)
                            }

                            if !acc.isAuthExpired {
                                Image(systemName: active ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(active ? GodTermTheme.sage : GodTermTheme.faint)
                            }
                        }
                        .padding(12)
                        .background(
                            active && acc.isUsable ? GodTermTheme.sage.opacity(0.12) : GodTermTheme.surface,
                            in: RoundedRectangle(cornerRadius: 14, style: .continuous)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 14, style: .continuous)
                                .stroke(active && acc.isUsable ? GodTermTheme.sage.opacity(0.55) : GodTermTheme.border, lineWidth: 1)
                        )
                        .opacity(acc.isUsable ? 1.0 : 0.68)
                    }
                    .buttonStyle(.plain)
                    .disabled(!acc.isUsable && !acc.isAuthExpired)
                }
            }
        }
    }

    private var folderSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Project Folder")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            TextField("~/code/my-project", text: $folderPath)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .font(.subheadline.monospaced())
                .padding(12)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))

            if !recentFolders.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(recentFolders, id: \.self) { path in
                            let selected = folderPath == path
                            let short = path.split(separator: "/").last.map(String.init) ?? path
                            Button {
                                Haptics.light()
                                folderPath = selected ? "" : path
                            } label: {
                                Label(short, systemImage: "folder")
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

    private var detailsSection: some View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 6) {
                Text("Tab Name (Optional)")
                    .font(.caption.weight(.bold))
                    .textCase(.uppercase)
                    .foregroundStyle(GodTermTheme.faint)
                TextField("e.g. Auth refactor", text: $tabName)
                    .font(.subheadline)
                    .padding(12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12))
                    .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))
            }

            VStack(alignment: .leading, spacing: 8) {
                Toggle(isOn: $useWorktree) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Isolated Git Worktree")
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(GodTermTheme.fg)
                        Text("Parallel branch beside repo with zero file conflicts")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.dim)
                    }
                }
                .padding(12)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))

                if useWorktree {
                    TextField("Branch name (optional, e.g. feat/voice)", text: $worktreeBranch)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .font(.subheadline.monospaced())
                        .padding(12)
                        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12))
                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))
                }
            }

            VStack(alignment: .leading, spacing: 6) {
                Text("Initial Prompt (Optional)")
                    .font(.caption.weight(.bold))
                    .textCase(.uppercase)
                    .foregroundStyle(GodTermTheme.faint)
                TextField("Start working on something right away…", text: $initialPrompt, axis: .vertical)
                    .lineLimit(3...6)
                    .font(.subheadline)
                    .padding(12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12))
                    .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))
            }

            Button {
                createTab()
            } label: {
                HStack(spacing: 8) {
                    if isCreating {
                        ProgressView().tint(GodTermTheme.bg)
                    } else {
                        Image(systemName: "plus.circle.fill")
                    }
                    Text(isCreating ? "Opening Tab…" : "Open Tab")
                        .font(.headline)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 14)
                .foregroundStyle(GodTermTheme.bg)
                .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 14))
            }
            .disabled(!canCreate)
        }
    }

    private func initializeDefaults() {
        if let presetDir, !presetDir.isEmpty {
            folderPath = presetDir
        } else if let firstFolder = recentFolders.first {
            folderPath = firstFolder
        }
        if let presetHarness, availableHarnesses.contains(presetHarness.lowercased()) {
            selectedHarness = presetHarness.lowercased()
        } else {
            selectedHarness = availableHarnesses.first ?? "claude"
        }
        pickBestAccount(for: selectedHarness)
    }

    private func pickBestAccount(for harness: String) {
        let matching = client.accounts.filter { $0.harness.lowercased() == harness.lowercased() }
        let usable = matching.filter(\.isUsable).sorted { a, b in
            (a.bestLeftPct ?? 50) > (b.bestLeftPct ?? 50)
        }
        selectedAccountNumber = (usable.first ?? matching.first ?? client.accounts.first)?.accountNumber ?? 1
    }

    private func createTab() {
        guard !isCreating else { return }
        isCreating = true
        Task {
            var accountToUse = selectedAccountNumber
            if isQwenSelected {
                if let ensured = await client.ensureQwen4Account(harness: selectedQwenBackend) {
                    accountToUse = ensured
                }
            }
            let openedId = await client.openTab(
                account: accountToUse,
                dir: folderPath.isEmpty ? nil : folderPath,
                name: tabName.isEmpty ? nil : tabName,
                prompt: initialPrompt.isEmpty ? nil : initialPrompt,
                worktree: useWorktree,
                worktreeBranch: worktreeBranch.isEmpty ? nil : worktreeBranch
            )
            isCreating = false
            dismiss()
            onCreated?(openedId)
        }
    }
}
