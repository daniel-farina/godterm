import SwiftUI

struct ArchivedTabItem: Identifiable, Equatable {
    let id: String
    let name: String
    let folder: String
    let harness: String
    let archivedAt: String
}

struct SessionHistoryItem: Identifiable, Equatable {
    let id: String
    let sessionId: String
    let title: String
    let folder: String
    let harness: String
    let when: String
    let openInTab: String?
}

struct SessionsSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss
    var onOpenedTab: ((String?) -> Void)? = nil

    enum Mode: String, CaseIterable {
        case archived = "Archived"
        case sessions = "Sessions"
    }

    @State private var mode: Mode = .archived
    @State private var query = ""
    @State private var archived: [ArchivedTabItem] = []
    @State private var sessions: [SessionHistoryItem] = []
    @State private var isLoading = true
    @State private var busyId: String?

    private var filteredArchived: [ArchivedTabItem] {
        guard !query.isEmpty else { return archived }
        let q = query.lowercased()
        return archived.filter {
            "\($0.name) \($0.folder) \($0.harness)".lowercased().contains(q)
        }
    }

    private var filteredSessions: [SessionHistoryItem] {
        guard !query.isEmpty else { return sessions }
        let q = query.lowercased()
        return sessions.filter {
            "\($0.title) \($0.folder) \($0.harness)".lowercased().contains(q)
        }
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 12) {
                Picker("Section", selection: $mode) {
                    ForEach(Mode.allCases, id: \.self) { m in
                        Text(m.rawValue).tag(m)
                    }
                }
                .pickerStyle(.segmented)
                .padding(.horizontal, 16)
                .padding(.top, 6)

                if isLoading && archived.isEmpty && sessions.isEmpty {
                    VStack(spacing: 10) {
                        ProgressView().tint(GodTermTheme.sage)
                        Text("Loading history…")
                            .font(.subheadline)
                            .foregroundStyle(GodTermTheme.dim)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else {
                    ScrollView {
                        LazyVStack(spacing: 8) {
                            if mode == .archived {
                                if filteredArchived.isEmpty {
                                    emptyCard(
                                        icon: "archivebox",
                                        title: "No archived tabs",
                                        subtitle: "Archived tabs stay resumable here without cluttering your active hub."
                                    )
                                } else {
                                    ForEach(filteredArchived) { item in
                                        archivedRow(item)
                                    }
                                }
                            } else {
                                if filteredSessions.isEmpty {
                                    emptyCard(
                                        icon: "clock.arrow.circlepath",
                                        title: "No matching sessions",
                                        subtitle: "Past Claude, Codex, OpenCode, Antigravity, Grok, and Qwen4 conversations appear here."
                                    )
                                } else {
                                    ForEach(filteredSessions) { item in
                                        sessionRow(item)
                                    }
                                }
                            }
                        }
                        .padding(.horizontal, 16)
                        .padding(.bottom, 24)
                    }
                }
            }
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Sessions & Archive")
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, prompt: "Search sessions, repos, or harnesses")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { dismiss() }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        Task { await loadAll() }
                    } label: {
                        Image(systemName: "arrow.clockwise")
                    }
                }
            }
            .task {
                await loadAll()
            }
        }
        .preferredColorScheme(.dark)
    }

    private func archivedRow(_ item: ArchivedTabItem) -> some View {
        HStack(spacing: 10) {
            HarnessBadgeView(harness: item.harness, boxSize: 32, cornerRadius: 9)
            VStack(alignment: .leading, spacing: 2) {
                Text(item.name)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(1)
                HStack(spacing: 6) {
                    Text(GodTermTheme.harnessDisplayName(item.harness))
                        .foregroundStyle(GodTermTheme.harnessColor(item.harness))
                    if !item.folder.isEmpty {
                        Text("· \(item.folder)")
                            .foregroundStyle(GodTermTheme.dim)
                    }
                }
                .font(.caption2)
                .lineLimit(1)
            }
            Spacer(minLength: 6)
            Button {
                restore(item)
            } label: {
                if busyId == item.id {
                    ProgressView().scaleEffect(0.75).tint(GodTermTheme.bg)
                } else {
                    Text("Restore")
                        .font(.caption.weight(.bold))
                }
            }
            .foregroundStyle(GodTermTheme.bg)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(GodTermTheme.sage, in: Capsule())
            .buttonStyle(.plain)
            .disabled(busyId != nil)
            .accessibilityIdentifier("restoreArchived_\(item.id)")
        }
        .padding(12)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func sessionRow(_ item: SessionHistoryItem) -> some View {
        HStack(spacing: 10) {
            HarnessBadgeView(harness: item.harness, boxSize: 32, cornerRadius: 9)
            VStack(alignment: .leading, spacing: 2) {
                Text(item.title)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(2)
                HStack(spacing: 6) {
                    Text(GodTermTheme.harnessDisplayName(item.harness))
                        .foregroundStyle(GodTermTheme.harnessColor(item.harness))
                    if !item.folder.isEmpty {
                        Text("· \(item.folder)")
                            .foregroundStyle(GodTermTheme.dim)
                    }
                    if !item.when.isEmpty {
                        Text("· \(item.when)")
                            .foregroundStyle(GodTermTheme.faint)
                    }
                }
                .font(.caption2)
                .lineLimit(1)
            }
            Spacer(minLength: 6)
            Button {
                openSession(item)
            } label: {
                if busyId == item.id {
                    ProgressView().scaleEffect(0.75).tint(GodTermTheme.fg)
                } else {
                    Text(item.openInTab != nil ? "Jump" : "Resume")
                        .font(.caption.weight(.semibold))
                }
            }
            .foregroundStyle(item.openInTab != nil ? GodTermTheme.sage : GodTermTheme.fg)
            .padding(.horizontal, 11)
            .padding(.vertical, 6)
            .background(GodTermTheme.surfaceElevated, in: Capsule())
            .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
            .buttonStyle(.plain)
            .disabled(busyId != nil)
        }
        .padding(12)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func emptyCard(icon: String, title: String, subtitle: String) -> some View {
        VStack(spacing: 8) {
            Image(systemName: icon)
                .font(.title2)
                .foregroundStyle(GodTermTheme.faint)
            Text(title)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(GodTermTheme.fg)
            Text(subtitle)
                .font(.caption)
                .foregroundStyle(GodTermTheme.dim)
                .multilineTextAlignment(.center)
        }
        .frame(maxWidth: .infinity)
        .padding(28)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func loadAll() async {
        isLoading = true
        async let arch = client.fetchArchivedTabs()
        async let sess = client.fetchSessionHistory()
        archived = await arch
        sessions = await sess
        isLoading = false
    }

    private func restore(_ item: ArchivedTabItem) {
        busyId = item.id
        Task {
            let tabId = await client.restoreArchivedTab(id: item.id, name: item.name)
            busyId = nil
            archived.removeAll { $0.id == item.id }
            dismiss()
            onOpenedTab?(tabId)
        }
    }

    private func openSession(_ item: SessionHistoryItem) {
        if let existing = item.openInTab {
            dismiss()
            onOpenedTab?(existing)
            return
        }
        busyId = item.id
        Task {
            let tabId = await client.resumeSession(item)
            busyId = nil
            dismiss()
            onOpenedTab?(tabId)
        }
    }
}
