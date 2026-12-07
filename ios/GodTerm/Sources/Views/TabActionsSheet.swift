import SwiftUI

// MARK: - Rich Tab Actions Sheet

struct TabActionsSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss

    let tabId: String
    var onOpenTab: ((String) -> Void)? = nil
    var onTabRemoved: (() -> Void)? = nil
    var onSwitchToTerminal: (() -> Void)? = nil

    @State private var showRenameAlert = false
    @State private var renameDraft = ""
    @State private var showDuplicateSheet = false
    @State private var showMoveSheet = false
    @State private var showReloginSheet = false
    @State private var showReloadConfirm = false
    @State private var showForceArchiveAlert = false
    @State private var forceArchiveReason = ""
    @State private var showCloseConfirm = false
    @State private var busyAction: String? = nil

    private var tab: GodTermTab? {
        client.tabs.first(where: { $0.id == tabId })
    }

    var body: some View {
        NavigationStack {
            ZStack(alignment: .top) {
                if let tab {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 18) {
                            tabSummaryCard(tab)
                            quickActionsGrid(tab)
                            sessionSection(tab)
                            sendKeysSection(tab)
                            copySection(tab)
                            dangerSection(tab)
                        }
                        .padding(16)
                        .padding(.bottom, 12)
                    }
                    .scrollDismissesKeyboard(.interactively)
                    .background(GodTermTheme.bg.ignoresSafeArea())
                    .alert("Rename Tab", isPresented: $showRenameAlert) {
                        TextField("Tab name", text: $renameDraft)
                        Button("Save") {
                            let target = renameDraft
                            Task { await client.renameTab(tab, to: target) }
                        }
                        Button("Cancel", role: .cancel) {}
                    }
                    .alert("Reload Working Tab?", isPresented: $showReloadConfirm) {
                        Button("Reload Tab", role: .destructive) {
                            performReload(tab)
                        }
                        Button("Cancel", role: .cancel) {}
                    } message: {
                        Text("This tab is currently working. Reloading stops its current turn and restarts the session here.")
                    }
                    .alert("Archive Working Tab?", isPresented: $showForceArchiveAlert) {
                        Button("Archive Anyway", role: .destructive) {
                            Task {
                                busyAction = "archive"
                                let res = await client.archiveTab(tab, force: true)
                                busyAction = nil
                                if res.ok {
                                    dismiss()
                                    onTabRemoved?()
                                }
                            }
                        }
                        Button("Cancel", role: .cancel) {}
                    } message: {
                        Text(forceArchiveReason.isEmpty ? "This tab is still working. Archiving stops what it is doing." : forceArchiveReason)
                    }
                    .alert(tab.pinned ? "Close Pinned Tab?" : "Close Tab?", isPresented: $showCloseConfirm) {
                        Button("Close Tab", role: .destructive) {
                            Task {
                                busyAction = "close"
                                await client.closeTab(tab)
                                busyAction = nil
                                dismiss()
                                onTabRemoved?()
                            }
                        }
                        Button("Cancel", role: .cancel) {}
                    } message: {
                        Text(
                            tab.pinned
                                ? "\"\(tab.name)\" is pinned. Closing it removes it from your active tabs."
                                : "Close \"\(tab.name)\"? You can reopen it later from Sessions & Archive."
                        )
                    }
                    .sheet(isPresented: $showDuplicateSheet) {
                        DuplicateTabSheet(tab: tab) { newTabId in
                            dismiss()
                            if let newTabId, !newTabId.isEmpty {
                                DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                                    onOpenTab?(newTabId)
                                }
                            }
                        }
                    }
                    .sheet(isPresented: $showMoveSheet) {
                        MoveTabSheet(tab: tab) { newTabId in
                            dismiss()
                            if let newTabId, !newTabId.isEmpty, newTabId != tab.id {
                                DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                                    onOpenTab?(newTabId)
                                }
                            }
                        }
                    }
                    .sheet(isPresented: $showReloginSheet) {
                        let accNum = tab.accountNumber ?? tab.sameAccount(in: client.accounts)?.accountNumber ?? 1
                        ReloginAccountSheet(
                            accountNumber: accNum,
                            tab: tab,
                            onSwitchToTerminal: {
                                dismiss()
                                DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                                    onSwitchToTerminal?()
                                }
                            }
                        )
                    }
                } else {
                    ContentUnavailableView(
                        "Tab Closed",
                        systemImage: "terminal",
                        description: Text("This tab is no longer open.")
                    )
                    .background(GodTermTheme.bg.ignoresSafeArea())
                }

                if let toast = client.toastMessage {
                    HStack(spacing: 6) {
                        Image(systemName: "checkmark.circle.fill")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(GodTermTheme.sage)
                        Text(toast)
                            .font(.footnote.weight(.medium))
                            .foregroundStyle(GodTermTheme.fg)
                            .lineLimit(2)
                    }
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background(GodTermTheme.surfaceElevated.shadow(.drop(color: .black.opacity(0.4), radius: 10, y: 4)), in: Capsule())
                    .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
                    .padding(.top, 8)
                    .padding(.horizontal, 16)
                    .transition(.move(edge: .top).combined(with: .opacity))
                    .accessibilityIdentifier("tabActionsToastBanner")
                }
            }
            .animation(.spring(response: 0.28, dampingFraction: 0.85), value: client.toastMessage)
            .navigationTitle("Tab Actions")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                        .fontWeight(.semibold)
                }
            }
        }
    }

    private func tabSummaryCard(_ tab: GodTermTab) -> some View {
        HStack(spacing: 12) {
            HarnessBadgeView(harness: tab.harness, boxSize: 38, cornerRadius: 11)

            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(tab.name)
                        .font(.headline)
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(1)
                    if tab.pinned {
                        Image(systemName: "pin.fill")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.sand)
                    }
                }
                Text([tab.displayAccountName(using: client.accounts), tab.folder].filter { !$0.isEmpty }.joined(separator: " · "))
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.dim)
                    .lineLimit(1)
            }

            Spacer(minLength: 4)

            let statusColor: Color = tab.needsAttention ? GodTermTheme.sand : (tab.isWorking ? GodTermTheme.sage : GodTermTheme.dim)
            HStack(spacing: 5) {
                Circle().fill(statusColor).frame(width: 6, height: 6)
                Text(tab.statusText)
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(statusColor)
            }
            .padding(.horizontal, 9)
            .padding(.vertical, 4)
            .background(statusColor.opacity(0.14), in: Capsule())
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func quickActionsGrid(_ tab: GodTermTab) -> some View {
        let canMove = !tab.otherUsableAccounts(from: client.accounts).isEmpty
        return HStack(spacing: 8) {
            quickPill(
                title: "Rename",
                icon: "pencil",
                tint: GodTermTheme.fg,
                id: "tabActionQuickRename"
            ) {
                renameDraft = tab.name
                showRenameAlert = true
            }

            quickPill(
                title: tab.pinned ? "Unpin" : "Pin",
                icon: tab.pinned ? "pin.slash" : "pin",
                tint: tab.pinned ? GodTermTheme.sand : GodTermTheme.fg,
                id: "tabActionQuickPin"
            ) {
                Task { await client.togglePin(tab: tab) }
            }

            quickPill(
                title: "Duplicate",
                icon: "doc.on.doc",
                tint: GodTermTheme.sage,
                id: "tabActionQuickDuplicate"
            ) {
                Haptics.light()
                showDuplicateSheet = true
            }

            quickPill(
                title: "Move",
                icon: "arrow.right.arrow.left",
                tint: canMove ? GodTermTheme.slate : GodTermTheme.faint,
                disabled: !canMove,
                id: "tabActionQuickMove"
            ) {
                Haptics.light()
                showMoveSheet = true
            }
        }
    }

    private func quickPill(
        title: String,
        icon: String,
        tint: Color,
        disabled: Bool = false,
        id: String,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            VStack(spacing: 6) {
                Image(systemName: icon)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(tint)
                Text(title)
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(disabled ? GodTermTheme.faint : GodTermTheme.fg)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 12)
            .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
            .opacity(disabled ? 0.5 : 1.0)
        }
        .buttonStyle(.plain)
        .disabled(disabled)
        .accessibilityIdentifier(id)
    }

    private func sessionSection(_ tab: GodTermTab) -> some View {
        let otherCount = tab.otherUsableAccounts(from: client.accounts).count
        let authStatus = client.isAuthExpired(for: tab)
        let showRelogin = authStatus.expired || ["claude", "grok"].contains(tab.harness.lowercased())
        let displayAccount = tab.displayAccountName(using: client.accounts)

        return actionGroup(title: "Session") {
            if showRelogin {
                actionRow(
                    icon: "person.badge.key.fill",
                    iconColor: authStatus.expired ? GodTermTheme.sand : GodTermTheme.slate,
                    title: "Re-login Account",
                    titleColor: authStatus.expired ? GodTermTheme.sand : GodTermTheme.fg,
                    subtitle: authStatus.expired
                        ? authStatus.message
                        : "Refresh sign-in for \(displayAccount)",
                    trailing: "chevron",
                    id: "tabActionReloginRow"
                ) {
                    Haptics.light()
                    showReloginSheet = true
                }

                Divider().overlay(GodTermTheme.borderSubtle).padding(.leading, 44)
            }

            actionRow(
                icon: "doc.on.doc",
                iconColor: GodTermTheme.sage,
                title: "Duplicate Session",
                subtitle: "Copy on \(displayAccount) or another account",
                trailing: "chevron",
                id: "tabActionDuplicateRow"
            ) {
                Haptics.light()
                showDuplicateSheet = true
            }

            Divider().overlay(GodTermTheme.borderSubtle).padding(.leading, 44)

            actionRow(
                icon: "arrow.right.arrow.left",
                iconColor: GodTermTheme.slate,
                title: "Move to Account",
                subtitle: otherCount > 0
                    ? "\(otherCount) other account\(otherCount == 1 ? "" : "s") available"
                    : "No other available accounts",
                trailing: "chevron",
                disabled: otherCount == 0,
                id: "tabActionMoveRow"
            ) {
                Haptics.light()
                showMoveSheet = true
            }

            Divider().overlay(GodTermTheme.borderSubtle).padding(.leading, 44)

            actionRow(
                icon: "arrow.clockwise",
                iconColor: GodTermTheme.fg,
                title: "Reload Tab",
                subtitle: tab.isWorking ? "Stops current work and resumes here" : "Restart CLI and resume conversation",
                isBusy: busyAction == "reload",
                id: "tabActionReloadRow"
            ) {
                if tab.isWorking {
                    showReloadConfirm = true
                } else {
                    performReload(tab)
                }
            }

            Divider().overlay(GodTermTheme.borderSubtle).padding(.leading, 44)

            actionRow(
                icon: "arrow.counterclockwise.circle",
                iconColor: GodTermTheme.fg,
                title: "Reopen Tab",
                subtitle: "Start tab again and resume its session",
                isBusy: busyAction == "reopen",
                id: "tabActionReopenRow"
            ) {
                Task {
                    busyAction = "reopen"
                    let reopenedId = await client.reopenTab(tab)
                    busyAction = nil
                    if let reopenedId, reopenedId != tab.id {
                        dismiss()
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
                            onOpenTab?(reopenedId)
                        }
                    }
                }
            }
        }
    }

    private func sendKeysSection(_ tab: GodTermTab) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Send Keys")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .padding(.horizontal, 4)

            HStack(spacing: 10) {
                Button {
                    Task {
                        busyAction = "escape"
                        _ = await client.pressKey("escape", in: tab)
                        busyAction = nil
                    }
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "stop.circle.fill")
                            .font(.subheadline)
                            .foregroundStyle(GodTermTheme.sand)
                        Text("Esc (Interrupt)")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(GodTermTheme.fg)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.sand.opacity(0.32), lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("tabActionEscButton")

                Button {
                    Task {
                        busyAction = "ctrl_c"
                        _ = await client.pressKey("ctrl_c", in: tab)
                        busyAction = nil
                    }
                } label: {
                    HStack(spacing: 8) {
                        Image(systemName: "bolt.slash.circle.fill")
                            .font(.subheadline)
                            .foregroundStyle(GodTermTheme.coral)
                        Text("Ctrl-C")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(GodTermTheme.fg)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.coral.opacity(0.32), lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("tabActionCtrlCButton")
            }
        }
    }

    private func copySection(_ tab: GodTermTab) -> some View {
        actionGroup(title: "Copy") {
            actionRow(
                icon: "folder",
                iconColor: GodTermTheme.slate,
                title: "Copy Folder Path",
                subtitle: tab.folder,
                trailingIcon: "doc.on.clipboard",
                id: "tabActionCopyFolderRow"
            ) {
                client.copyFolderPath(of: tab)
            }

            if let shortId = tab.shortSessionId {
                Divider().overlay(GodTermTheme.borderSubtle).padding(.leading, 44)
                actionRow(
                    icon: "number.square",
                    iconColor: GodTermTheme.mauve,
                    title: "Copy Session ID",
                    subtitle: shortId,
                    trailingIcon: "doc.on.clipboard",
                    id: "tabActionCopySessionRow"
                ) {
                    client.copySessionId(of: tab)
                }
            }
        }
    }

    private func dangerSection(_ tab: GodTermTab) -> some View {
        actionGroup(title: "Close") {
            actionRow(
                icon: "archivebox",
                iconColor: GodTermTheme.sand,
                title: "Archive Tab",
                subtitle: "Stop session and keep under Archived",
                isBusy: busyAction == "archive",
                id: "tabActionArchiveRow"
            ) {
                Task {
                    busyAction = "archive"
                    let res = await client.archiveTab(tab, force: false)
                    busyAction = nil
                    if res.needsForce {
                        forceArchiveReason = res.error ?? "This tab is working. Archiving stops what it is doing."
                        showForceArchiveAlert = true
                    } else if res.ok {
                        dismiss()
                        onTabRemoved?()
                    }
                }
            }

            Divider().overlay(GodTermTheme.borderSubtle).padding(.leading, 44)

            actionRow(
                icon: "xmark.circle",
                iconColor: GodTermTheme.coral,
                title: "Close Tab",
                titleColor: GodTermTheme.coral,
                subtitle: tab.pinned ? "Pinned tab — asks confirmation before closing" : "Remove tab from active workspace",
                isBusy: busyAction == "close",
                id: "tabActionCloseRow"
            ) {
                if tab.pinned {
                    showCloseConfirm = true
                } else {
                    Task {
                        busyAction = "close"
                        await client.closeTab(tab)
                        busyAction = nil
                        dismiss()
                        onTabRemoved?()
                    }
                }
            }
        }
    }

    private func performReload(_ tab: GodTermTab) {
        Task {
            busyAction = "reload"
            _ = await client.reloadTab(tab)
            busyAction = nil
        }
    }

    private func actionGroup<Content: View>(title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .padding(.horizontal, 4)

            VStack(spacing: 0) {
                content()
            }
            .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
        }
    }

    private func actionRow(
        icon: String,
        iconColor: Color,
        title: String,
        titleColor: Color = GodTermTheme.fg,
        subtitle: String,
        trailing: String? = nil,
        trailingIcon: String? = nil,
        disabled: Bool = false,
        isBusy: Bool = false,
        id: String,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: icon)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(disabled ? GodTermTheme.faint : iconColor)
                    .frame(width: 24)

                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(disabled ? GodTermTheme.faint : titleColor)
                    Text(subtitle)
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.dim)
                        .lineLimit(1)
                }

                Spacer(minLength: 4)

                if isBusy {
                    ProgressView()
                        .scaleEffect(0.8)
                        .tint(GodTermTheme.sage)
                } else if trailing == "chevron" {
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(GodTermTheme.faint)
                } else if let trailingIcon {
                    Image(systemName: trailingIcon)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(GodTermTheme.dim)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .contentShape(Rectangle())
            .opacity(disabled ? 0.55 : 1.0)
        }
        .buttonStyle(.plain)
        .disabled(disabled || isBusy)
        .accessibilityIdentifier(id)
    }
}

// MARK: - Duplicate Session Sheet

struct DuplicateTabSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss

    let tab: GodTermTab
    var onDuplicated: ((String?) -> Void)? = nil

    @State private var sessionName: String
    /// `nil` means explicitly "Same account" (resolved to `tab.accountNumber`)
    @State private var selectedAccountNumber: Int? = nil
    @State private var isDuplicating = false

    init(tab: GodTermTab, onDuplicated: ((String?) -> Void)? = nil) {
        self.tab = tab
        self.onDuplicated = onDuplicated
        _sessionName = State(initialValue: tab.defaultDuplicateName)
    }

    private var currentAccount: GodTermAccount? {
        tab.sameAccount(in: client.accounts)
    }

    private var otherAccounts: [GodTermAccount] {
        tab.otherUsableAccounts(from: client.accounts)
    }

    private var isSameAccountSelected: Bool {
        selectedAccountNumber == nil || selectedAccountNumber == tab.accountNumber
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    sourceBanner
                    sessionNameSection
                    destinationAccountSection
                    duplicatePrimaryButton
                }
                .padding(16)
                .contentShape(Rectangle())
                .onTapGesture { dismissKeyboard() }
            }
            .scrollDismissesKeyboard(.interactively)
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Duplicate Session")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button {
                        performDuplicate()
                    } label: {
                        if isDuplicating {
                            ProgressView().tint(GodTermTheme.sage)
                        } else {
                            Text("Duplicate")
                                .font(.subheadline.weight(.bold))
                        }
                    }
                    .disabled(isDuplicating)
                }
            }
        }
    }

    private var sourceBanner: some View {
        HStack(spacing: 10) {
            HarnessBadgeView(harness: tab.harness, boxSize: 30, cornerRadius: 8)
            VStack(alignment: .leading, spacing: 2) {
                Text("Duplicating \"\(tab.name)\"")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(1)
                Text("\(tab.displayAccountName(using: client.accounts)) · \(tab.folder)")
                    .font(.caption2)
                    .foregroundStyle(GodTermTheme.dim)
                    .lineLimit(1)
            }
            Spacer(minLength: 4)
        }
        .padding(12)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private var sessionNameSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Session Name")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            HStack(spacing: 8) {
                TextField("Session name", text: $sessionName)
                    .font(.subheadline)
                    .foregroundStyle(GodTermTheme.fg)
                    .accessibilityIdentifier("duplicateSessionNameField")

                if !sessionName.isEmpty {
                    Button {
                        sessionName = ""
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.subheadline)
                            .foregroundStyle(GodTermTheme.faint)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Clear session name")
                }
            }
            .padding(12)
            .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
        }
    }

    private var destinationAccountSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Destination Account")
                .font(.caption.weight(.bold))
                .textCase(.uppercase)
                .foregroundStyle(GodTermTheme.faint)

            // Prominent Same Account option at the top
            Button {
                Haptics.light()
                selectedAccountNumber = nil
            } label: {
                HStack(spacing: 10) {
                    HarnessBadgeView(harness: tab.harness, boxSize: 28, cornerRadius: 8)

                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            Text("Same account (\(tab.displayAccountName(using: client.accounts)))")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(GodTermTheme.fg)
                                .lineLimit(1)
                        }
                        let sameSubtitle = [currentAccount?.displaySubtitle, GodTermTheme.harnessDisplayName(tab.harness), "Keep on current account"]
                            .compactMap { $0 }
                            .joined(separator: " · ")
                        Text(sameSubtitle)
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.dim)
                            .lineLimit(1)
                    }

                    Spacer(minLength: 4)

                    if let left = currentAccount?.bestLeftPct {
                        VStack(alignment: .trailing, spacing: 3) {
                            Text("\(left)% left")
                                .font(.caption2.monospacedDigit().weight(.semibold))
                                .foregroundStyle(GodTermTheme.quotaColor(leftPct: left))
                            QuotaMeterBar(leftPct: left, width: 48, height: 4)
                        }
                    }

                    Image(systemName: isSameAccountSelected ? "checkmark.circle.fill" : "circle")
                        .foregroundStyle(isSameAccountSelected ? GodTermTheme.sage : GodTermTheme.faint)
                }
                .padding(12)
                .background(
                    isSameAccountSelected ? GodTermTheme.sage.opacity(0.14) : GodTermTheme.surface,
                    in: RoundedRectangle(cornerRadius: 14, style: .continuous)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .stroke(isSameAccountSelected ? GodTermTheme.sage.opacity(0.6) : GodTermTheme.border, lineWidth: 1.2)
                )
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("duplicateSameAccountButton")

            if !otherAccounts.isEmpty {
                Text("Other Accounts")
                    .font(.caption2.weight(.bold))
                    .textCase(.uppercase)
                    .foregroundStyle(GodTermTheme.faint)
                    .padding(.top, 4)

                VStack(spacing: 8) {
                    ForEach(otherAccounts) { acc in
                        let active = selectedAccountNumber == acc.accountNumber
                        let crossProvider = acc.harness.lowercased() != tab.harness.lowercased()
                        AccountPickerRow(
                            account: acc,
                            isSelected: active,
                            subtitleOverride: crossProvider
                                ? "\(GodTermTheme.harnessDisplayName(acc.harness)) · Cross-provider handoff"
                                : GodTermTheme.harnessDisplayName(acc.harness),
                            accessibilityId: "duplicateAccount_\(acc.accountNumber)"
                        ) {
                            Haptics.light()
                            selectedAccountNumber = acc.accountNumber
                        }
                    }
                }
            }
        }
    }

    private var duplicatePrimaryButton: some View {
        Button {
            performDuplicate()
        } label: {
            HStack(spacing: 8) {
                if isDuplicating {
                    ProgressView().tint(GodTermTheme.bg)
                } else {
                    Image(systemName: "doc.on.doc.fill")
                }
                Text(isDuplicating ? "Duplicating…" : "Duplicate Session")
                    .font(.headline)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 14)
            .foregroundStyle(GodTermTheme.bg)
            .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .buttonStyle(.plain)
        .disabled(isDuplicating)
        .accessibilityIdentifier("duplicateConfirmButton")
    }

    private func performDuplicate() {
        guard !isDuplicating else { return }
        isDuplicating = true
        let targetAccount = selectedAccountNumber ?? tab.accountNumber
        let chosenName = sessionName.trimmingCharacters(in: .whitespacesAndNewlines)
        Task {
            let newId = await client.duplicateTab(
                tab,
                toAccount: targetAccount,
                name: chosenName.isEmpty ? nil : chosenName
            )
            isDuplicating = false
            dismiss()
            onDuplicated?(newId)
        }
    }
}

// MARK: - Move to Account Sheet

struct MoveTabSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss

    let tab: GodTermTab
    var onMoved: ((String?) -> Void)? = nil

    @State private var selectedAccountNumber: Int? = nil
    @State private var isMoving = false
    @State private var busyWaitingWhy: String? = nil
    @State private var pendingMoveNowAccount: Int? = nil

    private var otherAccounts: [GodTermAccount] {
        tab.otherUsableAccounts(from: client.accounts)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    HStack(spacing: 10) {
                        HarnessBadgeView(harness: tab.harness, boxSize: 30, cornerRadius: 8)
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Moving \"\(tab.name)\"")
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(GodTermTheme.fg)
                                .lineLimit(1)
                            Text("Currently on \(tab.displayAccountName(using: client.accounts)) · \(GodTermTheme.harnessDisplayName(tab.harness))")
                                .font(.caption2)
                                .foregroundStyle(GodTermTheme.dim)
                                .lineLimit(1)
                        }
                        Spacer(minLength: 4)
                    }
                    .padding(12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))

                    if otherAccounts.isEmpty {
                        ContentUnavailableView(
                            "No Other Accounts",
                            systemImage: "person.2.slash",
                            description: Text("Add or sign in to another account on your Mac to move tabs.")
                        )
                        .padding(.vertical, 24)
                    } else {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("Choose Destination Account")
                                .font(.caption.weight(.bold))
                                .textCase(.uppercase)
                                .foregroundStyle(GodTermTheme.faint)

                            VStack(spacing: 8) {
                                ForEach(otherAccounts) { acc in
                                    let active = selectedAccountNumber == acc.accountNumber
                                    let crossProvider = acc.harness.lowercased() != tab.harness.lowercased()
                                    AccountPickerRow(
                                        account: acc,
                                        isSelected: active,
                                        subtitleOverride: crossProvider
                                            ? "\(GodTermTheme.harnessDisplayName(acc.harness)) · Cross-provider handoff"
                                            : GodTermTheme.harnessDisplayName(acc.harness),
                                        accessibilityId: "moveAccount_\(acc.accountNumber)"
                                    ) {
                                        Haptics.light()
                                        selectedAccountNumber = acc.accountNumber
                                    }
                                }
                            }
                        }

                        Button {
                            performMove()
                        } label: {
                            HStack(spacing: 8) {
                                if isMoving {
                                    ProgressView().tint(GodTermTheme.bg)
                                } else {
                                    Image(systemName: "arrow.right.arrow.left")
                                }
                                Text(isMoving ? "Moving…" : "Move Tab")
                                    .font(.headline)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 14)
                            .foregroundStyle(GodTermTheme.bg)
                            .background(
                                selectedAccountNumber != nil ? GodTermTheme.sage : GodTermTheme.faint,
                                in: RoundedRectangle(cornerRadius: 14, style: .continuous)
                            )
                        }
                        .buttonStyle(.plain)
                        .disabled(selectedAccountNumber == nil || isMoving)
                        .accessibilityIdentifier("moveConfirmButton")
                    }
                }
                .padding(16)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Move to Account")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
            .onAppear {
                if selectedAccountNumber == nil {
                    selectedAccountNumber = otherAccounts.first?.accountNumber
                }
            }
            .alert("Tab Is Busy", isPresented: Binding(
                get: { busyWaitingWhy != nil },
                set: { if !$0 { busyWaitingWhy = nil } }
            )) {
                Button("Move Now", role: .destructive) {
                    if let targetAcc = pendingMoveNowAccount {
                        Task {
                            isMoving = true
                            let newId = await client.moveTabNow(tab, toAccount: targetAcc)
                            isMoving = false
                            dismiss()
                            onMoved?(newId)
                        }
                    }
                }
                Button("Wait Until Idle", role: .cancel) {
                    dismiss()
                }
            } message: {
                Text("This tab is currently \(busyWaitingWhy ?? "busy"). It has been queued to move when idle, or you can interrupt and move it now.")
            }
        }
    }

    private func performMove() {
        guard let targetAcc = selectedAccountNumber, !isMoving else { return }
        isMoving = true
        Task {
            let res = await client.moveTab(tab, toAccount: targetAcc)
            isMoving = false
            if let why = res.waitingWhy {
                pendingMoveNowAccount = targetAcc
                busyWaitingWhy = why
                return
            }
            if res.ok {
                dismiss()
                onMoved?(res.newTabId)
            }
        }
    }
}

// MARK: - Reusable Account Picker Row

private struct AccountPickerRow: View {
    let account: GodTermAccount
    let isSelected: Bool
    let subtitleOverride: String?
    let accessibilityId: String
    let onTap: () -> Void

    var body: some View {
        Button(action: onTap) {
            HStack(spacing: 10) {
                HarnessBadgeView(harness: account.harness, boxSize: 28, cornerRadius: 8)

                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Text(account.displayTitle)
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(GodTermTheme.fg)
                            .lineLimit(1)
                        if account.recommended {
                            Text("Best")
                                .font(.caption2.weight(.bold))
                                .foregroundStyle(GodTermTheme.sage)
                                .padding(.horizontal, 6)
                                .padding(.vertical, 1)
                                .background(GodTermTheme.sage.opacity(0.16), in: Capsule())
                        }
                    }
                    let rowSubtitle = [account.displaySubtitle, subtitleOverride ?? GodTermTheme.harnessDisplayName(account.harness)]
                        .compactMap { $0 }
                        .joined(separator: " · ")
                    Text(rowSubtitle)
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.dim)
                        .lineLimit(1)
                }

                Spacer(minLength: 4)

                if let left = account.bestLeftPct {
                    VStack(alignment: .trailing, spacing: 3) {
                        Text("\(left)% left")
                            .font(.caption2.monospacedDigit().weight(.semibold))
                            .foregroundStyle(GodTermTheme.quotaColor(leftPct: left))
                        QuotaMeterBar(leftPct: left, width: 48, height: 4)
                    }
                } else if account.isUsable {
                    Text("Ready")
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(GodTermTheme.sage)
                }

                Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(isSelected ? GodTermTheme.sage : GodTermTheme.faint)
            }
            .padding(12)
            .background(
                isSelected ? GodTermTheme.sage.opacity(0.12) : GodTermTheme.surface,
                in: RoundedRectangle(cornerRadius: 14, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .stroke(isSelected ? GodTermTheme.sage.opacity(0.55) : GodTermTheme.border, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier(accessibilityId)
    }
}
