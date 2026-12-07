import SwiftUI

struct LocalModelsSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss

    @State private var segment = 0 // 0 = Installed & Stats, 1 = Discover & HF Search
    @State private var searchQuery = ""
    @State private var searchSort = "trendingScore"
    @State private var mlxOnly = true
    @State private var searchBusy = false
    @State private var searchResults: [CatalogLocalModel]? = nil
    @State private var searchError: String? = nil
    @State private var searchErrorWasAuth = false
    @State private var needsTokenBanner = false
    @State private var showTokenEditor = false
    @State private var tokenDraft = ""
    @State private var tokenError: String? = nil
    @State private var tokenBusy = false
    @State private var switchingModelId: String? = nil
    @State private var dismissedDlKey = ""
    @State private var confirmDeleteModel: InstalledLocalModel? = nil

    /// Recognize a direct Hugging Face `owner/repo` slug or full `https://huggingface.co/owner/repo` URL.
    private func parseDirectRepo(_ raw: String) -> String? {
        var s = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !s.isEmpty, !s.contains(where: { $0.isWhitespace }) else { return nil }
        for prefix in ["https://huggingface.co/", "http://huggingface.co/", "huggingface.co/"] {
            if s.lowercased().hasPrefix(prefix) {
                s = String(s.dropFirst(prefix.count))
                break
            }
        }
        let parts = s.split(separator: "/").map(String.init)
        guard parts.count >= 2, !parts[0].isEmpty, !parts[1].isEmpty else { return nil }
        let owner = parts[0]
        let repo = parts[1].split(separator: "?").first.map(String.init) ?? parts[1]
        guard !repo.isEmpty, owner != "models", owner != "datasets", owner != "spaces" else { return nil }
        return "\(owner)/\(repo)"
    }

    private var activeQwenTab: GodTermTab? {
        if let activeId = client.activeWorkspaceTabId,
           let t = client.tabs.first(where: { $0.id == activeId && $0.isQwen }) {
            return t
        }
        return client.tabs.first(where: { $0.isQwen })
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Picker("View", selection: $segment) {
                        Text("Installed & Stats").tag(0)
                        Text("Hugging Face").tag(1)
                    }
                    .pickerStyle(.segmented)

                    if let st = client.localModels {
                        if let job = st.downloadJob,
                           job.running || (job.done && (job.error != nil || job.ok || job.cancelled) && dismissedDlKey != "\(job.repoId):\(job.stage):\(job.error ?? ""):\(job.cancelled)") {
                            downloadBanner(job)
                        }
                        if segment == 0 {
                            installedSection(st)
                            statsSection(st)
                        } else {
                            discoverSection(st)
                        }
                    } else {
                        HStack(spacing: 10) {
                            ProgressView().tint(GodTermTheme.mauve)
                            Text("Loading local models & reliability stats…")
                                .font(.subheadline)
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 40)
                    }
                }
                .padding(16)
                .contentShape(Rectangle())
                .onTapGesture { dismissKeyboard() }
            }
            .refreshable {
                await client.fetchLocalModels()
            }
            .scrollDismissesKeyboard(.interactively)
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Local Model Manager")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                        .foregroundStyle(GodTermTheme.fg)
                }
            }
            .task {
                await client.fetchLocalModels()
                while !Task.isCancelled {
                    try? await Task.sleep(nanoseconds: 3_000_000_000)
                    guard !Task.isCancelled else { break }
                    if client.localModels?.downloadJob?.running == true {
                        await client.fetchLocalModels()
                    }
                }
            }
            .alert("Remove Local Model?", isPresented: Binding(
                get: { confirmDeleteModel != nil },
                set: { if !$0 { confirmDeleteModel = nil } }
            )) {
                Button(confirmDeleteModel?.isSymlink == true ? "Unlink Model" : "Delete Model", role: .destructive) {
                    if let m = confirmDeleteModel {
                        confirmDeleteModel = nil
                        Task { await client.deleteLocalModel(m.id, deleteFiles: !m.isSymlink) }
                    }
                }
                Button("Cancel", role: .cancel) { confirmDeleteModel = nil }
            } message: {
                if let m = confirmDeleteModel {
                    Text(m.isSymlink
                         ? "Unlink \(m.id) from oMLX?"
                         : "Permanently delete \(m.id) (~\(String(format: "%.1f", m.sizeGb)) GB) from your Mac?")
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    private func downloadBanner(_ job: LocalModelDownloadJob) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Text(job.running
                     ? "\(job.resumed ? "Resuming" : "Downloading") \(job.repoId)…"
                     : (job.ok ? "Installed \(job.localId)" : (job.cancelled ? "Paused \(job.repoId)" : "Download Failed")))
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(job.error != nil ? GodTermTheme.coral : (job.ok ? GodTermTheme.sage : GodTermTheme.fg))
                    .lineLimit(1)
                Spacer()
                Text(job.running && job.totalBytes > 0 ? "\(job.progressPct)%" : job.stage)
                    .font(.caption2.monospaced())
                    .foregroundStyle(GodTermTheme.dim)
                if job.running {
                    Button("Cancel") {
                        Haptics.medium()
                        Task { await client.cancelLocalModelDownload(deletePartial: false) }
                    }
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(GodTermTheme.coral)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background(GodTermTheme.coral.opacity(0.16), in: Capsule())
                    .buttonStyle(.plain)
                } else {
                    if (job.error != nil || job.cancelled), !job.repoId.isEmpty {
                        Button(job.cancelled ? "Resume" : "Retry") {
                            Haptics.light()
                            dismissedDlKey = ""
                            Task { await client.downloadLocalModel(repoId: job.repoId) }
                        }
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(GodTermTheme.mauve, in: Capsule())
                        .buttonStyle(.plain)
                        if job.cancelled && job.downloadedBytes > 0 {
                            Button("Delete Partial") {
                                Haptics.medium()
                                Task { await client.cancelLocalModelDownload(deletePartial: true) }
                            }
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(GodTermTheme.coral)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 3)
                            .background(GodTermTheme.coral.opacity(0.14), in: Capsule())
                            .buttonStyle(.plain)
                        }
                    }
                    Button {
                        dismissedDlKey = "\(job.repoId):\(job.stage):\(job.error ?? ""):\(job.cancelled)"
                    } label: {
                        Image(systemName: "xmark")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(GodTermTheme.dim)
                            .padding(4)
                    }
                    .buttonStyle(.plain)
                }
            }
            if job.downloadedBytes > 0 || job.totalBytes > 0 {
                let sizeStr = job.totalBytes > 0
                    ? "\(fmtBytes(job.downloadedBytes)) / \(fmtBytes(job.totalBytes))"
                    : "\(fmtBytes(job.downloadedBytes)) downloaded"
                let speedStr = job.running && job.speedMbS > 0.05 ? String(format: " · %.1f MB/s", job.speedMbS) : ""
                let etaStr = job.running ? fmtEta(job.etaSecs) : ""
                let filesStr = job.filesTotal > 0 ? " · \(job.filesDone)/\(job.filesTotal) files" : ""
                Text("\(sizeStr)\(speedStr)\(etaStr)\(filesStr)")
                    .font(.caption2.monospaced())
                    .foregroundStyle(GodTermTheme.dim)
            }
            if job.running {
                ProgressView(value: Double(max(3, job.progressPct)) / 100.0)
                    .tint(GodTermTheme.mauve)
            }
            if let err = job.error, !err.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text(err)
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.coral)
                    if !job.repoId.isEmpty,
                       err.lowercased().contains("gated") || err.lowercased().contains("accept the license"),
                       let repoURL = URL(string: "https://huggingface.co/\(job.repoId)") {
                        Link(destination: repoURL) {
                            HStack(spacing: 4) {
                                Text("Accept License on Hugging Face")
                                Image(systemName: "arrow.up.right")
                            }
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(GodTermTheme.mauve, in: Capsule())
                        }
                    }
                }
            }
        }
        .padding(12)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(job.error != nil ? GodTermTheme.coral.opacity(0.5) : GodTermTheme.mauve.opacity(0.4), lineWidth: 1))
    }

    private func installedSection(_ st: LocalModelsStatus) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Installed on Mac (\(st.ramGb > 0 ? "\(st.ramGb) GB" : "MLX"))")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(GodTermTheme.dim)
                Spacer()
                Text("oMLX \(st.omlxRunning ? "Online" : "Stopped")")
                    .font(.caption2.monospaced())
                    .foregroundStyle(st.omlxRunning ? GodTermTheme.sage : GodTermTheme.sand)
                Button {
                    Haptics.light()
                    Task {
                        await client.updateQwen4Options(["restart_server": true], label: st.omlxRunning ? "Reloading oMLX…" : "Starting oMLX…")
                        await client.fetchLocalModels()
                    }
                } label: {
                    Image(systemName: "arrow.triangle.2.circlepath")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(GodTermTheme.dim)
                        .padding(5)
                        .background(GodTermTheme.surface, in: Circle())
                }
                .buttonStyle(.plain)
                .disabled(client.qwen4Busy || client.localModelsBusy)
                .accessibilityLabel(st.omlxRunning ? "Reload oMLX Server" : "Start oMLX Server")
            }

            ForEach(st.installed) { m in
                HStack(spacing: 10) {
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 6) {
                            Text(m.id)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(GodTermTheme.fg)
                                .lineLimit(1)
                            if m.active {
                                Text("Active")
                                    .font(.caption2.weight(.bold))
                                    .foregroundStyle(GodTermTheme.mauve)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(GodTermTheme.mauve.opacity(0.18), in: Capsule())
                            } else if m.downloading {
                                Text("Downloading")
                                    .font(.caption2.weight(.bold))
                                    .foregroundStyle(GodTermTheme.sand)
                                    .padding(.horizontal, 6)
                                    .padding(.vertical, 2)
                                    .background(GodTermTheme.sand.opacity(0.18), in: Capsule())
                            }
                        }
                        HStack(spacing: 6) {
                            Text(m.quant)
                            if m.sizeGb > 0 {
                                Text("· \(String(format: "%.1f GB", m.sizeGb))")
                            }
                            if let ctx = m.maxModelLen {
                                Text("· \(fmtK(ctx)) ctx")
                            }
                            Text(m.downloading ? "· Downloading" : (m.loadedInServer ? "· Loaded" : "· On disk"))
                                .foregroundStyle(m.loadedInServer ? GodTermTheme.sage : GodTermTheme.dim)
                            if m.isSymlink {
                                Text("· Symlink")
                            }
                        }
                        .font(.caption2.monospaced())
                        .foregroundStyle(GodTermTheme.dim)
                        .lineLimit(1)
                    }
                    Spacer()
                    if !m.active && m.isChatCapable && !m.downloading {
                        let isSwitchingThis = switchingModelId == m.id
                        Button {
                            Haptics.light()
                            switchingModelId = m.id
                            Task {
                                await client.selectLocalModel(m.id, tab: activeQwenTab)
                                switchingModelId = nil
                            }
                        } label: {
                            if isSwitchingThis {
                                HStack(spacing: 4) {
                                    ProgressView().scaleEffect(0.65).tint(.white)
                                    Text("Switching…")
                                }
                            } else {
                                Text("Use")
                            }
                        }
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(GodTermTheme.mauve.opacity(0.55), in: Capsule())
                        .buttonStyle(.plain)
                        .disabled(client.localModelsBusy || switchingModelId != nil)
                    }
                    if !m.active && !m.downloading {
                        Button {
                            confirmDeleteModel = m
                        } label: {
                            Image(systemName: "trash")
                                .font(.caption)
                                .foregroundStyle(GodTermTheme.coral)
                                .padding(7)
                                .background(GodTermTheme.coral.opacity(0.12), in: Circle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(12)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(m.active ? GodTermTheme.mauve.opacity(0.55) : GodTermTheme.border, lineWidth: 1))
            }
        }
    }

    private func statsSection(_ st: LocalModelsStatus) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Usage History & Reliability Scorecard")
                .font(.caption.weight(.semibold))
                .foregroundStyle(GodTermTheme.dim)
                .padding(.top, 4)

            if st.stats.isEmpty {
                Text("No local inference turns logged yet.")
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.faint)
                    .padding(12)
            } else {
                ForEach(st.stats) { s in
                    let rateColor = s.successRatePct >= 98 ? GodTermTheme.sage : (s.successRatePct >= 90 ? GodTermTheme.sand : GodTermTheme.coral)
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text(s.modelId)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(GodTermTheme.fg)
                                .lineLimit(1)
                            Spacer()
                            Text(String(format: "%.1f%% OK", s.successRatePct))
                                .font(.caption2.weight(.bold).monospaced())
                                .foregroundStyle(rateColor)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 2)
                                .background(rateColor.opacity(0.16), in: Capsule())
                        }
                        HStack(spacing: 10) {
                            Label("\(s.successTurns) ok / \(s.failedTurns) fail", systemImage: "checkmark.circle")
                            if s.oomAborts > 0 {
                                Text("(\(s.oomAborts) OOM)")
                                    .foregroundStyle(GodTermTheme.coral)
                            }
                            Spacer()
                            Text(String(format: "%.1f tok/s (pk %.1f)", s.avgTokPerSec, s.peakTokPerSec))
                                .foregroundStyle(GodTermTheme.mauve)
                        }
                        .font(.caption2.monospaced())
                        .foregroundStyle(GodTermTheme.dim)

                        HStack {
                            Text("\(fmtK(s.totalOutputTokens)) out tok · max \(fmtK(s.maxContextTokens)) ctx")
                            Spacer()
                            if !s.lastUsed.isEmpty {
                                Text(s.lastUsed)
                            }
                        }
                        .font(.caption2.monospaced())
                        .foregroundStyle(GodTermTheme.faint)
                    }
                    .padding(12)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
                }
            }
        }
    }

    private func discoverSection(_ st: LocalModelsStatus) -> some View {
        let directRepo = parseDirectRepo(searchQuery)
        return VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                TextField("Search HF or paste owner/repo…", text: $searchQuery)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .font(.subheadline)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 9)
                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 11, style: .continuous).stroke(directRepo != nil ? GodTermTheme.mauve : GodTermTheme.border, lineWidth: 1))
                    .onSubmit {
                        if let repo = directRepo {
                            dismissKeyboard()
                            dismissedDlKey = ""
                            Task { await client.downloadLocalModel(repoId: repo, hfToken: tokenDraft.isEmpty ? nil : tokenDraft) }
                        } else {
                            runSearch()
                        }
                    }

                if let repo = directRepo {
                    Button {
                        Haptics.medium()
                        dismissKeyboard()
                        dismissedDlKey = ""
                        Task { await client.downloadLocalModel(repoId: repo, hfToken: tokenDraft.isEmpty ? nil : tokenDraft) }
                    } label: {
                        Text("Download")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 12)
                            .frame(height: 36)
                    }
                    .background(GodTermTheme.mauve, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
                    .buttonStyle(.plain)
                    .disabled(st.downloadJob?.running == true)
                } else {
                    Button {
                        dismissKeyboard()
                        runSearch()
                    } label: {
                        if searchBusy {
                            ProgressView().scaleEffect(0.8).tint(.white)
                                .frame(width: 60, height: 36)
                        } else {
                            Text("Search")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.white)
                                .frame(width: 60, height: 36)
                        }
                    }
                    .background(GodTermTheme.mauve, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
                    .buttonStyle(.plain)
                    .disabled(searchBusy)
                }
            }

            HStack(spacing: 6) {
                ForEach([("trendingScore", "Trending"), ("downloads", "Downloads"), ("likes", "Likes")], id: \.0) { key, lbl in
                    let on = searchSort == key
                    Button(lbl) {
                        searchSort = key
                        runSearch()
                    }
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(on ? .white : GodTermTheme.dim)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(on ? GodTermTheme.mauve.opacity(0.4) : GodTermTheme.surface, in: Capsule())
                    .buttonStyle(.plain)
                }
                Spacer()
                Button(mlxOnly ? "MLX ✓" : "All") {
                    mlxOnly.toggle()
                    runSearch()
                }
                .font(.caption2.weight(.semibold))
                .foregroundStyle(mlxOnly ? GodTermTheme.sage : GodTermTheme.dim)
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(GodTermTheme.surface, in: Capsule())
                .buttonStyle(.plain)

                Button {
                    showTokenEditor.toggle()
                    tokenError = nil
                } label: {
                    Text(st.hfTokenConfigured ? "HF ✓" : "HF Token")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(st.hfTokenConfigured ? GodTermTheme.sage : GodTermTheme.dim)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 6)
                        .background(
                            (st.hfTokenConfigured ? GodTermTheme.sage.opacity(0.14) : GodTermTheme.surface),
                            in: Capsule()
                        )
                }
                .buttonStyle(.plain)
            }

            // Expandable HF Token Card (only shown when requested or on actual 401/403 error)
            if showTokenEditor || needsTokenBanner {
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text(needsTokenBanner ? "Hugging Face Read Token Required" : (st.hfTokenConfigured ? "HF Token (\(st.hfTokenMasked ?? "Saved"))" : "Hugging Face Token"))
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(needsTokenBanner ? GodTermTheme.sand : GodTermTheme.fg)
                        Spacer()
                        if let tokURL = URL(string: "https://huggingface.co/settings/tokens") {
                            Link("Create Token ↗", destination: tokURL)
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(GodTermTheme.mauve)
                        }
                        Button {
                            showTokenEditor = false
                            needsTokenBanner = false
                            tokenError = nil
                        } label: {
                            Image(systemName: "xmark")
                                .font(.caption2.weight(.bold))
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .buttonStyle(.plain)
                    }
                    HStack(spacing: 6) {
                        SecureField(st.hfTokenConfigured ? "Paste new hf_… to replace" : "hf_… (for gated repos)", text: $tokenDraft)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .font(.caption.monospaced())
                            .padding(.horizontal, 10)
                            .padding(.vertical, 7)
                            .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                        Button(tokenBusy ? "…" : "Save") {
                            let t = tokenDraft.trimmingCharacters(in: .whitespacesAndNewlines)
                            guard !t.isEmpty else {
                                tokenError = "Paste a Hugging Face Read token (hf_…) first."
                                return
                            }
                            let retrySearch = searchErrorWasAuth
                            tokenBusy = true
                            tokenError = nil
                            Task {
                                let err = await client.setHuggingFaceToken(t)
                                tokenBusy = false
                                if let err, !err.isEmpty {
                                    tokenError = err
                                } else {
                                    tokenDraft = ""
                                    tokenError = nil
                                    needsTokenBanner = false
                                    showTokenEditor = false
                                    searchError = nil
                                    searchErrorWasAuth = false
                                    if retrySearch { runSearch() }
                                }
                            }
                        }
                        .disabled(tokenBusy)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 7)
                        .background(GodTermTheme.mauve.opacity(0.45), in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                        .buttonStyle(.plain)
                        if st.hfTokenConfigured {
                            Button("Clear") {
                                tokenDraft = ""
                                tokenError = nil
                                showTokenEditor = false
                                Task { await client.setHuggingFaceToken("") }
                            }
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(GodTermTheme.coral)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 7)
                            .background(GodTermTheme.coral.opacity(0.14), in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                            .buttonStyle(.plain)
                        }
                    }
                    if let tokErr = tokenError, !tokErr.isEmpty {
                        Text(tokErr)
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.coral)
                    }
                }
                .padding(11)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(needsTokenBanner ? GodTermTheme.sand : GodTermTheme.border, lineWidth: 1))
            }

            if let err = searchError, !err.isEmpty {
                HStack(spacing: 8) {
                    Text(err)
                        .font(.caption)
                        .foregroundStyle(GodTermTheme.coral)
                    Spacer()
                    Button("Retry") { runSearch() }
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(GodTermTheme.mauve, in: Capsule())
                        .buttonStyle(.plain)
                    Button {
                        searchError = nil
                        searchErrorWasAuth = false
                    } label: {
                        Image(systemName: "xmark")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(GodTermTheme.dim)
                    }
                    .buttonStyle(.plain)
                }
                .padding(10)
                .background(GodTermTheme.coral.opacity(0.12), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            }

            let items = searchResults ?? st.curated
            Text(searchResults != nil ? "Hugging Face Results (\(items.count))" : "Popular MLX Models (Curated)")
                .font(.caption.weight(.semibold))
                .foregroundStyle(GodTermTheme.dim)

            ForEach(items) { m in
                VStack(alignment: .leading, spacing: 6) {
                    HStack(alignment: .top) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(m.name)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(GodTermTheme.fg)
                            Text(m.repoId)
                                .font(.caption2.monospaced())
                                .foregroundStyle(GodTermTheme.mauve)
                                .lineLimit(1)
                        }
                        Spacer()
                        ramFitBadge(m.ramFit, ramGb: st.ramGb)
                    }
                    if !m.summary.isEmpty {
                        Text(m.summary)
                            .font(.caption)
                            .foregroundStyle(GodTermTheme.dim)
                            .lineLimit(2)
                    }
                    HStack(spacing: 8) {
                        if m.estGb > 0 { Text("~\(String(format: "%.0f", m.estGb)) GB") }
                        if let dl = m.downloads { Text("↓ \(fmtK(dl))") }
                        if let lk = m.likes { Text("♥ \(fmtK(lk))") }
                        Spacer()
                        if let url = URL(string: m.hfUrl) {
                            Link("HF ↗", destination: url)
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        if m.installed {
                            Text("Installed ✓")
                                .font(.caption2.weight(.bold))
                                .foregroundStyle(GodTermTheme.sage)
                        } else {
                            Button("Download") {
                                Haptics.medium()
                                Task { await client.downloadLocalModel(repoId: m.repoId, hfToken: tokenDraft.isEmpty ? nil : tokenDraft) }
                            }
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(GodTermTheme.mauve, in: Capsule())
                            .buttonStyle(.plain)
                            .disabled(st.downloadJob?.running == true)
                        }
                    }
                    .font(.caption2.monospaced())
                    .foregroundStyle(GodTermTheme.faint)
                }
                .padding(12)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(m.installed ? GodTermTheme.sage.opacity(0.35) : GodTermTheme.border, lineWidth: 1))
            }
        }
    }

    private func ramFitBadge(_ fit: String, ramGb: Int) -> some View {
        let (lbl, col): (String, Color) = {
            switch fit {
            case "great": return ("Fits \(ramGb > 0 ? "\(ramGb)G" : "Mac")", GodTermTheme.sage)
            case "tight": return ("Tight", GodTermTheme.sand)
            case "needs_ple": return ("PLE SSD", GodTermTheme.sand)
            default: return ("Too Large", GodTermTheme.coral)
            }
        }()
        return Text(lbl)
            .font(.caption2.weight(.bold))
            .foregroundStyle(col)
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(col.opacity(0.16), in: Capsule())
    }

    private func runSearch() {
        searchBusy = true
        searchError = nil
        searchErrorWasAuth = false
        Task {
            let res = await client.searchHuggingFaceModels(query: searchQuery, sort: searchSort, mlxOnly: mlxOnly)
            searchBusy = false
            searchResults = res.results
            if res.needsToken {
                needsTokenBanner = true
                showTokenEditor = true
                searchErrorWasAuth = true
            } else {
                needsTokenBanner = false
            }
            searchError = res.error
        }
    }

    private func fmtBytes(_ b: Int64) -> String {
        if b >= 1_073_741_824 { return String(format: "%.2f GB", Double(b) / 1_073_741_824.0) }
        return String(format: "%.0f MB", Double(b) / 1_048_576.0)
    }

    private func fmtEta(_ secs: Int?) -> String {
        guard let s = secs, s > 0 else { return "" }
        if s < 60 { return " · ~\(s)s left" }
        let m = s / 60
        if m < 60 { return " · ~\(m)m \(s % 60)s left" }
        return " · ~\(m / 60)h \(m % 60)m left"
    }

    private func fmtK(_ n: Int) -> String {
        if n >= 1_000_000 { return String(format: "%.1fM", Double(n) / 1_000_000.0) }
        if n >= 1_000 { return String(format: "%.1fk", Double(n) / 1_000.0) }
        return "\(n)"
    }
}
