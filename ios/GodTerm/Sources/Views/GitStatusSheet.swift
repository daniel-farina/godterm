import SwiftUI

struct GitStatusSheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss
    let tab: GodTermTab

    @State private var gitData: GitViewData?
    @State private var errorMessage: String?
    @State private var isLoading = true

    var body: some View {
        NavigationStack {
            Group {
                if isLoading && gitData == nil {
                    VStack(spacing: 12) {
                        ProgressView().tint(GodTermTheme.sage)
                        Text("Loading Git status…")
                            .font(.subheadline)
                            .foregroundStyle(GodTermTheme.dim)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else if let errorMessage, gitData == nil {
                    VStack(spacing: 12) {
                        Image(systemName: "exclamationmark.triangle.fill")
                            .font(.largeTitle)
                            .foregroundStyle(GodTermTheme.coral)
                        Text("Git Status Unavailable")
                            .font(.headline)
                            .foregroundStyle(GodTermTheme.fg)
                        Text(errorMessage)
                            .font(.caption)
                            .foregroundStyle(GodTermTheme.dim)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 24)
                        Button("Retry") {
                            Task { await load() }
                        }
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(GodTermTheme.sage)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                } else if let data = gitData {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 16) {
                            headerCard(data)

                            if !data.warnings.isEmpty {
                                VStack(alignment: .leading, spacing: 6) {
                                    ForEach(data.warnings, id: \.self) { warn in
                                        HStack(spacing: 8) {
                                            Image(systemName: "exclamationmark.triangle.fill")
                                                .foregroundStyle(GodTermTheme.sand)
                                            Text(warn)
                                                .font(.caption)
                                                .foregroundStyle(GodTermTheme.fg)
                                        }
                                        .padding(10)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .background(GodTermTheme.sand.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
                                    }
                                }
                            }

                            if data.isRepo {
                                changesSection(data)
                                commitsSection(data)
                            } else {
                                Text("This folder is not a git repository yet.")
                                    .font(.subheadline)
                                    .foregroundStyle(GodTermTheme.dim)
                                    .padding(14)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14))
                            }
                        }
                        .padding(16)
                    }
                }
            }
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Git · \(tab.name)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { dismiss() }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        Task { await load() }
                    } label: {
                        Image(systemName: "arrow.clockwise")
                    }
                }
            }
            .task {
                await load()
            }
        }
    }

    private func headerCard(_ data: GitViewData) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(data.dir)
                .font(.caption.monospaced())
                .foregroundStyle(GodTermTheme.dim)
                .lineLimit(2)

            if data.isRepo {
                HStack(spacing: 8) {
                    if !data.branch.isEmpty {
                        Label(data.branch, systemImage: "arrow.triangle.branch")
                            .font(.caption.weight(.bold).monospaced())
                            .foregroundStyle(GodTermTheme.slate)
                            .padding(.horizontal, 9)
                            .padding(.vertical, 4)
                            .background(GodTermTheme.slate.opacity(0.15), in: Capsule())
                    }
                    if data.ahead > 0 {
                        Text("↑ \(data.ahead) ahead")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(GodTermTheme.sage)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(GodTermTheme.sage.opacity(0.15), in: Capsule())
                    }
                    if data.behind > 0 {
                        Text("↓ \(data.behind) behind")
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(GodTermTheme.coral)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(GodTermTheme.coral.opacity(0.15), in: Capsule())
                    }
                }
                if !data.remote.isEmpty || !data.fetched.isEmpty {
                    Text([data.remote, data.state, data.fetched].filter { !$0.isEmpty }.joined(separator: " · "))
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.faint)
                }
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private func changesSection(_ data: GitViewData) -> some View {
        let total = data.stagedCount + data.unstagedCount + data.untracked.count
        return VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Working Tree")
                    .font(.caption.weight(.bold))
                    .textCase(.uppercase)
                    .foregroundStyle(GodTermTheme.faint)
                Spacer()
                if total > 0 {
                    HStack(spacing: 6) {
                        Text("+\(data.addedLines)")
                            .foregroundStyle(GodTermTheme.sage)
                        Text("-\(data.removedLines)")
                            .foregroundStyle(GodTermTheme.coral)
                    }
                    .font(.caption2.monospaced().weight(.semibold))
                }
            }

            if total == 0 {
                HStack(spacing: 8) {
                    Image(systemName: "checkmark.circle.fill")
                        .foregroundStyle(GodTermTheme.sage)
                    Text("Working tree is clean")
                        .font(.subheadline)
                        .foregroundStyle(GodTermTheme.dim)
                }
                .padding(14)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
            } else {
                VStack(spacing: 0) {
                    ForEach(data.files) { file in
                        HStack(spacing: 8) {
                            Text(file.staged ? "S" : "M")
                                .font(.caption2.monospaced().weight(.bold))
                                .foregroundStyle(file.staged ? GodTermTheme.sage : GodTermTheme.sand)
                                .frame(width: 18, height: 18)
                                .background((file.staged ? GodTermTheme.sage : GodTermTheme.sand).opacity(0.16), in: RoundedRectangle(cornerRadius: 4))

                            Text(file.path)
                                .font(.caption.monospaced())
                                .foregroundStyle(GodTermTheme.fg)
                                .lineLimit(1)
                                .truncationMode(.middle)

                            Spacer()

                            HStack(spacing: 4) {
                                Text("+\(file.added)")
                                    .foregroundStyle(GodTermTheme.sage)
                                Text("-\(file.removed)")
                                    .foregroundStyle(GodTermTheme.coral)
                            }
                            .font(.caption2.monospacedDigit())
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 9)

                        Divider().overlay(GodTermTheme.border)
                    }

                    ForEach(data.untracked.prefix(20), id: \.self) { path in
                        HStack(spacing: 8) {
                            Text("?")
                                .font(.caption2.monospaced().weight(.bold))
                                .foregroundStyle(GodTermTheme.slate)
                                .frame(width: 18, height: 18)
                                .background(GodTermTheme.slate.opacity(0.16), in: RoundedRectangle(cornerRadius: 4))

                            Text(path)
                                .font(.caption.monospaced())
                                .foregroundStyle(GodTermTheme.dim)
                                .lineLimit(1)
                                .truncationMode(.middle)

                            Spacer()

                            Text("new")
                                .font(.caption2)
                                .foregroundStyle(GodTermTheme.faint)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 9)
                        if path != data.untracked.prefix(20).last {
                            Divider().overlay(GodTermTheme.border)
                        }
                    }
                }
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
            }
        }
    }

    @ViewBuilder
    private func commitsSection(_ data: GitViewData) -> some View {
        if !data.commits.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                Text(data.ahead > 0 ? "Recent Commits (↑ unpushed)" : "Recent Commits")
                    .font(.caption.weight(.bold))
                    .textCase(.uppercase)
                    .foregroundStyle(GodTermTheme.faint)

                VStack(spacing: 0) {
                    ForEach(data.commits.prefix(12)) { commit in
                        VStack(alignment: .leading, spacing: 3) {
                            HStack(alignment: .firstTextBaseline, spacing: 6) {
                                Text((commit.unpushed ? "↑ " : "") + commit.subject)
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(commit.unpushed ? GodTermTheme.sand : GodTermTheme.fg)
                                    .lineLimit(2)
                                Spacer()
                                Text(commit.when)
                                    .font(.caption2)
                                    .foregroundStyle(GodTermTheme.faint)
                            }
                            Text("\(commit.hash) · \(commit.author)")
                                .font(.caption2.monospaced())
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 9)

                        if commit.id != data.commits.prefix(12).last?.id {
                            Divider().overlay(GodTermTheme.border)
                        }
                    }
                }
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14))
                .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
            }
        }
    }

    private func load() async {
        isLoading = true
        errorMessage = nil
        let result = await client.fetchGitView(for: tab)
        switch result {
        case .success(let data):
            gitData = data
        case .failure(let err):
            errorMessage = err.localizedDescription
        }
        isLoading = false
    }
}
