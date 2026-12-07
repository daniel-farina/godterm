import SwiftUI

@main
struct GodTermApp: App {
    @StateObject private var client = GodTermClient()
    @StateObject private var voice = VoiceManager()

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(client)
                .environmentObject(voice)
                .preferredColorScheme(.dark)
                .tint(GodTermTheme.sage)
                .onOpenURL { url in
                    if let parsed = GodTermClient.parsePairingString(url.absoluteString) {
                        let host = client.upsertHost(
                            name: parsed.suggestedName,
                            baseURL: parsed.baseURL,
                            token: parsed.token
                        )
                        client.connect(to: host)
                    }
                }
        }
    }
}

struct RootView: View {
    @EnvironmentObject private var client: GodTermClient
    @State private var didInitLaunch = false

    var body: some View {
        ZStack(alignment: .top) {
            Group {
                if client.status.isLiveOrDemo {
                    MainTabView()
                } else {
                    ConnectView()
                }
            }

            if let toast = client.toastMessage {
                Text(toast)
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(GodTermTheme.fg)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background(GodTermTheme.surfaceElevated.shadow(.drop(color: .black.opacity(0.35), radius: 10, y: 4)), in: Capsule())
                    .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
                    .padding(.top, 8)
                    .transition(.move(edge: .top).combined(with: .opacity))
                    .zIndex(99)
            }
        }
        .animation(.spring(response: 0.3, dampingFraction: 0.85), value: client.toastMessage)
        .onAppear {
            guard !didInitLaunch else { return }
            didInitLaunch = true
            let args = ProcessInfo.processInfo.arguments

            let requestedTabIndex: Int? = {
                if let idx = args.firstIndex(of: "-tab"),
                   idx + 1 < args.count,
                   let tabIndex = Int(args[idx + 1]) {
                    return tabIndex
                }
                return nil
            }()
            if let idx = args.firstIndex(of: "-openMode"), idx + 1 < args.count {
                client.pendingOpenMode = args[idx + 1].lowercased()
            }
            if args.contains("-openQwenOptions") {
                client.pendingOpenQwenOptions = true
            }

            if args.contains("-demo-auth-expired") {
                client.startDemoAuthExpiredMode()
            } else if args.contains("-demo") {
                client.startDemoMode()
            } else if let idx = args.firstIndex(of: "-connect"),
                      idx + 1 < args.count,
                      let parsed = GodTermClient.parsePairingString(args[idx + 1]) {
                let host = client.upsertHost(
                    name: parsed.suggestedName,
                    baseURL: parsed.baseURL,
                    token: parsed.token
                )
                client.connect(to: host)
            } else {
                client.attemptAutoReconnectIfEnabled()
            }
            if let requestedTabIndex {
                client.selectedMainTab = requestedTabIndex
            }
        }
    }
}
