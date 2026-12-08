import Foundation
import SwiftUI
import UIKit
import WebKit

private final class NoRedirectDelegate: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}

@MainActor
final class GodTermClient: ObservableObject {
    @Published var savedHosts: [SavedHost] = []
    @Published var activeHost: SavedHost?
    @Published var status: ConnectionStatus = .disconnected
    @Published var serverVersion: String = ""
    @Published var tabs: [GodTermTab] = []
    @Published var accounts: [GodTermAccount] = []
    @Published var agentStatuses: [GodTermAgentStatus] = []
    @Published var approvals: [GodTermApproval] = []
    @Published var assistantMessages: [AssistantMessage] = []
    @Published var assistantLiveText: String = ""
    @Published var latestAssistantReply: AssistantMessage?
    @Published var transcripts: [String: [TranscriptTurn]] = [:]
    @Published var transcriptHasMore: [String: Bool] = [:]
    @Published var transcriptTotals: [String: Int] = [:]
    @Published var loadingOlderTranscript: [String: Bool] = [:]
    @Published var screenTails: [String: String] = [:]
    @Published var liveStatuses: [String: String] = [:]
    @Published var interactivePrompts: [String: InteractivePromptData] = [:]
    @Published var interactivePromptBusy: Bool = false
    @Published var qwenActivities: [String: OmlxLiveActivity] = [:]

    /// Dynamic chat history buffer sizes (mobile-lean default, dynamically fetches older pages on demand).
    static let initialTranscriptLimit = 8
    static let olderTranscriptBatch = 12
    private var transcriptLoadedLimits: [String: Int] = [:]
    private var transcriptLRU: [String] = []
    var activeWorkspaceTabId: String?
    private var memoryWarningObserver: NSObjectProtocol?
    @Published var toastMessage: String?
    @Published var selectedMainTab: Int = 0
    @Published var activeCookies: [HTTPCookie] = []
    @Published var qwen4Options: Qwen4OptionsStatus?
    @Published var qwen4Busy: Bool = false
    @Published var localModels: LocalModelsStatus?
    @Published var localModelsBusy: Bool = false
    @Published var localFailedDeliveries: [String: [FailedDeliveryItem]] = [:]

    // Deep-link / Simulator test launch navigation hooks
    @Published var pendingOpenTabQuery: String?
    @Published var pendingOpenMode: String?
    @Published var pendingOpenQwenOptions: Bool = false
    @Published var pendingInitialFilter: TabFilter?
    @Published var pendingInitialTimeframe: WorkingTimeframe?

    private var webSocketTask: URLSessionWebSocketTask?
    private var urlSession: URLSession?
    private var receiveTask: Task<Void, Never>?
    private var pingTask: Task<Void, Never>?
    private var reconnectTask: Task<Void, Never>?
    private var cookieHeader: String = ""
    private var reqCounter: Int = 1
    private var pendingWaiters: [String: CheckedContinuation<[String: Any], Never>] = [:]
    private var intentionalDisconnect = false
    private var hasConnectedCurrentHost = false
    private var reconnectAttempt = 0
    /// Signatures of pre-relogin expired transcript/preview content cleared after a successful re-login.
    private var reloginClearedTurnSignature: [String: String] = [:]
    private let chatImageCache: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 128
        c.totalCostLimit = 40 * 1024 * 1024
        return c
    }()
    private lazy var imageURLSession: URLSession = {
        let cfg = URLSessionConfiguration.default
        cfg.httpMaximumConnectionsPerHost = 4
        cfg.timeoutIntervalForRequest = 35
        cfg.timeoutIntervalForResource = 60
        cfg.waitsForConnectivity = true
        return URLSession(configuration: cfg)
    }()
    private var permanentlyFailedChatImagePaths: Set<String> = []
    private var inFlightChatImages: [String: Task<UIImage?, Never>] = [:]
    private var demoUploadedImages: [String: [GodTermChatImage]] = [:]

    var sortedProviders: [GodTermProviderEntry] {
        GodTermProviderInfo.sortedProviders(
            accounts: accounts,
            agentStatuses: agentStatuses,
            qwenRunning: qwen4Options?.serverRunning ?? false
        )
    }

    init() {
        savedHosts = KeychainStore.loadHosts()
        NotificationManager.shared.client = self
        memoryWarningObserver = NotificationCenter.default.addObserver(
            forName: UIApplication.didReceiveMemoryWarningNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor in
                self?.handleMemoryWarning()
            }
        }
    }

    deinit {
        if let obs = memoryWarningObserver {
            NotificationCenter.default.removeObserver(obs)
        }
    }

    func handleMemoryWarning() {
        MarkdownParser.clearCache()
        chatImageCache.removeAllObjects()
        trimTranscriptMemory(keepingActive: activeWorkspaceTabId ?? transcriptLRU.last, maxCachedTabs: 1, maxInactiveTurns: 0)
        if !isDemo {
            screenTails.removeAll()
        }
    }

    /// Keeps iOS RAM lean by trimming inactive tab transcripts and capping cached tabs via LRU.
    func trimTranscriptMemory(keepingActive activeId: String?, maxCachedTabs: Int = 3, maxInactiveTurns: Int = 4) {
        if isDemo { return }
        let protectedId = activeId ?? activeWorkspaceTabId
        if let protectedId {
            transcriptLRU.removeAll { $0 == protectedId }
            transcriptLRU.append(protectedId)
        }
        let keepSet = Set(transcriptLRU.suffix(maxCachedTabs))
        for tabId in Array(transcripts.keys) {
            if tabId == protectedId { continue }
            if !keepSet.contains(tabId) || maxInactiveTurns == 0 {
                transcripts.removeValue(forKey: tabId)
                transcriptHasMore.removeValue(forKey: tabId)
                transcriptTotals.removeValue(forKey: tabId)
                transcriptLoadedLimits.removeValue(forKey: tabId)
                screenTails.removeValue(forKey: tabId)
            } else if let list = transcripts[tabId], list.count > maxInactiveTurns {
                transcripts[tabId] = Array(list.suffix(maxInactiveTurns))
                transcriptLoadedLimits[tabId] = Self.initialTranscriptLimit
                transcriptHasMore[tabId] = true
            }
        }
    }

    var isDemo: Bool {
        status == .demo
    }

    var needsAttentionCount: Int {
        approvals.count
    }

    var currentCookieHeader: String {
        cookieHeader
    }

    // MARK: - Pairing URL Parsing

    static func parsePairingString(_ raw: String) -> (baseURL: String, token: String, suggestedName: String)? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }

        // Support godterm://connect?url=...&token=... or standard https://host/?t=TOKEN
        if trimmed.lowercased().hasPrefix("godterm://"),
           let comps = URLComponents(string: trimmed) {
            let items = comps.queryItems ?? []
            if let urlVal = items.first(where: { $0.name == "url" })?.value {
                let tok = items.first(where: { $0.name == "token" || $0.name == "t" })?.value ?? ""
                return normalize(urlString: urlVal, fallbackToken: tok)
            }
        }

        let withScheme: String
        if trimmed.contains("://") {
            withScheme = trimmed
        } else if trimmed.hasPrefix("100.") || trimmed.hasPrefix("192.168.") || trimmed.hasPrefix("10.") || trimmed.hasPrefix("127.") || trimmed.hasPrefix("localhost") {
            withScheme = "http://\(trimmed)"
        } else {
            withScheme = "https://\(trimmed)"
        }
        return normalize(urlString: withScheme, fallbackToken: "")
    }

    private static func normalize(urlString: String, fallbackToken: String) -> (baseURL: String, token: String, suggestedName: String)? {
        guard var comps = URLComponents(string: urlString), let host = comps.host, !host.isEmpty else {
            return nil
        }
        let path = comps.path.lowercased()
        let pairCode = (path.hasSuffix("/auth/pair") || path.contains("/auth/pair"))
            ? comps.queryItems?.first(where: { $0.name == "c" })?.value
            : nil
        let token: String
        if let pairCode, !pairCode.isEmpty {
            token = "pair:\(pairCode)"
        } else {
            token = comps.queryItems?.first(where: { $0.name == "t" || $0.name == "token" })?.value ?? fallbackToken
        }
        comps.queryItems = nil
        comps.fragment = nil
        comps.path = ""
        guard let cleanBase = comps.url?.absoluteString.trimmingCharacters(in: CharacterSet(charactersIn: "/")) else {
            return nil
        }
        let isIPv4 = host.allSatisfy { $0.isNumber || $0 == "." }
        let niceName: String
        if host == "127.0.0.1" || host.lowercased() == "localhost" || host == "::1" {
            niceName = "Local Mac"
        } else if isIPv4 {
            niceName = "Mac (\(host))"
        } else {
            let trimmedHost = host
                .replacingOccurrences(of: ".ts.net", with: "")
                .split(separator: ".")
                .first
                .map(String.init) ?? host
            niceName = trimmedHost.isEmpty ? "My Mac" : trimmedHost
        }
        return (cleanBase, token, niceName)
    }

    // MARK: - Host Persistence

    func upsertHost(name: String, baseURL: String, token: String) -> SavedHost {
        let normalizedBase = baseURL.trimmingCharacters(in: CharacterSet(charactersIn: "/ "))
        let cleanName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if let idx = savedHosts.firstIndex(where: { $0.baseURL.caseInsensitiveCompare(normalizedBase) == .orderedSame }) {
            savedHosts[idx].name = cleanName.isEmpty ? savedHosts[idx].name : cleanName
            if !token.isEmpty {
                savedHosts[idx].token = token
            }
            savedHosts[idx].lastConnectedAt = Date()
            let updated = savedHosts.remove(at: idx)
            savedHosts.insert(updated, at: 0)
            KeychainStore.saveHosts(savedHosts)
            return updated
        } else {
            let host = SavedHost(
                name: cleanName.isEmpty ? (URL(string: normalizedBase)?.host ?? "Mac") : cleanName,
                baseURL: normalizedBase,
                token: token,
                lastConnectedAt: Date()
            )
            savedHosts.insert(host, at: 0)
            KeychainStore.saveHosts(savedHosts)
            return host
        }
    }

    func removeHost(_ host: SavedHost) {
        savedHosts.removeAll { $0.id == host.id }
        KeychainStore.saveHosts(savedHosts)
        if activeHost?.id == host.id {
            disconnect()
        }
    }

    func attemptAutoReconnectIfEnabled() {
        let autoEnabled = UserDefaults.standard.object(forKey: "godterm.autoReconnect") as? Bool ?? true
        guard autoEnabled,
              status == .disconnected,
              let lastHost = savedHosts.first else {
            return
        }
        connect(to: lastHost)
    }

    // MARK: - Demo Mode

    func startDemoMode() {
        teardownConnection()
        reloginClearedTurnSignature.removeAll()
        intentionalDisconnect = true
        hasConnectedCurrentHost = true
        activeHost = SavedHost(name: "Mac Studio (Demo)", baseURL: "https://mac-studio.demo.local", token: "demo")
        serverVersion = "demo-2.0"
        tabs = DemoDataset.initialTabs
        accounts = DemoDataset.accounts
        agentStatuses = GodTermProviderInfo.allProviders.map {
            GodTermAgentStatus(id: $0.id, name: $0.displayName, sub: $0.blurb, installed: true, how: nil)
        }
        demoUploadedImages.removeAll()
        permanentlyFailedChatImagePaths.removeAll()
        chatImageCache.removeAllObjects()
        approvals = DemoDataset.initialApprovals
        transcripts = DemoDataset.initialTranscripts
        screenTails = [
            "t107": "✶ Thinking… Looped-Qwen4 T=2 (56 layers)\n  Prefilling 426k / 502k tokens from paged SSD cache\n  ● Read(src/scene.ts)\n  ● Edit(src/waterShader.glsl)"
        ]
        liveStatuses = [
            "t102": "Running swift build & UI verification…",
            "t105": "Running 24 Playwright assertions (18/24 passed)…",
            "t107": "Thinking… (Looped-Qwen4 T=2)",
        ]
        qwenActivities = [
            "t107": .demoPrefill
        ]
        qwen4Options = .demo
        assistantMessages = DemoDataset.initialAssistantMessages
        assistantLiveText = ""
        latestAssistantReply = nil
        status = .demo
        selectedMainTab = 0
        Haptics.success()
    }

    func startDemoAuthExpiredMode() {
        if !isDemo {
            startDemoMode()
        }
        if let accIdx = accounts.firstIndex(where: { $0.accountNumber == 1 }) {
            accounts[accIdx].loggedIn = false
            accounts[accIdx].available = false
            accounts[accIdx].loginState = "expired"
            accounts[accIdx].authExpired = true
            accounts[accIdx].authFlow = nil
        }
        let expiredText = "Login reached its time limit · Please run /login"
        if let tabIdx = tabs.firstIndex(where: { $0.id == "t101" }) {
            tabs[tabIdx].authExpired = true
            tabs[tabIdx].authMessage = "Login reached its time limit"
            tabs[tabIdx].preview = expiredText
        }
        var existingTurns = transcripts["t101"] ?? []
        existingTurns.append(
            TranscriptTurn(
                id: "t101-expired",
                user: "Run the webhook verification tests",
                assistant: expiredText
            )
        )
        transcripts["t101"] = existingTurns
    }

    // MARK: - Live Connection

    func connect(to host: SavedHost) {
        teardownConnection()
        intentionalDisconnect = false
        hasConnectedCurrentHost = false
        reconnectAttempt = 0
        activeHost = host
        status = .connecting

        Task {
            await performHandshakeAndConnect(host: host)
        }
    }

    func retryReconnect() {
        guard let host = activeHost, !isDemo else { return }
        reconnectTask?.cancel()
        reconnectTask = nil
        reconnectAttempt = 0
        intentionalDisconnect = false
        status = hasConnectedCurrentHost ? .reconnecting("Reconnecting to \(host.name)…") : .connecting
        Task {
            await performHandshakeAndConnect(host: host)
        }
    }

    func disconnect() {
        intentionalDisconnect = true
        hasConnectedCurrentHost = false
        teardownConnection()
        activeHost = nil
        status = .disconnected
        tabs = []
        accounts = []
        agentStatuses = []
        approvals = []
        assistantMessages = []
        assistantLiveText = ""
        latestAssistantReply = nil
        transcripts = [:]
        transcriptHasMore = [:]
        transcriptTotals = [:]
        loadingOlderTranscript = [:]
        transcriptLoadedLimits = [:]
        transcriptLRU = []
        screenTails = [:]
        liveStatuses = [:]
        qwenActivities = [:]
        reloginClearedTurnSignature = [:]
        chatImageCache.removeAllObjects()
        permanentlyFailedChatImagePaths.removeAll()
        localFailedDeliveries.removeAll()
        for (_, task) in inFlightChatImages {
            task.cancel()
        }
        inFlightChatImages.removeAll()
        demoUploadedImages.removeAll()
        MarkdownParser.clearCache()
        activeCookies = []
        cookieHeader = ""
    }

    private func teardownConnection() {
        reconnectTask?.cancel()
        reconnectTask = nil
        pingTask?.cancel()
        pingTask = nil
        receiveTask?.cancel()
        receiveTask = nil
        webSocketTask?.cancel(with: .goingAway, reason: nil)
        webSocketTask = nil
        urlSession?.invalidateAndCancel()
        urlSession = nil
        for (_, cont) in pendingWaiters {
            cont.resume(returning: ["ok": false, "error": "disconnected"])
        }
        pendingWaiters.removeAll()
    }

    private static func makeCookie(name: String, value: String, baseURL: URL) -> HTTPCookie? {
        guard let host = baseURL.host, !host.isEmpty else { return nil }
        var props: [HTTPCookiePropertyKey: Any] = [
            .domain: host,
            .path: "/",
            .name: name,
            .value: value,
        ]
        // CRITICAL: Only include `.secure` for HTTPS — passing `false` still marks cookies Secure in Foundation!
        if baseURL.scheme?.lowercased() == "https" {
            props[.secure] = "TRUE"
        }
        return HTTPCookie(properties: props)
    }

    private func performHandshakeAndConnect(host: SavedHost) async {
        guard let baseURL = URL(string: host.baseURL) else {
            status = .failed("Invalid server URL")
            return
        }

        // Step 1: Authenticate via saved session cookie(s), one-time /auth/pair?c=CODE, GET /?t=TOKEN, or Tailscale identity
        var cookies: [HTTPCookie] = []
        if host.token.hasPrefix("cookie:") {
            let rawCookies = String(host.token.dropFirst("cookie:".count))
            for pair in rawCookies.split(separator: ";") {
                let parts = pair.trimmingCharacters(in: .whitespaces).split(separator: "=", maxSplits: 1)
                if parts.count == 2,
                   let cookie = Self.makeCookie(name: String(parts[0]), value: String(parts[1]), baseURL: baseURL) {
                    cookies.append(cookie)
                }
            }
        } else {
            var loginURL = baseURL
            if host.token.hasPrefix("pair:") {
                let code = String(host.token.dropFirst("pair:".count))
                if var comps = URLComponents(url: baseURL, resolvingAgainstBaseURL: false) {
                    comps.path = "/auth/pair"
                    comps.queryItems = [URLQueryItem(name: "c", value: code)]
                    if let u = comps.url { loginURL = u }
                }
            } else if !host.token.isEmpty, var comps = URLComponents(url: baseURL, resolvingAgainstBaseURL: false) {
                comps.queryItems = [URLQueryItem(name: "t", value: host.token)]
                if let u = comps.url { loginURL = u }
            }

            let noRedirectDelegate = NoRedirectDelegate()
            let config = URLSessionConfiguration.ephemeral
            config.timeoutIntervalForRequest = 12
            config.timeoutIntervalForResource = 30
            let handshakeSession = URLSession(configuration: config, delegate: noRedirectDelegate, delegateQueue: nil)
            defer { handshakeSession.finishTasksAndInvalidate() }

            do {
                var req = URLRequest(url: loginURL)
                req.httpMethod = "GET"
                req.setValue("text/html", forHTTPHeaderField: "Accept")
                let (_, resp) = try await handshakeSession.data(for: req)
                if let http = resp as? HTTPURLResponse {
                    if http.statusCode == 403 || http.statusCode == 429 {
                        let msg = "Pairing code expired or access denied (HTTP \(http.statusCode)) — generate a fresh QR code or token link on your Mac."
                        handleConnectionError(msg, fatalAuth: true)
                        return
                    }
                    if http.statusCode == 401 {
                        let msg = "Authentication required — scan a fresh QR code or paste your `godterm web-url` link."
                        handleConnectionError(msg, fatalAuth: true)
                        return
                    }
                    var stringHeaders: [String: String] = [:]
                    for (k, v) in http.allHeaderFields {
                        if let ks = k as? String, let vs = v as? String {
                            stringHeaders[ks] = vs
                        }
                    }
                    cookies = HTTPCookie.cookies(withResponseHeaderFields: stringHeaders, for: baseURL)
                }
            } catch {
                handleConnectionError("Could not reach \(host.displayHost): \(error.localizedDescription)", fatalAuth: false)
                return
            }

            // Persist session cookie(s) from one-time /auth/pair?c=CODE so future reconnects work without re-scanning
            if host.token.hasPrefix("pair:"), !cookies.isEmpty {
                let encoded = cookies.map { "\($0.name)=\($0.value)" }.joined(separator: "; ")
                let persisted = "cookie:\(encoded)"
                let updated = upsertHost(name: host.name, baseURL: host.baseURL, token: persisted)
                activeHost = updated
            }
        }

        activeCookies = cookies
        let cookieStore = WKWebsiteDataStore.default().httpCookieStore
        for c in cookies {
            HTTPCookieStorage.shared.setCookie(c)
            await cookieStore.setCookie(c)
        }
        cookieHeader = cookies.map { "\($0.name)=\($0.value)" }.joined(separator: "; ")

        // Step 2: Open WebSocket to /ws
        guard var wsComps = URLComponents(url: baseURL, resolvingAgainstBaseURL: false) else {
            status = .failed("Invalid WebSocket URL")
            return
        }
        wsComps.scheme = (wsComps.scheme?.lowercased() == "https") ? "wss" : "ws"
        wsComps.path = "/ws"
        guard let wsURL = wsComps.url else {
            status = .failed("Invalid WebSocket URL")
            return
        }

        let wsConfig = URLSessionConfiguration.default
        wsConfig.waitsForConnectivity = true
        let session = URLSession(configuration: wsConfig)
        urlSession = session

        var wsReq = URLRequest(url: wsURL)
        wsReq.setValue(host.baseURL, forHTTPHeaderField: "Origin")
        if !cookieHeader.isEmpty {
            wsReq.setValue(cookieHeader, forHTTPHeaderField: "Cookie")
        }

        let task = session.webSocketTask(with: wsReq)
        webSocketTask = task
        task.resume()

        startReceiveLoop(task: task)
        startPingLoop(task: task)
    }

    private func handleConnectionError(_ message: String, fatalAuth: Bool) {
        if hasConnectedCurrentHost && !fatalAuth && !intentionalDisconnect {
            scheduleReconnect(reason: "Reconnecting to \(activeHost?.name ?? "Mac")…")
        } else {
            status = .failed(message)
        }
    }

    private func startPingLoop(task: URLSessionWebSocketTask) {
        pingTask?.cancel()
        pingTask = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 20_000_000_000)
                guard !Task.isCancelled, let self, self.webSocketTask === task else { break }
                self.sendJSON(["t": "ping", "id": Int(Date().timeIntervalSince1970)])
            }
        }
    }

    private func startReceiveLoop(task: URLSessionWebSocketTask) {
        receiveTask?.cancel()
        receiveTask = Task { [weak self] in
            while !Task.isCancelled {
                do {
                    let message = try await task.receive()
                    guard let self else { break }
                    switch message {
                    case .string(let text):
                        self.handleTextFrame(text)
                    case .data:
                        break
                    @unknown default:
                        break
                    }
                } catch {
                    guard let self else { break }
                    if !self.intentionalDisconnect && self.webSocketTask === task {
                        if self.hasConnectedCurrentHost {
                            self.scheduleReconnect(reason: "Connection lost — reconnecting…")
                        } else {
                            self.status = .failed("WebSocket closed before handshake: \(error.localizedDescription)")
                        }
                    }
                    break
                }
            }
        }
    }

    private func scheduleReconnect(reason: String = "Reconnecting…") {
        guard let host = activeHost, !intentionalDisconnect else { return }
        reconnectAttempt += 1
        let delaySecs = min(8.0, 2.0 + Double(reconnectAttempt - 1) * 1.5)
        status = hasConnectedCurrentHost ? .reconnecting(reason) : .connecting
        reconnectTask?.cancel()
        reconnectTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: UInt64(delaySecs * 1_000_000_000))
            guard !Task.isCancelled, let self, !self.intentionalDisconnect else { return }
            await self.performHandshakeAndConnect(host: host)
        }
    }

    private func sendJSON(_ dict: [String: Any]) {
        guard let task = webSocketTask,
              let data = try? JSONSerialization.data(withJSONObject: dict),
              let str = String(data: data, encoding: .utf8) else {
            return
        }
        task.send(.string(str)) { _ in }
    }

    // MARK: - Frame Handling

    private func handleTextFrame(_ text: String) {
        guard let data = text.data(using: .utf8),
              let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let type = json["t"] as? String else {
            return
        }

        switch type {
        case "hello":
            let wasReconnecting = status.isReconnecting
            status = .connected
            hasConnectedCurrentHost = true
            reconnectAttempt = 0
            permanentlyFailedChatImagePaths.removeAll()
            serverVersion = json["version"] as? String ?? ""
            if let st = json["state"] as? [String: Any] {
                applyState(st)
            }
            if let msgs = json["messages"] as? [[String: Any]] {
                assistantMessages = msgs.compactMap(parseAssistantMessage)
            }
            assistantLiveText = json["live"] as? String ?? ""
            if wasReconnecting {
                showToast("Reconnected to \(activeHost?.name ?? "Mac")")
            }
            // Fetch full accounts view right after hello so emails, login_state & active login flows populate even on older servers.
            sendJSON(["t": "accounts", "op": "view"])
            Haptics.success()

        case "state":
            if let st = json["state"] as? [String: Any] {
                applyState(st)
            }

        case "accounts":
            if let view = json["view"] as? [String: Any] {
                applyAccountsView(view)
            }
            let id = "\(json["id"] ?? "")"
            if !id.isEmpty, let cont = pendingWaiters.removeValue(forKey: id) {
                cont.resume(returning: json)
            }

        case "assistant":
            let id = "\(json["id"] ?? "")"
            let text = json["text"] as? String ?? ""
            let done = json["done"] as? Bool ?? true
            if id == "live" {
                assistantLiveText = done ? "" : text
            } else if let msg = parseAssistantMessage(json) {
                let isNew = !assistantMessages.contains(where: { $0.id == msg.id })
                if let idx = assistantMessages.firstIndex(where: { $0.id == msg.id }) {
                    assistantMessages[idx] = msg
                } else {
                    assistantMessages.append(msg)
                }
                if isNew && msg.role == "assistant" && msg.done {
                    latestAssistantReply = msg
                }
            }

        case "assistant_reset":
            if let msgs = json["messages"] as? [[String: Any]] {
                assistantMessages = msgs.compactMap(parseAssistantMessage)
            }

        case "result":
            let id = "\(json["id"] ?? "")"
            if let cont = pendingWaiters.removeValue(forKey: id) {
                // Server ws.rs wraps control.rs `ok(v)` = `{"ok": true, "result": v}` inside `{"t": "result", "id": id, "result": r}`.
                // Flatten inner `result` dict into the outer dict while keeping top-level `ok`/`error`/`token`/`needs_confirmation`.
                let outer = json["result"] as? [String: Any] ?? json
                var merged = outer
                if let inner = outer["result"] as? [String: Any] {
                    for (k, v) in inner where merged[k] == nil {
                        merged[k] = v
                    }
                }
                cont.resume(returning: merged)
            }

        case "image", "git":
            let id = "\(json["id"] ?? "")"
            if let cont = pendingWaiters.removeValue(forKey: id) {
                cont.resume(returning: json)
            }

        case "toast":
            if let msg = json["text"] as? String, !msg.isEmpty {
                showToast(msg)
            }

        case "error":
            let id = "\(json["id"] ?? "")"
            if !id.isEmpty, let cont = pendingWaiters.removeValue(forKey: id) {
                cont.resume(returning: ["ok": false, "error": json["error"] as? String ?? "error"])
            } else if let msg = json["error"] as? String, !msg.isEmpty {
                showToast(msg)
            }

        default:
            break
        }
    }

    private func parseAssistantMessage(_ dict: [String: Any]) -> AssistantMessage? {
        if dict["hidden"] as? Bool == true { return nil }
        let role = dict["role"] as? String ?? "note"
        if role == "tool" || role == "preamble" { return nil }
        let text = (dict["text"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return nil }
        return AssistantMessage(
            id: "\(dict["id"] ?? UUID().uuidString)",
            role: role,
            text: text,
            tabName: dict["tab_name"] as? String,
            done: dict["done"] as? Bool ?? true
        )
    }

    func applyState(_ st: [String: Any]) {
        // Parse accounts using real GodTerm state_json fields
        let existingByNumber = Dictionary(uniqueKeysWithValues: accounts.map { ($0.accountNumber, $0) })
        var accountHarnessMap: [Int: String] = [:]
        if let rawAccounts = st["accounts"] as? [[String: Any]] {
            let parsedAccounts: [GodTermAccount] = rawAccounts.enumerated().map { idx, a in
                let accountNum = (a["account"] as? NSNumber)?.intValue ?? (idx + 1)
                let prev = existingByNumber[accountNum]
                let label = a["label"] as? String ?? a["name"] as? String ?? "Account \(accountNum)"
                let harness = a["harness"] as? String ?? prev?.harness ?? "claude"
                let incomingEmail = (a["email"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                let email = incomingEmail.isEmpty ? (prev?.email ?? "") : incomingEmail
                let available = a["available"] as? Bool ?? true
                let loggedIn = a["logged_in"] as? Bool ?? true
                let tabsCount = (a["tabs"] as? NSNumber)?.intValue ?? 0
                let recommended = a["recommended"] as? Bool ?? false
                let cliManaged = a["login_managed_by_cli"] as? Bool ?? false

                let rawLoginState = (a["login_state"] as? String) ?? (a["state"] as? String)
                let loginState = rawLoginState ?? (loggedIn ? "logged_in" : (cliManaged ? "cli" : "logged_out"))

                let usageErr = (a["usage_error"] as? String ?? "").lowercased()
                let usageUnauthorized = usageErr.contains("unauthorized") || usageErr.contains("expired") || usageErr.contains("not_logged_in")
                let explicitAuthExpired = a["auth_expired"] as? Bool
                let authExpired = explicitAuthExpired
                    ?? (loginState == "expired" || loginState == "logged_out" || usageUnauthorized || (!loggedIn && loginState != "cli"))

                let parsedFlow: GodTermLoginFlow? = {
                    if let flowObj = a["flow"] as? [String: Any] {
                        return GodTermLoginFlow.parse(flowObj)
                    }
                    if a.keys.contains("flow") {
                        return nil
                    }
                    return prev?.authFlow
                }()

                let isDefaultLabel = (a["is_default_label"] as? Bool) ?? GodTermAccount.isAutoGeneratedLabel(label)

                // Real server puts `effective_left_pct`, `five_hour_left_pct`, `week_left_pct` top-level
                let effectiveLeft = (a["effective_left_pct"] as? NSNumber)?.intValue
                let fiveHourLeft = (a["five_hour_left_pct"] as? NSNumber)?.intValue
                let weekLeft = (a["week_left_pct"] as? NSNumber)?.intValue
                let pct5hLeft = effectiveLeft ?? fiveHourLeft

                accountHarnessMap[accountNum] = harness
                return GodTermAccount(
                    id: "acc-\(accountNum)",
                    accountNumber: accountNum,
                    label: label,
                    harness: harness,
                    email: email,
                    available: available,
                    loggedIn: loggedIn,
                    tabsCount: tabsCount,
                    recommended: recommended,
                    pct5hLeft: pct5hLeft,
                    pct7dLeft: weekLeft,
                    loginState: loginState,
                    authExpired: authExpired,
                    authFlow: parsedFlow,
                    isDefaultLabel: isDefaultLabel
                )
            }
            if parsedAccounts != accounts {
                accounts = parsedAccounts
            }
        }

        // Parse active loops & scheduled jobs per tab for indicators
        var loopsByTabId: [String: Int] = [:]
        if let rawLoops = st["loops"] as? [[String: Any]] {
            for l in rawLoops {
                if let tid = l["tab"] as? String {
                    loopsByTabId[tid, default: 0] += 1
                }
            }
        }
        var liveJobsByTabName: [String: Int] = [:]
        var pausedJobsByTabName: [String: Int] = [:]
        if let jobsObj = st["jobs"] as? [String: Any],
           let rawJobs = jobsObj["jobs"] as? [[String: Any]] {
            for j in rawJobs {
                if let tname = j["tab"] as? String {
                    let isPaused = (j["paused"] as? Bool == true)
                        || ((j["status"] as? String ?? "").lowercased().contains("pause"))
                    if isPaused {
                        pausedJobsByTabName[tname, default: 0] += 1
                    } else {
                        liveJobsByTabName[tname, default: 0] += 1
                    }
                }
            }
        }

        if let rawTabs = st["tabs"] as? [[String: Any]] {
            let parsedTabs: [GodTermTab] = rawTabs.enumerated().compactMap { idx, t -> GodTermTab? in
                if t["placeholder"] as? Bool == true { return nil }
                let uid = (t["uid"] as? NSNumber)?.intValue ?? 0
                let id = t["id"] as? String ?? "t\(uid)"
                let name = t["name"] as? String ?? id
                let folder = t["folder"] as? String ?? t["cwd"] as? String ?? "~"
                let accountNum = (t["account"] as? NSNumber)?.intValue
                let accountLabel = t["account_label"] as? String ?? "Default"
                let harness = (t["harness"] as? String)
                    ?? accountNum.flatMap { accountHarnessMap[$0] }
                    ?? "claude"
                let state = t["state"] as? String ?? "ready"
                let label = t["label"] as? String ?? state
                let busy = t["busy"] as? Bool ?? false
                let pinned = t["pinned"] as? Bool ?? false
                let running = t["running"] as? Bool ?? true
                let activeAt = (t["active_at"] as? NSNumber)?.doubleValue ?? 0
                let preview = t["preview"] as? String ?? ""
                let model = t["model"] as? String ?? ""
                let gitWarn = t["git_warn"] as? String ?? ""
                let queuedPrompts = (t["queued_prompts"] as? NSNumber)?.intValue ?? 0
                let queueItems: [QueuedPromptItem] = (t["queue"] as? [[String: Any]] ?? []).compactMap { q in
                    guard let qid = (q["id"] as? NSNumber)?.intValue,
                          let qtext = q["text"] as? String else { return nil }
                    let age = (q["age_s"] as? NSNumber)?.intValue ?? 0
                    return QueuedPromptItem(id: qid, text: qtext, ageSeconds: age)
                }
                let failedItems: [FailedDeliveryItem] = (t["failed_deliveries"] as? [[String: Any]] ?? []).compactMap { f in
                    guard let fid = (f["id"] as? NSNumber)?.intValue,
                          let ftext = f["text"] as? String else { return nil }
                    let ferr = (f["error"] as? String) ?? "Delivery failed"
                    let age = (f["age_s"] as? NSNumber)?.intValue ?? 0
                    return FailedDeliveryItem(id: fid, text: ftext, error: ferr, ageSeconds: age)
                }
                let loopsCount = (t["loops"] as? NSNumber)?.intValue ?? loopsByTabId[id] ?? 0
                let sessionId = t["session_id"] as? String
                let authExpired = t["auth_expired"] as? Bool ?? false
                let authMessage = (t["auth_message"] as? String).flatMap { $0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : $0 }

                // Parse position like "tab 2 of 5"
                let posStr = t["position"] as? String ?? ""
                let posIndex: Int = {
                    if let numStr = posStr.replacingOccurrences(of: "tab ", with: "").split(separator: " ").first,
                       let n = Int(numStr) {
                        return n
                    }
                    return idx + 1
                }()

                var gitFacts: GitFacts?
                if let g = t["git_facts"] as? [String: Any], let branch = g["branch"] as? String, !branch.isEmpty {
                    gitFacts = GitFacts(
                        branch: branch,
                        dirty: (g["dirty"] as? NSNumber)?.intValue ?? 0,
                        unpushed: (g["unpushed"] as? NSNumber)?.intValue ?? 0,
                        behind: (g["behind"] as? NSNumber)?.intValue ?? 0,
                        hasError: g["error"] as? Bool ?? false
                    )
                }

                return GodTermTab(
                    uid: uid,
                    id: id,
                    name: name,
                    folder: folder,
                    accountNumber: accountNum,
                    accountLabel: accountLabel,
                    harness: harness,
                    state: state,
                    label: label,
                    busy: busy,
                    pinned: pinned,
                    running: running,
                    activeAt: activeAt,
                    preview: preview,
                    model: model,
                    gitFacts: gitFacts,
                    gitWarn: gitWarn,
                    positionIndex: posIndex,
                    queuedPrompts: max(queuedPrompts, queueItems.count),
                    queue: queueItems,
                    failedDeliveries: failedItems,
                    loopsCount: loopsCount,
                    scheduledJobsCount: liveJobsByTabName[name] ?? 0,
                    pausedJobsCount: pausedJobsByTabName[name] ?? 0,
                    sessionId: sessionId,
                    authExpired: authExpired,
                    authMessage: authMessage
                )
            }
            if parsedTabs != tabs {
                tabs = parsedTabs
            }
        }

        if let rawApprovals = st["approvals"] as? [[String: Any]] {
            let parsedApprovals: [GodTermApproval] = rawApprovals.map { a in
                let tabUid = (a["tab"] as? NSNumber)?.intValue
                let tabUids = (a["tabs"] as? [NSNumber])?.map(\.intValue) ?? []
                return GodTermApproval(
                    id: a["id"] as? String ?? UUID().uuidString,
                    kind: a["kind"] as? String ?? "tab",
                    tabUid: tabUid,
                    tabUids: tabUids,
                    tabName: a["name"] as? String ?? (tabUid.map { "Tab \($0)" } ?? "GodTerm"),
                    folder: a["folder"] as? String ?? "",
                    tool: a["tool"] as? String ?? "",
                    question: a["question"] as? String ?? "Approval requested",
                    choices: a["choices"] as? [String] ?? ["yes", "no"],
                    risk: a["risk"] as? String ?? "review",
                    riskReason: a["risk_reason"] as? String ?? ""
                )
            }
            if parsedApprovals != approvals {
                approvals = parsedApprovals
            }
        }

        NotificationManager.shared.observe(tabs: tabs, approvals: approvals)
    }

    // MARK: - Accounts View, Auth Expiry Detection & Re-login Flow

    func applyAccountsView(_ view: [String: Any]) {
        if let rawAgents = view["agents"] as? [[String: Any]] {
            let parsedAgents = rawAgents.compactMap(GodTermAgentStatus.parse)
            if !parsedAgents.isEmpty && parsedAgents != agentStatuses {
                agentStatuses = parsedAgents
            }
        }
        guard let rawAccounts = view["accounts"] as? [[String: Any]] else { return }
        let existingByNumber = Dictionary(uniqueKeysWithValues: accounts.map { ($0.accountNumber, $0) })
        var newlyCompletedAccounts: [Int] = []

        var updated: [GodTermAccount] = []
        for (idx, a) in rawAccounts.enumerated() {
            if a["removed"] as? Bool == true { continue }
            let accountNum = (a["account"] as? NSNumber)?.intValue ?? (idx + 1)
            let prev = existingByNumber[accountNum]
            let label = a["label"] as? String ?? a["name"] as? String ?? prev?.label ?? "Account \(accountNum)"
            let harness = a["harness"] as? String ?? prev?.harness ?? "claude"
            let incomingEmail = (a["email"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            let email = incomingEmail.isEmpty ? (prev?.email ?? "") : incomingEmail
            let loginState = (a["state"] as? String) ?? (a["login_state"] as? String) ?? prev?.loginState ?? "logged_in"
            let loggedIn = (a["logged_in"] as? Bool) ?? (loginState == "logged_in" || loginState == "cli")
            let usageErr = (a["usage_error"] as? String ?? "").lowercased()
            let usageUnauthorized = usageErr.contains("expired") || usageErr.contains("revoked") || usageErr.contains("not logged in") || usageErr.contains("unauthorized")
            let authExpired = (a["auth_expired"] as? Bool)
                ?? (loginState == "expired" || loginState == "logged_out" || usageUnauthorized)
            let available = (a["available"] as? Bool) ?? (prev?.available ?? !authExpired)
            let tabsCount = (a["tabs"] as? NSNumber)?.intValue ?? prev?.tabsCount ?? 0
            let recommended = (a["recommended"] as? Bool) ?? prev?.recommended ?? false
            let pct5hLeft = (a["effective_left_pct"] as? NSNumber)?.intValue ?? prev?.pct5hLeft
            let pct7dLeft = (a["week_left_pct"] as? NSNumber)?.intValue ?? prev?.pct7dLeft
            let isDefaultLabel = (a["is_default_label"] as? Bool) ?? GodTermAccount.isAutoGeneratedLabel(label)
            let flow = (a["flow"] as? [String: Any]).flatMap(GodTermLoginFlow.parse)

            if flow?.isDone == true && prev?.authFlow?.isDone != true {
                newlyCompletedAccounts.append(accountNum)
            }

            updated.append(
                GodTermAccount(
                    id: "acc-\(accountNum)",
                    accountNumber: accountNum,
                    label: label,
                    harness: harness,
                    email: email,
                    available: available && !authExpired,
                    loggedIn: loggedIn,
                    tabsCount: tabsCount,
                    recommended: recommended,
                    pct5hLeft: pct5hLeft,
                    pct7dLeft: pct7dLeft,
                    loginState: loginState,
                    authExpired: authExpired,
                    authFlow: flow,
                    isDefaultLabel: isDefaultLabel
                )
            )
        }

        if !updated.isEmpty && updated != accounts {
            accounts = updated
        }
        for accNum in newlyCompletedAccounts {
            markAccountReloginSucceeded(accountNumber: accNum)
        }
    }

    func isAuthExpired(for tab: GodTermTab, turns explicitTurns: [TranscriptTurn]? = nil) -> (expired: Bool, message: String) {
        // 1. Explicit backend flag on tab
        if tab.authExpired {
            let msg = tab.authMessage?.trimmingCharacters(in: .whitespacesAndNewlines)
            return (true, (msg?.isEmpty == false) ? msg! : "Session expired — sign in again")
        }

        // 2. Matching account login state / authExpired flag
        if let acc = tab.sameAccount(in: accounts),
           acc.loginState == "expired" || acc.loginState == "logged_out" || acc.authExpired {
            let msg = acc.loginState == "logged_out"
                ? "Account signed out — sign in to continue"
                : "Login reached its time limit"
            return (true, msg)
        }

        // 3. Client-side fallback detector on latest assistant message or tab preview (works with older Mac servers too!)
        let resolvedTurns = explicitTurns ?? transcripts[tab.id] ?? []
        let latestAssistant = resolvedTurns
            .last(where: { !$0.assistant.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty })?
            .assistant ?? ""

        let detectedFromTurn = GodTermAuthDetector.detectExpiredMessage(in: latestAssistant)
        let detectedFromPreview = GodTermAuthDetector.detectExpiredMessage(in: tab.preview)
        if let detected = detectedFromTurn ?? detectedFromPreview {
            let sig = authTurnSignature(turnCount: resolvedTurns.count, latestAssistant: latestAssistant, preview: tab.preview)
            if reloginClearedTurnSignature[tab.id] == sig {
                return (false, "")
            }
            return (true, detected)
        }

        return (false, "")
    }

    private func authTurnSignature(turnCount: Int, latestAssistant: String, preview: String) -> String {
        "\(turnCount)|\(latestAssistant)|\(preview)"
    }

    func markAccountReloginSucceeded(accountNumber: Int) {
        if let idx = accounts.firstIndex(where: { $0.accountNumber == accountNumber }) {
            accounts[idx].loggedIn = true
            accounts[idx].available = true
            accounts[idx].loginState = "logged_in"
            accounts[idx].authExpired = false
        }
        for i in tabs.indices where tabs[i].accountNumber == accountNumber {
            let tabId = tabs[i].id
            tabs[i].authExpired = false
            tabs[i].authMessage = nil
            let turns = transcripts[tabId] ?? []
            let latestAssistant = turns
                .last(where: { !$0.assistant.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty })?
                .assistant ?? ""
            reloginClearedTurnSignature[tabId] = authTurnSignature(
                turnCount: turns.count,
                latestAssistant: latestAssistant,
                preview: tabs[i].preview
            )
        }
        Haptics.success()
        if !isDemo {
            Task { [weak self] in
                await self?.refreshState()
            }
        }
    }

    func watchAccounts(_ on: Bool) {
        guard !isDemo else { return }
        sendJSON(["t": "accounts", "op": "watch", "on": on])
    }

    func sendAccountsOp(_ op: String, extra: [String: Any] = [:], timeoutSeconds: Double = 15) async -> [String: Any] {
        guard !isDemo else { return ["ok": true] }
        let reqId = "acct-\(reqCounter)"
        reqCounter += 1

        var payload: [String: Any] = [
            "t": "accounts",
            "id": reqId,
            "op": op,
        ]
        for (k, v) in extra {
            payload[k] = v
        }

        return await withCheckedContinuation { cont in
            pendingWaiters[reqId] = cont
            sendJSON(payload)
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: UInt64(timeoutSeconds * 1_000_000_000))
                if let waiter = self?.pendingWaiters.removeValue(forKey: reqId) {
                    waiter.resume(returning: ["ok": false, "error": "Account request timed out"])
                }
            }
        }
    }

    func startAccountRelogin(accountNumber: Int) async -> (ok: Bool, error: String?) {
        Haptics.medium()
        if isDemo {
            if let idx = accounts.firstIndex(where: { $0.accountNumber == accountNumber }) {
                accounts[idx].authFlow = GodTermLoginFlow(
                    kind: "login",
                    stage: "code",
                    note: nil,
                    tabUid: nil,
                    url: "https://claude.ai/oauth/authorize?demo=1",
                    openOnMac: true,
                    userCode: "DEMO-4821",
                    wantsCode: true,
                    error: nil,
                    retry: false,
                    seconds: 1
                )
            }
            return (true, nil)
        }

        watchAccounts(true)
        let resp = await sendAccountsOp("login", extra: ["account": accountNumber], timeoutSeconds: 20)
        if resp["ok"] as? Bool == true {
            return (true, nil)
        }

        // Fallback to control tool `relogin_account` if needed
        let firstErr = resp["error"] as? String
        let toolResp = await callTool("relogin_account", args: ["account": accountNumber], timeoutSeconds: 20)
        if let err = errorMessage(from: toolResp) {
            let finalErr = firstErr ?? err
            showToast(finalErr)
            return (false, finalErr)
        }
        return (true, nil)
    }

    func submitAccountLoginCode(accountNumber: Int, code: String) async -> (ok: Bool, error: String?) {
        let trimmed = code.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return (false, "Enter or paste a sign-in code first") }
        Haptics.medium()

        if isDemo {
            if let idx = accounts.firstIndex(where: { $0.accountNumber == accountNumber }) {
                let display = accounts[idx].displayTitle
                accounts[idx].authFlow = GodTermLoginFlow(
                    kind: "login",
                    stage: "checking",
                    note: nil,
                    url: accounts[idx].authFlow?.url,
                    openOnMac: true,
                    wantsCode: false,
                    seconds: 2
                )
                try? await Task.sleep(nanoseconds: 250_000_000)
                accounts[idx].authFlow = GodTermLoginFlow(
                    kind: "login",
                    stage: "done",
                    note: "\(display) is signed in",
                    wantsCode: false,
                    seconds: 3
                )
                markAccountReloginSucceeded(accountNumber: accountNumber)
                showToast("Signed in to \(display)")
            }
            return (true, nil)
        }

        let resp = await sendAccountsOp("code", extra: ["account": accountNumber, "code": trimmed], timeoutSeconds: 20)
        if resp["ok"] as? Bool == false {
            let err = resp["error"] as? String ?? "Could not submit code"
            showToast(err)
            return (false, err)
        }
        return (true, nil)
    }

    func openAccountLoginOnMac(accountNumber: Int) async -> (ok: Bool, error: String?) {
        Haptics.light()
        if isDemo {
            showToast("Opened sign-in page on \(activeHost?.name ?? "Host Computer")")
            return (true, nil)
        }
        let resp = await sendAccountsOp("open_mac", extra: ["account": accountNumber], timeoutSeconds: 15)
        if resp["ok"] as? Bool == false {
            let err = resp["error"] as? String ?? "Could not open sign-in page on host"
            showToast(err)
            return (false, err)
        }
        showToast((resp["said"] as? String) ?? "Opened on host computer")
        return (true, nil)
    }

    func retryAccountLogin(accountNumber: Int) async {
        Haptics.light()
        if isDemo {
            _ = await startAccountRelogin(accountNumber: accountNumber)
            return
        }
        _ = await sendAccountsOp("retry", extra: ["account": accountNumber], timeoutSeconds: 15)
    }

    func cancelAccountLogin(accountNumber: Int) async {
        Haptics.light()
        if isDemo {
            if let idx = accounts.firstIndex(where: { $0.accountNumber == accountNumber }) {
                accounts[idx].authFlow = nil
            }
            return
        }
        _ = await sendAccountsOp("cancel", extra: ["account": accountNumber], timeoutSeconds: 12)
    }

    func renameAccount(accountNumber: Int, nickname: String) async -> (ok: Bool, error: String?) {
        let trimmed = nickname.trimmingCharacters(in: .whitespacesAndNewlines)
        Haptics.light()
        if isDemo {
            if let idx = accounts.firstIndex(where: { $0.accountNumber == accountNumber }) {
                if trimmed.isEmpty {
                    let fallback = "Account \(accountNumber)"
                    accounts[idx].label = fallback
                    accounts[idx].isDefaultLabel = true
                    showToast("Using email (\(accounts[idx].displayTitle))")
                } else {
                    accounts[idx].label = trimmed
                    accounts[idx].isDefaultLabel = GodTermAccount.isAutoGeneratedLabel(trimmed)
                    showToast("Renamed to \(accounts[idx].displayTitle)")
                }
            }
            return (true, nil)
        }

        let resp = await sendAccountsOp("rename", extra: ["account": accountNumber, "label": trimmed], timeoutSeconds: 15)
        if resp["ok"] as? Bool == false {
            let err = resp["error"] as? String ?? "Could not update nickname"
            showToast(err)
            return (false, err)
        }
        let said = (resp["said"] as? String) ?? (trimmed.isEmpty ? "Cleared nickname" : "Renamed to \(trimmed)")
        showToast(said)
        return (true, nil)
    }

    func addAccount(
        harness: String,
        label: String,
        color: String,
        folder: String
    ) async -> (ok: Bool, accountNumber: Int?, message: String) {
        let canonical = GodTermProviderInfo.canonicalHarnessId(harness)
        let trimmedLabel = label.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedFolder = folder.trimmingCharacters(in: .whitespacesAndNewlines)
        let resolvedFolder = trimmedFolder.isEmpty ? "~" : trimmedFolder
        let resolvedColor = GodTermProviderInfo.swatchNames.contains(color.lowercased()) ? color.lowercased() : "sage"
        Haptics.medium()

        if isDemo {
            let nextNum = (accounts.map(\.accountNumber).max() ?? 0) + 1
            let provider = GodTermProviderInfo.info(for: canonical)
            let finalLabel = trimmedLabel.isEmpty ? "\(provider.displayName) \(nextNum)" : trimmedLabel
            let isDefault = trimmedLabel.isEmpty || GodTermAccount.isAutoGeneratedLabel(finalLabel)
            let demoFlow = GodTermLoginFlow(
                kind: "login",
                stage: "code",
                note: "Open the sign-in page in Safari and paste the code below to connect \(provider.displayName).",
                url: "https://godterm.com/auth/\(canonical)?demo=1",
                openOnMac: true,
                userCode: "DEMO-\(1000 + nextNum)",
                wantsCode: true,
                seconds: 1
            )
            let newAcc = GodTermAccount(
                id: "acc-\(nextNum)",
                accountNumber: nextNum,
                label: finalLabel,
                harness: canonical,
                email: "\(canonical)@studio.local",
                available: false,
                loggedIn: false,
                tabsCount: 0,
                recommended: false,
                pct5hLeft: nil,
                pct7dLeft: nil,
                loginState: "logged_out",
                authExpired: true,
                authFlow: demoFlow,
                isDefaultLabel: isDefault
            )
            accounts.append(newAcc)
            let msg = "Added \(provider.displayName); sign-in started"
            showToast(msg)
            return (true, nextNum, msg)
        }

        watchAccounts(true)
        let resp = await sendAccountsOp(
            "add",
            extra: [
                "harness": canonical,
                "label": trimmedLabel,
                "color": resolvedColor,
                "folder": resolvedFolder,
            ],
            timeoutSeconds: 20
        )
        if resp["ok"] as? Bool == false {
            let err = (resp["error"] as? String) ?? "Could not add account"
            showToast(err)
            return (false, nil, err)
        }
        let accNum = (resp["account"] as? NSNumber)?.intValue
            ?? accounts.last(where: { GodTermProviderInfo.canonicalHarnessId($0.harness) == canonical })?.accountNumber
        let said = (resp["said"] as? String) ?? "Added account; sign-in started"
        showToast(said)
        return (true, accNum, said)
    }

    // MARK: - Generic Request / Tool Helpers

    func callTool(
        _ name: String,
        args: [String: Any],
        timeoutSeconds: Double = 20,
        userSays: String? = nil
    ) async -> [String: Any] {
        guard !isDemo else { return ["ok": true] }
        let reqId = "tool-\(reqCounter)"
        reqCounter += 1

        var payload: [String: Any] = [
            "t": "tool",
            "id": reqId,
            "name": name,
            "args": args,
        ]
        if let userSays, !userSays.isEmpty {
            payload["user_says"] = userSays
        }

        return await withCheckedContinuation { cont in
            pendingWaiters[reqId] = cont
            sendJSON(payload)
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: UInt64(timeoutSeconds * 1_000_000_000))
                if let waiter = self?.pendingWaiters.removeValue(forKey: reqId) {
                    waiter.resume(returning: ["ok": false, "error": "Request timed out"])
                }
            }
        }
    }

    func refreshState() async {
        guard !isDemo else { return }
        let resp = await callTool("get_state", args: [:], timeoutSeconds: 10)
        if resp["tabs"] != nil || resp["accounts"] != nil {
            applyState(resp)
        }
    }

    // MARK: - Qwen4 / Local MLX Options

    func fetchQwen4Options() async {
        if isDemo {
            if qwen4Options == nil { qwen4Options = .demo }
            return
        }
        let res = await callTool("qwen4_status", args: [:], timeoutSeconds: 15)
        parseQwen4Status(res)
    }

    func updateQwen4Options(_ args: [String: Any], label: String? = nil) async {
        if isDemo {
            var cur = qwen4Options ?? .demo
            if let d = args["loop_depth"] as? Int {
                cur.loopDepth = d
                cur.restartNeeded = (d != cur.activeLoopDepth)
            }
            if let o = args["loop_cd_omega"] as? Double { cur.loopCdOmega = o }
            if let b = args["mtp_enabled"] as? Bool { cur.mtpEnabled = b; cur.restartNeeded = true }
            if let b = args["turboquant_kv_enabled"] as? Bool { cur.turboquantKvEnabled = b; cur.restartNeeded = true }
            if let b = args["ple_ssd_offload"] as? Bool { cur.pleSsdOffload = b; cur.restartNeeded = true }
            if let t = args["memory_guard_tier"] as? String { cur.memoryGuardTier = t; cur.restartNeeded = true }
            if let ac = args["auto_compact_pct"] as? String {
                if ac == "auto" {
                    cur.autoCompactMode = "auto"
                    cur.autoCompactPct = cur.recommendedAutoCompactPct
                } else if ac == "off" {
                    cur.autoCompactMode = "off"
                    cur.autoCompactPct = 0
                }
            } else if let ac = args["auto_compact_pct"] as? Int {
                cur.autoCompactMode = ac == 0 ? "off" : "custom"
                cur.autoCompactPct = ac
            }
            if args["restart_server"] as? Bool == true {
                cur.activeLoopDepth = cur.loopDepth
                cur.restartNeeded = false
                showToast("oMLX server reloaded")
            } else {
                showToast(label ?? "Qwen4 options saved")
            }
            qwen4Options = cur
            return
        }
        qwen4Busy = true
        defer { qwen4Busy = false }
        let res = await callTool("qwen4_set_options", args: args, timeoutSeconds: 60)
        if let err = res["error"] as? String, !err.isEmpty {
            showToast(err)
            return
        }
        parseQwen4Status(res)
        if args["restart_server"] as? Bool == true {
            showToast("oMLX server reloaded")
        } else if qwen4Options?.restartNeeded == true {
            showToast("Saved — tap Reload oMLX to apply")
        } else {
            showToast(label ?? "Qwen4 options updated")
        }
    }

    private func parseQwen4Status(_ raw: [String: Any]) {
        let payload = (raw["result"] as? [String: Any]) ?? raw
        guard let opts = payload["options"] as? [String: Any] else { return }
        let srv = payload["server"] as? [String: Any] ?? [:]
        let act = (payload["live_activity"] as? [String: Any]).flatMap { OmlxLiveActivity.parse($0) }
        qwen4Options = Qwen4OptionsStatus(
            serverRunning: (srv["running"] as? Bool) ?? false,
            activeModel: (srv["active_model"] as? String) ?? "Qwen4-35B-A3B-oQ6e-mtp",
            loopDepth: (opts["loop_depth"] as? Int) ?? 1,
            activeLoopDepth: (opts["active_loop_depth"] as? Int) ?? 1,
            loopCdOmega: (opts["loop_cd_omega"] as? Double) ?? 0.0,
            loopAdapterInstalled: (opts["loop_adapter_installed"] as? Bool) ?? false,
            mtpEnabled: (opts["mtp_enabled"] as? Bool) ?? true,
            turboquantKvEnabled: (opts["turboquant_kv_enabled"] as? Bool) ?? false,
            pleSsdOffload: (opts["ple_ssd_offload"] as? Bool) ?? false,
            memoryGuardTier: (opts["memory_guard_tier"] as? String) ?? "balanced",
            autoCompactMode: (opts["auto_compact_mode"] as? String) ?? "auto",
            autoCompactPct: (opts["auto_compact_pct"] as? Int) ?? 35,
            recommendedAutoCompactPct: (opts["recommended_auto_compact_pct"] as? Int) ?? 35,
            recommendedAutoCompactReason: (opts["recommended_auto_compact_reason"] as? String) ?? "RAM-based auto-compact suggestion",
            ramGb: (payload["ram_gb"] as? Int) ?? 0,
            restartNeeded: (opts["restart_needed"] as? Bool) ?? false,
            liveActivity: act
        )
    }

    func fastCompactTab(_ tab: GodTermTab, note: String? = nil) async -> Bool {
        if isDemo {
            showToast("Fast-compacted \(tab.name) (Demo)")
            return true
        }
        qwen4Busy = true
        defer { qwen4Busy = false }
        var args: [String: Any] = ["tab": tab.id]
        if let note, !note.isEmpty { args["note"] = note }
        let res = await callTool("fast_compact_tab", args: args, timeoutSeconds: 20)
        if let err = res["error"] as? String, !err.isEmpty {
            showToast(err)
            return false
        }
        let say = (res["say"] as? String) ?? "Fast-compacted \(tab.name)"
        showToast(say)
        return true
    }

    // MARK: - Local MLX Model Manager

    func fetchLocalModels() async {
        if isDemo {
            if localModels == nil { localModels = .demo }
            return
        }
        let res = await callTool("local_models_status", args: [:], timeoutSeconds: 20)
        parseLocalModelsStatus(res)
    }

    func searchHuggingFaceModels(query: String, sort: String = "trendingScore", mlxOnly: Bool = true) async -> (results: [CatalogLocalModel], needsToken: Bool, error: String?) {
        if isDemo {
            let base = localModels?.curated ?? LocalModelsStatus.demo.curated
            let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            let filtered = q.isEmpty ? base : base.filter { $0.repoId.lowercased().contains(q) || $0.name.lowercased().contains(q) }
            return (filtered, false, nil)
        }
        let res = await callTool("local_models_search", args: [
            "query": query,
            "sort": sort,
            "mlx_only": mlxOnly,
            "limit": 20,
        ], timeoutSeconds: 25)
        let payload = (res["result"] as? [String: Any]) ?? res
        let items = (payload["results"] as? [[String: Any]] ?? []).compactMap(CatalogLocalModel.parse)
        let needsTok = payload["needs_hf_token"] as? Bool ?? false
        let err = (payload["error"] as? String) ?? (res["error"] as? String)
        return (items, needsTok, err)
    }

    func selectLocalModel(_ modelId: String, tab: GodTermTab? = nil) async {
        if isDemo {
            var cur = localModels ?? .demo
            cur.activeModel = modelId
            cur.installed = cur.installed.map { m in
                var copy = m
                copy.active = (m.id == modelId)
                return copy
            }
            localModels = cur
            qwen4Options?.activeModel = modelId
            showToast("Active model: \(modelId)")
            return
        }
        localModelsBusy = true
        defer { localModelsBusy = false }
        var args: [String: Any] = ["model_id": modelId]
        if let tab { args["tab"] = tab.id }
        let res = await callTool("local_models_select", args: args, timeoutSeconds: 45)
        if let err = res["error"] as? String, !err.isEmpty {
            showToast(err)
            return
        }
        if let st = res["status"] as? [String: Any] {
            parseLocalModelsStatus(st)
        }
        qwen4Options?.activeModel = modelId
        showToast((res["say"] as? String) ?? "Active model: \(modelId)")
        await fetchQwen4Options()
    }

    func downloadLocalModel(repoId: String, hfToken: String? = nil) async {
        if isDemo {
            showToast("Downloading \(repoId) (Demo)")
            return
        }
        localModelsBusy = true
        defer { localModelsBusy = false }
        var args: [String: Any] = ["repo_id": repoId]
        if let hfToken, !hfToken.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            args["hf_token"] = hfToken.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        let res = await callTool("local_models_download", args: args, timeoutSeconds: 25)
        if let err = res["error"] as? String, !err.isEmpty {
            showToast(err)
            return
        }
        if let st = res["status"] as? [String: Any] {
            parseLocalModelsStatus(st)
        }
        showToast("Downloading \(repoId) on your Mac…")
    }

    func cancelLocalModelDownload(deletePartial: Bool = false) async {
        if isDemo {
            showToast("Download cancelled (Demo)")
            return
        }
        let res = await callTool("local_models_cancel_download", args: ["delete_partial": deletePartial], timeoutSeconds: 15)
        if let err = res["error"] as? String, !err.isEmpty {
            showToast(err)
            return
        }
        if let st = res["status"] as? [String: Any] {
            parseLocalModelsStatus(st)
        }
        showToast((res["say"] as? String) ?? "Download cancelled")
    }

    func deleteLocalModel(_ modelId: String, deleteFiles: Bool = false) async {
        if isDemo {
            var cur = localModels ?? .demo
            cur.installed.removeAll { $0.id == modelId }
            localModels = cur
            showToast("Removed \(modelId) (Demo)")
            return
        }
        localModelsBusy = true
        defer { localModelsBusy = false }
        let res = await callTool("local_models_delete", args: [
            "model_id": modelId,
            "delete_files": deleteFiles,
        ], timeoutSeconds: 25)
        if let err = res["error"] as? String, !err.isEmpty {
            showToast(err)
            return
        }
        if let st = res["status"] as? [String: Any] {
            parseLocalModelsStatus(st)
        }
        showToast((res["say"] as? String) ?? "Removed \(modelId)")
    }

    @discardableResult
    func setHuggingFaceToken(_ token: String) async -> String? {
        if isDemo {
            var cur = localModels ?? .demo
            let trimmed = token.trimmingCharacters(in: .whitespacesAndNewlines)
            cur.hfTokenConfigured = !trimmed.isEmpty
            cur.hfTokenMasked = trimmed.isEmpty ? nil : "hf_••••"
            localModels = cur
            showToast(trimmed.isEmpty ? "Cleared HF token" : "Saved HF token")
            return nil
        }
        let res = await callTool("local_models_set_token", args: ["hf_token": token], timeoutSeconds: 15)
        if let err = res["error"] as? String, !err.isEmpty {
            showToast(err)
            return err
        }
        if let st = res["status"] as? [String: Any] {
            parseLocalModelsStatus(st)
        }
        showToast((res["say"] as? String) ?? "Updated Hugging Face token")
        return nil
    }

    private func parseLocalModelsStatus(_ raw: [String: Any]) {
        let p = (raw["result"] as? [String: Any]) ?? raw
        guard let active = p["active_model"] as? String else { return }
        let installed = (p["installed"] as? [[String: Any]] ?? []).compactMap(InstalledLocalModel.parse)
        let curated = (p["curated"] as? [[String: Any]] ?? []).compactMap(CatalogLocalModel.parse)
        let stats = (p["stats"] as? [[String: Any]] ?? []).compactMap(LocalModelStats.parse)
        let dlJob = (p["download_job"] as? [String: Any]).map(LocalModelDownloadJob.parse)
        localModels = LocalModelsStatus(
            activeModel: active,
            ramGb: p["ram_gb"] as? Int ?? 0,
            omlxRunning: p["omlx_running"] as? Bool ?? false,
            hfTokenConfigured: p["hf_token_configured"] as? Bool ?? false,
            hfTokenMasked: p["hf_token_masked"] as? String,
            installed: installed,
            curated: curated,
            stats: stats,
            downloadJob: dlJob
        )
    }

    // MARK: - Transcripts & Prompt Delivery

    private func parseRawTurns(_ rawTurns: [[String: Any]], tabId: String, startIndex: Int) -> [TranscriptTurn] {
        rawTurns.enumerated().map { idx, item in
            let rawToolCalls = item["tool_calls"] as? [[String: Any]] ?? []
            let toolCalls: [ToolCallItem] = rawToolCalls.enumerated().compactMap { tIdx, tc in
                guard let name = tc["name"] as? String, !name.isEmpty else { return nil }
                return ToolCallItem(
                    id: "\(tabId)-\(startIndex + idx)-tc-\(tIdx)",
                    name: name,
                    detail: tc["detail"] as? String
                )
            }
            let rawUserImages = item["user_images"] as? [[String: Any]] ?? []
            let parsedUserImages = rawUserImages.compactMap { GodTermChatImage.parse($0, defaultSender: "user") }
            let rawAssistantImages = item["assistant_images"] as? [[String: Any]] ?? []
            let parsedAssistantImages = rawAssistantImages.compactMap { GodTermChatImage.parse($0, defaultSender: "agent") }
            return TranscriptTurn(
                id: "\(tabId)-\(startIndex + idx)",
                user: item["user"] as? String ?? "",
                assistant: item["assistant"] as? String ?? "",
                thinking: item["thinking"] as? String ?? "",
                tools: item["tools"] as? [String] ?? [],
                toolCalls: toolCalls,
                userImages: parsedUserImages,
                assistantImages: parsedAssistantImages
            )
        }
    }

    func fetchTranscript(for tab: GodTermTab) async {
        if isDemo { return }
        let limit = min(80, max(Self.initialTranscriptLimit, transcriptLoadedLimits[tab.id] ?? Self.initialTranscriptLimit))
        let response = await callTool("read_tab", args: [
            "tab": tab.id,
            "what": "transcript",
            "limit": limit,
            "offset": 0,
        ], timeoutSeconds: 12)

        if let rawTurns = response["turns"] as? [[String: Any]] {
            let total = (response["total_turns"] as? NSNumber)?.intValue ?? rawTurns.count
            let startIdx = max(0, total - rawTurns.count)
            let parsed = parseRawTurns(rawTurns, tabId: tab.id, startIndex: startIdx)
            if transcripts[tab.id] != parsed {
                transcripts[tab.id] = parsed
            }
            let hasMore = response["has_more"] as? Bool ?? false
            if transcriptHasMore[tab.id] != hasMore {
                transcriptHasMore[tab.id] = hasMore
            }
            if transcriptTotals[tab.id] != total {
                transcriptTotals[tab.id] = total
            }
            trimTranscriptMemory(keepingActive: tab.id)
        }
        if let tail = response["screen_tail"] as? String, screenTails[tab.id] != tail {
            screenTails[tab.id] = tail
        }
        let nextLive = (response["live_status"] as? String).flatMap { $0.isEmpty ? nil : $0 }
        if liveStatuses[tab.id] != nextLive {
            liveStatuses[tab.id] = nextLive
        }
        let parsedPrompt: InteractivePromptData? = {
            if let ipDict = response["interactive_prompt"] as? [String: Any],
               let parsed = InteractivePromptData.parse(ipDict) {
                return parsed
            }
            if let tail = screenTails[tab.id], !tail.isEmpty {
                return InteractivePromptData.fallbackParse(screenTail: tail)
            }
            return nil
        }()
        if interactivePrompts[tab.id] != parsedPrompt {
            if let parsedPrompt {
                interactivePrompts[tab.id] = parsedPrompt
            } else {
                interactivePrompts.removeValue(forKey: tab.id)
            }
        }
        if let qActDict = response["qwen_activity"] as? [String: Any],
           let qAct = OmlxLiveActivity.parse(qActDict) {
            if qwenActivities[tab.id] != qAct {
                qwenActivities[tab.id] = qAct
            }
        } else if !tab.isQwen && qwenActivities[tab.id] != nil {
            qwenActivities.removeValue(forKey: tab.id)
        }
    }

    /// Dynamically fetches the next page of earlier chat history on demand when user scrolls back.
    func loadOlderTranscript(for tab: GodTermTab) async {
        if isDemo || loadingOlderTranscript[tab.id] == true { return }
        guard transcriptHasMore[tab.id] == true else { return }
        loadingOlderTranscript[tab.id] = true
        defer { loadingOlderTranscript[tab.id] = false }

        let current = transcripts[tab.id] ?? []
        let offset = current.count
        let response = await callTool("read_tab", args: [
            "tab": tab.id,
            "what": "transcript",
            "limit": Self.olderTranscriptBatch,
            "offset": offset,
        ], timeoutSeconds: 12)

        if let rawTurns = response["turns"] as? [[String: Any]], !rawTurns.isEmpty {
            let total = (response["total_turns"] as? NSNumber)?.intValue ?? (offset + rawTurns.count)
            let startIdx = max(0, total - offset - rawTurns.count)
            let older = parseRawTurns(rawTurns, tabId: tab.id, startIndex: startIdx)
            let merged = older + current
            transcripts[tab.id] = merged
            transcriptLoadedLimits[tab.id] = min(80, merged.count)
            transcriptTotals[tab.id] = total
            transcriptHasMore[tab.id] = response["has_more"] as? Bool ?? false
        } else {
            transcriptHasMore[tab.id] = false
        }
    }

    /// Interact with an active CLI multiple-choice, multi-select checkbox, or multi-step question dialog.
    func answerInteractivePrompt(
        for tab: GodTermTab,
        action: String,
        index: Int? = nil,
        text: String? = nil
    ) async {
        if isDemo {
            showToast("Answered prompt (\(action))")
            interactivePrompts.removeValue(forKey: tab.id)
            return
        }
        interactivePromptBusy = true
        defer { interactivePromptBusy = false }

        var args: [String: Any] = [
            "tab": tab.id,
            "action": action,
        ]
        if let index { args["index"] = index }
        if let text { args["text"] = text }

        let res = await callTool("answer_interactive_prompt", args: args, timeoutSeconds: 12)
        if let err = res["error"] as? String, !err.isEmpty {
            // Fallback for older servers that do not have `answer_interactive_prompt` yet:
            // send raw keystrokes directly via PTY input so selection still works!
            if err.lowercased().contains("unknown tool"), let prompt = interactivePrompts[tab.id] {
                sendFallbackInteractiveKeys(to: tab, prompt: prompt, action: action, index: index, text: text)
            } else {
                showToast(err)
                return
            }
        }
        try? await Task.sleep(nanoseconds: 220_000_000)
        await fetchTranscript(for: tab)
        await refreshState()
    }

    private func sendFallbackInteractiveKeys(
        to tab: GodTermTab,
        prompt: InteractivePromptData,
        action: String,
        index: Int?,
        text: String?
    ) {
        func moveSeq(to target: Int) -> String {
            let delta = target - prompt.selected
            if delta > 0 { return String(repeating: "\u{1B}[B", count: delta) }
            if delta < 0 { return String(repeating: "\u{1B}[A", count: -delta) }
            return ""
        }
        switch action {
        case "toggle":
            if let idx = index { sendRawKey(to: tab, sequence: moveSeq(to: idx) + " ") }
        case "select":
            if let idx = index {
                let suffix = prompt.multiSelect ? " " : "\r"
                sendRawKey(to: tab, sequence: moveSeq(to: idx) + suffix)
            }
        case "custom":
            if let idx = index, let txt = text {
                sendRawKey(to: tab, sequence: moveSeq(to: idx) + txt + "\r")
            }
        case "submit":
            sendRawKey(to: tab, sequence: "\r")
        case "tab_next":
            sendRawKey(to: tab, sequence: "\u{1B}[C")
        case "tab_prev":
            sendRawKey(to: tab, sequence: "\u{1B}[D")
        case "cancel":
            sendRawKey(to: tab, sequence: "\u{1B}")
        default:
            break
        }
    }

    /// Dispatches a locally-composed prompt atomically via GodTerm's real `send_prompt` tool (zero local typing lag).
    @discardableResult
    func sendPrompt(
        to tab: GodTermTab,
        text: String,
        imagePaths: [String] = [],
        mode explicitMode: PromptDeliveryMode? = nil
    ) async -> Bool {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty || !imagePaths.isEmpty else { return false }
        let mode: PromptDeliveryMode = explicitMode ?? (tab.isWorking ? .queue : .auto)
        Haptics.medium()

        if isDemo {
            if mode == .queue {
                if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                    let nextId = (tabs[idx].queue.map(\.id).max() ?? 0) + 1
                    tabs[idx].queue.append(QueuedPromptItem(id: nextId, text: trimmed, ageSeconds: 0))
                    tabs[idx].queuedPrompts = tabs[idx].queue.count
                }
                showToast("Queued behind current work")
                return true
            }
            let existing = transcripts[tab.id] ?? []
            let turnId = "\(tab.id)-\(existing.count + 1)"
            let imgNote = imagePaths.isEmpty ? "" : " (with \(imagePaths.count) attached image\(imagePaths.count == 1 ? "" : "s"))"
            let modeTag = mode == .now ? " (sent immediately)" : (mode == .interrupt ? " (interrupted & sent)" : "")
            let reply = "Received instantaneously via GodTerm's zero-lag composer\(modeTag)\(imgNote)! In a live Mac session, this dispatches atomically to \(GodTermTheme.harnessDisplayName(tab.harness)) in `\(tab.folder)` without per-keystroke network latency."
            let attachedModels = imagePaths.map { GodTermChatImage.fromPath($0, sender: "user", caption: trimmed.isEmpty ? nil : trimmed) }
            if !attachedModels.isEmpty {
                demoUploadedImages[tab.id, default: []].append(contentsOf: attachedModels)
            }
            transcripts[tab.id] = existing + [
                TranscriptTurn(
                    id: turnId,
                    user: trimmed.isEmpty ? "[Attached image]" : trimmed,
                    assistant: reply,
                    tools: ["read_file", "edit_file"],
                    userImages: attachedModels
                )
            ]
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].preview = reply
                tabs[idx].activeAt = Date().timeIntervalSince1970
            }
            showToast(mode == .now ? "Sent now to \(tab.name)" : (mode == .interrupt ? "Interrupted & sent now" : "Sent atomically to \(tab.name)"))
            return true
        }

        // Optimistically display newly queued message immediately in Chat mode until next state sync
        let optimisticId = -Int(Date().timeIntervalSince1970 * 1000)
        if mode == .queue, !trimmed.isEmpty, let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
            tabs[idx].queue.append(QueuedPromptItem(id: optimisticId, text: trimmed, ageSeconds: 0))
            tabs[idx].queuedPrompts = tabs[idx].queue.count
        }

        var args: [String: Any] = [
            "tab": tab.id,
            "text": trimmed,
            "mode": mode.rawValue,
        ]
        if !imagePaths.isEmpty {
            args["images"] = imagePaths
        }
        var resp = await callTool("send_prompt", args: args, timeoutSeconds: 20)
        var errStr = (resp["error"] as? String) ?? ((resp["result"] as? [String: Any])?["error"] as? String) ?? ""

        // Automatic 1× retry on transient network/socket drop or timeout
        let isTransient = errStr.localizedCaseInsensitiveContains("timed out")
            || errStr.localizedCaseInsensitiveContains("disconnected")
            || errStr.localizedCaseInsensitiveContains("not connected")
        if isTransient {
            if status != .connected {
                for _ in 0..<6 {
                    try? await Task.sleep(nanoseconds: 400_000_000)
                    if status == .connected { break }
                }
            } else {
                try? await Task.sleep(nanoseconds: 500_000_000)
            }
            if status == .connected {
                resp = await callTool("send_prompt", args: args, timeoutSeconds: 20)
                errStr = (resp["error"] as? String) ?? ((resp["result"] as? [String: Any])?["error"] as? String) ?? ""
            }
        }

        // Clean fallback for older Mac servers that don't support mode="now"/"interrupt" yet
        if (mode == .now || mode == .interrupt) && errStr.localizedCaseInsensitiveContains("mode must be") {
            if mode == .interrupt {
                sendRawKey(to: tab, sequence: "\u{1b}")
                try? await Task.sleep(nanoseconds: 250_000_000)
            }
            let payload = imagePaths.isEmpty ? trimmed : ([trimmed] + imagePaths).filter { !$0.isEmpty }.joined(separator: "\n")
            sendRawKey(to: tab, sequence: "\u{1b}[200~\(payload)\u{1b}[201~")
            try? await Task.sleep(nanoseconds: 120_000_000)
            sendRawKey(to: tab, sequence: "\r")
            if mode == .now && tab.harness.lowercased() == "antigravity" && tab.isWorking {
                try? await Task.sleep(nanoseconds: 160_000_000)
                sendRawKey(to: tab, sequence: "\u{1b}m")
            }
            showToast(mode == .interrupt ? "Interrupted & sent now" : "Sent now")
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: 1_000_000_000)
                await self?.fetchTranscript(for: tab)
            }
            return true
        }

        // Verify server delivery record (id / status / error) so dropped or rejected sends surface immediately
        let firstDelivery: [String: Any]? = (resp["deliveries"] as? [[String: Any]])?.first
            ?? (resp["prompt"] as? [String: Any])
        let deliveryStatus = (firstDelivery?["status"] as? String)?.lowercased() ?? ""
        let deliveryError = (firstDelivery?["error"] as? String) ?? ""
        let deliveryId = (firstDelivery?["id"] as? NSNumber)?.intValue

        let effectiveError: String? = {
            if !errStr.isEmpty { return errStr }
            if resp["ok"] as? Bool == false { return "Could not deliver prompt" }
            if deliveryStatus == "failed" {
                return deliveryError.isEmpty ? "Prompt could not be delivered" : deliveryError
            }
            return nil
        }()

        if let failReason = effectiveError {
            if mode == .queue, let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].queue.removeAll { $0.id == optimisticId }
                tabs[idx].queuedPrompts = tabs[idx].queue.count
            }
            recordLocalFailedDelivery(
                tabId: tab.id,
                text: trimmed,
                error: failReason,
                imagePaths: imagePaths,
                mode: mode
            )
            showToast(failReason)
            return false
        }

        // Replace optimistic negative queue ID with verified server delivery ID when queued
        if let realId = deliveryId, realId > 0,
           let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
            if deliveryStatus == "queued" {
                if let qIdx = tabs[idx].queue.firstIndex(where: { $0.id == optimisticId }) {
                    tabs[idx].queue[qIdx] = QueuedPromptItem(id: realId, text: trimmed, ageSeconds: 0)
                } else if !tabs[idx].queue.contains(where: { $0.id == realId }) {
                    tabs[idx].queue.append(QueuedPromptItem(id: realId, text: trimmed, ageSeconds: 0))
                }
                tabs[idx].queuedPrompts = tabs[idx].queue.count
            } else {
                // Delivered directly (not waiting in queue) -> clear optimistic queue chip
                tabs[idx].queue.removeAll { $0.id == optimisticId }
                tabs[idx].queuedPrompts = tabs[idx].queue.count
            }
        }

        switch mode {
        case .queue:
            showToast(deliveryStatus == "queued" ? "Verified in queue" : "Sent to \(tab.name)")
        case .now:
            showToast("Sending now")
        case .interrupt:
            showToast("Interrupting & sending now")
        case .auto:
            break
        }
        // Verify queue/state & transcript after sending
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 1_200_000_000)
            await self?.refreshState()
            await self?.fetchTranscript(for: tab)
        }
        return true
    }

    func allFailedDeliveries(for tab: GodTermTab) -> [FailedDeliveryItem] {
        var combined = tab.failedDeliveries
        let serverTexts = Set(combined.map(\.text))
        for local in localFailedDeliveries[tab.id] ?? [] where !serverTexts.contains(local.text) {
            combined.append(local)
        }
        return combined
    }

    private func recordLocalFailedDelivery(
        tabId: String,
        text: String,
        error: String,
        imagePaths: [String],
        mode: PromptDeliveryMode
    ) {
        let localId = -Int(Date().timeIntervalSince1970 * 1000) - Int.random(in: 1...999)
        var list = localFailedDeliveries[tabId] ?? []
        list.removeAll { $0.text == text }
        list.insert(
            FailedDeliveryItem(
                id: localId,
                text: text,
                error: error,
                ageSeconds: 0,
                imagePaths: imagePaths,
                mode: mode
            ),
            at: 0
        )
        if list.count > 5 { list = Array(list.prefix(5)) }
        localFailedDeliveries[tabId] = list
    }

    func retryFailedDelivery(_ item: FailedDeliveryItem, in tab: GodTermTab) async {
        Haptics.medium()
        if item.id < 0 {
            localFailedDeliveries[tab.id]?.removeAll { $0.id == item.id }
            _ = await sendPrompt(to: tab, text: item.text, imagePaths: item.imagePaths, mode: item.mode)
            return
        }
        // Server-side dropped delivery -> ask server to retry_failed, falling back to fresh sendPrompt on older servers
        let resp = await callTool("manage_queue", args: ["op": "retry_failed", "id": item.id], timeoutSeconds: 15)
        let errStr = (resp["error"] as? String) ?? ((resp["result"] as? [String: Any])?["error"] as? String) ?? ""
        if !errStr.isEmpty {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].failedDeliveries.removeAll { $0.id == item.id }
            }
            _ = await sendPrompt(to: tab, text: item.text, imagePaths: item.imagePaths, mode: .queue)
            return
        }
        if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
            tabs[idx].failedDeliveries.removeAll { $0.id == item.id }
        }
        showToast("Retrying message…")
        await refreshState()
    }

    func dismissFailedDelivery(_ item: FailedDeliveryItem, in tab: GodTermTab) async {
        Haptics.light()
        if item.id < 0 {
            localFailedDeliveries[tab.id]?.removeAll { $0.id == item.id }
            return
        }
        if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
            tabs[idx].failedDeliveries.removeAll { $0.id == item.id }
        }
        _ = await callTool("manage_queue", args: ["op": "dismiss_failed", "id": item.id], timeoutSeconds: 10)
    }

    func manageQueue(op: String, id: Int, tab: GodTermTab, text: String? = nil, delta: Int? = nil) async {
        Haptics.light()
        if isDemo || id < 0 {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                if op == "remove" || op == "send_now" || op == "interrupt_send" {
                    tabs[idx].queue.removeAll { $0.id == id }
                    tabs[idx].queuedPrompts = tabs[idx].queue.count
                }
            }
            showToast(op == "send_now" ? "Sending now" : (op == "interrupt_send" ? "Interrupting & sending now" : "Updated queue"))
            return
        }
        var args: [String: Any] = ["op": op, "id": id]
        if let text { args["text"] = text }
        if let delta { args["delta"] = delta }
        let resp = await callTool("manage_queue", args: args, timeoutSeconds: 15)
        let errStr = (resp["error"] as? String) ?? ((resp["result"] as? [String: Any])?["error"] as? String) ?? ""
        if !errStr.isEmpty {
            showToast(errStr)
            return
        }
        if let say = (resp["result"] as? [String: Any])?["say"] as? String, !say.isEmpty {
            showToast(say)
        } else {
            showToast(op == "send_now" ? "Sending now" : (op == "remove" ? "Removed from queue" : "Updated queue"))
        }
    }

    func sendAntigravityImmediate(to tab: GodTermTab) {
        Haptics.medium()
        sendRawKey(to: tab, sequence: "\u{1b}m")
        showToast("Sent Alt+M (send immediately)")
    }

    func sendRawKey(to tab: GodTermTab, sequence: String) {
        Haptics.light()
        if isDemo {
            showToast("Sent key signal to \(tab.name)")
            return
        }
        sendJSON(["t": "input", "tab": tab.uid, "data": sequence])
    }

    // MARK: - Tab Lifecycle & Actions (open_tab, pin, rename, interrupt, archive, close)

    @discardableResult
    func openTab(
        account: Int,
        dir: String?,
        name: String?,
        prompt: String?,
        worktree: Bool = false,
        worktreeBranch: String? = nil
    ) async -> String? {
        Haptics.medium()
        if isDemo {
            let nextUid = (tabs.map(\.uid).max() ?? 100) + 1
            let acc = accounts.first(where: { $0.accountNumber == account }) ?? accounts.first
            let cleanDir = (dir ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            let finalDir = cleanDir.isEmpty ? "~/code/new-project" : cleanDir
            let cleanName = (name ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            let finalName = cleanName.isEmpty ? (finalDir.split(separator: "/").last.map(String.init) ?? "New Tab") : cleanName
            let cleanPrompt = (prompt ?? "").trimmingCharacters(in: .whitespacesAndNewlines)

            let newTab = GodTermTab(
                uid: nextUid,
                id: "t\(nextUid)",
                name: finalName,
                folder: finalDir,
                accountNumber: acc?.accountNumber ?? 1,
                accountLabel: acc?.label ?? "Claude Pro",
                harness: acc?.harness ?? "claude",
                state: cleanPrompt.isEmpty ? "ready" : "working",
                label: cleanPrompt.isEmpty ? "ready" : "working",
                busy: !cleanPrompt.isEmpty,
                pinned: false,
                running: true,
                activeAt: Date().timeIntervalSince1970,
                preview: cleanPrompt.isEmpty ? "New agent session ready." : "Started working on: \(cleanPrompt)",
                model: "",
                gitFacts: worktree ? GitFacts(branch: (worktreeBranch?.isEmpty == false ? worktreeBranch! : "wt/new"), dirty: 0, unpushed: 0, behind: 0) : nil,
                positionIndex: tabs.count + 1,
                sessionId: "sess-demo-\(nextUid)"
            )
            tabs.insert(newTab, at: 0)
            if !cleanPrompt.isEmpty {
                transcripts[newTab.id] = [
                    TranscriptTurn(id: "\(newTab.id)-1", user: cleanPrompt, assistant: "Session started in `\(finalDir)` — working on your request now.", tools: [])
                ]
            }
            showToast("Opened \(finalName)")
            return newTab.id
        }

        var args: [String: Any] = ["account": account]
        if let dir, !dir.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            args["dir"] = dir.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        if let name, !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            args["name"] = name.trimmingCharacters(in: .whitespacesAndNewlines)
        }
        if worktree {
            args["worktree"] = true
            if let branch = worktreeBranch?.trimmingCharacters(in: .whitespacesAndNewlines), !branch.isEmpty {
                args["worktree_branch"] = branch
            }
        }
        if let prompt, !prompt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            args["prompt"] = prompt.trimmingCharacters(in: .whitespacesAndNewlines)
        }

        let resp = await callTool("open_tab", args: args, timeoutSeconds: 30)
        if let err = resp["error"] as? String, !err.isEmpty {
            showToast(err)
            return nil
        }
        let openedId: String? = (resp["tab"] as? String)
            ?? (resp["tab_id"] as? String)
            ?? (resp["tabs"] as? [String])?.first
        showToast(resp["say"] as? String ?? "Tab opened")
        return openedId
    }

    func ensureQwen4Account(harness: String) async -> Int? {
        if isDemo {
            return accounts.first(where: { $0.harness.lowercased().hasPrefix("qwen") })?.accountNumber ?? 5
        }
        let resp = await callTool("qwen4_ensure_account", args: ["harness": harness], timeoutSeconds: 15)
        if let err = resp["error"] as? String, !err.isEmpty {
            showToast(err)
            return nil
        }
        return (resp["account"] as? NSNumber)?.intValue
    }

    func setTabModel(_ tab: GodTermTab, model: String) async {
        Haptics.light()
        if isDemo {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].model = model
            }
            showToast("Model set to \(model)")
            return
        }
        let resp = await callTool("set_tab_model", args: ["tab": tab.id, "model": model], timeoutSeconds: 15)
        if let err = resp["error"] as? String, !err.isEmpty {
            showToast(err)
        } else {
            showToast(resp["say"] as? String ?? "Model switched to \(model)")
        }
    }

    // MARK: - Tab Action Payload Builders & Parsers

    nonisolated static func renameTabArgs(tab: GodTermTab, name: String) -> [String: Any] {
        ["tab": tab.id, "name": name.trimmingCharacters(in: .whitespacesAndNewlines)]
    }

    nonisolated static func pinTabToolAndArgs(tab: GodTermTab) -> (tool: String, args: [String: Any]) {
        (tab.pinned ? "unpin_tab" : "pin_tab", ["tab": tab.id])
    }

    nonisolated static func duplicateTabArgs(tab: GodTermTab, toAccount: Int?, name: String?) -> [String: Any] {
        var args: [String: Any] = ["tab": tab.id]
        if let toAccount {
            args["to"] = toAccount
        }
        if let trimmed = name?.trimmingCharacters(in: .whitespacesAndNewlines), !trimmed.isEmpty {
            args["name"] = trimmed
        }
        return args
    }

    nonisolated static func moveTabArgs(
        tab: GodTermTab,
        toAccount: Int,
        copy: Bool = false,
        name: String? = nil
    ) -> [String: Any] {
        var args: [String: Any] = [
            "tab": tab.id,
            "to": toAccount,
        ]
        if copy {
            args["copy"] = true
        }
        if let trimmed = name?.trimmingCharacters(in: .whitespacesAndNewlines), !trimmed.isEmpty {
            args["name"] = trimmed
        }
        return args
    }

    nonisolated static func reloadTabArgs(tab: GodTermTab) -> [String: Any] {
        ["id": tab.id]
    }

    nonisolated static func reopenTabArgs(tab: GodTermTab, name: String? = nil) -> [String: Any] {
        var args: [String: Any] = ["id": tab.id]
        if let trimmed = name?.trimmingCharacters(in: .whitespacesAndNewlines), !trimmed.isEmpty {
            args["name"] = trimmed
        }
        return args
    }

    nonisolated static func pressKeyArgs(tab: GodTermTab, key: String) -> [String: Any] {
        ["tab": tab.id, "key": key]
    }

    nonisolated static func extractResultTabId(from resp: [String: Any]) -> String? {
        func normalize(_ raw: Any?) -> String? {
            if let s = raw as? String {
                let trimmed = s.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !trimmed.isEmpty else { return nil }
                if trimmed.allSatisfy(\.isNumber) {
                    return "t\(trimmed)"
                }
                return trimmed
            }
            if let num = raw as? NSNumber {
                return "t\(num.intValue)"
            }
            return nil
        }

        let candidates: [Any?] = [
            resp["new_tab"],
            resp["tab"],
            resp["tab_id"],
            resp["now"],
            (resp["moved"] as? [[String: Any]])?.first?["now"],
            (resp["result"] as? [String: Any])?["new_tab"],
            (resp["result"] as? [String: Any])?["tab"],
            (resp["result"] as? [String: Any])?["tab_id"],
            (resp["result"] as? [String: Any])?["now"],
            ((resp["result"] as? [String: Any])?["moved"] as? [[String: Any]])?.first?["now"],
        ]
        for candidate in candidates {
            if let id = normalize(candidate) {
                return id
            }
        }
        return nil
    }

    private func errorMessage(from resp: [String: Any]) -> String? {
        if let err = resp["error"] as? String, !err.isEmpty { return err }
        if let inner = resp["result"] as? [String: Any], let err = inner["error"] as? String, !err.isEmpty { return err }
        return nil
    }

    func togglePin(tab: GodTermTab) async {
        Haptics.light()
        let wasPinned = tab.pinned
        if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
            tabs[idx].pinned = !wasPinned
        }
        if isDemo {
            showToast(wasPinned ? "Unpinned \(tab.name)" : "Pinned \(tab.name)")
            return
        }
        let spec = Self.pinTabToolAndArgs(tab: tab)
        let resp = await callTool(spec.tool, args: spec.args, timeoutSeconds: 12)
        if let err = errorMessage(from: resp) {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].pinned = wasPinned
            }
            showToast(err)
        } else {
            showToast(wasPinned ? "Unpinned \(tab.name)" : "Pinned \(tab.name)")
        }
    }

    func renameTab(_ tab: GodTermTab, to newName: String) async {
        let trimmed = newName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        Haptics.light()
        let oldName = tab.name
        if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
            tabs[idx].name = trimmed
        }
        if isDemo {
            showToast("Renamed to \(trimmed)")
            return
        }
        let resp = await callTool("rename_tab", args: Self.renameTabArgs(tab: tab, name: trimmed), timeoutSeconds: 12)
        if let err = errorMessage(from: resp) {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].name = oldName
            }
            showToast(err)
        } else {
            showToast("Renamed to \(trimmed)")
        }
    }

    @discardableResult
    func duplicateTab(_ tab: GodTermTab, toAccount: Int?, name: String?) async -> String? {
        Haptics.medium()
        let trimmedName = name?.trimmingCharacters(in: .whitespacesAndNewlines)
        let finalName = (trimmedName?.isEmpty == false) ? trimmedName! : tab.defaultDuplicateName
        let resolvedAccount = toAccount ?? tab.accountNumber

        if isDemo {
            let nextUid = (tabs.map(\.uid).max() ?? 100) + 1
            let destAcc = resolvedAccount.flatMap { num in
                accounts.first(where: { $0.accountNumber == num })
            } ?? tab.sameAccount(in: accounts)
            let newId = "t\(nextUid)"
            let duplicated = GodTermTab(
                uid: nextUid,
                id: newId,
                name: finalName,
                folder: tab.folder,
                accountNumber: destAcc?.accountNumber ?? tab.accountNumber,
                accountLabel: destAcc?.label ?? tab.accountLabel,
                harness: destAcc?.harness ?? tab.harness,
                state: "ready",
                label: "ready",
                busy: false,
                pinned: false,
                running: true,
                activeAt: Date().timeIntervalSince1970,
                preview: tab.preview.isEmpty ? "Duplicated from \(tab.name)." : tab.preview,
                model: (destAcc?.harness.lowercased() == tab.harness.lowercased()) ? tab.model : "",
                gitFacts: tab.gitFacts,
                gitWarn: tab.gitWarn,
                positionIndex: tabs.count + 1,
                sessionId: "sess-demo-\(nextUid)"
            )
            if let origIdx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs.insert(duplicated, at: origIdx + 1)
            } else {
                tabs.insert(duplicated, at: 0)
            }
            if let origTurns = transcripts[tab.id], !origTurns.isEmpty {
                transcripts[newId] = origTurns.enumerated().map { idx, turn in
                    TranscriptTurn(
                        id: "\(newId)-\(idx)",
                        user: turn.user,
                        assistant: turn.assistant,
                        thinking: turn.thinking,
                        tools: turn.tools,
                        toolCalls: turn.toolCalls
                    )
                }
            }
            showToast("Duplicated \(finalName)")
            return newId
        }

        var resp = await callTool(
            "duplicate_tab",
            args: Self.duplicateTabArgs(tab: tab, toAccount: resolvedAccount, name: trimmedName),
            timeoutSeconds: 30
        )

        if let err = errorMessage(from: resp),
           err.localizedCaseInsensitiveContains("unknown tool"),
           let targetAcc = resolvedAccount {
            resp = await callTool(
                "move_tab",
                args: Self.moveTabArgs(tab: tab, toAccount: targetAcc, copy: true, name: trimmedName),
                timeoutSeconds: 30
            )
        }

        if let err = errorMessage(from: resp) {
            showToast(err)
            return nil
        }
        if resp["ok"] as? Bool == false {
            showToast("Could not duplicate tab")
            return nil
        }

        let newId = Self.extractResultTabId(from: resp)
        let alreadyThere = (resp["already_there"] as? [Any]) ?? []
        let movedList = (resp["moved"] as? [Any]) ?? []
        if newId == nil && !alreadyThere.isEmpty && movedList.isEmpty {
            showToast("Same-account duplicate requires an updated Mac GodTerm server")
            return nil
        }

        await refreshState()
        let say = (resp["say"] as? String) ?? "Duplicated \(finalName)"
        showToast(say)
        return newId
    }

    func moveTab(_ tab: GodTermTab, toAccount: Int) async -> (ok: Bool, newTabId: String?, waitingWhy: String?, error: String?) {
        Haptics.medium()
        let destAcc = accounts.first(where: { $0.accountNumber == toAccount })
        if isDemo {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }), let destAcc {
                let crossHarness = destAcc.harness.lowercased() != tabs[idx].harness.lowercased()
                tabs[idx].accountNumber = destAcc.accountNumber
                tabs[idx].accountLabel = destAcc.label
                tabs[idx].harness = destAcc.harness
                if crossHarness {
                    tabs[idx].model = ""
                }
                showToast("Moved \(tab.name) → \(destAcc.displayTitle)")
                return (true, tab.id, nil, nil)
            }
            return (false, nil, nil, "Account not found")
        }

        let resp = await callTool(
            "move_tab",
            args: Self.moveTabArgs(tab: tab, toAccount: toAccount, copy: false),
            timeoutSeconds: 30
        )
        if let err = errorMessage(from: resp) {
            showToast(err)
            return (false, nil, nil, err)
        }
        if resp["ok"] as? Bool == false {
            let msg = "Could not move tab"
            showToast(msg)
            return (false, nil, nil, msg)
        }

        if let waits = resp["waiting_for"] as? [[String: Any]], let first = waits.first {
            let why = first["why"] as? String ?? "working"
            showToast((resp["say"] as? String) ?? "Tab is busy — queued to move when idle")
            return (true, nil, why, nil)
        }

        let newId = Self.extractResultTabId(from: resp)
        await refreshState()
        let destLabel = destAcc?.displayTitle ?? (resp["to"] as? String ?? "account \(toAccount)")
        showToast((resp["say"] as? String) ?? "Moved \(tab.name) → \(destLabel)")
        return (true, newId, nil, nil)
    }

    @discardableResult
    func moveTabNow(_ tab: GodTermTab, toAccount: Int) async -> String? {
        Haptics.warning()
        if isDemo {
            let res = await moveTab(tab, toAccount: toAccount)
            return res.newTabId
        }
        var resp = await callTool("move_now", args: ["tab": tab.id, "to": toAccount], timeoutSeconds: 30)
        if let token = resp["token"] as? String, resp["needs_confirmation"] != nil {
            resp = await callTool("move_now", args: ["confirm_token": token], timeoutSeconds: 30, userSays: "yes")
        }
        if let err = errorMessage(from: resp) {
            showToast(err)
            return nil
        }
        let newId = Self.extractResultTabId(from: resp)
        await refreshState()
        showToast((resp["say"] as? String) ?? "Moved \(tab.name)")
        return newId
    }

    @discardableResult
    func reloadTab(_ tab: GodTermTab) async -> Bool {
        Haptics.medium()
        if isDemo {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].busy = false
                tabs[idx].running = true
                tabs[idx].state = "ready"
                tabs[idx].label = "ready"
                tabs[idx].activeAt = Date().timeIntervalSince1970
            }
            showToast("Reloaded \(tab.name)")
            return true
        }
        let resp = await callTool("reload_tab", args: Self.reloadTabArgs(tab: tab), timeoutSeconds: 20)
        if let err = errorMessage(from: resp) {
            showToast(err)
            return false
        }
        await refreshState()
        showToast((resp["say"] as? String) ?? "Reloaded \(tab.name)")
        return true
    }

    @discardableResult
    func reopenTab(_ tab: GodTermTab) async -> String? {
        Haptics.medium()
        if isDemo {
            if let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].running = true
                tabs[idx].activeAt = Date().timeIntervalSince1970
            }
            showToast("Reopened \(tab.name)")
            return tab.id
        }
        let resp = await callTool("reopen_tab", args: Self.reopenTabArgs(tab: tab), timeoutSeconds: 20)
        if let err = errorMessage(from: resp) {
            showToast(err)
            return nil
        }
        let reopenedId = Self.extractResultTabId(from: resp) ?? tab.id
        await refreshState()
        showToast((resp["say"] as? String) ?? "Reopened \(tab.name)")
        return reopenedId
    }

    @discardableResult
    func pressKey(_ key: String, in tab: GodTermTab) async -> Bool {
        Haptics.warning()
        let friendlyLabel: String
        switch key.lowercased() {
        case "escape": friendlyLabel = "Esc (Interrupt)"
        case "ctrl_c": friendlyLabel = "Ctrl-C"
        case "ctrl_d": friendlyLabel = "Ctrl-D"
        case "enter": friendlyLabel = "Enter"
        default: friendlyLabel = key
        }

        if isDemo {
            if key == "escape" || key == "ctrl_c", let idx = tabs.firstIndex(where: { $0.id == tab.id }) {
                tabs[idx].busy = false
                tabs[idx].state = "ready"
                tabs[idx].label = "ready"
            }
            showToast("Sent \(friendlyLabel) to \(tab.name)")
            return true
        }

        var resp = await callTool("press_key", args: Self.pressKeyArgs(tab: tab, key: key), timeoutSeconds: 12)
        if let token = resp["token"] as? String, resp["needs_confirmation"] != nil {
            resp = await callTool("press_key", args: ["confirm_token": token], timeoutSeconds: 12, userSays: "yes")
        }
        if let err = errorMessage(from: resp) {
            showToast(err)
            return false
        }
        if let warning = resp["warning"] as? String, !warning.isEmpty {
            showToast(warning)
        } else {
            showToast("Sent \(friendlyLabel)")
        }
        return true
    }

    func interruptTab(_ tab: GodTermTab) async {
        _ = await pressKey("escape", in: tab)
    }

    func copyFolderPath(of tab: GodTermTab) {
        UIPasteboard.general.string = tab.folder
        Haptics.light()
        showToast("Copied folder path")
    }

    func copySessionId(of tab: GodTermTab) {
        guard let sid = tab.trimmedSessionId else { return }
        UIPasteboard.general.string = sid
        Haptics.light()
        showToast("Copied session ID")
    }

    func archiveTab(_ tab: GodTermTab, force: Bool = false) async -> (ok: Bool, needsForce: Bool, error: String?) {
        Haptics.medium()
        if isDemo {
            tabs.removeAll { $0.id == tab.id }
            showToast("Archived \(tab.name)")
            return (true, false, nil)
        }
        if tab.isEmptyTab {
            await closeTab(tab)
            return (true, false, nil)
        }
        var args: [String: Any] = ["tab": tab.id]
        if force { args["force"] = true }
        let resp = await callTool("archive_tabs", args: args, timeoutSeconds: 15)
        let err = resp["error"] as? String ?? ""
        if resp["ok"] as? Bool == false || !err.isEmpty {
            if !tab.running && (err.localizedCaseInsensitiveContains("nothing to resume") || err.localizedCaseInsensitiveContains("session id")) {
                await closeTab(tab)
                return (true, false, nil)
            }
            if err.localizedCaseInsensitiveContains("force") {
                return (false, true, err)
            }
            showToast(err.isEmpty ? "Could not archive tab" : err)
            return (false, false, err)
        }
        showToast(resp["say"] as? String ?? "Archived \(tab.name)")
        return (true, false, nil)
    }

    func closeTab(_ tab: GodTermTab) async {
        Haptics.medium()
        if isDemo {
            tabs.removeAll { $0.id == tab.id }
            showToast("Closed \(tab.name)")
            return
        }
        let resp = await callTool("close_tabs", args: ["tab": tab.id], timeoutSeconds: 15)
        if let token = resp["token"] as? String, resp["needs_confirmation"] != nil {
            // Confirm close directly since user already confirmed on iPhone
            _ = await callTool("close_tabs", args: ["confirm_token": token], timeoutSeconds: 15, userSays: "yes")
        } else if let err = errorMessage(from: resp) {
            showToast(err)
            return
        }
        showToast("Closed \(tab.name)")
    }

    // MARK: - Git Status / Diff View

    func fetchGitView(for tab: GodTermTab) async -> Result<GitViewData, Error> {
        if isDemo {
            return .success(DemoDataset.demoGitView(for: tab))
        }
        let reqId = "git-\(reqCounter)"
        reqCounter += 1

        let response: [String: Any] = await withCheckedContinuation { cont in
            pendingWaiters[reqId] = cont
            sendJSON([
                "t": "git",
                "id": reqId,
                "op": "view",
                "tab": tab.id,
            ])
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: 15_000_000_000)
                if let waiter = self?.pendingWaiters.removeValue(forKey: reqId) {
                    waiter.resume(returning: ["ok": false, "error": "Git status timed out"])
                }
            }
        }

        if response["ok"] as? Bool == false {
            let msg = response["error"] as? String ?? "Could not load git status"
            return .failure(NSError(domain: "GodTerm", code: 1, userInfo: [NSLocalizedDescriptionKey: msg]))
        }
        guard let v = response["view"] as? [String: Any] else {
            return .failure(NSError(domain: "GodTerm", code: 2, userInfo: [NSLocalizedDescriptionKey: "Missing git view payload"]))
        }

        let ch = v["changes"] as? [String: Any] ?? [:]
        let rawFiles = ch["files"] as? [[String: Any]] ?? []
        let files: [GitFileChange] = rawFiles.enumerated().map { idx, f in
            GitFileChange(
                id: "gf-\(idx)-\(f["path"] as? String ?? "")",
                path: f["path"] as? String ?? "",
                staged: f["staged"] as? Bool ?? false,
                added: (f["added"] as? NSNumber)?.intValue ?? 0,
                removed: (f["removed"] as? NSNumber)?.intValue ?? 0
            )
        }
        let rawCommits = v["commits"] as? [[String: Any]] ?? []
        let commits: [GitCommitItem] = rawCommits.enumerated().map { idx, c in
            GitCommitItem(
                id: "gc-\(idx)-\(c["hash"] as? String ?? "")",
                hash: c["hash"] as? String ?? "",
                subject: c["subject"] as? String ?? "",
                author: c["author"] as? String ?? "",
                when: c["when"] as? String ?? "",
                unpushed: c["unpushed"] as? Bool ?? false
            )
        }

        return .success(GitViewData(
            isRepo: v["is_repo"] as? Bool ?? false,
            dir: v["top"] as? String ?? v["dir"] as? String ?? tab.folder,
            branch: v["branch"] as? String ?? "",
            remote: v["remote"] as? String ?? "",
            state: v["state"] as? String ?? "",
            ahead: (v["ahead"] as? NSNumber)?.intValue ?? 0,
            behind: (v["behind"] as? NSNumber)?.intValue ?? 0,
            fetched: v["fetched"] as? String ?? "",
            warnings: v["warnings"] as? [String] ?? [],
            stagedCount: (ch["staged_n"] as? NSNumber)?.intValue ?? 0,
            unstagedCount: (ch["unstaged_n"] as? NSNumber)?.intValue ?? 0,
            addedLines: (ch["added"] as? NSNumber)?.intValue ?? 0,
            removedLines: (ch["removed"] as? NSNumber)?.intValue ?? 0,
            files: files,
            untracked: ch["untracked"] as? [String] ?? [],
            commits: commits
        ))
    }

    func fetchGitDiff(for tab: GodTermTab, file: String? = nil) async -> Result<String, Error> {
        if isDemo {
            let target = file ?? "src/webhooks/stripe.rs"
            return .success("""
            diff --git a/\(target) b/\(target)
            --- a/\(target)
            +++ b/\(target)
            @@ -42,8 +42,14 @@ pub async fn handle_webhook(event: StripeEvent, db: &Pool) -> Result<()> {
            -    credit_account(db, &event.account_id, event.amount).await?;
            +    let inserted = sqlx::query!(
            +        "INSERT INTO webhook_events (provider, event_id) VALUES ('stripe', $1) ON CONFLICT DO NOTHING",
            +        event.id
            +    ).execute(db).await?.rows_affected();
            +    if inserted == 0 {
            +        return Ok(()); // Idempotent replay
            +    }
            +    credit_account(db, &event.account_id, event.amount).await?;
                 Ok(())
             }
            """)
        }
        var args: [String: Any] = ["tab": tab.id]
        if let file, !file.isEmpty { args["file"] = file }
        let res = await callTool("git_diff", args: args, timeoutSeconds: 15)
        let payload = (res["result"] as? [String: Any]) ?? res
        if let err = payload["error"] as? String, !err.isEmpty {
            return .failure(NSError(domain: "GodTerm", code: 3, userInfo: [NSLocalizedDescriptionKey: err]))
        }
        let diff = payload["diff"] as? String ?? ""
        return .success(diff)
    }

    // MARK: - Sessions & Archived Tabs

    func fetchArchivedTabs() async -> [ArchivedTabItem] {
        if isDemo {
            return [
                ArchivedTabItem(id: "arch-1", name: "Codex Billing Migration", folder: "~/code/payments-api", harness: "codex", archivedAt: "2h ago"),
                ArchivedTabItem(id: "arch-2", name: "OpenCode Shaders v1", folder: "~/code/3d-shooter", harness: "opencode", archivedAt: "1d ago"),
            ]
        }
        let res = await callTool("list_archived", args: [:], timeoutSeconds: 12)
        let payload = (res["result"] as? [String: Any]) ?? res
        let rows = payload["archived"] as? [[String: Any]] ?? []
        return rows.enumerated().map { idx, row in
            ArchivedTabItem(
                id: row["id"] as? String ?? row["name"] as? String ?? "arch-\(idx)",
                name: row["name"] as? String ?? "Archived Tab",
                folder: row["folder"] as? String ?? row["cwd"] as? String ?? "",
                harness: row["harness"] as? String ?? "claude",
                archivedAt: row["when"] as? String ?? row["archived_at"] as? String ?? ""
            )
        }
    }

    func restoreArchivedTab(id: String, name: String) async -> String? {
        Haptics.medium()
        if isDemo {
            showToast("Restored \(name)")
            return tabs.first?.id
        }
        let res = await callTool("restore_archived", args: ["tab": name], timeoutSeconds: 20)
        let payload = (res["result"] as? [String: Any]) ?? res
        if let err = payload["error"] as? String, !err.isEmpty {
            showToast(err)
            return nil
        }
        showToast(payload["say"] as? String ?? "Restored \(name)")
        return payload["tab"] as? String ?? payload["tab_id"] as? String
    }

    func fetchSessionHistory() async -> [SessionHistoryItem] {
        if isDemo {
            return [
                SessionHistoryItem(id: "s1", sessionId: "rollout-019dd0bc", title: "Squadron X shader uniforms & fog", folder: "~/code/gamev1", harness: "codex", when: "3h ago", openInTab: nil),
                SessionHistoryItem(id: "s2", sessionId: "ses_1ead00cb", title: "Game preview & X-wing cockpit", folder: "~/code/3d-shooter", harness: "opencode", when: "5h ago", openInTab: "t108"),
                SessionHistoryItem(id: "s3", sessionId: "sess-qwen-42", title: "Looped-Qwen4 T=2 island lighting", folder: "~/qwen4_demo", harness: "qwen", when: "12m ago", openInTab: "t107"),
            ]
        }
        let res = await callTool("sessions", args: ["limit": 25], timeoutSeconds: 15)
        let payload = (res["result"] as? [String: Any]) ?? res
        let rows = payload["sessions"] as? [[String: Any]] ?? []
        return rows.enumerated().map { idx, row in
            let sid = row["id"] as? String ?? row["session_id"] as? String ?? "s-\(idx)"
            let openTab: String? = (row["open_in_tab"] as? String)
                ?? (row["open_in_tab"] as? NSNumber).map { "t\($0.intValue)" }
            return SessionHistoryItem(
                id: "\(sid)-\(idx)",
                sessionId: sid,
                title: row["title"] as? String ?? row["summary"] as? String ?? row["first_prompt"] as? String ?? sid,
                folder: row["folder"] as? String ?? row["cwd"] as? String ?? "",
                harness: row["harness"] as? String ?? "claude",
                when: row["when"] as? String ?? row["age"] as? String ?? "",
                openInTab: openTab
            )
        }
    }

    func resumeSession(_ item: SessionHistoryItem) async -> String? {
        Haptics.medium()
        if isDemo {
            showToast("Resumed \(item.title)")
            return tabs.first?.id
        }
        let res = await callTool("open_session", args: ["session": item.sessionId], timeoutSeconds: 25)
        let payload = (res["result"] as? [String: Any]) ?? res
        if let err = payload["error"] as? String, !err.isEmpty {
            showToast(err)
            return nil
        }
        showToast(payload["say"] as? String ?? "Resumed session")
        return payload["tab"] as? String ?? payload["tab_id"] as? String
    }

    // MARK: - Image Upload & Resizing

    nonisolated static func prepareJPEGData(from rawData: Data, maxSide: CGFloat = 2000, quality: CGFloat = 0.85) -> Data? {
        guard let image = UIImage(data: rawData) else { return nil }
        let size = image.size
        let longest = max(size.width, size.height)
        let scale = longest > maxSide ? (maxSide / longest) : 1.0
        let targetSize = CGSize(width: floor(size.width * scale), height: floor(size.height * scale))
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1.0
        let renderer = UIGraphicsImageRenderer(size: targetSize, format: format)
        let resized = renderer.image { _ in
            image.draw(in: CGRect(origin: .zero, size: targetSize))
        }
        return resized.jpegData(compressionQuality: quality)
    }

    func uploadImage(jpegData: Data) async -> Result<String, Error> {
        if isDemo {
            let fakePath = "/tmp/godterm-demo-\(Int(Date().timeIntervalSince1970)).jpg"
            return .success(fakePath)
        }
        let reqId = "img-\(reqCounter)"
        reqCounter += 1
        let dataURL = "data:image/jpeg;base64,\(jpegData.base64EncodedString())"

        let resp: [String: Any] = await withCheckedContinuation { cont in
            pendingWaiters[reqId] = cont
            sendJSON([
                "t": "image",
                "id": reqId,
                "data": dataURL,
            ])
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: 45_000_000_000)
                if let waiter = self?.pendingWaiters.removeValue(forKey: reqId) {
                    waiter.resume(returning: ["ok": false, "error": "Image upload timed out"])
                }
            }
        }

        if let path = resp["path"] as? String, !path.isEmpty {
            return .success(path)
        }
        let err = resp["error"] as? String ?? "Image upload failed"
        return .failure(NSError(domain: "GodTerm", code: 3, userInfo: [NSLocalizedDescriptionKey: err]))
    }

    func pasteImagePath(to tab: GodTermTab, path: String) {
        let prefix = tab.harness.lowercased() == "grok" ? "Image: " : ""
        let payload = "\(prefix)\(path) "
        if isDemo {
            showToast("Pasted \(path) into \(tab.name)")
            return
        }
        sendJSON(["t": "input", "tab": tab.uid, "data": payload])
        showToast("Image path pasted into \(tab.name)")
    }

    // MARK: - Chat Image Previews & Full-Session Gallery

    private func chatImageCacheKey(for image: GodTermChatImage, variant: ChatImageVariant) -> String {
        "\(variant.rawValue)::\(image.url)"
    }

    func isPermanentlyFailedChatImage(_ image: GodTermChatImage) -> Bool {
        permanentlyFailedChatImagePaths.contains(image.url)
    }

    func cachedChatImage(for image: GodTermChatImage, variant: ChatImageVariant = .preview) -> UIImage? {
        let exactKey = chatImageCacheKey(for: image, variant: variant) as NSString
        if let exact = chatImageCache.object(forKey: exactKey) {
            return exact
        }
        // Higher-resolution variants already in RAM can immediately satisfy smaller tiers.
        let higherVariants: [ChatImageVariant]
        switch variant {
        case .filmstrip:
            higherVariants = [.thumbnail, .preview, .original]
        case .thumbnail:
            higherVariants = [.preview, .original]
        case .preview:
            higherVariants = [.original]
        case .original:
            higherVariants = []
        }
        for candidate in higherVariants {
            if let hit = chatImageCache.object(forKey: chatImageCacheKey(for: image, variant: candidate) as NSString) {
                return hit
            }
        }
        return nil
    }

    /// Returns any already-cached smaller variant (e.g. thumbnail or filmstrip) as an instant placeholder while the lightbox preview loads.
    func placeholderChatImage(for image: GodTermChatImage) -> UIImage? {
        for variant in [ChatImageVariant.preview, .thumbnail, .filmstrip, .original] {
            if let hit = chatImageCache.object(forKey: chatImageCacheKey(for: image, variant: variant) as NSString) {
                return hit
            }
        }
        return nil
    }

    func fetchChatImage(
        for image: GodTermChatImage,
        variant: ChatImageVariant = .preview,
        forceRetry: Bool = false
    ) async -> UIImage? {
        if let cached = cachedChatImage(for: image, variant: variant) {
            return cached
        }
        let keyString = chatImageCacheKey(for: image, variant: variant)
        let cacheKey = keyString as NSString

        if isDemo {
            let rendered = Self.renderDemoChatImage(for: image)
            let cost = Int(rendered.size.width * rendered.size.height * 4)
            chatImageCache.setObject(rendered, forKey: cacheKey, cost: cost)
            return rendered
        }
        if forceRetry {
            permanentlyFailedChatImagePaths.remove(image.url)
        } else if permanentlyFailedChatImagePaths.contains(image.url) {
            return nil
        }

        if let existing = inFlightChatImages[keyString] {
            return await existing.value
        }

        guard let host = activeHost else { return nil }
        let requestPath = image.requestURL(for: variant)
        let fullURLString: String
        if requestPath.hasPrefix("http://") || requestPath.hasPrefix("https://") {
            fullURLString = requestPath
        } else if requestPath.hasPrefix("/") {
            fullURLString = host.baseURL + requestPath
        } else {
            let base = GodTermChatImage.apiURL(forPath: image.path)
            if let w = variant.maxDimension, let q = variant.quality {
                fullURLString = host.baseURL + "\(base)&w=\(w)&q=\(q)"
            } else {
                fullURLString = host.baseURL + base
            }
        }
        guard let reqURL = URL(string: fullURLString) else {
            permanentlyFailedChatImagePaths.insert(image.url)
            return nil
        }

        var req = URLRequest(url: reqURL)
        req.httpMethod = "GET"
        req.timeoutInterval = variant.timeoutInterval
        if !cookieHeader.isEmpty {
            req.setValue(cookieHeader, forHTTPHeaderField: "Cookie")
        }
        if !host.token.isEmpty && !host.token.hasPrefix("cookie:") && !host.token.hasPrefix("pair:") {
            req.setValue("Bearer \(host.token)", forHTTPHeaderField: "Authorization")
        }

        let session = imageURLSession
        let task = Task<UIImage?, Never> { [weak self] in
            do {
                let (data, resp) = try await session.data(for: req)
                guard let http = resp as? HTTPURLResponse else {
                    return nil
                }
                if http.statusCode == 403 || http.statusCode == 404 {
                    self?.permanentlyFailedChatImagePaths.insert(image.url)
                    return nil
                }
                guard (200..<300).contains(http.statusCode),
                      let uiImage = UIImage(data: data) else {
                    return nil
                }
                let cost = max(data.count, Int(uiImage.size.width * uiImage.size.height * 4))
                self?.chatImageCache.setObject(uiImage, forKey: cacheKey, cost: cost)
                return uiImage
            } catch {
                return nil
            }
        }
        inFlightChatImages[keyString] = task
        let result = await task.value
        inFlightChatImages.removeValue(forKey: keyString)
        return result
    }

    func fetchTabImages(tabId: String) async -> [GodTermChatImage] {
        if isDemo {
            var base = DemoDataset.demoTabImages(for: tabId)
            if let extra = demoUploadedImages[tabId], !extra.isEmpty {
                var seen = Set(base.map(\.path))
                for item in extra where seen.insert(item.path).inserted {
                    base.append(item)
                }
            }
            return base
        }

        let resp = await callTool("tab_images", args: ["tab": tabId], timeoutSeconds: 15)
        let payload = (resp["result"] as? [String: Any]) ?? resp
        let rawImages = payload["images"] as? [[String: Any]] ?? []
        return rawImages.compactMap { GodTermChatImage.parse($0) }
    }

    /// Generates crisp procedural demo images (sunset render, benchmark chart, wireframe, etc.) with zero network calls.
    nonisolated static func renderDemoChatImage(for image: GodTermChatImage) -> UIImage {
        let size = CGSize(width: 640, height: 420)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1.0
        let renderer = UIGraphicsImageRenderer(size: size, format: format)
        let lowerName = image.filename.lowercased()

        return renderer.image { ctx in
            let cg = ctx.cgContext
            let rect = CGRect(origin: .zero, size: size)

            if lowerName.contains("chart") || lowerName.contains("benchmark") {
                // Dark analytics benchmark chart
                UIColor(red: 0.06, green: 0.07, blue: 0.10, alpha: 1).setFill()
                cg.fill(rect)

                // Grid lines
                UIColor.white.withAlphaComponent(0.08).setStroke()
                cg.setLineWidth(1)
                for row in 1...4 {
                    let y = 76 + CGFloat(row) * 64
                    cg.move(to: CGPoint(x: 48, y: y))
                    cg.addLine(to: CGPoint(x: size.width - 36, y: y))
                }
                cg.strokePath()

                // Bars
                let bars: [(CGFloat, UIColor, String)] = [
                    (0.54, UIColor(red: 0.55, green: 0.66, blue: 0.77, alpha: 0.9), "T=1"),
                    (0.82, UIColor(red: 0.55, green: 0.42, blue: 0.96, alpha: 0.95), "T=2"),
                    (0.92, UIColor(red: 0.58, green: 0.75, blue: 0.62, alpha: 0.95), "T=2+CD"),
                    (0.76, UIColor(red: 0.88, green: 0.71, blue: 0.48, alpha: 0.9), "T=3"),
                ]
                for (i, bar) in bars.enumerated() {
                    let x = 86 + CGFloat(i) * 126
                    let h = bar.0 * 220
                    let barRect = CGRect(x: x, y: 332 - h, width: 68, height: h)
                    let path = UIBezierPath(roundedRect: barRect, cornerRadius: 10)
                    bar.1.setFill()
                    path.fill()

                    let attrs: [NSAttributedString.Key: Any] = [
                        .font: UIFont.monospacedSystemFont(ofSize: 15, weight: .semibold),
                        .foregroundColor: UIColor.white.withAlphaComponent(0.85),
                    ]
                    bar.2.draw(at: CGPoint(x: x + 10, y: 344), withAttributes: attrs)
                }

                let titleAttrs: [NSAttributedString.Key: Any] = [
                    .font: UIFont.systemFont(ofSize: 22, weight: .bold),
                    .foregroundColor: UIColor.white,
                ]
                "Decode & Cache Hit Benchmark".draw(at: CGPoint(x: 48, y: 34), withAttributes: titleAttrs)
            } else if lowerName.contains("wireframe") {
                // Dark UI wireframe screenshot
                UIColor(red: 0.08, green: 0.09, blue: 0.11, alpha: 1).setFill()
                cg.fill(rect)

                UIColor(red: 0.15, green: 0.16, blue: 0.20, alpha: 1).setFill()
                UIBezierPath(roundedRect: CGRect(x: 34, y: 32, width: 572, height: 52), cornerRadius: 14).fill()
                UIBezierPath(roundedRect: CGRect(x: 34, y: 102, width: 170, height: 286), cornerRadius: 16).fill()
                UIBezierPath(roundedRect: CGRect(x: 220, y: 102, width: 386, height: 174), cornerRadius: 16).fill()
                UIBezierPath(roundedRect: CGRect(x: 220, y: 292, width: 386, height: 96), cornerRadius: 16).fill()

                UIColor(red: 0.58, green: 0.75, blue: 0.62, alpha: 0.9).setFill()
                UIBezierPath(roundedRect: CGRect(x: 52, y: 48, width: 110, height: 20), cornerRadius: 8).fill()
                UIBezierPath(roundedRect: CGRect(x: 242, y: 126, width: 220, height: 18), cornerRadius: 6).fill()
                UIColor.white.withAlphaComponent(0.24).setFill()
                UIBezierPath(roundedRect: CGRect(x: 242, y: 158, width: 320, height: 12), cornerRadius: 5).fill()
                UIBezierPath(roundedRect: CGRect(x: 242, y: 182, width: 280, height: 12), cornerRadius: 5).fill()

                let labelAttrs: [NSAttributedString.Key: Any] = [
                    .font: UIFont.monospacedSystemFont(ofSize: 15, weight: .semibold),
                    .foregroundColor: UIColor.white.withAlphaComponent(0.75),
                ]
                "UI Layout Mockup · iOS + Desktop".draw(at: CGPoint(x: 242, y: 328), withAttributes: labelAttrs)
            } else {
                // Atmospheric sunset / island coastal render
                let colors: [CGColor] = image.isUser
                    ? [
                        UIColor(red: 0.14, green: 0.11, blue: 0.28, alpha: 1).cgColor,
                        UIColor(red: 0.85, green: 0.45, blue: 0.30, alpha: 1).cgColor,
                        UIColor(red: 0.95, green: 0.73, blue: 0.44, alpha: 1).cgColor,
                    ]
                    : [
                        UIColor(red: 0.08, green: 0.14, blue: 0.28, alpha: 1).cgColor,
                        UIColor(red: 0.32, green: 0.24, blue: 0.62, alpha: 1).cgColor,
                        UIColor(red: 0.90, green: 0.56, blue: 0.38, alpha: 1).cgColor,
                    ]
                if let gradient = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: colors as CFArray, locations: [0.0, 0.58, 1.0]) {
                    cg.drawLinearGradient(gradient, start: CGPoint(x: 0, y: 0), end: CGPoint(x: 0, y: 280), options: [])
                }

                // Sun glow
                UIColor(red: 1.0, green: 0.86, blue: 0.58, alpha: 0.92).setFill()
                cg.fillEllipse(in: CGRect(x: 256, y: 120, width: 128, height: 128))

                // Island silhouette
                let hill = UIBezierPath()
                hill.move(to: CGPoint(x: 0, y: 284))
                hill.addCurve(to: CGPoint(x: 340, y: 240), controlPoint1: CGPoint(x: 110, y: 190), controlPoint2: CGPoint(x: 220, y: 175))
                hill.addCurve(to: CGPoint(x: 640, y: 284), controlPoint1: CGPoint(x: 440, y: 268), controlPoint2: CGPoint(x: 540, y: 230))
                hill.addLine(to: CGPoint(x: 640, y: 420))
                hill.addLine(to: CGPoint(x: 0, y: 420))
                hill.close()
                UIColor(red: 0.09, green: 0.10, blue: 0.16, alpha: 0.95).setFill()
                hill.fill()

                // Water reflection bands
                UIColor(red: 0.10, green: 0.16, blue: 0.28, alpha: 0.92).setFill()
                cg.fill(CGRect(x: 0, y: 284, width: 640, height: 136))
                UIColor(red: 0.98, green: 0.78, blue: 0.48, alpha: 0.42).setFill()
                for row in 0..<5 {
                    let w = CGFloat(140 - row * 18)
                    let y = CGFloat(300 + row * 18)
                    UIBezierPath(roundedRect: CGRect(x: 320 - w / 2, y: y, width: w, height: 6), cornerRadius: 3).fill()
                }
            }

            // Corner badge pill
            let pillRect = CGRect(x: 20, y: size.height - 46, width: 150, height: 28)
            UIColor.black.withAlphaComponent(0.55).setFill()
            UIBezierPath(roundedRect: pillRect, cornerRadius: 14).fill()
            let badgeAttrs: [NSAttributedString.Key: Any] = [
                .font: UIFont.systemFont(ofSize: 13, weight: .bold),
                .foregroundColor: UIColor.white,
            ]
            let badgeText = image.isUser ? "Shared by You" : "Shared by Agent"
            badgeText.draw(at: CGPoint(x: 34, y: size.height - 40), withAttributes: badgeAttrs)
        }
    }

    // MARK: - Approvals & Assistant

    func answerApproval(_ approval: GodTermApproval, choice: String) {
        Haptics.success()
        if isDemo {
            approvals.removeAll { $0.id == approval.id }
            if let uid = approval.tabUid, let idx = tabs.firstIndex(where: { $0.uid == uid }) {
                tabs[idx].state = choice == "no" ? "ready" : "working"
                tabs[idx].label = tabs[idx].state
                tabs[idx].busy = choice != "no"
                tabs[idx].preview = choice == "no"
                    ? "Denied by user from iPhone."
                    : "Approved from iPhone — continuing execution…"
            }
            showToast(choice == "no" ? "Denied \(approval.tabName)" : "Approved \(approval.tabName)")
            return
        }
        sendJSON(["t": "answer", "id": approval.id, "choice": choice])
    }

    func approveAllSafe() {
        let safeOnes = approvals.filter { $0.isSafe }
        guard !safeOnes.isEmpty else { return }
        Haptics.success()
        for item in safeOnes {
            answerApproval(item, choice: "yes")
        }
        showToast("Approved \(safeOnes.count) safe \(safeOnes.count == 1 ? "request" : "requests")")
    }

    func sendAssistantMessage(_ text: String, imageDataURLs: [String] = []) {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty || !imageDataURLs.isEmpty else { return }
        Haptics.light()

        if isDemo {
            let userLabel = trimmed.isEmpty
                ? "[Sent \(imageDataURLs.count) image\(imageDataURLs.count == 1 ? "" : "s")]"
                : trimmed
            assistantMessages.append(
                AssistantMessage(id: UUID().uuidString, role: "user", text: userLabel, tabName: nil, done: true)
            )
            let workingCount = tabs.filter(\.isWorking).count
            let replyText = "Here's your live status across \(tabs.count) tabs: \(workingCount) working, \(approvals.count) awaiting approval. Tap any tab to inspect transcripts or reply with zero lag."
            let reply = AssistantMessage(id: UUID().uuidString, role: "assistant", text: replyText, tabName: nil, done: true)
            assistantMessages.append(reply)
            latestAssistantReply = reply
            return
        }

        var frame: [String: Any] = ["t": "say", "text": trimmed]
        if !imageDataURLs.isEmpty {
            frame["images"] = imageDataURLs
        }
        sendJSON(frame)
    }

    func webTerminalURL(for tab: GodTermTab) -> URL? {
        guard let host = activeHost, !isDemo else { return nil }
        return URL(string: "\(host.baseURL)/?tab=t\(tab.uid)&embed=ios")
    }

    func showToast(_ message: String) {
        toastMessage = message
        Task {
            try? await Task.sleep(nanoseconds: 2_600_000_000)
            if self.toastMessage == message {
                self.toastMessage = nil
            }
        }
    }
}
