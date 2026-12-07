import SwiftUI

struct Qwen4OptionsSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss
    @State private var showBusyConfirm = false
    @State private var showModelManager = false

    private var anyQwenWorking: Bool {
        client.tabs.contains { $0.isQwen && $0.isWorking }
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
                VStack(alignment: .leading, spacing: 16) {
                    if let opts = client.qwen4Options {
                        headerBanner(opts)
                        modelManagerShortcut(opts)
                        loopDepthCard(opts)
                        togglesCard(opts)
                        autoCompactCard(opts)
                        memoryGuardCard(opts)
                        if let qTab = activeQwenTab {
                            fastCompactButton(tab: qTab, opts: opts)
                        }
                        reloadButton(opts)
                    } else {
                        HStack(spacing: 10) {
                            ProgressView().tint(GodTermTheme.mauve)
                            Text("Loading local MLX / oMLX status…")
                                .font(.subheadline)
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 40)
                    }
                }
                .padding(16)
            }
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Local MLX / oMLX")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                        .foregroundStyle(GodTermTheme.fg)
                }
            }
            .task {
                await client.fetchQwen4Options()
                await client.fetchLocalModels()
            }
            .sheet(isPresented: $showModelManager) {
                LocalModelsSheet()
            }
            .alert("Reload oMLX Server?", isPresented: $showBusyConfirm) {
                Button("Reload Now", role: .destructive) {
                    Task { await client.updateQwen4Options(["restart_server": true]) }
                }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("A Qwen4 tab is currently working. Reloading oMLX interrupts active generation while keeping your conversation saved.")
            }
        }
        .preferredColorScheme(.dark)
    }

    private func headerBanner(_ opts: Qwen4OptionsStatus) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                Circle()
                    .fill(opts.serverRunning ? GodTermTheme.sage : GodTermTheme.sand)
                    .frame(width: 8, height: 8)
                VStack(alignment: .leading, spacing: 2) {
                    Text(opts.activeModel)
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(1)
                    Text(opts.serverRunning
                         ? "oMLX Live · Active Depth T=\(opts.activeLoopDepth)\(opts.loopCdOmega > 0.001 ? " + LoopCD" : "")"
                         : "oMLX Server Stopped")
                        .font(.caption)
                        .foregroundStyle(GodTermTheme.dim)
                }
                Spacer()
                if client.qwen4Busy {
                    ProgressView().scaleEffect(0.8).tint(GodTermTheme.mauve)
                } else if opts.restartNeeded {
                    Text("Reload")
                        .font(.caption2.weight(.bold))
                        .foregroundStyle(GodTermTheme.sand)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(GodTermTheme.sand.opacity(0.16), in: Capsule())
                }
            }

            if let act = opts.liveActivity, !act.summary.isEmpty {
                Divider().overlay(GodTermTheme.borderSubtle)
                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 6) {
                        Image(systemName: act.isPrefilling ? "gauge.with.dots.needle.67percent" : "bolt.horizontal.circle.fill")
                            .font(.caption2)
                            .foregroundStyle(act.throttled ? GodTermTheme.sand : GodTermTheme.mauve)
                        Text(act.summary)
                            .font(.caption.monospaced())
                            .foregroundStyle(act.throttled ? GodTermTheme.sand : GodTermTheme.fg.opacity(0.9))
                            .lineLimit(2)
                        Spacer(minLength: 0)
                        if let gb = act.memoryGb {
                            Text(String(format: "%.1f GB", gb))
                                .font(.caption2.monospaced())
                                .foregroundStyle(GodTermTheme.faint)
                        }
                    }
                    if let progress = act.prefillProgress {
                        ProgressView(value: progress)
                            .tint(act.throttled ? GodTermTheme.sand : GodTermTheme.mauve)
                    }
                }
            }
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
        .accessibilityIdentifier("qwen4HeaderBanner")
    }

    private func modelManagerShortcut(_ opts: Qwen4OptionsStatus) -> some View {
        let installed = (client.localModels?.installed ?? []).filter(\.isChatCapable)
        let readyModels = installed.filter { !$0.downloading }
        let count = max(installed.count, 1)
        return VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Active Model")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                Text("\(count) installed")
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(GodTermTheme.sage)
                    .padding(.horizontal, 7)
                    .padding(.vertical, 2)
                    .background(GodTermTheme.sage.opacity(0.16), in: Capsule())
                Spacer()
                Button {
                    Haptics.light()
                    showModelManager = true
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: "square.stack.3d.up.fill")
                            .font(.caption2)
                        Text("Manage & HF")
                            .font(.caption.weight(.semibold))
                    }
                    .foregroundStyle(GodTermTheme.mauve)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
                    .background(GodTermTheme.mauve.opacity(0.15), in: Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("openLocalModelManagerButton")
            }

            if !readyModels.isEmpty {
                Menu {
                    ForEach(readyModels) { m in
                        Button {
                            guard !m.active else { return }
                            Haptics.light()
                            Task { await client.selectLocalModel(m.id, tab: activeQwenTab) }
                        } label: {
                            let sz = m.sizeGb > 0 ? String(format: " (%.1f GB)", m.sizeGb) : ""
                            Label("\(m.id)\(sz)", systemImage: m.active ? "checkmark" : "cpu")
                        }
                    }
                    Divider()
                    Button {
                        showModelManager = true
                    } label: {
                        Label("Download & Manage Models…", systemImage: "arrow.down.circle")
                    }
                } label: {
                    HStack(spacing: 8) {
                        Text(opts.activeModel)
                            .font(.caption.weight(.semibold).monospaced())
                            .foregroundStyle(GodTermTheme.fg)
                            .lineLimit(1)
                        Spacer()
                        if client.localModelsBusy {
                            ProgressView().scaleEffect(0.7).tint(GodTermTheme.mauve)
                        } else {
                            Image(systemName: "chevron.up.chevron.down")
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(GodTermTheme.dim)
                        }
                    }
                    .padding(.horizontal, 11)
                    .padding(.vertical, 9)
                    .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
                }
                .disabled(client.localModelsBusy)
            } else {
                Button {
                    Haptics.light()
                    showModelManager = true
                } label: {
                    HStack(spacing: 8) {
                        Text("Switch, download from Hugging Face & view reliability stats")
                            .font(.caption)
                            .foregroundStyle(GodTermTheme.dim)
                            .lineLimit(1)
                        Spacer()
                        Image(systemName: "chevron.right")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(GodTermTheme.faint)
                    }
                }
                .buttonStyle(.plain)
            }
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func loopDepthCard(_ opts: Qwen4OptionsStatus) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Text("Looped Depth")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(GodTermTheme.fg)
                        if opts.loopDepth > 1 {
                            Text("T=\(opts.loopDepth)")
                                .font(.caption2.weight(.bold))
                                .foregroundStyle(GodTermTheme.mauve)
                                .padding(.horizontal, 7)
                                .padding(.vertical, 2)
                                .background(GodTermTheme.mauve.opacity(0.18), in: Capsule())
                        }
                    }
                    Text(opts.loopAdapterInstalled
                         ? "Recurrent middle layers L12..27 · +18.3 pp LiveCodeBench"
                         : "Auto-downloads 23 MB Looped-Qwen4 sidecar when enabled")
                        .font(.caption)
                        .foregroundStyle(GodTermTheme.dim)
                }
                Spacer()
            }

            HStack(spacing: 6) {
                depthPill(title: "Off (T=1)", subtitle: "40 layers", selected: opts.loopDepth == 1) {
                    Task { await client.updateQwen4Options(["loop_depth": 1], label: "Looped Depth Off") }
                }
                depthPill(title: "T=2", subtitle: "56 layers", selected: opts.loopDepth == 2) {
                    Task { await client.updateQwen4Options(["loop_depth": 2], label: "Looped Depth T=2") }
                }
                depthPill(title: "T=3", subtitle: "72 layers", selected: opts.loopDepth == 3) {
                    Task { await client.updateQwen4Options(["loop_depth": 3], label: "Looped Depth T=3") }
                }
            }
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.mauve.opacity(0.28), lineWidth: 1))
    }

    private func depthPill(title: String, subtitle: String, selected: Bool, action: @escaping () -> Void) -> some View {
        Button {
            Haptics.light()
            action()
        } label: {
            VStack(spacing: 2) {
                Text(title)
                    .font(.caption.weight(.bold))
                    .foregroundStyle(selected ? .white : GodTermTheme.fg)
                Text(subtitle)
                    .font(.caption2)
                    .foregroundStyle(selected ? Color.white.opacity(0.78) : GodTermTheme.faint)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 9)
            .background(
                selected ? GodTermTheme.mauve.opacity(0.35) : GodTermTheme.surfaceElevated,
                in: RoundedRectangle(cornerRadius: 12, style: .continuous)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .stroke(selected ? GodTermTheme.mauve : GodTermTheme.border, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .disabled(client.qwen4Busy)
    }

    private func togglesCard(_ opts: Qwen4OptionsStatus) -> some View {
        VStack(spacing: 0) {
            optionToggleRow(
                title: "LoopCD-Hidden (ω=0.15)",
                subtitle: opts.loopDepth > 1 ? "Live hot-toggle · +3 pp LCB Hard" : "Requires Looped Depth T=2 or T=3",
                isOn: opts.loopCdOmega > 0.001,
                disabled: client.qwen4Busy || opts.loopDepth <= 1
            ) { on in
                Task { await client.updateQwen4Options(["loop_cd_omega": on ? 0.15 : 0.0], label: on ? "LoopCD On" : "LoopCD Off") }
            }
            Divider().overlay(GodTermTheme.borderSubtle).padding(.horizontal, 14)

            optionToggleRow(
                title: "MTP Speculative Decode",
                subtitle: "Embedded multi-token draft head",
                isOn: opts.mtpEnabled,
                disabled: client.qwen4Busy
            ) { on in
                Task { await client.updateQwen4Options(["mtp_enabled": on]) }
            }
            Divider().overlay(GodTermTheme.borderSubtle).padding(.horizontal, 14)

            optionToggleRow(
                title: "TurboQuant 4-bit KV",
                subtitle: "~50% less context RAM for long sessions",
                isOn: opts.turboquantKvEnabled,
                disabled: client.qwen4Busy
            ) { on in
                Task { await client.updateQwen4Options(["turboquant_kv_enabled": on]) }
            }
            Divider().overlay(GodTermTheme.borderSubtle).padding(.horizontal, 14)

            optionToggleRow(
                title: "PLE SSD Offload",
                subtitle: "Stream L2 3-gram table from SSD (~10 GB less RAM)",
                isOn: opts.pleSsdOffload,
                disabled: client.qwen4Busy
            ) { on in
                Task { await client.updateQwen4Options(["ple_ssd_offload": on]) }
            }
        }
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func optionToggleRow(
        title: String,
        subtitle: String,
        isOn: Bool,
        disabled: Bool,
        onChange: @escaping (Bool) -> Void
    ) -> some View {
        Toggle(isOn: Binding(get: { isOn }, set: { newVal in
            Haptics.light()
            onChange(newVal)
        })) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(disabled ? GodTermTheme.faint : GodTermTheme.fg)
                Text(subtitle)
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.dim)
            }
        }
        .tint(GodTermTheme.mauve)
        .disabled(disabled)
        .padding(.horizontal, 14)
        .padding(.vertical, 11)
    }

    private func autoCompactCard(_ opts: Qwen4OptionsStatus) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text("Auto-Compact")
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(GodTermTheme.fg)
                    let badge = opts.autoCompactMode == "auto"
                        ? "Auto \(opts.recommendedAutoCompactPct)%"
                        : (opts.autoCompactPct > 0 ? "\(opts.autoCompactPct)%" : "Off")
                    Text(badge)
                        .font(.caption2.weight(.bold))
                        .foregroundStyle(opts.autoCompactPct > 0 ? GodTermTheme.mauve : GodTermTheme.dim)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(
                            (opts.autoCompactPct > 0 ? GodTermTheme.mauve : GodTermTheme.dim).opacity(0.16),
                            in: Capsule()
                        )
                }
                Text(opts.recommendedAutoCompactReason)
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.dim)
            }

            let choices: [(String, Any, String)] = [
                ("auto", "auto", "Auto"),
                ("20", 20, "20%"),
                ("35", 35, "35%"),
                ("50", 50, "50%"),
                ("off", "off", "Off"),
            ]
            HStack(spacing: 6) {
                ForEach(choices, id: \.0) { key, payload, label in
                    let on: Bool = {
                        if key == "auto" { return opts.autoCompactMode == "auto" }
                        if key == "off" { return opts.autoCompactMode == "off" || opts.autoCompactPct == 0 }
                        return opts.autoCompactMode == "custom" && String(opts.autoCompactPct) == key
                    }()
                    Button {
                        Haptics.light()
                        Task { await client.updateQwen4Options(["auto_compact_pct": payload], label: "Auto-Compact \(label)") }
                    } label: {
                        Text(label)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(on ? .white : GodTermTheme.dim)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 8)
                            .background(on ? GodTermTheme.mauve.opacity(0.35) : GodTermTheme.surfaceElevated, in: Capsule())
                            .overlay(Capsule().stroke(on ? GodTermTheme.mauve : GodTermTheme.border, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .disabled(client.qwen4Busy)
                }
            }
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func fastCompactButton(tab: GodTermTab, opts: Qwen4OptionsStatus) -> some View {
        let highCtx = (opts.liveActivity?.throttled == true)
            || (opts.liveActivity?.totalTokens ?? 0) >= 200_000
            || opts.liveActivity?.memoryPressure == "hard"
            || opts.liveActivity?.memoryPressure == "aborted"
        return Button {
            Haptics.medium()
            Task {
                let ok = await client.fastCompactTab(tab)
                if ok { dismiss() }
            }
        } label: {
            HStack(spacing: 8) {
                Image(systemName: highCtx ? "exclamationmark.triangle.fill" : "sparkles.rectangle.stack")
                    .font(.subheadline.weight(.semibold))
                Text("Fast Compact \(tab.name) (2s Handoff)")
                    .font(.subheadline.weight(.semibold))
                    .lineLimit(1)
            }
            .foregroundStyle(highCtx ? GodTermTheme.sand : GodTermTheme.fg)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 12)
            .background(
                highCtx ? GodTermTheme.sand.opacity(0.16) : GodTermTheme.surface,
                in: Capsule()
            )
            .overlay(Capsule().stroke(highCtx ? GodTermTheme.sand : GodTermTheme.border, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .disabled(client.qwen4Busy)
    }

    private func memoryGuardCard(_ opts: Qwen4OptionsStatus) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Memory Guard Tier")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                Text("oMLX prefill RAM ceiling policy")
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.dim)
            }

            HStack(spacing: 6) {
                ForEach([("safe", "Safe"), ("balanced", "Balanced"), ("aggressive", "Aggressive")], id: \.0) { key, label in
                    let on = opts.memoryGuardTier.lowercased() == key
                    Button {
                        Haptics.light()
                        Task { await client.updateQwen4Options(["memory_guard_tier": key]) }
                    } label: {
                        Text(label)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(on ? .white : GodTermTheme.dim)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 8)
                            .background(on ? GodTermTheme.mauve.opacity(0.35) : GodTermTheme.surfaceElevated, in: Capsule())
                            .overlay(Capsule().stroke(on ? GodTermTheme.mauve : GodTermTheme.border, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .disabled(client.qwen4Busy)
                }
            }
        }
        .padding(14)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func reloadButton(_ opts: Qwen4OptionsStatus) -> some View {
        Button {
            Haptics.medium()
            if opts.serverRunning && anyQwenWorking {
                showBusyConfirm = true
            } else {
                Task { await client.updateQwen4Options(["restart_server": true]) }
            }
        } label: {
            HStack(spacing: 8) {
                if client.qwen4Busy {
                    ProgressView().scaleEffect(0.8).tint(.white)
                } else {
                    Image(systemName: "arrow.triangle.2.circlepath")
                        .font(.subheadline.weight(.semibold))
                }
                Text(opts.serverRunning
                     ? (opts.restartNeeded ? "Apply & Reload oMLX Server" : "Reload oMLX Server")
                     : "Start oMLX Server")
                    .font(.subheadline.weight(.semibold))
            }
            .foregroundStyle(.white)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 13)
            .background(
                opts.restartNeeded ? GodTermTheme.mauve : GodTermTheme.surfaceElevated,
                in: Capsule()
            )
            .overlay(Capsule().stroke(opts.restartNeeded ? GodTermTheme.mauve : GodTermTheme.border, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .disabled(client.qwen4Busy)
    }
}
