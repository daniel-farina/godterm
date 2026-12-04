import PhotosUI
import SwiftUI
import UIKit
import WebKit

private struct UploadedImageAttachment: Identifiable {
    let id = UUID()
    let thumbnail: UIImage
    let macPath: String
}

struct TabWorkspaceView: View {
    @EnvironmentObject private var client: GodTermClient
    @EnvironmentObject private var voice: VoiceManager
    @Environment(\.dismiss) private var dismiss
    let tabId: String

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
    @State private var showRenameAlert = false
    @State private var renameDraft = ""
    @State private var showForceArchiveAlert = false
    @State private var forceArchiveReason = ""
    @State private var didApplyLaunchMode = false
    @State private var scrollBottomNonce: Int = 0
    @State private var toggleShellNonce: Int = 0

    @FocusState private var composerFocused: Bool

    enum WorkspaceMode: String, CaseIterable {
        case chat = "Chat"
        case terminal = "Terminal"
    }

    private var tab: GodTermTab? {
        client.tabs.first(where: { $0.id == tabId })
    }

    private var turns: [TranscriptTurn] {
        client.transcripts[tabId] ?? []
    }

    private var tabApprovals: [GodTermApproval] {
        guard let tab else { return [] }
        return client.approvals.filter { $0.matches(tabUid: tab.uid) }
    }

    private var canSend: Bool {
        (!draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !attachments.isEmpty) && !isSending
    }

    var body: some View {
        VStack(spacing: 0) {
            if let tab {
                modeHeader(tab: tab)

                if mode == .chat {
                    chatStreamView(tab: tab)
                    zeroLagComposerBar(tab: tab)
                } else {
                    terminalView(tab: tab)
                }
            } else {
                ContentUnavailableView("Tab Closed", systemImage: "terminal", description: Text("This tab is no longer open on your Mac."))
            }
        }
        .background(GodTermTheme.bg.ignoresSafeArea())
        .navigationTitle(tab?.name ?? "Tab")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .toolbar {
            ToolbarItemGroup(placement: .topBarTrailing) {
                if mode == .terminal {
                    Button {
                        Haptics.light()
                        toggleShellNonce &+= 1
                    } label: {
                        Image(systemName: "terminal")
                            .foregroundStyle(GodTermTheme.fg)
                    }
                    .accessibilityLabel("Toggle Shared Shell")

                    Button {
                        Haptics.light()
                        scrollBottomNonce &+= 1
                    } label: {
                        Image(systemName: "arrow.down.to.line.compact")
                            .foregroundStyle(GodTermTheme.sand)
                    }
                    .accessibilityLabel("Scroll to Bottom")
                }

                if let tab, tab.isWorking {
                    Button {
                        Task { await client.interruptTab(tab) }
                    } label: {
                        Image(systemName: "stop.circle.fill")
                            .foregroundStyle(GodTermTheme.coral)
                    }
                    .accessibilityLabel("Interrupt Agent")
                }

                Menu {
                    if let tab {
                        Button {
                            Task { await reloadTranscript() }
                        } label: {
                            Label("Refresh Transcript", systemImage: "arrow.clockwise")
                        }

                        Button {
                            showGitSheet = true
                        } label: {
                            Label("Git Status & Changes", systemImage: "arrow.triangle.branch")
                        }

                        Button {
                            Task { await client.togglePin(tab: tab) }
                        } label: {
                            Label(tab.pinned ? "Unpin Tab" : "Pin Tab", systemImage: tab.pinned ? "pin.slash" : "pin")
                        }

                        Button {
                            renameDraft = tab.name
                            showRenameAlert = true
                        } label: {
                            Label("Rename Tab", systemImage: "pencil")
                        }

                        if tab.isWorking {
                            Button {
                                Task { await client.interruptTab(tab) }
                            } label: {
                                Label("Interrupt (Esc)", systemImage: "stop.circle")
                            }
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
                            Task {
                                await client.closeTab(tab)
                                dismiss()
                            }
                        } label: {
                            Label("Close Tab", systemImage: "xmark.circle")
                        }
                    }
                } label: {
                    Image(systemName: "ellipsis.circle")
                        .foregroundStyle(GodTermTheme.fg)
                }
            }
        }
        .sheet(isPresented: $showGitSheet) {
            if let tab {
                GitStatusSheet(tab: tab)
            }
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
        .task(id: "\(tabId)-\(mode.rawValue)") {
            if !didApplyLaunchMode {
                didApplyLaunchMode = true
                if ProcessInfo.processInfo.arguments.contains("-terminal") {
                    mode = .terminal
                }
                if ProcessInfo.processInfo.arguments.contains("-open-git") {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                        showGitSheet = true
                    }
                }
            }
            loadDraft()
            guard mode == .chat else { return }
            await reloadTranscript(showSpinner: turns.isEmpty)
            // Live auto-refresh loop: 2.5s when working/approval, 6s when idle
            while !Task.isCancelled {
                let fast = (tab?.isWorking == true) || (tab?.needsAttention == true)
                let delayNs: UInt64 = fast ? 2_500_000_000 : 6_000_000_000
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
        }
        .onChange(of: draft) { _, newValue in
            UserDefaults.standard.set(newValue, forKey: "godterm.draft.\(tabId)")
        }
        .onChange(of: selectedPhotos) { _, items in
            guard !items.isEmpty, let tab else { return }
            selectedPhotos = []
            Task { await handlePickedPhotos(items, for: tab) }
        }
    }

    private func modeHeader(tab: GodTermTab) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                HarnessBadgeView(harness: tab.harness, boxSize: 24, cornerRadius: 6)

                VStack(alignment: .leading, spacing: 2) {
                    Text(tab.folder)
                        .font(.caption2.monospaced())
                        .foregroundStyle(GodTermTheme.dim)
                        .lineLimit(1)

                    if let git = tab.gitFacts {
                        Button {
                            Haptics.light()
                            showGitSheet = true
                        } label: {
                            HStack(spacing: 4) {
                                Image(systemName: "arrow.triangle.branch")
                                    .font(.system(size: 9))
                                Text(git.branch)
                                    .lineLimit(1)
                                if git.dirty > 0 {
                                    Text("+\(git.dirty)")
                                        .foregroundStyle(GodTermTheme.sand)
                                }
                                if git.unpushed > 0 {
                                    Text("↑\(git.unpushed)")
                                        .foregroundStyle(GodTermTheme.sage)
                                }
                            }
                            .font(.caption2.monospacedDigit().weight(.medium))
                            .foregroundStyle(GodTermTheme.slate)
                        }
                        .buttonStyle(.plain)
                    }
                }

                Spacer(minLength: 4)

                Picker("Mode", selection: $mode) {
                    ForEach(WorkspaceMode.allCases, id: \.self) { m in
                        Text(m.rawValue).tag(m)
                    }
                }
                .pickerStyle(.segmented)
                .frame(width: 158)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .background(GodTermTheme.surface)

            Divider().overlay(GodTermTheme.border)
        }
    }

    private func chatStreamView(tab: GodTermTab) -> some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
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
                        ForEach(turns) { turn in
                            TurnView(turn: turn, harness: tab.harness)
                        }
                    }

                    if tab.isWorking {
                        HStack(spacing: 8) {
                            ProgressView()
                                .scaleEffect(0.8)
                                .tint(GodTermTheme.sage)
                            Text("\(GodTermTheme.harnessDisplayName(tab.harness)) is working…")
                                .font(.caption.weight(.medium))
                                .foregroundStyle(GodTermTheme.sage)
                            Spacer(minLength: 0)
                            Button("Stop") {
                                Task { await client.interruptTab(tab) }
                            }
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(GodTermTheme.coral)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(GodTermTheme.coral.opacity(0.14), in: Capsule())
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .background(GodTermTheme.sage.opacity(0.10), in: RoundedRectangle(cornerRadius: 12))
                    }

                    Color.clear
                        .frame(height: 1)
                        .id("bottom")
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 14)
            }
            .onChange(of: turns.count) { _, _ in
                withAnimation {
                    proxy.scrollTo("bottom", anchor: .bottom)
                }
            }
            .onChange(of: turns.last?.assistant.count) { _, _ in
                withAnimation {
                    proxy.scrollTo("bottom", anchor: .bottom)
                }
            }
        }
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

    private func zeroLagComposerBar(tab: GodTermTab) -> some View {
        VStack(spacing: 0) {
            Divider().overlay(GodTermTheme.border)

            // Quick terminal keys bar
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    quickKeyButton("Esc", sequence: "\u{1b}", tab: tab)
                    quickKeyButton("Tab", sequence: "\t", tab: tab)
                    quickKeyButton("Ctrl+C", sequence: "\u{03}", tab: tab, tint: GodTermTheme.coral)
                    quickKeyButton("↑", sequence: "\u{1b}[A", tab: tab)
                    quickKeyButton("↓", sequence: "\u{1b}[B", tab: tab)
                    quickKeyButton("Enter", sequence: "\r", tab: tab)

                    Spacer(minLength: 4)

                    HStack(spacing: 4) {
                        Image(systemName: "bolt.fill")
                            .font(.system(size: 9))
                        Text("0ms local")
                            .font(.caption2.weight(.medium))
                    }
                    .foregroundStyle(GodTermTheme.sage.opacity(0.9))
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(GodTermTheme.sage.opacity(0.10), in: Capsule())
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 7)
            }
            .background(GodTermTheme.surface.opacity(0.85))

            // Voice dictation live status strip
            if isDictatingHere && voice.isListening {
                HStack(spacing: 8) {
                    AudioLevelBars(level: voice.audioLevel, color: GodTermTheme.coral)
                    Text("Listening — speaking directly into draft…")
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(1)
                    Spacer()
                    Button("Done") {
                        voice.stopListening(commit: true)
                        isDictatingHere = false
                    }
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(GodTermTheme.bg)
                    .padding(.horizontal, 9)
                    .padding(.vertical, 3)
                    .background(GodTermTheme.sage, in: Capsule())
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .background(GodTermTheme.coral.opacity(0.12))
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
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
                .background(GodTermTheme.sand.opacity(0.10))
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
                                    .frame(width: 52, height: 52)
                                    .clipShape(RoundedRectangle(cornerRadius: 9))
                                    .overlay(RoundedRectangle(cornerRadius: 9).stroke(GodTermTheme.border, lineWidth: 1))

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
                                ProgressView().scaleEffect(0.75).tint(GodTermTheme.sage)
                                Text("Uploading…")
                                    .font(.caption2)
                                    .foregroundStyle(GodTermTheme.dim)
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 8)
                            .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 9))
                        }
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                }
                .background(GodTermTheme.surface)
            }

            // Native zero-lag SwiftUI composer row
            HStack(alignment: .bottom, spacing: 8) {
                PhotosPicker(
                    selection: $selectedPhotos,
                    maxSelectionCount: 4,
                    matching: .images
                ) {
                    Image(systemName: "photo.badge.plus")
                        .font(.system(size: 18, weight: .medium))
                        .foregroundStyle(GodTermTheme.dim)
                        .frame(width: 34, height: 36)
                }
                .disabled(isUploadingImage)
                .accessibilityLabel("Attach Photo")

                TextField(
                    tab.isWorking ? "Queue follow-up (instant local typing)…" : "Message \(tab.name) — instant typing…",
                    text: $draft,
                    axis: .vertical
                )
                .lineLimit(1...5)
                .focused($composerFocused)
                .font(.subheadline)
                .foregroundStyle(GodTermTheme.fg)
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(GodTermTheme.bg, in: RoundedRectangle(cornerRadius: 16))
                .overlay(RoundedRectangle(cornerRadius: 16).stroke(isDictatingHere && voice.isListening ? GodTermTheme.coral.opacity(0.6) : GodTermTheme.border, lineWidth: 1))

                // Voice dictation mic button
                Button {
                    toggleDictation()
                } label: {
                    Image(systemName: (isDictatingHere && voice.isListening) ? "stop.circle.fill" : "mic.circle.fill")
                        .font(.system(size: 32))
                        .foregroundStyle(
                            (isDictatingHere && voice.isListening)
                                ? GodTermTheme.coral
                                : GodTermTheme.slate
                        )
                }
                .accessibilityLabel(isDictatingHere && voice.isListening ? "Stop Dictation" : "Dictate Prompt")

                Button {
                    submitComposer(for: tab)
                } label: {
                    Image(systemName: "arrow.up.circle.fill")
                        .font(.system(size: 32))
                        .foregroundStyle(canSend ? GodTermTheme.sage : GodTermTheme.faint)
                }
                .disabled(!canSend)
                .accessibilityLabel("Send Prompt")
            }
            .padding(.horizontal, 10)
            .padding(.top, 6)
            .padding(.bottom, 10)
            .background(GodTermTheme.surface)
        }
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

    private func submitComposer(for tab: GodTermTab) {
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
        UserDefaults.standard.removeObject(forKey: "godterm.draft.\(tabId)")
        isSending = true

        Task {
            let ok = await client.sendPrompt(to: tab, text: msg, imagePaths: paths)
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
        draft = UserDefaults.standard.string(forKey: "godterm.draft.\(tabId)") ?? ""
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

private struct TurnView: View {
    let turn: TranscriptTurn
    let harness: String
    @State private var showTools = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if !turn.user.isEmpty {
                HStack {
                    Spacer(minLength: 36)
                    Text(turn.user)
                        .font(.subheadline)
                        .foregroundStyle(GodTermTheme.fg)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 10)
                        .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 16))
                        .overlay(RoundedRectangle(cornerRadius: 16).stroke(GodTermTheme.border, lineWidth: 1))
                }
            }

            if !turn.tools.isEmpty {
                Button {
                    withAnimation(.easeInOut(duration: 0.18)) {
                        showTools.toggle()
                    }
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: "bolt.fill")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.sand)
                        Text("\(turn.tools.count) tool \(turn.tools.count == 1 ? "call" : "calls")")
                            .font(.caption.weight(.medium))
                            .foregroundStyle(GodTermTheme.dim)
                        Image(systemName: showTools ? "chevron.up" : "chevron.down")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.faint)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
                    .background(GodTermTheme.surface, in: Capsule())
                    .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
                }
                .buttonStyle(.plain)

                if showTools {
                    let uniqueTools = Array(Set(turn.tools)).sorted()
                    Text(uniqueTools.joined(separator: " · "))
                        .font(.caption2.monospaced())
                        .foregroundStyle(GodTermTheme.faint)
                        .padding(.horizontal, 10)
                }
            }

            if !turn.assistant.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 6) {
                        HarnessLogoView(harness: harness, size: 13)
                        Text(GodTermTheme.harnessDisplayName(harness))
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(GodTermTheme.harnessColor(harness))
                    }
                    Text(LocalizedStringKey(turn.assistant))
                        .font(.subheadline)
                        .foregroundStyle(GodTermTheme.fg)
                        .textSelection(.enabled)
                }
                .padding(14)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16))
                .overlay(RoundedRectangle(cornerRadius: 16).stroke(GodTermTheme.border, lineWidth: 1))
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
            s.textContent = 'body.embed-ios{--hh:0px}body.embed-ios #top{display:none!important}';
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
