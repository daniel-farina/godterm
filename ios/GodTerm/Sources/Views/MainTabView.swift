import SwiftUI

struct MainTabView: View {
    @EnvironmentObject private var client: GodTermClient

    var body: some View {
        VStack(spacing: 0) {
            if case .reconnecting(let reason) = client.status {
                reconnectBanner(reason: reason ?? "Reconnecting to \(client.activeHost?.name ?? "Mac")…")
                    .transition(.move(edge: .top).combined(with: .opacity))
            }

            TabView(selection: $client.selectedMainTab) {
                TabsDashboardView()
                    .tabItem {
                        Label("Tabs", systemImage: "square.grid.2x2.fill")
                    }
                    .tag(0)

                ApprovalsInboxView()
                    .tabItem {
                        Label("Approvals", systemImage: "checkmark.shield.fill")
                    }
                    .badge(client.needsAttentionCount)
                    .tag(1)

                AssistantView()
                    .tabItem {
                        Label("Assistant", systemImage: "sparkles")
                    }
                    .tag(2)

                SettingsView()
                    .tabItem {
                        Label("Settings", systemImage: "gearshape.fill")
                    }
                    .tag(3)
            }
            .tint(GodTermTheme.sage)
        }
        .animation(.easeInOut(duration: 0.22), value: client.status.isReconnecting)
    }

    private func reconnectBanner(reason: String) -> some View {
        HStack(spacing: 10) {
            ProgressView()
                .scaleEffect(0.75)
                .tint(GodTermTheme.sand)
            Text(reason)
                .font(.caption.weight(.medium))
                .foregroundStyle(GodTermTheme.fg)
                .lineLimit(1)
            Spacer(minLength: 4)
            Button("Retry") {
                Haptics.light()
                client.retryReconnect()
            }
            .font(.caption.weight(.bold))
            .foregroundStyle(GodTermTheme.bg)
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(GodTermTheme.sand, in: Capsule())

            Button {
                client.disconnect()
            } label: {
                Image(systemName: "xmark")
                    .font(.caption2.weight(.bold))
                    .foregroundStyle(GodTermTheme.dim)
                    .padding(5)
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(GodTermTheme.sand.opacity(0.16))
        .overlay(
            Rectangle()
                .frame(height: 1)
                .foregroundStyle(GodTermTheme.sand.opacity(0.32)),
            alignment: .bottom
        )
    }
}
