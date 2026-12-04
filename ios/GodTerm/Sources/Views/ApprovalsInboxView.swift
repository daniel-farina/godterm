import SwiftUI

struct ApprovalsInboxView: View {
    @EnvironmentObject private var client: GodTermClient

    private var safeCount: Int {
        client.approvals.filter(\.isSafe).count
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                LazyVStack(spacing: 14) {
                    if safeCount > 0 {
                        Button {
                            client.approveAllSafe()
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: "checkmark.seal.fill")
                                Text("Approve All Safe (\(safeCount))")
                                    .font(.subheadline.weight(.semibold))
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 13)
                            .foregroundStyle(GodTermTheme.bg)
                            .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 14))
                        }
                    }

                    if client.approvals.isEmpty {
                        VStack(spacing: 12) {
                            Image(systemName: "checkmark.shield.fill")
                                .font(.system(size: 46))
                                .foregroundStyle(GodTermTheme.sage)
                            Text("All Clear")
                                .font(.title3.weight(.bold))
                                .foregroundStyle(GodTermTheme.fg)
                            Text("No agents are waiting on permissions right now.")
                                .font(.subheadline)
                                .foregroundStyle(GodTermTheme.dim)
                                .multilineTextAlignment(.center)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 80)
                    } else {
                        ForEach(client.approvals) { approval in
                            ApprovalCard(approval: approval)
                        }
                    }
                }
                .padding(16)
            }
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Approvals")
        }
    }
}

private struct ApprovalCard: View {
    @EnvironmentObject private var client: GodTermClient
    let approval: GodTermApproval

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(approval.tabName)
                        .font(.subheadline.weight(.bold))
                        .foregroundStyle(GodTermTheme.fg)
                    if !approval.folder.isEmpty {
                        Text(approval.folder)
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.dim)
                    }
                }

                Spacer()

                HStack(spacing: 4) {
                    Image(systemName: approval.isSafe ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                        .font(.caption2)
                    Text(approval.isSafe ? "Safe" : "Review")
                        .font(.caption2.weight(.bold))
                }
                .foregroundStyle(approval.isSafe ? GodTermTheme.sage : GodTermTheme.sand)
                .padding(.horizontal, 9)
                .padding(.vertical, 4)
                .background((approval.isSafe ? GodTermTheme.sage : GodTermTheme.sand).opacity(0.15), in: Capsule())
            }

            Text(approval.question)
                .font(.system(.caption, design: .monospaced))
                .foregroundStyle(GodTermTheme.fg)
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(GodTermTheme.bg, in: RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.border, lineWidth: 1))

            if !approval.riskReason.isEmpty {
                Text(approval.riskReason)
                    .font(.caption2)
                    .foregroundStyle(GodTermTheme.dim)
            }

            HStack(spacing: 8) {
                Button {
                    client.answerApproval(approval, choice: "yes")
                } label: {
                    Label("Approve", systemImage: "checkmark")
                        .font(.caption.weight(.semibold))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .foregroundStyle(GodTermTheme.bg)
                        .background(GodTermTheme.sage, in: RoundedRectangle(cornerRadius: 11))
                }

                if approval.choices.contains("always") {
                    Button {
                        client.answerApproval(approval, choice: "always")
                    } label: {
                        Text("Always")
                            .font(.caption.weight(.semibold))
                            .padding(.horizontal, 14)
                            .padding(.vertical, 10)
                            .foregroundStyle(GodTermTheme.fg)
                            .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 11))
                    }
                }

                Button {
                    client.answerApproval(approval, choice: "no")
                } label: {
                    Text("Deny")
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 14)
                        .padding(.vertical, 10)
                        .foregroundStyle(GodTermTheme.coral)
                        .background(GodTermTheme.coral.opacity(0.14), in: RoundedRectangle(cornerRadius: 11))
                }
            }
        }
        .padding(16)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 18))
        .overlay(
            RoundedRectangle(cornerRadius: 18)
                .stroke(approval.isSafe ? GodTermTheme.border : GodTermTheme.sand.opacity(0.35), lineWidth: 1)
        )
    }
}
