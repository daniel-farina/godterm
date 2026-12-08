import PhotosUI
import SwiftUI
import UIKit
import WebKit

private struct UploadedImageAttachment: Identifiable {
    let id = UUID()
    let thumbnail: UIImage
    let macPath: String
}

private struct ChatImageGalleryPresentation: Identifiable {
    let id = UUID()
    let initialImagePath: String?
}

struct TabWorkspaceView: View {
    @EnvironmentObject private var client: GodTermClient
    @EnvironmentObject private var voice: VoiceManager
    @Environment(\.dismiss) private var dismiss
    @Environment(\.horizontalSizeClass) private var sizeClass
    let tabId: String

    @State private var activeTabId: String
    @State private var lastKnownTabMeta: (name: String, folder: String, harness: String)? = nil
    @State private var mode: WorkspaceMode = .chat
    @State private var draft: String = ""
    @State private var isLoadingTranscript = false
    @State private var isSending = false
    @State private var isUploadingImage = false
    @State private var selectedPhotos: [PhotosPickerItem] = []
    @State private var attachments: [UploadedImageAttachment] = []
    @State private var dictationBaseDraft: String = ""
    @State private var isDictatingHere = false

    @State private var showGitSheet = false
    @State private var showQwenOptionsSheet = false
    @State private var showLocalModelsSheet = false
    @State private var showTabActionsSheet = false
    @State private var showDuplicateSheet = false
    @State private var showMoveSheet = false
    @State private var showReloginSheet = false
    @State private var galleryPresentation: ChatImageGalleryPresentation? = nil
    @State private var showReloadConfirm = false
    @State private var showCloseConfirm = false
    @State private var showQuickKeys = false
    @State private var showSlashCommands = false
    @State private var showLiveTerminalPeek = false
    @State private var isNearBottom = true
    @State private var hasUnreadOutput = false
    @State private var showPhotoPicker = false
    @State private var showRenameAlert = false
    @State private var renameDraft = ""
    @State private var showForceArchiveAlert = false
    @State private var forceArchiveReason = ""
    @State private var didApplyLaunchMode = false
    @State private var didInitialBottomScroll = false
    @State private var scrollBottomNonce: Int = 0
    @State private var toggleShellNonce: Int = 0

    @FocusState private var composerFocused: Bool

    init(tabId: String) {
        self.tabId = tabId
        _activeTabId = State(initialValue: tabId)
    }

    enum WorkspaceMode: String, CaseIterable {
        case chat = "Chat"
        case terminal = "Terminal"
    }

    private var tab: GodTermTab? {
        client.tabs.first(where: { $0.id == activeTabId })
    }

    private var turns: [TranscriptTurn] {
        client.transcripts[activeTabId] ?? []
    }

    private var tabApprovals: [GodTermApproval] {
        guard let tab else { return [] }
        return client.approvals.filter { $0.matches(tabUid: tab.uid) }
    }

    private var inlineSessionImages: [GodTermChatImage] {
        var list: [GodTermChatImage] = []
        var seen = Set<String>()
        for turn in turns {
            for img in turn.resolvedUserImages where seen.insert(img.path).inserted {
                list.append(img)
            }
            for img in turn.resolvedAssistantImages where seen.insert(img.path).inserted {
                list.append(img)
            }
        }
        return list
    }

    private func dismissComposerKeyboard() {
        if composerFocused {
            composerFocused = false
        }
        dismissKeyboard()
    }

    private func openImageGallery(initialPath: String? = nil) {
        dismissComposerKeyboard()
        Haptics.light()
        galleryPresentation = ChatImageGalleryPresentation(initialImagePath: initialPath)
    }

    private var canSend: Bool {
        (!draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !attachments.isEmpty) && !isSending
    }

    var body: some View {
        VStack(spacing: 0) {
            if let tab {
                floatingGlassHeader(tab: tab)

                if mode == .chat {
                    chatStreamView(tab: tab)
                    let authStatus = client.isAuthExpired(for: tab, turns: turns)
                    if authStatus.expired {
                        authExpiredBanner(tab: tab, message: authStatus.message)
                            .transition(.move(edge: .bottom).combined(with: .opacity))
                    }
                    zeroLagComposerBar(tab: tab)
                } else {
                    terminalView(tab: tab)
                }
            } else {
                ContentUnavailableView("Tab Closed", systemImage: "terminal", description: Text("This tab is no longer open on your Mac."))
            }
        }
        .background(GodTermTheme.bg.ignoresSafeArea())
        .toolbar(.hidden, for: .navigationBar)
        .toolbar(.hidden, for: .tabBar)
        .photosPicker(isPresented: $showPhotoPicker, selection: $selectedPhotos, maxSelectionCount: 4, matching: .images)
        .sheet(isPresented: $showGitSheet) {
            if let tab {
                GitStatusSheet(tab: tab)
            }
        }
        .sheet(isPresented: $showQwenOptionsSheet) {
            Qwen4OptionsSheet()
        }
        .sheet(isPresented: $showLocalModelsSheet) {
            LocalModelsSheet()
        }
        .sheet(isPresented: $showTabActionsSheet) {
            TabActionsSheet(
                tabId: activeTabId,
                onOpenTab: { newId in
                    switchActiveTab(to: newId)
                },
                onTabRemoved: {
                    dismiss()
                },
                onSwitchToTerminal: {
                    mode = .terminal
                }
            )
        }
        .sheet(isPresented: $showReloginSheet) {
            if let tab {
                let accNum = tab.accountNumber ?? tab.sameAccount(in: client.accounts)?.accountNumber ?? 1
                ReloginAccountSheet(
                    accountNumber: accNum,
                    tab: tab,
                    onSwitchToTerminal: {
                        mode = .terminal
                    }
                )
            }
        }
        .sheet(isPresented: $showDuplicateSheet) {
            if let tab {
                DuplicateTabSheet(tab: tab) { newId in
                    if let newId, !newId.isEmpty {
                        switchActiveTab(to: newId)
                    }
                }
            }
        }
        .sheet(isPresented: $showMoveSheet) {
            if let tab {
                MoveTabSheet(tab: tab) { newId in
                    if let newId, !newId.isEmpty, newId != activeTabId {
                        switchActiveTab(to: newId)
                    }
                }
            }
        }
        .sheet(item: $galleryPresentation) { presentation in
            ChatImageGallerySheet(
                tabId: activeTabId,
                tabName: tab?.name ?? "Session",
                initialInlineImages: inlineSessionImages,
                initialSelectedPath: presentation.initialImagePath
            )
        }
        .alert("Rename Tab", isPresented: $showRenameAlert) {
            TextField("Tab name", text: $renameDraft)
            Button("Save") {
                if let tab {
                    Task { await client.renameTab(tab, to: renameDraft) }
                }
            }
            Button("Cancel", role: .cancel) {}
        }
        .alert("Reload Working Tab?", isPresented: $showReloadConfirm) {
            Button("Reload Tab", role: .destructive) {
                if let tab {
                    Task { _ = await client.reloadTab(tab) }
                }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This tab is currently working. Reloading stops its current turn and restarts the session here.")
        }
        .alert("Close Pinned Tab?", isPresented: $showCloseConfirm) {
            Button("Close Tab", role: .destructive) {
                if let tab {
                    Task {
                        await client.closeTab(tab)
                        dismiss()
                    }
                }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("\"\(tab?.name ?? "This tab")\" is pinned. Are you sure you want to close it?")
        }
        .alert("Archive Working Tab?", isPresented: $showForceArchiveAlert) {
            Button("Archive Anyway", role: .destructive) {
                if let tab {
                    Task {
                        let res = await client.archiveTab(tab, force: true)
                        if res.ok { dismiss() }
                    }
                }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(forceArchiveReason)
        }
        .onAppear {
            client.activeWorkspaceTabId = activeTabId
        }
        .onChange(of: client.status) { _, newStatus in
            if newStatus == .connected, mode == .chat {
                Task { await reloadTranscript(showSpinner: turns.isEmpty) }
            }
        }
        .onChange(of: mode) { _, _ in
            dismissComposerKeyboard()
        }
        .task(id: "\(activeTabId)-\(mode.rawValue)") {
            client.activeWorkspaceTabId = activeTabId
            didInitialBottomScroll = false
            if !didApplyLaunchMode {
                didApplyLaunchMode = true
                if ProcessInfo.processInfo.arguments.contains("-terminal") || client.pendingOpenMode == "terminal" {
                    mode = .terminal
                    client.pendingOpenMode = nil
                }
                if ProcessInfo.processInfo.arguments.contains("-open-git") {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                        showGitSheet = true
                    }
                }
                if ProcessInfo.processInfo.arguments.contains("-openQwenOptions") || client.pendingOpenQwenOptions {
                    client.pendingOpenQwenOptions = false
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) {
                        showQwenOptionsSheet = true
                    }
                }
                if ProcessInfo.processInfo.arguments.contains("-open-tab-actions") {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) {
                        showTabActionsSheet = true
                    }
                }
                if ProcessInfo.processInfo.arguments.contains("-open-duplicate") {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) {
                        showDuplicateSheet = true
                    }
                }
            }
            loadDraft()
            if tab?.isQwen == true && client.qwen4Options == nil {
                Task { await client.fetchQwen4Options() }
            }
            guard mode == .chat else { return }
            await reloadTranscript(showSpinner: turns.isEmpty)
            // Live auto-refresh loop: 1.8s when waiting on interactive prompt, 2.5s when working/approval, 6s when idle
            while !Task.isCancelled {
                let hasInteractive = client.interactivePrompts[activeTabId] != nil
                let fast = (tab?.isWorking == true) || (tab?.needsAttention == true)
                let delayNs: UInt64 = hasInteractive ? 1_800_000_000 : (fast ? 2_500_000_000 : 6_000_000_000)
                try? await Task.sleep(nanoseconds: delayNs)
                guard !Task.isCancelled, mode == .chat else { break }
                if client.status == .connected, let currentTab = tab {
                    await client.fetchTranscript(for: currentTab)
                }
            }
        }
        .onDisappear {
            if isDictatingHere {
                voice.stopListening(commit: true)
                isDictatingHere = false
            }
            if client.activeWorkspaceTabId == activeTabId {
                client.activeWorkspaceTabId = nil
            }
            client.trimTranscriptMemory(keepingActive: client.activeWorkspaceTabId)
        }
        .onChange(of: client.tabs) { _, newTabs in
            if let live = newTabs.first(where: { $0.id == activeTabId }) {
                lastKnownTabMeta = (live.name, live.folder, live.harness)
            } else if let meta = lastKnownTabMeta,
                      let rebound = newTabs.first(where: { $0.name == meta.name && $0.folder == meta.folder && $0.harness == meta.harness })
                        ?? newTabs.first(where: { $0.name == meta.name && $0.harness == meta.harness }) {
                activeTabId = rebound.id
                client.activeWorkspaceTabId = rebound.id
                Task { await client.fetchTranscript(for: rebound) }
            }
        }
        .onChange(of: draft) { _, newValue in
            UserDefaults.standard.set(newValue, forKey: "godterm.draft.\(activeTabId)")
        }
        .onChange(of: selectedPhotos) { _, items in
            guard !items.isEmpty, let tab else { return }
            selectedPhotos = []
            Task { await handlePickedPhotos(items, for: tab) }
        }
    }

    private func switchActiveTab(to newId: String) {
        dismissComposerKeyboard()
        Haptics.light()
        activeTabId = newId
        client.activeWorkspaceTabId = newId
        showLiveTerminalPeek = false
        isNearBottom = true
        hasUnreadOutput = false
    }

    private func shortModelSubtitle(for tab: GodTermTab) -> String {
        if tab.isQwen, let opts = client.qwen4Options {
            return opts.loopDepth > 1 ? "Qwen4 \(opts.loopBadge)" : "Qwen4"
        }
        let m = tab.model.trimmingCharacters(in: .whitespacesAndNewlines)
        if !m.isEmpty {
            return m
                .replacingOccurrences(of: "claude-", with: "")
                .replacingOccurrences(of: "Qwen4-35B-A3B-", with: "Qwen4 ")
        }
        return GodTermTheme.harnessDisplayName(tab.harness)
    }

    private func floatingGlassHeader(tab: GodTermTab) -> some View {
        HStack(spacing: 12) {
            if sizeClass != .regular {
                // Left circular Liquid-Glass back button (compact iPhone navigation)
                Button {
                    Haptics.light()
                    dismiss()
                } label: {
                    Image(systemName: "chevron.left")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(GodTermTheme.fg)
                        .frame(width: 42, height: 42)
                        .background(GodTermTheme.glassFill, in: Circle())
                        .overlay(Circle().stroke(GodTermTheme.border, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Back to Tabs")
            }

            // Center-left: Tab title + muted model/harness dropdown
            Menu {
                Section("View Mode") {
                    Button {
                        Haptics.light()
                        mode = .chat
                    } label: {
                        Label("Reader Chat", systemImage: mode == .chat ? "checkmark" : "bubble.left")
                    }
                    Button {
                        Haptics.light()
                        mode = .terminal
                    } label: {
                        Label("Live Terminal", systemImage: mode == .terminal ? "checkmark" : "terminal")
                    }
                }

                if tab.isQwen {
                    Section("Local MLX / oMLX") {
                        Button {
                            showQwenOptionsSheet = true
                        } label: {
                            Label("Qwen4 Options (\(client.qwen4Options?.loopBadge ?? "T=1"))", systemImage: "cpu")
                        }
                        Button {
                            showLocalModelsSheet = true
                        } label: {
                            Label("Manage Local Models", systemImage: "square.stack.3d.up.fill")
                        }
                    }
                } else {
                    let models = HarnessModelCatalog.options(for: tab.harness)
                    if !models.isEmpty {
                        Menu {
                            ForEach(models) { opt in
                                Button {
                                    Task { await client.setTabModel(tab, model: opt.id) }
                                } label: {
                                    let isCur = tab.model.lowercased().contains(opt.id.lowercased())
                                    Label("\(opt.label) — \(opt.subtitle)", systemImage: isCur ? "checkmark" : "sparkles")
                                }
                            }
                        } label: {
                            Label("Switch Model", systemImage: "slider.horizontal.3")
                        }
                    }
                }

                Section("\(tab.displayAccountName(using: client.accounts)) · \(tab.folder)") {
                    Button {
                        showGitSheet = true
                    } label: {
                        Label(
                            tab.gitFacts.map { "Git: \($0.branch)\($0.dirty > 0 ? " (+\($0.dirty))" : "")" } ?? "Git Status",
                            systemImage: "arrow.triangle.branch"
                        )
                    }
                }

                let siblingTabs = client.tabs
                    .filter { $0.id != tab.id && !$0.isEmptyTab }
                    .sorted { lhs, rhs in
                        if lhs.stateSortRank != rhs.stateSortRank { return lhs.stateSortRank < rhs.stateSortRank }
                        return lhs.activeAt > rhs.activeAt
                    }
                    .prefix(6)
                if !siblingTabs.isEmpty {
                    Section("Switch Tab") {
                        ForEach(Array(siblingTabs)) { other in
                            Button {
                                Haptics.light()
                                activeTabId = other.id
                                showLiveTerminalPeek = false
                                isNearBottom = true
                                hasUnreadOutput = false
                            } label: {
                                Label(
                                    "\(other.name) (\(other.statusText))",
                                    systemImage: other.isWorking ? "bolt.fill" : (other.needsAttention ? "exclamationmark.circle.fill" : "terminal")
                                )
                            }
                        }
                    }
                }
            } label: {
                HStack(spacing: 6) {
                    Text(tab.name)
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(1)
                    Text(shortModelSubtitle(for: tab))
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(tab.isQwen && (client.qwen4Options?.loopDepth ?? 1) > 1 ? GodTermTheme.mauve : GodTermTheme.dim)
                        .lineLimit(1)
                        .fixedSize(horizontal: true, vertical: false)
                    Image(systemName: "chevron.down")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(GodTermTheme.dim)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("workspaceHeaderMenu")

            Spacer(minLength: 4)

            // Right fused Liquid-Glass capsule (Session Images + Terminal/Chat switch + More menu)
            HStack(spacing: 0) {
                Button {
                    openImageGallery(initialPath: nil)
                } label: {
                    Image(systemName: "photo.on.rectangle.angled")
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(GodTermTheme.fg)
                        .frame(width: 40, height: 42)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Session Images")
                .accessibilityIdentifier("openImageGalleryButton")

                if mode == .terminal {
                    Button {
                        dismissComposerKeyboard()
                        Haptics.light()
                        toggleShellNonce &+= 1
                    } label: {
                        Image(systemName: "rectangle.bottomhalf.inset.filled")
                            .font(.system(size: 15, weight: .medium))
                            .foregroundStyle(GodTermTheme.fg)
                            .frame(width: 42, height: 42)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Toggle Shared Shell")
                } else {
                    Button {
                        dismissComposerKeyboard()
                        Haptics.light()
                        mode = .terminal
                    } label: {
                        Image(systemName: "terminal")
                            .font(.system(size: 15, weight: .medium))
                            .foregroundStyle(GodTermTheme.fg)
                            .frame(width: 42, height: 42)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Switch to Live Terminal")
                    .accessibilityIdentifier("switchToTerminalButton")
                }

                Menu {
                    Button {
                        Haptics.light()
                        showTabActionsSheet = true
                    } label: {
                        Label("All Tab Actions…", systemImage: "slider.horizontal.3")
                    }

                    Divider()

                    Section("Workspace") {
                        Button {
                            Haptics.light()
                            mode = (mode == .chat ? .terminal : .chat)
                        } label: {
                            Label(mode == .chat ? "Open Live Terminal" : "Back to Clean Chat", systemImage: mode == .chat ? "terminal" : "bubble.left")
                        }

                        Button {
                            Haptics.light()
                            scrollBottomNonce &+= 1
                        } label: {
                            Label("Scroll to Bottom", systemImage: "arrow.down.to.line.compact")
                        }

                        if tab.isQwen {
                            Button {
                                showQwenOptionsSheet = true
                            } label: {
                                Label("Qwen4 MLX Options", systemImage: "cpu")
                            }
                        }

                        Button {
                            Task { await reloadTranscript() }
                        } label: {
                            Label("Refresh Transcript", systemImage: "arrow.clockwise")
                        }

                        Button {
                            openImageGallery(initialPath: nil)
                        } label: {
                            Label("Shared Images Gallery", systemImage: "photo.on.rectangle.angled")
                        }

                        Button {
                            dismissComposerKeyboard()
                            showGitSheet = true
                        } label: {
                            Label("Git Status & Changes", systemImage: "arrow.triangle.branch")
                        }
                    }

                    Section("Tab & Session") {
                        let isExpiredHere = client.isAuthExpired(for: tab, turns: turns).expired
                        if isExpiredHere || ["claude", "grok"].contains(tab.harness.lowercased()) {
                            Button {
                                Haptics.light()
                                showReloginSheet = true
                            } label: {
                                Label("Re-login Account", systemImage: "person.badge.key.fill")
                            }
                        }

                        Button {
                            renameDraft = tab.name
                            showRenameAlert = true
                        } label: {
                            Label("Rename Tab", systemImage: "pencil")
                        }

                        Button {
                            Task { await client.togglePin(tab: tab) }
                        } label: {
                            Label(tab.pinned ? "Unpin Tab" : "Pin Tab", systemImage: tab.pinned ? "pin.slash" : "pin")
                        }

                        Button {
                            Haptics.light()
                            showDuplicateSheet = true
                        } label: {
                            Label("Duplicate Session…", systemImage: "doc.on.doc")
                        }

                        if !tab.otherUsableAccounts(from: client.accounts).isEmpty {
                            Button {
                                Haptics.light()
                                showMoveSheet = true
                            } label: {
                                Label("Move to Account…", systemImage: "arrow.right.arrow.left")
                            }
                        }

                        Button {
                            if tab.isWorking {
                                showReloadConfirm = true
                            } else {
                                Task { _ = await client.reloadTab(tab) }
                            }
                        } label: {
                            Label("Reload Tab", systemImage: "arrow.clockwise.circle")
                        }

                        Button {
                            Task {
                                if let reopened = await client.reopenTab(tab), reopened != tab.id {
                                    switchActiveTab(to: reopened)
                                }
                            }
                        } label: {
                            Label("Reopen Tab", systemImage: "arrow.counterclockwise.circle")
                        }
                    }

                    Menu {
                        Button {
                            Task { _ = await client.pressKey("escape", in: tab) }
                        } label: {
                            Label("Esc (Interrupt)", systemImage: "stop.circle")
                        }
                        Button {
                            Task { _ = await client.pressKey("ctrl_c", in: tab) }
                        } label: {
                            Label("Ctrl-C", systemImage: "bolt.slash.circle")
                        }
                    } label: {
                        Label("Send Keys", systemImage: "keyboard")
                    }

                    Menu {
                        Button {
                            client.copyFolderPath(of: tab)
                        } label: {
                            Label("Copy Folder Path", systemImage: "folder")
                        }
                        if tab.hasSessionId {
                            Button {
                                client.copySessionId(of: tab)
                            } label: {
                                Label("Copy Session ID", systemImage: "number.square")
                            }
                        }
                    } label: {
                        Label("Copy", systemImage: "doc.on.clipboard")
                    }

                    Divider()

                    Button(role: .destructive) {
                        Task {
                            let res = await client.archiveTab(tab, force: false)
                            if res.needsForce {
                                forceArchiveReason = res.error ?? "This tab is working. Archiving stops what it is doing."
                                showForceArchiveAlert = true
                            } else if res.ok {
                                dismiss()
                            }
                        }
                    } label: {
                        Label("Archive Tab", systemImage: "archivebox")
                    }

                    Button(role: .destructive) {
                        if tab.pinned {
                            showCloseConfirm = true
                        } else {
                            Task {
                                await client.closeTab(tab)
                                dismiss()
                            }
                        }
                    } label: {
                        Label("Close Tab", systemImage: "xmark.circle")
                    }
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(GodTermTheme.fg)
                        .frame(width: 44, height: 42)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Tab Actions Menu")
                .accessibilityIdentifier("workspaceMoreMenu")
            }
            .background(GodTermTheme.glassFill, in: Capsule())
            .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
        }
        .padding(.horizontal, 14)
        .padding(.top, 6)
        .padding(.bottom, 8)
        .background(GodTermTheme.bg)
        .contentShape(Rectangle())
        .onTapGesture {
            dismissComposerKeyboard()
        }
    }

    private func chatStreamView(tab: GodTermTab) -> some View {
        ScrollViewReader { proxy in
            ZStack(alignment: .bottomTrailing) {
                ScrollView {
                    // Use eager VStack instead of LazyVStack: dynamic pagination already caps active turns
                    // leanly (8 initial + 12/page), and VStack computes exact intrinsic heights immediately,
                    // avoiding iOS SwiftUI's LazyVStack + .defaultScrollAnchor(.bottom) blank-viewport bug.
                    VStack(alignment: .leading, spacing: 14) {
                        if !tabApprovals.isEmpty {
                            ForEach(tabApprovals) { approval in
                                InlineApprovalBanner(approval: approval)
                            }
                        }

                        if turns.isEmpty {
                            if let tail = client.screenTails[tab.id], !tail.isEmpty {
                                VStack(alignment: .leading, spacing: 8) {
                                    Text("Live Terminal Output")
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(GodTermTheme.dim)
                                    Text(tail)
                                        .font(.system(.caption, design: .monospaced))
                                        .foregroundStyle(GodTermTheme.fg)
                                        .padding(12)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12))
                                }
                            } else if isLoadingTranscript {
                                HStack(spacing: 10) {
                                    ProgressView().tint(GodTermTheme.sage)
                                    Text("Loading transcript…")
                                        .font(.subheadline)
                                        .foregroundStyle(GodTermTheme.dim)
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 40)
                            } else {
                                VStack(spacing: 10) {
                                    HarnessBadgeView(harness: tab.harness, boxSize: 48, cornerRadius: 14)
                                    Text("Ready for your prompt")
                                        .font(.headline)
                                        .foregroundStyle(GodTermTheme.fg)
                                    Text("Compose below with instant zero-lag native typing, voice dictation, or screenshot attach.")
                                        .font(.caption)
                                        .foregroundStyle(GodTermTheme.dim)
                                        .multilineTextAlignment(.center)
                                        .padding(.horizontal, 24)
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 48)
                            }
                        } else {
                            if client.transcriptHasMore[tab.id] == true {
                                let hiddenCount = max(0, (client.transcriptTotals[tab.id] ?? turns.count) - turns.count)
                                let isFetchingOlder = client.loadingOlderTranscript[tab.id] == true
                                HStack {
                                    Spacer()
                                    Button {
                                        Haptics.light()
                                        Task { await client.loadOlderTranscript(for: tab) }
                                    } label: {
                                        HStack(spacing: 6) {
                                            if isFetchingOlder {
                                                ProgressView().scaleEffect(0.75).tint(GodTermTheme.fg)
                                            } else {
                                                Image(systemName: "clock.arrow.circlepath")
                                                    .font(.caption2.weight(.semibold))
                                            }
                                            Text(isFetchingOlder
                                                 ? "Loading earlier…"
                                                 : (hiddenCount > 0 ? "Load earlier messages (\(hiddenCount) more)" : "Load earlier messages"))
                                                .font(.caption.weight(.semibold))
                                        }
                                        .foregroundStyle(GodTermTheme.fg.opacity(0.9))
                                        .padding(.horizontal, 14)
                                        .padding(.vertical, 8)
                                        .background(GodTermTheme.glassFill, in: Capsule())
                                        .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
                                    }
                                    .buttonStyle(.plain)
                                    .disabled(isFetchingOlder)
                                    .accessibilityIdentifier("loadEarlierMessagesButton")
                                    Spacer()
                                }
                                .padding(.bottom, 4)
                            }

                            ForEach(turns) { turn in
                                TurnView(
                                    turn: turn,
                                    harness: tab.harness,
                                    onSpeak: { text in voice.speak(text) },
                                    onOpenTerminal: {
                                        dismissComposerKeyboard()
                                        Haptics.light()
                                        mode = .terminal
                                    },
                                    onTapImage: { img in
                                        openImageGallery(initialPath: img.path)
                                    }
                                )
                                .equatable()
                            }
                        }

                        if let prompt = client.interactivePrompts[tab.id] {
                            InteractivePromptCard(tab: tab, prompt: prompt) {
                                dismissComposerKeyboard()
                                Haptics.light()
                                mode = .terminal
                            }
                        } else if tab.isWorking {
                            liveWorkingCard(tab: tab)
                        } else if tab.isQwen, let qAct = client.qwenActivities[tab.id], !qAct.summary.isEmpty {
                            HStack(spacing: 6) {
                                Image(systemName: "cpu")
                                    .font(.caption2)
                                    .foregroundStyle(GodTermTheme.mauve)
                                Text(qAct.summary)
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(GodTermTheme.dim)
                                Spacer(minLength: 0)
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                            .background(GodTermTheme.mauve.opacity(0.08), in: Capsule())
                        }

                        Color.clear
                            .frame(height: 16)
                            .id("bottom")
                            .onAppear {
                                isNearBottom = true
                                hasUnreadOutput = false
                            }
                            .onDisappear {
                                isNearBottom = false
                            }
                    }
                    .padding(.horizontal, 18)
                    .padding(.top, 10)
                    .padding(.bottom, 6)
                    .contentShape(Rectangle())
                    .onTapGesture {
                        dismissComposerKeyboard()
                    }
                }
                .scrollDismissesKeyboard(.interactively)
                .defaultScrollAnchor(.bottom)
                .onAppear {
                    if !turns.isEmpty {
                        didInitialBottomScroll = true
                        isNearBottom = true
                        hasUnreadOutput = false
                    }
                    proxy.scrollTo("bottom", anchor: .bottom)
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) {
                        proxy.scrollTo("bottom", anchor: .bottom)
                    }
                }
                .onChange(of: turns.count) { oldCount, newCount in
                    if newCount > 0 && (oldCount == 0 || !didInitialBottomScroll) {
                        didInitialBottomScroll = true
                        isNearBottom = true
                        hasUnreadOutput = false
                        proxy.scrollTo("bottom", anchor: .bottom)
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.06) {
                            proxy.scrollTo("bottom", anchor: .bottom)
                        }
                    } else if isNearBottom {
                        withAnimation {
                            proxy.scrollTo("bottom", anchor: .bottom)
                        }
                    } else if newCount > oldCount {
                        hasUnreadOutput = true
                    }
                }
                .onChange(of: turns.last?.assistant.count) { _, _ in
                    if isNearBottom {
                        withAnimation {
                            proxy.scrollTo("bottom", anchor: .bottom)
                        }
                    } else {
                        hasUnreadOutput = true
                    }
                }
                .onChange(of: client.interactivePrompts[tab.id] != nil) { _, hasPrompt in
                    if hasPrompt && isNearBottom {
                        withAnimation {
                            proxy.scrollTo("bottom", anchor: .bottom)
                        }
                    }
                }
                .onChange(of: scrollBottomNonce) { _, _ in
                    isNearBottom = true
                    hasUnreadOutput = false
                    withAnimation(.easeOut(duration: 0.22)) {
                        proxy.scrollTo("bottom", anchor: .bottom)
                    }
                }

                if !turns.isEmpty && (!isNearBottom || hasUnreadOutput) {
                    Button {
                        Haptics.light()
                        hasUnreadOutput = false
                        withAnimation(.easeOut(duration: 0.22)) {
                            proxy.scrollTo("bottom", anchor: .bottom)
                        }
                    } label: {
                        HStack(spacing: 5) {
                            if hasUnreadOutput {
                                Text("New output")
                                    .font(.caption2.weight(.semibold))
                                    .foregroundStyle(GodTermTheme.fg)
                            }
                            Image(systemName: "arrow.down")
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(GodTermTheme.fg)
                        }
                        .padding(.horizontal, hasUnreadOutput ? 12 : 0)
                        .frame(minWidth: 36, minHeight: 36)
                        .background(hasUnreadOutput ? GodTermTheme.mauve.opacity(0.35) : GodTermTheme.glassFill, in: Capsule())
                        .overlay(Capsule().stroke(hasUnreadOutput ? GodTermTheme.mauve : GodTermTheme.border, lineWidth: 1))
                        .shadow(color: Color.black.opacity(0.45), radius: 8, y: 3)
                    }
                    .buttonStyle(.plain)
                    .padding(.trailing, 14)
                    .padding(.bottom, 10)
                    .accessibilityLabel("Scroll to Bottom")
                    .accessibilityIdentifier("scrollToBottomButton")
                    .transition(.scale.combined(with: .opacity))
                }
            }
        }
    }

    private func liveWorkingCard(tab: GodTermTab) -> some View {
        let liveLine = client.liveStatuses[tab.id]
        let qAct = tab.isQwen ? (client.qwenActivities[tab.id] ?? client.qwen4Options?.liveActivity) : nil
        let tail = client.screenTails[tab.id] ?? ""
        let accent = tab.isQwen ? GodTermTheme.mauve : GodTermTheme.sage

        return VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                ProgressView()
                    .scaleEffect(0.8)
                    .tint(accent)
                VStack(alignment: .leading, spacing: 2) {
                    Text(liveLine ?? "\(GodTermTheme.harnessDisplayName(tab.harness)) is working…")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(accent)
                        .lineLimit(2)
                    if let qAct, !qAct.summary.isEmpty {
                        Text(qAct.summary)
                            .font(.caption2.monospaced())
                            .foregroundStyle(qAct.throttled ? GodTermTheme.sand : GodTermTheme.dim)
                            .lineLimit(2)
                    }
                }
                Spacer(minLength: 4)
                if !tail.isEmpty {
                    Button {
                        Haptics.light()
                        withAnimation(.easeInOut(duration: 0.18)) {
                            showLiveTerminalPeek.toggle()
                        }
                    } label: {
                        Image(systemName: showLiveTerminalPeek ? "chevron.up" : "terminal")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(GodTermTheme.dim)
                            .frame(width: 26, height: 24)
                            .background(GodTermTheme.surfaceElevated, in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Peek Live Terminal Output")
                    .accessibilityIdentifier("peekLiveTerminalButton")
                }
                Button("Stop") {
                    Task { await client.interruptTab(tab) }
                }
                .font(.caption2.weight(.bold))
                .foregroundStyle(GodTermTheme.coral)
                .padding(.horizontal, 9)
                .padding(.vertical, 4)
                .background(GodTermTheme.coral.opacity(0.14), in: Capsule())
            }

            if let qAct, let progress = qAct.prefillProgress {
                VStack(alignment: .leading, spacing: 4) {
                    ProgressView(value: progress)
                        .tint(qAct.throttled ? GodTermTheme.sand : GodTermTheme.mauve)
                    HStack {
                        Text("\(Int((progress * 100).rounded()))% prefilled")
                            .font(.caption2.monospaced())
                            .foregroundStyle(GodTermTheme.dim)
                        Spacer()
                        if let gb = qAct.memoryGb {
                            Text(String(format: "%.1f GB RAM", gb))
                                .font(.caption2.monospaced())
                                .foregroundStyle(qAct.throttled ? GodTermTheme.sand : GodTermTheme.faint)
                        }
                    }
                }
            }

            if showLiveTerminalPeek && !tail.isEmpty {
                Divider().overlay(GodTermTheme.borderSubtle)
                ScrollView(.vertical, showsIndicators: true) {
                    Text(tail)
                        .font(.system(size: 11.5, design: .monospaced))
                        .foregroundStyle(GodTermTheme.fg.opacity(0.88))
                        .lineSpacing(2)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 170)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(accent.opacity(0.10), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(accent.opacity(0.24), lineWidth: 1))
        .accessibilityIdentifier("liveWorkingCard")
    }

    @ViewBuilder
    private func terminalView(tab: GodTermTab) -> some View {
        if let url = client.webTerminalURL(for: tab) {
            LiveWebTerminalView(
                url: url,
                tabUid: tab.uid,
                cookies: client.activeCookies,
                cookieHeader: client.currentCookieHeader,
                scrollBottomNonce: scrollBottomNonce,
                toggleShellNonce: toggleShellNonce
            )
        } else {
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        Circle().fill(GodTermTheme.coral).frame(width: 9, height: 9)
                        Circle().fill(GodTermTheme.sand).frame(width: 9, height: 9)
                        Circle().fill(GodTermTheme.sage).frame(width: 9, height: 9)
                        Spacer()
                        Text("zsh · \(tab.folder)")
                            .font(.caption2.monospaced())
                            .foregroundStyle(GodTermTheme.dim)
                    }
                    Divider().overlay(GodTermTheme.border)
                    Text("""
$ cd \(tab.folder)
$ git status -sb
## \(tab.gitFacts?.branch ?? "main")
 M src/webhooks/stripe.rs
 A migrations/014_webhook_events.sql

[\(GodTermTheme.harnessDisplayName(tab.harness))] \(tab.preview)

> Type below in the zero-lag native bar — prompts send atomically without per-keystroke network lag.
""")
                    .font(.system(.caption, design: .monospaced))
                    .foregroundStyle(GodTermTheme.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(14)
                .background(Color(red: 0.055, green: 0.063, blue: 0.071), in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
                .padding(14)
            }
        }
    }

    private func authExpiredBanner(tab: GodTermTab, message: String) -> some View {
        let harnessName = GodTermTheme.harnessDisplayName(tab.harness)
        let matchedAccount = tab.sameAccount(in: client.accounts)
        let emailOrAccount = matchedAccount?.nonEmptyEmail ?? matchedAccount?.displayTitle
        let subtitleParts = [message, emailOrAccount].compactMap { $0 }.filter { !$0.isEmpty }
        let subtitle = subtitleParts.joined(separator: " · ")

        return HStack(spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(GodTermTheme.sand)

            VStack(alignment: .leading, spacing: 2) {
                Text("\(harnessName) signed out")
                    .font(.subheadline.weight(.bold))
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(1)
                Text(subtitle)
                    .font(.caption2)
                    .foregroundStyle(GodTermTheme.sand.opacity(0.92))
                    .lineLimit(2)
            }

            Spacer(minLength: 4)

            Button {
                Haptics.light()
                client.sendRawKey(to: tab, sequence: "/login\r")
                mode = .terminal
            } label: {
                Text("/login")
                    .font(.caption.monospaced().weight(.semibold))
                    .foregroundStyle(GodTermTheme.sand)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 6)
                    .background(GodTermTheme.sand.opacity(0.14), in: Capsule())
                    .overlay(Capsule().stroke(GodTermTheme.sand.opacity(0.35), lineWidth: 1))
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("authExpiredSlashLoginButton")

            Button {
                Haptics.medium()
                showReloginSheet = true
            } label: {
                Text("Re-login")
                    .font(.caption.weight(.bold))
                    .foregroundStyle(Color.black)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 7)
                    .background(GodTermTheme.sand, in: Capsule())
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("authExpiredReloginButton")
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .background(
            GodTermTheme.sand.opacity(0.15),
            in: RoundedRectangle(cornerRadius: 16, style: .continuous)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(GodTermTheme.sand.opacity(0.55), lineWidth: 1.2)
        )
        .padding(.horizontal, 14)
        .padding(.top, 6)
        .padding(.bottom, 2)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("authExpiredBanner")
    }

    private func zeroLagComposerBar(tab: GodTermTab) -> some View {
        let failedItems = client.allFailedDeliveries(for: tab)
        return VStack(spacing: 8) {
            // Visible Failed/Dropped Delivery Tray with 1-tap Retry
            if !failedItems.isEmpty {
                failedDeliveriesTray(tab: tab, items: failedItems)
                    .transition(.opacity.combined(with: .move(edge: .bottom)))
            }

            // Visible Queued Messages Tray in Chat Mode (with Send now, Move up, Interrupt & Send, Remove)
            if !tab.queue.isEmpty {
                queuedMessagesTray(tab: tab)
                    .transition(.opacity.combined(with: .move(edge: .bottom)))
            }

            // Slash command quick bar (auto-appears when typing "/" or toggled from + menu)
            if showSlashCommands || draft.trimmingCharacters(in: .whitespaces).hasPrefix("/") {
                slashCommandsBar(tab: tab)
                    .transition(.opacity.combined(with: .move(edge: .bottom)))
            }

            // Optional collapsible quick terminal keys strip
            if showQuickKeys {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        quickKeyButton("Esc", sequence: "\u{1b}", tab: tab)
                        quickKeyButton("Tab", sequence: "\t", tab: tab)
                        quickKeyButton("Ctrl+C", sequence: "\u{03}", tab: tab, tint: GodTermTheme.coral)
                        quickKeyButton("↑", sequence: "\u{1b}[A", tab: tab)
                        quickKeyButton("↓", sequence: "\u{1b}[B", tab: tab)
                        quickKeyButton("Enter", sequence: "\r", tab: tab)
                    }
                    .padding(.horizontal, 16)
                }
                .transition(.opacity.combined(with: .move(edge: .bottom)))
            }

            // Voice dictation live status strip
            if isDictatingHere && voice.isListening {
                HStack(spacing: 8) {
                    AudioLevelBars(level: voice.audioLevel, color: GodTermTheme.orbGlow)
                    Text("Listening…")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(GodTermTheme.fg)
                    Spacer()
                    Button("Done") {
                        voice.stopListening(commit: true)
                        isDictatingHere = false
                    }
                    .font(.caption.weight(.bold))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 11)
                    .padding(.vertical, 4)
                    .background(GodTermTheme.orbGlow, in: Capsule())
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .background(GodTermTheme.glassFill, in: Capsule())
                .overlay(Capsule().stroke(GodTermTheme.orbGlow.opacity(0.45), lineWidth: 1))
                .padding(.horizontal, 14)
            } else if let voiceErr = voice.errorMessage, !voiceErr.isEmpty {
                HStack(spacing: 6) {
                    Image(systemName: "mic.slash.fill")
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.sand)
                    Text(voiceErr)
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.dim)
                        .lineLimit(2)
                    Spacer()
                    Button {
                        voice.errorMessage = nil
                    } label: {
                        Image(systemName: "xmark")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.faint)
                    }
                }
                .padding(.horizontal, 16)
            }

            // Attached image chips strip
            if !attachments.isEmpty || isUploadingImage {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(attachments) { att in
                            ZStack(alignment: .topTrailing) {
                                Image(uiImage: att.thumbnail)
                                    .resizable()
                                    .scaledToFill()
                                    .frame(width: 50, height: 50)
                                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))

                                Button {
                                    attachments.removeAll { $0.id == att.id }
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .font(.system(size: 16))
                                        .foregroundStyle(.white, GodTermTheme.bg)
                                }
                                .offset(x: 4, y: -4)
                            }
                        }
                        if isUploadingImage {
                            HStack(spacing: 6) {
                                ProgressView().scaleEffect(0.75).tint(GodTermTheme.orbGlow)
                                Text("Uploading…")
                                    .font(.caption2)
                                    .foregroundStyle(GodTermTheme.dim)
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 8)
                            .background(GodTermTheme.surface, in: Capsule())
                        }
                    }
                    .padding(.horizontal, 16)
                }
            }

            // Subtle discoverability hint when tab is working & a prompt is ready (hidden when answering an interactive choice card)
            if tab.isWorking && canSend && client.interactivePrompts[tab.id] == nil {
                HStack(spacing: 5) {
                    Image(systemName: "bolt.fill")
                        .font(.system(size: 9, weight: .bold))
                        .foregroundStyle(GodTermTheme.sand)
                    Text("Tap Send to queue · Hold Send for Send now")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(GodTermTheme.dim)
                }
                .padding(.horizontal, 16)
                .frame(maxWidth: .infinity, alignment: .trailing)
                .transition(.opacity)
            }

            // Floating Liquid-Glass bottom composer capsule (Gemini iOS style)
            HStack(alignment: .center, spacing: 10) {
                Menu {
                    Button {
                        showPhotoPicker = true
                    } label: {
                        Label("Attach Photo", systemImage: "photo.on.rectangle")
                    }
                    Button {
                        withAnimation(.easeInOut(duration: 0.16)) {
                            showSlashCommands.toggle()
                        }
                    } label: {
                        Label(showSlashCommands ? "Hide Slash Commands" : "Slash Commands (/compact, /clear…)", systemImage: "command")
                    }
                    Button {
                        withAnimation(.easeInOut(duration: 0.16)) {
                            showQuickKeys.toggle()
                        }
                    } label: {
                        Label(showQuickKeys ? "Hide Terminal Keys" : "Terminal Keys (Esc, Ctrl+C…)", systemImage: "keyboard")
                    }
                    Button {
                        Haptics.light()
                        mode = .terminal
                        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) {
                            toggleShellNonce &+= 1
                        }
                    } label: {
                        Label("Open Shared Shell", systemImage: "terminal")
                    }
                    if tab.isQwen {
                        Button {
                            showQwenOptionsSheet = true
                        } label: {
                            Label("Qwen4 MLX Options (\(client.qwen4Options?.loopBadge ?? "T=1"))", systemImage: "cpu")
                        }
                    }
                } label: {
                    ZStack(alignment: .topTrailing) {
                        Image(systemName: "plus")
                            .font(.system(size: 19, weight: .regular))
                            .foregroundStyle(GodTermTheme.fg)
                            .frame(width: 34, height: 34)
                        if showQuickKeys || !attachments.isEmpty {
                            Circle()
                                .fill(GodTermTheme.orbGlow)
                                .frame(width: 7, height: 7)
                                .offset(x: -2, y: 3)
                        }
                    }
                }
                .buttonStyle(.plain)
                .disabled(isUploadingImage)
                .accessibilityLabel("Add attachment or tools")

                TextField(
                    tab.isWorking ? "Queue follow-up…" : "Ask \(tab.name)",
                    text: $draft,
                    axis: .vertical
                )
                .lineLimit(1...5)
                .focused($composerFocused)
                .font(.system(size: 16))
                .foregroundStyle(GodTermTheme.fg)
                .tint(GodTermTheme.orbGlow)
                .accessibilityIdentifier("composerTextField")

                Button {
                    toggleDictation()
                } label: {
                    Image(systemName: (isDictatingHere && voice.isListening) ? "mic.fill" : "mic")
                        .font(.system(size: 18, weight: .regular))
                        .foregroundStyle((isDictatingHere && voice.isListening) ? GodTermTheme.coral : GodTermTheme.fg.opacity(0.85))
                        .frame(width: 34, height: 34)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Dictate Prompt")

                Button {
                    if canSend {
                        submitComposer(for: tab)
                    } else if tab.isWorking {
                        Haptics.medium()
                        Task { await client.interruptTab(tab) }
                    } else {
                        toggleDictation()
                    }
                } label: {
                    ZStack(alignment: .topTrailing) {
                        Group {
                            if canSend {
                                Image(systemName: "arrow.up")
                                    .font(.system(size: 16, weight: .bold))
                                    .foregroundStyle(.white)
                            } else if tab.isWorking {
                                Image(systemName: "stop.fill")
                                    .font(.system(size: 13, weight: .bold))
                                    .foregroundStyle(.white)
                            } else {
                                Image(systemName: "waveform")
                                    .font(.system(size: 16, weight: .semibold))
                                    .foregroundStyle(Color.white.opacity(0.92))
                            }
                        }
                        .frame(width: 38, height: 38)
                        .background(
                            canSend
                                ? GodTermTheme.orbGlow
                                : (tab.isWorking ? GodTermTheme.coral : GodTermTheme.orbFill),
                            in: Circle()
                        )
                        .overlay(Circle().stroke(Color.white.opacity(0.14), lineWidth: 0.75))

                        // Subtle hold-for-Send-Now indicator badge when tab is busy
                        if tab.isWorking && canSend {
                            Image(systemName: "bolt.fill")
                                .font(.system(size: 8, weight: .black))
                                .foregroundStyle(Color.black)
                                .frame(width: 15, height: 15)
                                .background(GodTermTheme.sand, in: Circle())
                                .overlay(Circle().stroke(GodTermTheme.glassFill, lineWidth: 1.5))
                                .offset(x: 3, y: -3)
                        }
                    }
                }
                .buttonStyle(.plain)
                .contentShape(.contextMenuPreview, Circle())
                .contextMenu {
                    if canSend {
                        Button {
                            submitComposer(for: tab, mode: .now)
                        } label: {
                            Label(
                                tab.harness.lowercased() == "antigravity"
                                    ? "Send Now (Alt+M)"
                                    : "Send Now",
                                systemImage: "bolt.fill"
                            )
                        }

                        Button {
                            submitComposer(for: tab, mode: .interrupt)
                        } label: {
                            Label("Interrupt & Send Now", systemImage: "stop.circle.fill")
                        }

                        Button {
                            submitComposer(for: tab, mode: .queue)
                        } label: {
                            Label("Queue Behind Work", systemImage: "clock.arrow.circlepath")
                        }
                    } else if tab.isWorking {
                        if tab.harness.lowercased() == "antigravity" {
                            Button {
                                client.sendAntigravityImmediate(to: tab)
                            } label: {
                                Label("Send Queued Now (Alt+M)", systemImage: "bolt.fill")
                            }
                        }
                        Button(role: .destructive) {
                            Haptics.medium()
                            Task { await client.interruptTab(tab) }
                        } label: {
                            Label("Interrupt (Esc)", systemImage: "stop.circle")
                        }
                    }
                }
                .accessibilityLabel(canSend ? (tab.isWorking ? "Queue Prompt, hold for Send Now" : "Send Prompt") : (tab.isWorking ? "Stop Agent" : "Voice Input"))
            }
            .padding(.leading, 12)
            .padding(.trailing, 8)
            .padding(.vertical, 7)
            .frame(minHeight: 54)
            .background(GodTermTheme.glassFill, in: Capsule())
            .overlay(Capsule().stroke(isDictatingHere && voice.isListening ? GodTermTheme.orbGlow.opacity(0.65) : GodTermTheme.border, lineWidth: 1))
            .padding(.horizontal, 14)
            .padding(.top, 4)
            .padding(.bottom, 8)
        }
        .background(GodTermTheme.bg)
    }

    private func toggleDictation() {
        if isDictatingHere && voice.isListening {
            voice.stopListening(commit: true)
            isDictatingHere = false
            return
        }
        dictationBaseDraft = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        isDictatingHere = true
        voice.startListening(
            onPartial: { partial in
                guard !partial.isEmpty else { return }
                if dictationBaseDraft.isEmpty {
                    draft = partial
                } else {
                    draft = dictationBaseDraft + " " + partial
                }
            },
            onFinal: { final in
                if !final.isEmpty {
                    if dictationBaseDraft.isEmpty {
                        draft = final
                    } else {
                        draft = dictationBaseDraft + " " + final
                    }
                }
                isDictatingHere = false
            }
        )
    }

    private func failedDeliveriesTray(tab: GodTermTab, items: [FailedDeliveryItem]) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(GodTermTheme.coral)
                Text("Not Delivered (\(items.count))")
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(GodTermTheme.coral)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 4)

            ForEach(items) { item in
                HStack(spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.text)
                            .font(.caption.weight(.medium))
                            .foregroundStyle(GodTermTheme.fg)
                            .lineLimit(2)
                        Text(item.error)
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.dim)
                            .lineLimit(1)
                    }
                    Spacer(minLength: 4)
                    Button {
                        Task { await client.retryFailedDelivery(item, in: tab) }
                    } label: {
                        Label("Retry", systemImage: "arrow.clockwise")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(GodTermTheme.bg)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(GodTermTheme.coral, in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("retryFailedDelivery_\(item.id)")

                    Button {
                        Task { await client.dismissFailedDelivery(item, in: tab) }
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 10, weight: .bold))
                            .foregroundStyle(GodTermTheme.dim)
                            .frame(width: 22, height: 22)
                            .background(GodTermTheme.surface, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Dismiss failed message")
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .background(GodTermTheme.coral.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .stroke(GodTermTheme.coral.opacity(0.4), lineWidth: 1)
                )
            }
        }
        .padding(.horizontal, 14)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("failedDeliveriesTray")
    }

    private func queuedMessagesTray(tab: GodTermTab) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Image(systemName: "clock.arrow.circlepath")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(GodTermTheme.sand)
                Text("Queued (\(tab.queue.count))")
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(GodTermTheme.dim)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 4)

            ForEach(Array(tab.queue.enumerated()), id: \.element.id) { idx, item in
                HStack(spacing: 8) {
                    Text(item.text)
                        .font(.system(size: 13.5))
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(2)
                        .frame(maxWidth: .infinity, alignment: .leading)

                    if idx > 0 && item.id > 0 {
                        Button {
                            Task { await client.manageQueue(op: "move", id: item.id, tab: tab, delta: -1) }
                        } label: {
                            Image(systemName: "chevron.up")
                                .font(.system(size: 11, weight: .bold))
                                .foregroundStyle(GodTermTheme.dim)
                                .frame(width: 26, height: 26)
                                .background(GodTermTheme.surfaceElevated, in: Circle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Move Up")
                    }

                    Button {
                        Task { await client.manageQueue(op: "send_now", id: item.id, tab: tab) }
                    } label: {
                        HStack(spacing: 3) {
                            Image(systemName: "bolt.fill")
                                .font(.system(size: 10, weight: .bold))
                            Text("Send now")
                                .font(.caption2.weight(.bold))
                        }
                        .foregroundStyle(Color.black)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(GodTermTheme.sand, in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .contextMenu {
                        Button {
                            Task { await client.manageQueue(op: "send_now", id: item.id, tab: tab) }
                        } label: {
                            Label("Send Now", systemImage: "bolt.fill")
                        }
                        Button {
                            Task { await client.manageQueue(op: "interrupt_send", id: item.id, tab: tab) }
                        } label: {
                            Label("Interrupt & Send Now", systemImage: "stop.circle.fill")
                        }
                        Button(role: .destructive) {
                            Task { await client.manageQueue(op: "remove", id: item.id, tab: tab) }
                        } label: {
                            Label("Remove", systemImage: "trash")
                        }
                    }

                    Button {
                        Task { await client.manageQueue(op: "remove", id: item.id, tab: tab) }
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(GodTermTheme.dim)
                            .frame(width: 26, height: 26)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Remove from queue")
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(GodTermTheme.glassFill, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
            }
        }
        .padding(.horizontal, 14)
    }

    private func submitComposer(for tab: GodTermTab, mode: PromptDeliveryMode? = nil) {
        if isDictatingHere && voice.isListening {
            voice.stopListening(commit: false)
            isDictatingHere = false
        }
        let msg = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        let paths = attachments.map(\.macPath)
        guard !msg.isEmpty || !paths.isEmpty else { return }

        let savedDraft = draft
        let savedAttachments = attachments
        draft = ""
        attachments = []
        showSlashCommands = false
        UserDefaults.standard.removeObject(forKey: "godterm.draft.\(activeTabId)")
        isSending = true

        Task {
            let ok = await client.sendPrompt(to: tab, text: msg, imagePaths: paths, mode: mode)
            isSending = false
            if !ok {
                draft = savedDraft
                attachments = savedAttachments
            }
        }
    }

    private func handlePickedPhotos(_ items: [PhotosPickerItem], for tab: GodTermTab) async {
        isUploadingImage = true
        defer { isUploadingImage = false }

        for item in items {
            guard let rawData = try? await item.loadTransferable(type: Data.self),
                  let jpeg = GodTermClient.prepareJPEGData(from: rawData),
                  let thumb = UIImage(data: jpeg) else {
                client.showToast("Could not read selected photo")
                continue
            }
            let result = await client.uploadImage(jpegData: jpeg)
            switch result {
            case .success(let macPath):
                if mode == .terminal {
                    client.pasteImagePath(to: tab, path: macPath)
                } else {
                    attachments.append(UploadedImageAttachment(thumbnail: thumb, macPath: macPath))
                    Haptics.success()
                }
            case .failure(let err):
                client.showToast(err.localizedDescription)
            }
        }
    }

    private func slashCommandsBar(tab: GodTermTab) -> some View {
        let commands: [(String, String)] = [
            ("/compact", "Shrink context"),
            ("/clear", "Fresh session"),
            ("/status", "Check status"),
            ("/model", "Switch model"),
            ("/cost", "Usage"),
            ("/btw ", "Quick side note"),
        ]
        let typed = draft.trimmingCharacters(in: .whitespaces).lowercased()
        let filtered = typed.hasPrefix("/") && typed.count > 1
            ? commands.filter { $0.0.lowercased().hasPrefix(typed) }
            : commands

        return ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(filtered.isEmpty ? commands : filtered, id: \.0) { cmd, hint in
                    Button {
                        Haptics.light()
                        if cmd.hasSuffix(" ") {
                            draft = cmd
                            composerFocused = true
                        } else {
                            draft = cmd
                            showSlashCommands = false
                            submitComposer(for: tab)
                        }
                    } label: {
                        HStack(spacing: 5) {
                            Text(cmd.trimmingCharacters(in: .whitespaces))
                                .font(.caption.monospaced().weight(.semibold))
                                .foregroundStyle(GodTermTheme.fg)
                            Text(hint)
                                .font(.caption2)
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(GodTermTheme.glassFill, in: Capsule())
                        .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .accessibilityIdentifier("slashCmd_\(cmd.trimmingCharacters(in: .whitespaces))")
                }
            }
            .padding(.horizontal, 16)
        }
        .accessibilityIdentifier("slashCommandsBar")
    }

    private func quickKeyButton(_ title: String, sequence: String, tab: GodTermTab, tint: Color = GodTermTheme.fg) -> some View {
        Button {
            client.sendRawKey(to: tab, sequence: sequence)
        } label: {
            Text(title)
                .font(.caption2.monospaced().weight(.semibold))
                .foregroundStyle(tint)
                .padding(.horizontal, 9)
                .padding(.vertical, 5)
                .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 7))
                .overlay(RoundedRectangle(cornerRadius: 7).stroke(GodTermTheme.border, lineWidth: 1))
        }
    }

    private func loadDraft() {
        draft = UserDefaults.standard.string(forKey: "godterm.draft.\(activeTabId)") ?? ""
    }

    private func reloadTranscript(showSpinner: Bool = true) async {
        guard let tab else { return }
        if showSpinner { isLoadingTranscript = true }
        await client.fetchTranscript(for: tab)
        isLoadingTranscript = false
    }
}

/// Animated live audio level bars for Voice Mode.
struct AudioLevelBars: View {
    let level: Float
    var color: Color = GodTermTheme.sage
    private let weights: [CGFloat] = [0.45, 0.85, 1.0, 0.72, 0.4]

    var body: some View {
        HStack(spacing: 2.5) {
            ForEach(0..<weights.count, id: \.self) { i in
                let h = max(4, min(18, 4 + CGFloat(level) * 16 * weights[i]))
                Capsule()
                    .fill(color)
                    .frame(width: 3, height: h)
            }
        }
        .frame(height: 18)
        .animation(.easeOut(duration: 0.1), value: level)
    }
}

private struct TurnView: View, Equatable {
    let turn: TranscriptTurn
    let harness: String
    let onSpeak: (String) -> Void
    let onOpenTerminal: () -> Void
    let onTapImage: (GodTermChatImage) -> Void
    @State private var showThinking = false
    @State private var showTools = false
    @State private var expandedUser = false
    @State private var copied = false

    static func == (lhs: TurnView, rhs: TurnView) -> Bool {
        lhs.turn == rhs.turn && lhs.harness == rhs.harness
    }

    private var isLongUserPrompt: Bool {
        turn.user.count > 160 || turn.user.components(separatedBy: "\n").count > 4
    }

    private var hasThinking: Bool {
        !turn.thinking.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var toolCount: Int {
        max(turn.toolCalls.count, turn.tools.count)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            if !turn.user.isEmpty || !turn.resolvedUserImages.isEmpty {
                VStack(alignment: .trailing, spacing: 8) {
                    if !turn.user.isEmpty {
                        HStack {
                            Spacer(minLength: 48)
                            ZStack(alignment: .bottomTrailing) {
                                Text(turn.user)
                                    .font(.system(size: 16, weight: .regular))
                                    .lineSpacing(4)
                                    .foregroundStyle(GodTermTheme.fg)
                                    .lineLimit(isLongUserPrompt && !expandedUser ? 4 : nil)
                                    .padding(.horizontal, 16)
                                    .padding(.vertical, 13)
                                    .padding(.bottom, isLongUserPrompt && !expandedUser ? 10 : 0)

                                if isLongUserPrompt {
                                    Button {
                                        Haptics.light()
                                        withAnimation(.easeInOut(duration: 0.18)) {
                                            expandedUser.toggle()
                                        }
                                    } label: {
                                        Image(systemName: expandedUser ? "chevron.up" : "chevron.down")
                                            .font(.system(size: 11, weight: .semibold))
                                            .foregroundStyle(GodTermTheme.dim)
                                            .frame(width: 26, height: 26)
                                            .background(GodTermTheme.surfaceElevated.opacity(0.9), in: Circle())
                                    }
                                    .buttonStyle(.plain)
                                    .padding(8)
                                }
                            }
                            .background(GodTermTheme.userBubble, in: RoundedRectangle(cornerRadius: 22, style: .continuous))
                        }
                    }

                    let userImgs = turn.resolvedUserImages
                    if !userImgs.isEmpty {
                        ChatImageThumbStrip(
                            images: userImgs,
                            alignTrailing: true,
                            onSelect: onTapImage
                        )
                        .padding(.leading, 48)
                    }
                }
            }

            if hasThinking || toolCount > 0 {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        if hasThinking {
                            Button {
                                Haptics.light()
                                withAnimation(.easeInOut(duration: 0.18)) {
                                    showThinking.toggle()
                                }
                            } label: {
                                HStack(spacing: 6) {
                                    Image(systemName: "sparkles")
                                        .font(.caption2)
                                        .foregroundStyle(GodTermTheme.mauve)
                                    Text(showThinking ? "Hide thinking" : "Thinking")
                                        .font(.caption.weight(.medium))
                                        .foregroundStyle(GodTermTheme.fg.opacity(0.88))
                                    Image(systemName: showThinking ? "chevron.up" : "chevron.down")
                                        .font(.caption2)
                                        .foregroundStyle(GodTermTheme.faint)
                                }
                                .padding(.horizontal, 11)
                                .padding(.vertical, 5)
                                .background(GodTermTheme.mauve.opacity(0.12), in: Capsule())
                                .overlay(Capsule().stroke(GodTermTheme.mauve.opacity(0.28), lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                            .accessibilityIdentifier("thinkingToggleButton")
                        }

                        if toolCount > 0 {
                            Button {
                                Haptics.light()
                                withAnimation(.easeInOut(duration: 0.18)) {
                                    showTools.toggle()
                                }
                            } label: {
                                HStack(spacing: 6) {
                                    Image(systemName: "bolt.fill")
                                        .font(.caption2)
                                        .foregroundStyle(GodTermTheme.sand)
                                    Text("\(toolCount) tool \(toolCount == 1 ? "call" : "calls")")
                                        .font(.caption.weight(.medium))
                                        .foregroundStyle(GodTermTheme.dim)
                                    Image(systemName: showTools ? "chevron.up" : "chevron.down")
                                        .font(.caption2)
                                        .foregroundStyle(GodTermTheme.faint)
                                }
                                .padding(.horizontal, 11)
                                .padding(.vertical, 5)
                                .background(GodTermTheme.surface, in: Capsule())
                                .overlay(Capsule().stroke(GodTermTheme.borderSubtle, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                            .accessibilityIdentifier("toolsToggleButton")
                        }
                    }

                    if showThinking && hasThinking {
                        VStack(alignment: .leading, spacing: 6) {
                            MarkdownMessageView(text: turn.thinking, fontSize: 13.5)
                                .foregroundStyle(GodTermTheme.dim)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .padding(12)
                        .background(GodTermTheme.mauve.opacity(0.07), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.mauve.opacity(0.22), lineWidth: 1))
                        .accessibilityIdentifier("thinkingContentCard")
                    }

                    if showTools && toolCount > 0 {
                        VStack(alignment: .leading, spacing: 6) {
                            if !turn.toolCalls.isEmpty {
                                ForEach(turn.toolCalls) { tc in
                                    HStack(alignment: .top, spacing: 8) {
                                        Text(tc.name)
                                            .font(.caption2.weight(.semibold).monospaced())
                                            .foregroundStyle(GodTermTheme.sand)
                                            .padding(.horizontal, 6)
                                            .padding(.vertical, 2)
                                            .background(GodTermTheme.sand.opacity(0.12), in: RoundedRectangle(cornerRadius: 5))
                                        if let detail = tc.detail, !detail.isEmpty {
                                            Text(detail)
                                                .font(.caption2.monospaced())
                                                .foregroundStyle(GodTermTheme.dim)
                                                .lineLimit(2)
                                                .frame(maxWidth: .infinity, alignment: .leading)
                                        }
                                    }
                                }
                            } else {
                                let uniqueTools = Array(Set(turn.tools)).sorted()
                                Text(uniqueTools.joined(separator: " · "))
                                    .font(.caption2.monospaced())
                                    .foregroundStyle(GodTermTheme.faint)
                            }
                        }
                        .padding(10)
                        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.borderSubtle, lineWidth: 1))
                        .accessibilityIdentifier("toolsDetailCard")
                    }
                }
            }

            if !turn.assistant.isEmpty || !turn.resolvedAssistantImages.isEmpty {
                // Bubble-less, airy Gemini-style reading flow with full native Markdown + Code blocks
                VStack(alignment: .leading, spacing: 12) {
                    if !turn.assistant.isEmpty {
                        MarkdownMessageView(text: turn.assistant, fontSize: 16)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    let assistantImgs = turn.resolvedAssistantImages
                    if !assistantImgs.isEmpty {
                        ChatImageThumbStrip(
                            images: assistantImgs,
                            alignTrailing: false,
                            onSelect: onTapImage
                        )
                    }

                    // Subtle Gemini-style action bar right underneath each reply
                    HStack(spacing: 22) {
                        Button {
                            Haptics.light()
                            UIPasteboard.general.string = turn.assistant
                            copied = true
                            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { copied = false }
                        } label: {
                            Image(systemName: copied ? "checkmark" : "doc.on.doc")
                                .font(.system(size: 15, weight: .regular))
                                .foregroundStyle(copied ? GodTermTheme.sage : GodTermTheme.dim)
                        }
                        .buttonStyle(.plain)

                        ShareLink(item: turn.assistant) {
                            Image(systemName: "square.and.arrow.up")
                                .font(.system(size: 15, weight: .regular))
                                .foregroundStyle(GodTermTheme.dim)
                        }

                        Button {
                            Haptics.light()
                            onSpeak(turn.assistant)
                        } label: {
                            Image(systemName: "speaker.wave.2")
                                .font(.system(size: 15, weight: .regular))
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .buttonStyle(.plain)

                        Button {
                            onOpenTerminal()
                        } label: {
                            Image(systemName: "terminal")
                                .font(.system(size: 15, weight: .regular))
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .buttonStyle(.plain)

                        Spacer()
                    }
                    .padding(.top, 2)
                }
                .padding(.vertical, 4)
            }
        }
    }
}

private struct InlineApprovalBanner: View {
    @EnvironmentObject private var client: GodTermClient
    let approval: GodTermApproval

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Label("Approval Requested", systemImage: "exclamationmark.shield.fill")
                    .font(.caption.weight(.bold))
                    .foregroundStyle(GodTermTheme.sand)
                Spacer()
                Text(approval.isSafe ? "Safe" : "Review")
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(approval.isSafe ? GodTermTheme.sage : GodTermTheme.sand)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background((approval.isSafe ? GodTermTheme.sage : GodTermTheme.sand).opacity(0.16), in: Capsule())
            }

            Text(approval.question)
                .font(.caption.monospaced())
                .foregroundStyle(GodTermTheme.fg)

            HStack(spacing: 8) {
                Button {
                    client.answerApproval(approval, choice: "yes")
                } label: {
                    Text("Approve")
                        .font(.caption.weight(.semibold))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 9)
                        .foregroundStyle(GodTermTheme.bg)
                        .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 10))
                }

                if approval.choices.contains("always") {
                    Button {
                        client.answerApproval(approval, choice: "always")
                    } label: {
                        Text("Always")
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 14)
                            .padding(.vertical, 9)
                            .foregroundStyle(GodTermTheme.fg)
                            .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 10))
                    }
                }

                Button {
                    client.answerApproval(approval, choice: "no")
                } label: {
                    Text("Deny")
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 14)
                        .padding(.vertical, 9)
                        .foregroundStyle(GodTermTheme.coral)
                        .background(GodTermTheme.coral.opacity(0.14), in: RoundedRectangle(cornerRadius: 10))
                }
            }
        }
        .padding(14)
        .background(GodTermTheme.sand.opacity(0.08), in: RoundedRectangle(cornerRadius: 16))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(GodTermTheme.sand.opacity(0.35), lineWidth: 1))
    }
}

private struct InteractivePromptCard: View {
    @EnvironmentObject private var client: GodTermClient
    let tab: GodTermTab
    let prompt: InteractivePromptData
    let onOpenTerminal: () -> Void

    @State private var customOptionIndex: Int? = nil
    @State private var customDraft: String = ""
    @State private var pendingIndex: Int? = nil
    @State private var showRawScreen: Bool = false

    private var accent: Color {
        switch prompt.kind {
        case "permission", "trust", "bypass": return GodTermTheme.sand
        case "plan": return GodTermTheme.sage
        default: return tab.isQwen ? GodTermTheme.mauve : GodTermTheme.sage
        }
    }

    private var headerIcon: String {
        switch prompt.kind {
        case "multi_select": return "checklist"
        case "permission", "trust", "bypass": return "shield.lefthalf.filled"
        case "plan": return "doc.text.magnifyingglass"
        default: return "questionmark.circle.fill"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            // Header row
            HStack(spacing: 8) {
                Image(systemName: headerIcon)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(accent)
                Text(prompt.title.isEmpty ? "\(GodTermTheme.harnessDisplayName(tab.harness)) is asking" : prompt.title)
                    .font(.caption.weight(.bold))
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(1)
                Text(prompt.badgeLabel)
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(accent)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 2)
                    .background(accent.opacity(0.16), in: Capsule())
                Spacer(minLength: 4)
                if client.interactivePromptBusy {
                    ProgressView().scaleEffect(0.75).tint(accent)
                }
                Button {
                    Haptics.light()
                    withAnimation(.easeInOut(duration: 0.16)) { showRawScreen.toggle() }
                } label: {
                    Image(systemName: showRawScreen ? "text.bubble" : "terminal")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(GodTermTheme.dim)
                        .frame(width: 26, height: 24)
                        .background(GodTermTheme.surfaceElevated, in: Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Toggle Raw CLI Prompt")
            }

            // Multi-step wizard tabs (e.g. `← □ Tool type  □ Language  ✓ Submit →`)
            if !prompt.steps.isEmpty {
                HStack(spacing: 6) {
                    Button {
                        Haptics.light()
                        Task { await client.answerInteractivePrompt(for: tab, action: "tab_prev") }
                    } label: {
                        Image(systemName: "chevron.left")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(GodTermTheme.dim)
                            .frame(width: 24, height: 24)
                            .background(GodTermTheme.surfaceElevated, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .disabled(client.interactivePromptBusy)

                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(prompt.steps) { step in
                                HStack(spacing: 4) {
                                    Image(systemName: step.checked || step.isSubmit ? "checkmark.circle.fill" : "square")
                                        .font(.system(size: 10, weight: .semibold))
                                        .foregroundStyle(step.checked ? GodTermTheme.sage : (step.isSubmit ? accent : GodTermTheme.dim))
                                    Text(step.label)
                                        .font(.caption2.weight(.semibold))
                                        .foregroundStyle(GodTermTheme.fg.opacity(0.92))
                                }
                                .padding(.horizontal, 8)
                                .padding(.vertical, 4)
                                .background(GodTermTheme.surfaceElevated, in: Capsule())
                                .overlay(Capsule().stroke(GodTermTheme.borderSubtle, lineWidth: 1))
                            }
                        }
                    }

                    Button {
                        Haptics.light()
                        Task { await client.answerInteractivePrompt(for: tab, action: "tab_next") }
                    } label: {
                        Image(systemName: "chevron.right")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(GodTermTheme.dim)
                            .frame(width: 24, height: 24)
                            .background(GodTermTheme.surfaceElevated, in: Circle())
                    }
                    .buttonStyle(.plain)
                    .disabled(client.interactivePromptBusy)
                }
            }

            // Optional command / context detail block
            if !prompt.detail.isEmpty {
                Text(prompt.detail)
                    .font(.system(size: 12, design: .monospaced))
                    .foregroundStyle(GodTermTheme.fg.opacity(0.92))
                    .padding(10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color(red: 0.055, green: 0.06, blue: 0.07), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(GodTermTheme.borderSubtle, lineWidth: 1))
            }

            // Question text (always fully wrapped, never clipped)
            Text(prompt.question)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(GodTermTheme.fg)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)

            if showRawScreen, let tail = client.screenTails[tab.id], !tail.isEmpty {
                ScrollView(.vertical, showsIndicators: true) {
                    Text(tail)
                        .font(.system(size: 11, design: .monospaced))
                        .foregroundStyle(GodTermTheme.dim)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 160)
                .padding(8)
                .background(Color(red: 0.055, green: 0.06, blue: 0.07), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            }

            // Tappable option cards (hide standalone Next/Submit row when rendered in bottom bar)
            let visibleOptions = prompt.canSubmit
                ? prompt.options.filter { !($0.isSubmit && $0.number == nil) }
                : prompt.options
            VStack(spacing: 8) {
                ForEach(visibleOptions) { opt in
                    let isPending = pendingIndex == opt.index && client.interactivePromptBusy
                    let isActive = opt.checked || (!prompt.multiSelect && opt.selected)
                    VStack(alignment: .leading, spacing: 8) {
                        Button {
                            Haptics.light()
                            if opt.isFreeText {
                                withAnimation(.easeInOut(duration: 0.16)) {
                                    customOptionIndex = (customOptionIndex == opt.index) ? nil : opt.index
                                }
                                return
                            }
                            pendingIndex = opt.index
                            Task {
                                let act = prompt.multiSelect ? "toggle" : "select"
                                await client.answerInteractivePrompt(for: tab, action: act, index: opt.index)
                                pendingIndex = nil
                            }
                        } label: {
                            HStack(alignment: .top, spacing: 10) {
                                // Leading radio / checkbox / number indicator
                                Group {
                                    if isPending {
                                        ProgressView().scaleEffect(0.7).tint(accent)
                                    } else if prompt.multiSelect && !opt.isFreeText && !opt.isSubmit {
                                        Image(systemName: opt.checked ? "checkmark.square.fill" : "square")
                                            .font(.system(size: 17, weight: .semibold))
                                            .foregroundStyle(opt.checked ? accent : GodTermTheme.dim)
                                    } else if opt.isFreeText {
                                        Image(systemName: "pencil.line")
                                            .font(.system(size: 14, weight: .semibold))
                                            .foregroundStyle(accent)
                                    } else if let n = opt.number {
                                        Text("\(n)")
                                            .font(.caption.weight(.bold).monospaced())
                                            .foregroundStyle(opt.selected ? .white : GodTermTheme.fg)
                                            .frame(width: 22, height: 22)
                                            .background(opt.selected ? accent : GodTermTheme.surfaceElevated, in: Circle())
                                    } else {
                                        Image(systemName: opt.selected ? "largecircle.fill.circle" : "circle")
                                            .font(.system(size: 16, weight: .semibold))
                                            .foregroundStyle(opt.selected ? accent : GodTermTheme.dim)
                                    }
                                }
                                .frame(width: 24, alignment: .center)
                                .padding(.top, 1)

                                VStack(alignment: .leading, spacing: 3) {
                                    HStack(spacing: 6) {
                                        Text(opt.label)
                                            .font(.subheadline.weight(.semibold))
                                            .foregroundStyle(GodTermTheme.fg)
                                            .multilineTextAlignment(.leading)
                                            .fixedSize(horizontal: false, vertical: true)
                                        if opt.recommended {
                                            Text("Recommended")
                                                .font(.caption2.weight(.bold))
                                                .foregroundStyle(GodTermTheme.sage)
                                                .padding(.horizontal, 6)
                                                .padding(.vertical, 2)
                                                .background(GodTermTheme.sage.opacity(0.16), in: Capsule())
                                        }
                                        Spacer(minLength: 0)
                                        if let hk = opt.hotkey, !hk.isEmpty {
                                            Text(hk)
                                                .font(.caption2.weight(.semibold).monospaced())
                                                .foregroundStyle(GodTermTheme.dim)
                                                .padding(.horizontal, 6)
                                                .padding(.vertical, 2)
                                                .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 5))
                                        }
                                    }
                                    if !opt.description.isEmpty {
                                        Text(opt.description)
                                            .font(.caption)
                                            .foregroundStyle(GodTermTheme.dim)
                                            .multilineTextAlignment(.leading)
                                            .fixedSize(horizontal: false, vertical: true)
                                    }
                                }
                            }
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(
                                isActive ? accent.opacity(0.14) : GodTermTheme.surface,
                                in: RoundedRectangle(cornerRadius: 12, style: .continuous)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .stroke(isActive ? accent.opacity(0.65) : GodTermTheme.border, lineWidth: 1)
                            )
                        }
                        .buttonStyle(.plain)
                        .disabled(client.interactivePromptBusy)
                        .accessibilityIdentifier("interactiveOption_\(opt.index)")

                        // Inline custom text input when tapping "Type something." / "Other"
                        if customOptionIndex == opt.index {
                            HStack(spacing: 8) {
                                TextField("Type your answer…", text: $customDraft)
                                    .font(.subheadline)
                                    .padding(.horizontal, 11)
                                    .padding(.vertical, 8)
                                    .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(accent.opacity(0.5), lineWidth: 1))
                                    .onSubmit { submitCustom(index: opt.index) }
                                Button("Send") {
                                    submitCustom(index: opt.index)
                                }
                                .font(.caption.weight(.bold))
                                .foregroundStyle(.white)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 8)
                                .background(accent, in: Capsule())
                                .buttonStyle(.plain)
                                .disabled(customDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || client.interactivePromptBusy)
                            }
                            .padding(.horizontal, 4)
                        }
                    }
                }
            }

            // Bottom action bar (Cancel / Open Terminal / Next or Submit)
            HStack(spacing: 8) {
                if prompt.canCancel {
                    Button {
                        Haptics.light()
                        Task { await client.answerInteractivePrompt(for: tab, action: "cancel") }
                    } label: {
                        Text("Cancel")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(GodTermTheme.coral)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 8)
                            .background(GodTermTheme.coral.opacity(0.14), in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .disabled(client.interactivePromptBusy)
                }

                Button {
                    onOpenTerminal()
                } label: {
                    Label("Terminal", systemImage: "terminal")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(GodTermTheme.dim)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 8)
                        .background(GodTermTheme.surfaceElevated, in: Capsule())
                }
                .buttonStyle(.plain)

                Spacer()

                if prompt.canSubmit {
                    let submitTitle = prompt.submitLabel.isEmpty
                        ? (prompt.hasTabs ? "Next" : "Submit")
                        : prompt.submitLabel
                    Button {
                        Haptics.medium()
                        Task { await client.answerInteractivePrompt(for: tab, action: "submit") }
                    } label: {
                        HStack(spacing: 5) {
                            Text(submitTitle)
                            Image(systemName: "arrow.right")
                                .font(.caption2.weight(.bold))
                        }
                        .font(.caption.weight(.bold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .background(accent, in: Capsule())
                    }
                    .buttonStyle(.plain)
                    .disabled(client.interactivePromptBusy)
                    .accessibilityIdentifier("interactiveSubmitButton")
                }
            }
        }
        .padding(14)
        .background(accent.opacity(0.08), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(accent.opacity(0.38), lineWidth: 1))
        .accessibilityIdentifier("interactivePromptCard")
    }

    private func submitCustom(index: Int) {
        let trimmed = customDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        Haptics.medium()
        customDraft = ""
        customOptionIndex = nil
        pendingIndex = index
        Task {
            await client.answerInteractivePrompt(for: tab, action: "custom", index: index, text: trimmed)
            pendingIndex = nil
        }
    }
}

private struct LiveWebTerminalView: View {
    let url: URL
    let tabUid: Int
    let cookies: [HTTPCookie]
    let cookieHeader: String
    let scrollBottomNonce: Int
    let toggleShellNonce: Int

    @State private var isLoading = true

    var body: some View {
        ZStack {
            LiveWebTerminalRepresentable(
                url: url,
                tabUid: tabUid,
                cookies: cookies,
                cookieHeader: cookieHeader,
                scrollBottomNonce: scrollBottomNonce,
                toggleShellNonce: toggleShellNonce,
                isLoading: $isLoading
            )

            if isLoading {
                VStack(spacing: 10) {
                    ProgressView().tint(GodTermTheme.sage)
                    Text("Connecting to live terminal…")
                        .font(.caption)
                        .foregroundStyle(GodTermTheme.dim)
                }
                .padding(18)
                .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
            }
        }
    }
}

private struct LiveWebTerminalRepresentable: UIViewRepresentable {
    let url: URL
    let tabUid: Int
    let cookies: [HTTPCookie]
    let cookieHeader: String
    let scrollBottomNonce: Int
    let toggleShellNonce: Int
    @Binding var isLoading: Bool

    func makeCoordinator() -> Coordinator {
        Coordinator(isLoading: $isLoading)
    }

    func makeUIView(context: Context) -> WKWebView {
        let cfg = WKWebViewConfiguration()
        cfg.allowsInlineMediaPlayback = true
        cfg.websiteDataStore = .default()
        let embedJS = """
        (function(){
          try { sessionStorage.setItem('gt.embed', 'ios'); } catch(e) {}
          document.body && document.body.classList.add('embed-ios');
          if (!document.getElementById('gt-ios-embed-css')) {
            var s = document.createElement('style');
            s.id = 'gt-ios-embed-css';
            s.textContent = 'body.embed-ios{--hh:0px}body.embed-ios #top{display:none!important}#mcomp:not([hidden]) ~ #keyrow #b-ksend{display:none!important}';
            (document.head || document.documentElement).appendChild(s);
          }
          if (!window.__gtScrollBottom) {
            window.__gtScrollBottom = function() {
              document.querySelectorAll('.pane-body').forEach(function(b) {
                b.scrollTop = b.scrollHeight;
                var vp = b.querySelector('.xterm-viewport');
                if (vp) vp.scrollTop = vp.scrollHeight;
              });
            };
          }
        })();
        """
        cfg.userContentController.addUserScript(WKUserScript(source: embedJS, injectionTime: .atDocumentEnd, forMainFrameOnly: true))
        let webView = WKWebView(frame: .zero, configuration: cfg)
        webView.navigationDelegate = context.coordinator
        webView.isOpaque = false
        webView.backgroundColor = UIColor(GodTermTheme.bg)
        webView.scrollView.backgroundColor = UIColor(GodTermTheme.bg)
        webView.scrollView.isScrollEnabled = false
        webView.scrollView.bounces = false
        webView.scrollView.contentInsetAdjustmentBehavior = .never

        context.coordinator.loadAuthenticated(
            webView: webView,
            url: url,
            tabUid: tabUid,
            cookies: cookies,
            cookieHeader: cookieHeader
        )
        return webView
    }

    func updateUIView(_ uiView: WKWebView, context: Context) {
        let sameHost = context.coordinator.lastHost == url.host && context.coordinator.lastPort == url.port
        if sameHost && context.coordinator.didFinishInitialLoad {
            if context.coordinator.lastTabUid != tabUid {
                context.coordinator.lastTabUid = tabUid
                uiView.evaluateJavaScript("window.__gtShowTab && window.__gtShowTab('t\(tabUid)')", completionHandler: nil)
            }
            if context.coordinator.lastScrollNonce != scrollBottomNonce {
                context.coordinator.lastScrollNonce = scrollBottomNonce
                uiView.evaluateJavaScript("window.__gtScrollBottom && window.__gtScrollBottom()", completionHandler: nil)
            }
            if context.coordinator.lastShellNonce != toggleShellNonce {
                context.coordinator.lastShellNonce = toggleShellNonce
                uiView.evaluateJavaScript("window.__gtToggleShell && window.__gtToggleShell()", completionHandler: nil)
            }
        } else if context.coordinator.lastURL != url || context.coordinator.lastCookieHeader != cookieHeader {
            context.coordinator.loadAuthenticated(
                webView: uiView,
                url: url,
                tabUid: tabUid,
                cookies: cookies,
                cookieHeader: cookieHeader
            )
        }
    }

    final class Coordinator: NSObject, WKNavigationDelegate {
        @Binding var isLoading: Bool
        var lastURL: URL?
        var lastHost: String?
        var lastPort: Int?
        var lastTabUid: Int?
        var lastCookieHeader: String = ""
        var lastScrollNonce: Int = 0
        var lastShellNonce: Int = 0
        var didFinishInitialLoad = false

        init(isLoading: Binding<Bool>) {
            _isLoading = isLoading
        }

        func loadAuthenticated(
            webView: WKWebView,
            url: URL,
            tabUid: Int,
            cookies: [HTTPCookie],
            cookieHeader: String
        ) {
            lastURL = url
            lastHost = url.host
            lastPort = url.port
            lastTabUid = tabUid
            lastCookieHeader = cookieHeader
            didFinishInitialLoad = false
            DispatchQueue.main.async { self.isLoading = true }

            let store = webView.configuration.websiteDataStore.httpCookieStore
            let group = DispatchGroup()
            for cookie in cookies {
                group.enter()
                store.setCookie(cookie) { group.leave() }
            }
            group.notify(queue: .main) {
                var req = URLRequest(url: url)
                if !cookieHeader.isEmpty {
                    req.setValue(cookieHeader, forHTTPHeaderField: "Cookie")
                }
                webView.load(req)
            }
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            didFinishInitialLoad = true
            DispatchQueue.main.async { self.isLoading = false }
            if let uid = lastTabUid {
                webView.evaluateJavaScript("window.__gtShowTab && window.__gtShowTab('t\(uid)')", completionHandler: nil)
            }
        }

        func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
            DispatchQueue.main.async { self.isLoading = false }
        }

        func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
            DispatchQueue.main.async { self.isLoading = false }
        }
    }
}
