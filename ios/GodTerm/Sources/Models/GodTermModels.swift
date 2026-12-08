import Foundation

struct SavedHost: Identifiable, Codable, Equatable, Hashable {
    let id: UUID
    var name: String
    var baseURL: String
    var token: String
    var lastConnectedAt: Date?

    init(id: UUID = UUID(), name: String, baseURL: String, token: String, lastConnectedAt: Date? = nil) {
        self.id = id
        self.name = name
        self.baseURL = baseURL
        self.token = token
        self.lastConnectedAt = lastConnectedAt
    }

    var displayHost: String {
        guard let url = URL(string: baseURL), let host = url.host else { return baseURL }
        if let port = url.port, port != 443 && port != 80 {
            return "\(host):\(port)"
        }
        return host
    }
}

enum ConnectionStatus: Equatable {
    case disconnected
    case connecting
    case connected
    case reconnecting(String?)
    case demo
    case failed(String)

    var label: String {
        switch self {
        case .disconnected: return "Disconnected"
        case .connecting: return "Connecting…"
        case .connected: return "Live"
        case .reconnecting(let reason): return reason ?? "Reconnecting…"
        case .demo: return "Interactive Demo"
        case .failed(let msg): return msg
        }
    }

    var isLiveOrDemo: Bool {
        switch self {
        case .connected, .reconnecting, .demo: return true
        default: return false
        }
    }

    var isReconnecting: Bool {
        if case .reconnecting = self { return true }
        return false
    }
}

struct GitFacts: Equatable, Hashable {
    let branch: String
    let dirty: Int
    let unpushed: Int
    let behind: Int
    let hasError: Bool

    init(branch: String, dirty: Int, unpushed: Int, behind: Int, hasError: Bool = false) {
        self.branch = branch
        self.dirty = dirty
        self.unpushed = unpushed
        self.behind = behind
        self.hasError = hasError
    }
}

struct GitFileChange: Identifiable, Equatable {
    let id: String
    let path: String
    let staged: Bool
    let added: Int
    let removed: Int
}

struct GitCommitItem: Identifiable, Equatable {
    let id: String
    let hash: String
    let subject: String
    let author: String
    let when: String
    let unpushed: Bool
}

struct GitViewData: Equatable {
    let isRepo: Bool
    let dir: String
    let branch: String
    let remote: String
    let state: String
    let ahead: Int
    let behind: Int
    let fetched: String
    let warnings: [String]
    let stagedCount: Int
    let unstagedCount: Int
    let addedLines: Int
    let removedLines: Int
    let files: [GitFileChange]
    let untracked: [String]
    let commits: [GitCommitItem]
}

struct QueuedPromptItem: Identifiable, Equatable, Hashable {
    let id: Int
    let text: String
    let ageSeconds: Int
}

struct FailedDeliveryItem: Identifiable, Equatable, Hashable {
    let id: Int
    let text: String
    let error: String
    let ageSeconds: Int
    let imagePaths: [String]
    let mode: PromptDeliveryMode

    init(
        id: Int,
        text: String,
        error: String,
        ageSeconds: Int = 0,
        imagePaths: [String] = [],
        mode: PromptDeliveryMode = .queue
    ) {
        self.id = id
        self.text = text
        self.error = error
        self.ageSeconds = ageSeconds
        self.imagePaths = imagePaths
        self.mode = mode
    }
}

enum PromptDeliveryMode: String {
    case auto
    case queue
    case now
    case interrupt
}

struct GodTermTab: Identifiable, Equatable, Hashable {
    let uid: Int
    let id: String
    var name: String
    var folder: String
    var accountNumber: Int?
    var accountLabel: String
    var harness: String
    var state: String
    var label: String
    var busy: Bool
    var pinned: Bool
    var running: Bool
    var activeAt: TimeInterval
    var preview: String
    var model: String
    var gitFacts: GitFacts?
    var gitWarn: String
    var positionIndex: Int
    var queuedPrompts: Int
    var queue: [QueuedPromptItem]
    var failedDeliveries: [FailedDeliveryItem]
    var loopsCount: Int
    var scheduledJobsCount: Int
    var pausedJobsCount: Int
    var sessionId: String?
    var authExpired: Bool
    var authMessage: String?

    init(
        uid: Int,
        id: String,
        name: String,
        folder: String,
        accountNumber: Int? = nil,
        accountLabel: String,
        harness: String,
        state: String,
        label: String,
        busy: Bool,
        pinned: Bool,
        running: Bool,
        activeAt: TimeInterval,
        preview: String,
        model: String,
        gitFacts: GitFacts?,
        gitWarn: String = "",
        positionIndex: Int = 0,
        queuedPrompts: Int = 0,
        queue: [QueuedPromptItem] = [],
        failedDeliveries: [FailedDeliveryItem] = [],
        loopsCount: Int = 0,
        scheduledJobsCount: Int = 0,
        pausedJobsCount: Int = 0,
        sessionId: String? = nil,
        authExpired: Bool = false,
        authMessage: String? = nil
    ) {
        self.uid = uid
        self.id = id
        self.name = name
        self.folder = folder
        self.accountNumber = accountNumber
        self.accountLabel = accountLabel
        self.harness = harness
        self.state = state
        self.label = label
        self.busy = busy
        self.pinned = pinned
        self.running = running
        self.activeAt = activeAt
        self.preview = preview
        self.model = model
        self.gitFacts = gitFacts
        self.gitWarn = gitWarn
        self.positionIndex = positionIndex
        self.queuedPrompts = queuedPrompts
        self.queue = queue
        self.failedDeliveries = failedDeliveries
        self.loopsCount = loopsCount
        self.scheduledJobsCount = scheduledJobsCount
        self.pausedJobsCount = pausedJobsCount
        self.sessionId = sessionId
        self.authExpired = authExpired
        self.authMessage = authMessage
    }

    var needsAttention: Bool {
        ["approval", "waiting", "blocked", "confirm", "permission"].contains(state.lowercased())
            || ["approval", "waiting", "blocked", "confirm"].contains(label.lowercased())
    }

    var hasBackgroundTask: Bool {
        state.lowercased() == "background"
    }

    var isWorking: Bool {
        if hasBackgroundTask { return false }
        return busy || ["working", "busy"].contains(state.lowercased())
    }

    var isReady: Bool {
        !needsAttention && !isWorking
    }

    var isQwen: Bool {
        let h = harness.lowercased()
        return h == "qwen" || h == "qwen4" || h == "qwen-claude"
    }

    var relativeActivityLabel: String? {
        if isWorking { return "active now" }
        guard activeAt > 0 else { return nil }
        let s = max(0, Date().timeIntervalSince1970 - activeAt)
        if s < 75 { return "active now" }
        let m = Int((s / 60).rounded())
        if m < 60 { return "\(m)m ago" }
        let h = Int((Double(m) / 60).rounded())
        if h < 48 { return "\(h)h ago" }
        return "\(Int((Double(h) / 24).rounded()))d ago"
    }

    var isEmptyTab: Bool {
        !running && (sessionId == nil || sessionId?.isEmpty == true) && !isWorking && !needsAttention
    }

    var activeIndicatorCount: Int {
        min(loopsCount + scheduledJobsCount, 5)
    }

    var pausedIndicatorCount: Int {
        min(pausedJobsCount, max(0, 5 - activeIndicatorCount))
    }

    var isGitHazard: Bool {
        let w = gitWarn.lowercased()
        if gitFacts?.hasError == true { return true }
        return ["conflict", "detach", "rebase", "merge", "diverge", "behind", "error", "fail", "corrupt"]
            .contains { w.contains($0) }
    }

    var projectName: String {
        let trimmed = folder.trimmingCharacters(in: CharacterSet(charactersIn: "/ "))
        if trimmed.isEmpty || trimmed == "~" { return "Home" }
        let last = trimmed.split(separator: "/").last.map(String.init) ?? trimmed
        if let range = last.range(of: "-wt-", options: .caseInsensitive) {
            return String(last[..<range.lowerBound])
        }
        return last
    }

    var statusText: String {
        if needsAttention { return "Needs you" }
        if isWorking { return "Working" }
        if hasBackgroundTask { return "Bg task" }
        if !label.isEmpty && label.lowercased() != "ready" { return label.capitalized }
        return "Ready"
    }

    var stateSortRank: Int {
        if needsAttention { return 0 }
        if isWorking { return 1 }
        if state.lowercased() == "ready" { return 2 }
        return 3
    }

    var defaultDuplicateName: String {
        let base = name.trimmingCharacters(in: .whitespacesAndNewlines)
        return base.isEmpty ? "Session (copy)" : "\(base) (copy)"
    }

    var trimmedSessionId: String? {
        guard let raw = sessionId?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else {
            return nil
        }
        return raw
    }

    var hasSessionId: Bool {
        trimmedSessionId != nil
    }

    var shortSessionId: String? {
        guard let sid = trimmedSessionId else { return nil }
        return sid.count > 12 ? String(sid.prefix(12)) + "…" : sid
    }

    func sameAccount(in accounts: [GodTermAccount]) -> GodTermAccount? {
        if let num = accountNumber,
           let match = accounts.first(where: { $0.accountNumber == num }) {
            return match
        }
        return accounts.first(where: {
            $0.label.caseInsensitiveCompare(accountLabel) == .orderedSame
                || $0.displayTitle.caseInsensitiveCompare(accountLabel) == .orderedSame
        })
    }

    func displayAccountName(using accounts: [GodTermAccount]) -> String {
        if let acc = sameAccount(in: accounts) {
            return acc.displayTitle
        }
        return accountLabel
    }

    func otherUsableAccounts(from accounts: [GodTermAccount]) -> [GodTermAccount] {
        let currentHarness = harness.lowercased()
        return accounts
            .filter { acc in
                guard acc.isUsable else { return false }
                if let num = accountNumber {
                    return acc.accountNumber != num
                }
                return acc.label.caseInsensitiveCompare(accountLabel) != .orderedSame
            }
            .sorted { lhs, rhs in
                let lhsSame = lhs.harness.lowercased() == currentHarness
                let rhsSame = rhs.harness.lowercased() == currentHarness
                if lhsSame != rhsSame { return lhsSame && !rhsSame }
                if lhs.recommended != rhs.recommended { return lhs.recommended && !rhs.recommended }
                let lp = lhs.bestLeftPct ?? -1
                let rp = rhs.bestLeftPct ?? -1
                if lp != rp { return lp > rp }
                return lhs.accountNumber < rhs.accountNumber
            }
    }
}

enum GodTermAuthDetector {
    /// Detects session-expiry / signed-out error messages in assistant replies, previews, or screen tails.
    static func detectExpiredMessage(in text: String) -> String? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        let lower = trimmed.lowercased()

        if lower.contains("login reached its time limit") {
            return "Login reached its time limit"
        }
        if lower.contains("please run /login") {
            return "Session expired — please run /login"
        }
        if lower.contains("oauth token has expired") {
            return "OAuth token has expired"
        }
        if lower.contains("invalid bearer token") {
            return "Invalid bearer token"
        }
        if lower.contains("authentication_error") {
            return "Authentication error — sign in again"
        }
        if lower.contains("invalid authentication credentials") {
            return "Invalid authentication credentials"
        }
        if lower.contains("session expired") && lower.contains("login") {
            return "Session expired — sign in again"
        }
        return nil
    }
}

struct GodTermLoginFlow: Equatable {
    let kind: String
    let stage: String
    let note: String?
    let tabUid: Int?
    let url: String?
    let openOnMac: Bool
    let userCode: String?
    let wantsCode: Bool
    let error: String?
    let retry: Bool
    let seconds: Int

    init(
        kind: String = "login",
        stage: String,
        note: String? = nil,
        tabUid: Int? = nil,
        url: String? = nil,
        openOnMac: Bool = false,
        userCode: String? = nil,
        wantsCode: Bool = false,
        error: String? = nil,
        retry: Bool = false,
        seconds: Int = 0
    ) {
        self.kind = kind
        self.stage = stage
        self.note = note
        self.tabUid = tabUid
        self.url = url
        self.openOnMac = openOnMac
        self.userCode = userCode
        self.wantsCode = wantsCode
        self.error = error
        self.retry = retry
        self.seconds = seconds
    }

    var isDone: Bool { stage == "done" }
    var isFailed: Bool { stage == "failed" }
    var isActive: Bool { !isDone && !isFailed }

    var stageTitle: String {
        switch stage.lowercased() {
        case "starting": return "Opening sign-in page…"
        case "sign_in": return "Sign in with your browser"
        case "code": return "Waiting for code…"
        case "checking": return "Checking code…"
        case "done": return "Signed in!"
        case "failed": return "Sign-in failed"
        default: return stage.capitalized
        }
    }

    static func parse(_ dict: [String: Any]) -> GodTermLoginFlow? {
        guard let stage = dict["stage"] as? String, !stage.isEmpty else { return nil }
        let note = (dict["note"] as? String).flatMap { $0.isEmpty ? nil : $0 }
        let url = (dict["url"] as? String).flatMap { $0.isEmpty ? nil : $0 }
        let userCode = (dict["user_code"] as? String).flatMap { $0.isEmpty ? nil : $0 }
        let error = (dict["error"] as? String).flatMap { $0.isEmpty ? nil : $0 }
        return GodTermLoginFlow(
            kind: dict["kind"] as? String ?? "login",
            stage: stage,
            note: note,
            tabUid: (dict["tab"] as? NSNumber)?.intValue,
            url: url,
            openOnMac: dict["open_on_mac"] as? Bool ?? false,
            userCode: userCode,
            wantsCode: dict["wants_code"] as? Bool ?? false,
            error: error,
            retry: dict["retry"] as? Bool ?? false,
            seconds: (dict["seconds"] as? NSNumber)?.intValue ?? 0
        )
    }
}

struct GodTermAccount: Identifiable, Equatable {
    let id: String
    let accountNumber: Int
    var label: String
    let harness: String
    var email: String
    var available: Bool
    var loggedIn: Bool
    var tabsCount: Int
    var recommended: Bool
    var pct5hLeft: Int?
    var pct7dLeft: Int?
    var loginState: String
    var authExpired: Bool
    var authFlow: GodTermLoginFlow?
    var isDefaultLabel: Bool

    init(
        id: String,
        accountNumber: Int,
        label: String,
        harness: String,
        email: String,
        available: Bool,
        loggedIn: Bool,
        tabsCount: Int,
        recommended: Bool,
        pct5hLeft: Int?,
        pct7dLeft: Int?,
        loginState: String? = nil,
        authExpired: Bool? = nil,
        authFlow: GodTermLoginFlow? = nil,
        isDefaultLabel: Bool? = nil
    ) {
        self.id = id
        self.accountNumber = accountNumber
        self.label = label
        self.harness = harness
        self.email = email
        self.available = available
        self.loggedIn = loggedIn
        self.tabsCount = tabsCount
        self.recommended = recommended
        self.pct5hLeft = pct5hLeft
        self.pct7dLeft = pct7dLeft
        let resolvedLoginState = loginState ?? (loggedIn ? "logged_in" : "logged_out")
        self.loginState = resolvedLoginState
        self.authExpired = authExpired ?? (resolvedLoginState == "expired" || resolvedLoginState == "logged_out")
        self.authFlow = authFlow
        self.isDefaultLabel = isDefaultLabel ?? Self.isAutoGeneratedLabel(label)
    }

    static func isAutoGeneratedLabel(_ raw: String) -> Bool {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !trimmed.isEmpty else { return true }
        if trimmed == "main" || trimmed == "default" {
            return true
        }
        let pattern = #"^(account|acct|claude|codex|openai|grok|antigravity|gemini|cursor|opencode|qwen|qwen4|shell)([-_\s]*\d+)?$"#
        return trimmed.range(of: pattern, options: .regularExpression) != nil
    }

    var nonEmptyEmail: String? {
        let trimmed = email.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    var customNickname: String? {
        let trimmed = label.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !isDefaultLabel, !Self.isAutoGeneratedLabel(trimmed) else {
            return nil
        }
        return trimmed
    }

    var displayTitle: String {
        customNickname ?? nonEmptyEmail ?? label
    }

    var displaySubtitle: String? {
        customNickname != nil ? nonEmptyEmail : nil
    }

    var isAuthExpired: Bool {
        authExpired
            || loginState == "expired"
            || loginState == "logged_out"
            || (!loggedIn && loginState != "cli")
    }

    var bestLeftPct: Int? {
        pct5hLeft ?? pct7dLeft
    }

    var isUsable: Bool {
        available && loggedIn && !isAuthExpired
    }
}

struct GodTermApproval: Identifiable, Equatable {
    let id: String
    let kind: String
    let tabUid: Int?
    let tabUids: [Int]
    let tabName: String
    let folder: String
    let tool: String
    let question: String
    let choices: [String]
    let risk: String
    let riskReason: String

    init(
        id: String,
        kind: String,
        tabUid: Int?,
        tabUids: [Int] = [],
        tabName: String,
        folder: String,
        tool: String,
        question: String,
        choices: [String],
        risk: String,
        riskReason: String
    ) {
        self.id = id
        self.kind = kind
        self.tabUid = tabUid
        self.tabUids = tabUids
        self.tabName = tabName
        self.folder = folder
        self.tool = tool
        self.question = question
        self.choices = choices
        self.risk = risk
        self.riskReason = riskReason
    }

    var isSafe: Bool {
        risk.lowercased() == "safe"
    }

    func matches(tabUid uid: Int) -> Bool {
        tabUid == uid || tabUids.contains(uid)
    }
}

struct ToolCallItem: Identifiable, Equatable {
    let id: String
    let name: String
    let detail: String?

    var displayText: String {
        if let detail, !detail.isEmpty {
            return "\(name)  \(detail)"
        }
        return name
    }
}

struct GodTermChatImage: Identifiable, Equatable, Hashable {
    let id: String
    let path: String
    let url: String
    let filename: String
    let sender: String // "user" | "agent"
    let timestamp: String?
    let caption: String?
    let sizeBytes: Int64

    init(
        id: String? = nil,
        path: String,
        url: String? = nil,
        filename: String? = nil,
        sender: String,
        timestamp: String? = nil,
        caption: String? = nil,
        sizeBytes: Int64 = 0
    ) {
        let normalizedSender = sender.lowercased() == "user" ? "user" : "agent"
        self.path = path
        self.url = (url?.isEmpty == false) ? url! : Self.apiURL(forPath: path)
        self.filename = (filename?.isEmpty == false) ? filename! : Self.extractFilename(from: path)
        self.sender = normalizedSender
        self.timestamp = timestamp?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty == false ? timestamp : nil
        self.caption = caption?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty == false ? caption : nil
        self.sizeBytes = sizeBytes
        self.id = id ?? "\(normalizedSender):\(path)"
    }

    var isUser: Bool { sender == "user" }
    var isAgent: Bool { sender != "user" }

    var senderDisplayLabel: String {
        isUser ? "You" : "Agent"
    }

    var formattedTimestamp: String? {
        guard let raw = timestamp, !raw.isEmpty else { return nil }
        let isoFrac = ISO8601DateFormatter()
        isoFrac.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let iso = ISO8601DateFormatter()
        iso.formatOptions = [.withInternetDateTime]
        guard let date = isoFrac.date(from: raw) ?? iso.date(from: raw) else {
            return raw
        }
        let fmt = DateFormatter()
        fmt.doesRelativeDateFormatting = true
        fmt.dateStyle = .short
        fmt.timeStyle = .short
        return fmt.string(from: date)
    }

    var formattedSize: String? {
        guard sizeBytes > 0 else { return nil }
        let formatter = ByteCountFormatter()
        formatter.allowedUnits = [.useKB, .useMB]
        formatter.countStyle = .file
        return formatter.string(fromByteCount: sizeBytes)
    }

    static func percentEncodeQuery(_ s: String) -> String {
        var allowed = CharacterSet.alphanumerics
        allowed.insert(charactersIn: "-_.~")
        return s.addingPercentEncoding(withAllowedCharacters: allowed) ?? s
    }

    static func apiURL(forPath path: String) -> String {
        "/api/chat-image?path=\(percentEncodeQuery(path))"
    }

    func requestURL(for variant: ChatImageVariant) -> String {
        guard let maxDim = variant.maxDimension, let quality = variant.quality else {
            return url
        }
        guard url.contains("/api/chat-image?") else {
            return url
        }
        if url.contains("&w=") || url.contains("?w=") {
            return url
        }
        return "\(url)&w=\(maxDim)&q=\(quality)"
    }

    static func extractFilename(from path: String) -> String {
        let parts = path.split { $0 == "/" || $0 == "\\" }
        return parts.last.map(String.init) ?? path
    }

    static func fromPath(
        _ path: String,
        sender: String,
        caption: String? = nil,
        timestamp: String? = nil,
        sizeBytes: Int64 = 0
    ) -> GodTermChatImage {
        GodTermChatImage(
            path: path,
            url: apiURL(forPath: path),
            filename: extractFilename(from: path),
            sender: sender,
            timestamp: timestamp,
            caption: caption,
            sizeBytes: sizeBytes
        )
    }

    static func parse(_ dict: [String: Any], defaultSender: String = "agent") -> GodTermChatImage? {
        guard let path = dict["path"] as? String, !path.isEmpty else { return nil }
        let url = dict["url"] as? String
        let filename = dict["filename"] as? String
        let sender = (dict["sender"] as? String) ?? defaultSender
        let timestamp = dict["timestamp"] as? String
        let caption = dict["caption"] as? String
        let sizeBytes = (dict["size_bytes"] as? NSNumber)?.int64Value ?? 0
        return GodTermChatImage(
            path: path,
            url: url,
            filename: filename,
            sender: sender,
            timestamp: timestamp,
            caption: caption,
            sizeBytes: sizeBytes
        )
    }
}

enum ChatImageVariant: String, Hashable, Sendable {
    case filmstrip
    case thumbnail
    case preview
    case original

    var maxDimension: Int? {
        switch self {
        case .filmstrip: return 180
        case .thumbnail: return 520
        case .preview: return 1600
        case .original: return nil
        }
    }

    var quality: Int? {
        switch self {
        case .filmstrip: return 76
        case .thumbnail: return 82
        case .preview: return 85
        case .original: return nil
        }
    }

    var timeoutInterval: TimeInterval {
        switch self {
        case .filmstrip, .thumbnail: return 25
        case .preview: return 35
        case .original: return 45
        }
    }
}

enum GodTermImageExtractor {
    private static let allowedExtensions: Set<String> = ["png", "jpg", "jpeg", "gif", "webp", "bmp"]
    private static let trailingPunctuation = CharacterSet(charactersIn: ".,)]};:!?\"'`>")

    /// Extract unique local image paths from chat / transcript text, matching `src/chat_images.rs`.
    static func extractPaths(from text: String) -> [String] {
        guard !text.isEmpty, containsImageExtension(text) else { return [] }

        var out: [String] = []
        var seen = Set<String>()
        let scalars = Array(text.utf8)
        let n = scalars.count
        var i = 0

        func sliceString(_ start: Int, _ end: Int) -> String {
            String(decoding: scalars[start..<end], as: UTF8.self)
        }

        func pushUnique(_ raw: String) {
            if let norm = normalizeCandidate(raw), seen.insert(norm).inserted {
                out.append(norm)
            }
        }

        while i < n {
            // 1. Skip remote http:// / https:// URLs completely
            if startsWithASCII(scalars, at: i, prefix: "http://") || startsWithASCII(scalars, at: i, prefix: "https://") {
                while i < n && !isURLStopByte(scalars[i]) {
                    i += 1
                }
                continue
            }

            // 2. Markdown image or link: ![alt](target) or [label](target)
            if scalars[i] == UInt8(ascii: "[") || (scalars[i] == UInt8(ascii: "!") && i + 1 < n && scalars[i + 1] == UInt8(ascii: "[")) {
                let bracketStart = scalars[i] == UInt8(ascii: "!") ? i + 1 : i
                if let close = findByte(UInt8(ascii: "]"), in: scalars, from: bracketStart + 1),
                   close + 1 < n,
                   scalars[close + 1] == UInt8(ascii: "("),
                   let targetEnd = findByte(UInt8(ascii: ")"), in: scalars, from: close + 2) {
                    let rawTarget = sliceString(close + 2, targetEnd).trimmingCharacters(in: .whitespacesAndNewlines)
                    if !rawTarget.contains("\n") {
                        let target: String
                        if rawTarget.hasPrefix("<"), let gt = rawTarget.firstIndex(of: ">") {
                            target = String(rawTarget[rawTarget.index(after: rawTarget.startIndex)..<gt])
                        } else if let r = rawTarget.range(of: " \"") {
                            target = String(rawTarget[..<r.lowerBound]).trimmingCharacters(in: .whitespaces)
                        } else if let r = rawTarget.range(of: " '") {
                            target = String(rawTarget[..<r.lowerBound]).trimmingCharacters(in: .whitespaces)
                        } else {
                            target = rawTarget
                        }
                        if normalizeCandidate(target) != nil {
                            pushUnique(target)
                            i = targetEnd + 1
                            continue
                        }
                    }
                }
            }

            // 3. file:// URI
            if startsWithASCII(scalars, at: i, prefix: "file://") {
                let start = i
                i += 7
                while i < n && !isURLStopByte(scalars[i]) {
                    i += 1
                }
                pushUnique(sliceString(start, i))
                continue
            }

            // 4. Quoted / backticked path (allows spaces inside)
            let b = scalars[i]
            if b == UInt8(ascii: "\"") || b == UInt8(ascii: "'") || b == UInt8(ascii: "`") {
                let innerStart = i + 1
                if innerStart < n && (scalars[innerStart] == UInt8(ascii: "/") || isWinDriveAt(scalars, innerStart)) {
                    if let innerEnd = findByte(b, in: scalars, from: innerStart) {
                        let candidate = sliceString(innerStart, innerEnd)
                        if !candidate.contains("\n"), normalizeCandidate(candidate) != nil {
                            pushUnique(candidate)
                            i = innerEnd + 1
                            continue
                        }
                    }
                }
            }

            // 5. Bare absolute POSIX path (/.../img.ext)
            if b == UInt8(ascii: "/") && isValidBoundaryBefore(scalars, i) {
                if i + 1 < n && scalars[i + 1] == UInt8(ascii: "/") {
                    // Skip protocol-relative URLs like //cdn.example.com/a.png
                    while i < n && !isASCIIWhitespace(scalars[i]) {
                        i += 1
                    }
                    continue
                }
                let start = i
                i += 1
                while i < n {
                    if scalars[i] == UInt8(ascii: "\\") && i + 1 < n && scalars[i + 1] == UInt8(ascii: " ") {
                        i += 2
                        continue
                    }
                    if isPathStopByte(scalars[i]) {
                        break
                    }
                    i += 1
                }
                pushUnique(sliceString(start, i))
                continue
            }

            // 6. Bare Windows path (C:\...\img.ext or C:/...\img.ext)
            if isWinDriveAt(scalars, i) && isValidBoundaryBefore(scalars, i) {
                let start = i
                i += 3
                while i < n && !isPathStopByte(scalars[i]) {
                    i += 1
                }
                pushUnique(sliceString(start, i))
                continue
            }

            i += 1
        }

        return out
    }

    private static func containsImageExtension(_ text: String) -> Bool {
        let lower = text.lowercased()
        for ext in allowedExtensions {
            if lower.contains(".\(ext)") {
                return true
            }
        }
        return false
    }

    private static func hasAllowedExtension(_ path: String) -> Bool {
        guard let dot = path.lastIndex(of: ".") else { return false }
        let ext = path[path.index(after: dot)...].lowercased()
        return allowedExtensions.contains(ext)
    }

    private static func trimTrailingPunct(_ s: String) -> String {
        var result = s
        while let last = result.unicodeScalars.last, trailingPunctuation.contains(last) {
            result.unicodeScalars.removeLast()
        }
        return result
    }

    private static func normalizeFileURI(_ raw: String) -> String? {
        let lower = raw.lowercased()
        let rest: String
        if lower.hasPrefix("file://localhost/") {
            rest = "/" + String(raw.dropFirst("file://localhost/".count))
        } else if lower.hasPrefix("file://") {
            rest = String(raw.dropFirst("file://".count))
        } else {
            return nil
        }
        let decoded = rest.removingPercentEncoding ?? rest
        let bytes = Array(decoded.utf8)
        if bytes.count >= 4,
           bytes[0] == UInt8(ascii: "/"),
           isASCIIAlpha(bytes[1]),
           bytes[2] == UInt8(ascii: ":"),
           (bytes[3] == UInt8(ascii: "/") || bytes[3] == UInt8(ascii: "\\")) {
            return String(decoded.dropFirst())
        }
        return decoded
    }

    private static func normalizeCandidate(_ raw: String) -> String? {
        let s = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !s.isEmpty else { return nil }
        let low = s.lowercased()
        if low.hasPrefix("http://")
            || low.hasPrefix("https://")
            || low.hasPrefix("data:")
            || low.hasPrefix("mailto:")
            || low.hasPrefix("ftp://")
            || s.hasPrefix("//") {
            return nil
        }

        let cleaned: String
        if low.hasPrefix("file://") {
            guard let uriPath = normalizeFileURI(trimTrailingPunct(s)) else { return nil }
            cleaned = uriPath
        } else {
            let trimmedQuotes = s.trimmingCharacters(in: CharacterSet(charactersIn: "<>\"'`"))
            cleaned = trimTrailingPunct(trimmedQuotes)
        }

        let unescaped = cleaned.contains("\\ ") ? cleaned.replacingOccurrences(of: "\\ ", with: " ") : cleaned
        guard !unescaped.isEmpty, !unescaped.contains("\0") else { return nil }

        let isPosix = unescaped.hasPrefix("/") && !unescaped.hasPrefix("//")
        let bytes = Array(unescaped.utf8)
        let isWin = bytes.count >= 4
            && isASCIIAlpha(bytes[0])
            && bytes[1] == UInt8(ascii: ":")
            && (bytes[2] == UInt8(ascii: "\\") || bytes[2] == UInt8(ascii: "/"))
        guard isPosix || isWin else { return nil }
        guard hasAllowedExtension(unescaped) else { return nil }
        return unescaped
    }

    private static func startsWithASCII(_ bytes: [UInt8], at idx: Int, prefix: String) -> Bool {
        let pBytes = Array(prefix.utf8)
        guard idx + pBytes.count <= bytes.count else { return false }
        for k in 0..<pBytes.count {
            let a = bytes[idx + k]
            let lowerA = (a >= 65 && a <= 90) ? (a + 32) : a
            if lowerA != pBytes[k] { return false }
        }
        return true
    }

    private static func findByte(_ target: UInt8, in bytes: [UInt8], from start: Int) -> Int? {
        var idx = start
        while idx < bytes.count {
            if bytes[idx] == target { return idx }
            idx += 1
        }
        return nil
    }

    private static func isASCIIAlpha(_ b: UInt8) -> Bool {
        (b >= 65 && b <= 90) || (b >= 97 && b <= 122)
    }

    private static func isASCIIWhitespace(_ b: UInt8) -> Bool {
        b == 32 || b == 9 || b == 10 || b == 13
    }

    private static func isWinDriveAt(_ bytes: [UInt8], _ i: Int) -> Bool {
        i + 2 < bytes.count
            && isASCIIAlpha(bytes[i])
            && bytes[i + 1] == UInt8(ascii: ":")
            && (bytes[i + 2] == UInt8(ascii: "\\") || bytes[i + 2] == UInt8(ascii: "/"))
    }

    private static func isValidBoundaryBefore(_ bytes: [UInt8], _ i: Int) -> Bool {
        if i == 0 { return true }
        switch bytes[i - 1] {
        case UInt8(ascii: " "), UInt8(ascii: "\t"), UInt8(ascii: "\n"), UInt8(ascii: "\r"),
             UInt8(ascii: "("), UInt8(ascii: "["), UInt8(ascii: "{"), UInt8(ascii: "<"),
             UInt8(ascii: "\""), UInt8(ascii: "'"), UInt8(ascii: "`"), UInt8(ascii: "="),
             UInt8(ascii: ":"), UInt8(ascii: ","), UInt8(ascii: ";"):
            return true
        default:
            return false
        }
    }

    private static func isURLStopByte(_ b: UInt8) -> Bool {
        switch b {
        case UInt8(ascii: " "), UInt8(ascii: "\t"), UInt8(ascii: "\n"), UInt8(ascii: "\r"),
             UInt8(ascii: ")"), UInt8(ascii: "]"), UInt8(ascii: ">"),
             UInt8(ascii: "\""), UInt8(ascii: "'"), UInt8(ascii: "`"):
            return true
        default:
            return false
        }
    }

    private static func isPathStopByte(_ b: UInt8) -> Bool {
        switch b {
        case UInt8(ascii: " "), UInt8(ascii: "\t"), UInt8(ascii: "\n"), UInt8(ascii: "\r"),
             UInt8(ascii: "\""), UInt8(ascii: "'"), UInt8(ascii: "`"),
             UInt8(ascii: "<"), UInt8(ascii: ">"), UInt8(ascii: "|"):
            return true
        default:
            return false
        }
    }
}

struct TranscriptTurn: Identifiable, Equatable {
    let id: String
    let user: String
    let assistant: String
    let thinking: String
    let tools: [String]
    let toolCalls: [ToolCallItem]
    let userImages: [GodTermChatImage]
    let assistantImages: [GodTermChatImage]

    init(
        id: String,
        user: String,
        assistant: String,
        thinking: String = "",
        tools: [String] = [],
        toolCalls: [ToolCallItem] = [],
        userImages: [GodTermChatImage] = [],
        assistantImages: [GodTermChatImage] = []
    ) {
        self.id = id
        self.user = user
        self.assistant = assistant
        self.thinking = thinking
        self.tools = tools
        self.toolCalls = toolCalls
        self.userImages = userImages
        self.assistantImages = assistantImages
    }

    var resolvedUserImages: [GodTermChatImage] {
        if !userImages.isEmpty { return userImages }
        return GodTermImageExtractor.extractPaths(from: user).map {
            GodTermChatImage.fromPath($0, sender: "user")
        }
    }

    var resolvedAssistantImages: [GodTermChatImage] {
        if !assistantImages.isEmpty { return assistantImages }
        return GodTermImageExtractor.extractPaths(from: assistant).map {
            GodTermChatImage.fromPath($0, sender: "agent")
        }
    }
}

struct OmlxLiveActivity: Equatable {
    let phase: String // "prefilling" | "generating" | "idle"
    let totalTokens: Int
    let cachedTokens: Int
    let suffixTokens: Int
    let prefillDone: Int
    let prefillTarget: Int
    let throttled: Bool
    let throttleChunk: Int?
    let memoryPressure: String
    let memoryGb: Double?
    let lastTokPerSec: Double?
    let lastOutputTokens: Int?
    let summary: String

    var isPrefilling: Bool { phase == "prefilling" }

    var prefillProgress: Double? {
        guard isPrefilling else { return nil }
        let target = max(prefillTarget, totalTokens)
        guard target > 0 else { return nil }
        return min(1.0, max(0.0, Double(prefillDone) / Double(target)))
    }

    static func parse(_ dict: [String: Any]) -> OmlxLiveActivity? {
        guard let phase = dict["phase"] as? String else { return nil }
        return OmlxLiveActivity(
            phase: phase,
            totalTokens: dict["total_tokens"] as? Int ?? 0,
            cachedTokens: dict["cached_tokens"] as? Int ?? 0,
            suffixTokens: dict["suffix_tokens"] as? Int ?? 0,
            prefillDone: dict["prefill_done"] as? Int ?? 0,
            prefillTarget: dict["prefill_target"] as? Int ?? 0,
            throttled: dict["throttled"] as? Bool ?? false,
            throttleChunk: dict["throttle_chunk"] as? Int,
            memoryPressure: dict["memory_pressure"] as? String ?? "ok",
            memoryGb: dict["memory_gb"] as? Double,
            lastTokPerSec: dict["last_tok_per_sec"] as? Double,
            lastOutputTokens: dict["last_output_tokens"] as? Int,
            summary: dict["summary"] as? String ?? ""
        )
    }

    static let demoPrefill = OmlxLiveActivity(
        phase: "prefilling",
        totalTokens: 502_339,
        cachedTokens: 425_984,
        suffixTokens: 76_355,
        prefillDone: 425_984,
        prefillTarget: 502_339,
        throttled: false,
        throttleChunk: nil,
        memoryPressure: "ok",
        memoryGb: 84.2,
        lastTokPerSec: 37.0,
        lastOutputTokens: 2610,
        summary: "Prefilling 426k / 502k tokens (76k left)"
    )
}

struct AssistantMessage: Identifiable, Equatable {
    let id: String
    let role: String
    let text: String
    let tabName: String?
    let done: Bool
}

enum TabFilter: String, CaseIterable, Identifiable {
    case all = "All"
    case needsYou = "Needs You"
    case working = "Working"
    case ready = "Ready"
    case pinned = "Pinned"

    var id: String { rawValue }
}

enum TabGrouping: String, CaseIterable, Identifiable {
    case account = "Account"
    case project = "Project"
    case harness = "Harness"
    case status = "Status"
    case none = "None"

    var id: String { rawValue }
}

enum TabSort: String, CaseIterable, Identifiable {
    case tabOrder = "Tab Order"
    case recent = "Recent"
    case status = "Status"
    case name = "Name"
    case project = "Project"

    var id: String { rawValue }
}

enum WorkingTimeframe: String, CaseIterable, Identifiable {
    case now = "Now"
    case m15 = "15m"
    case h3 = "3h"
    case h6 = "6h"
    case h24 = "24h"
    case d3 = "3d"
    case d7 = "7d"
    case d30 = "30d"
    case custom = "Custom"

    var id: String { rawValue }

    func windowSeconds(customValue: Int, customUnit: CustomTimeUnit) -> TimeInterval {
        switch self {
        case .now: return 0
        case .m15: return 15 * 60
        case .h3: return 3 * 3600
        case .h6: return 6 * 3600
        case .h24: return 24 * 3600
        case .d3: return 3 * 86400
        case .d7: return 7 * 86400
        case .d30: return 30 * 86400
        case .custom: return TimeInterval(max(1, customValue)) * customUnit.seconds
        }
    }

    func chipLabel(customValue: Int, customUnit: CustomTimeUnit) -> String {
        if self == .custom {
            return "\(max(1, customValue))\(customUnit.short)"
        }
        return rawValue
    }
}

enum CustomTimeUnit: String, CaseIterable, Identifiable {
    case minutes = "min"
    case hours = "hours"
    case days = "days"

    var id: String { rawValue }

    var short: String {
        switch self {
        case .minutes: return "m"
        case .hours: return "h"
        case .days: return "d"
        }
    }

    var seconds: TimeInterval {
        switch self {
        case .minutes: return 60
        case .hours: return 3600
        case .days: return 86400
        }
    }
}

struct Qwen4OptionsStatus: Equatable {
    var serverRunning: Bool
    var activeModel: String
    var loopDepth: Int          // 1 (Off), 2 (T=2), 3 (T=3)
    var activeLoopDepth: Int
    var loopCdOmega: Double     // 0.0 or 0.15
    var loopAdapterInstalled: Bool
    var mtpEnabled: Bool
    var turboquantKvEnabled: Bool
    var pleSsdOffload: Bool
    var memoryGuardTier: String // safe | balanced | aggressive
    var autoCompactMode: String = "auto" // auto | off | custom
    var autoCompactPct: Int = 35
    var recommendedAutoCompactPct: Int = 35
    var recommendedAutoCompactReason: String = "128 GB RAM · T=2 + 4-bit KV → 35% suggested"
    var ramGb: Int = 128
    var restartNeeded: Bool
    var liveActivity: OmlxLiveActivity? = nil

    var loopBadge: String {
        if restartNeeded { return "Reload oMLX" }
        if loopDepth > 1 {
            let d = activeLoopDepth > 1 ? activeLoopDepth : loopDepth
            return loopCdOmega > 0.001 ? "T=\(d)+CD" : "T=\(d)"
        }
        return "T=1"
    }

    static let demo = Qwen4OptionsStatus(
        serverRunning: true,
        activeModel: "Qwen4-35B-A3B-oQ6e-mtp",
        loopDepth: 2,
        activeLoopDepth: 2,
        loopCdOmega: 0.15,
        loopAdapterInstalled: true,
        mtpEnabled: true,
        turboquantKvEnabled: true,
        pleSsdOffload: false,
        memoryGuardTier: "balanced",
        autoCompactMode: "auto",
        autoCompactPct: 35,
        recommendedAutoCompactPct: 35,
        recommendedAutoCompactReason: "128 GB RAM · T=2 + 4-bit KV → 35% suggested (compacts before OOM/throttle)",
        ramGb: 128,
        restartNeeded: false,
        liveActivity: .demoPrefill
    )
}

struct GodTermAgentStatus: Identifiable, Equatable {
    let id: String
    let name: String
    let sub: String
    let installed: Bool
    let how: String?

    static func parse(_ dict: [String: Any]) -> GodTermAgentStatus? {
        guard let id = dict["id"] as? String, !id.isEmpty else { return nil }
        return GodTermAgentStatus(
            id: id.lowercased(),
            name: dict["name"] as? String ?? GodTermTheme.harnessDisplayName(id),
            sub: dict["sub"] as? String ?? "",
            installed: dict["installed"] as? Bool ?? true,
            how: (dict["how"] as? String).flatMap { $0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : $0 }
        )
    }
}

struct GodTermProviderInfo: Identifiable, Equatable, Hashable {
    let id: String          // "claude" | "qwen" | "grok" | "antigravity" | "cursor" | "codex" | "opencode"
    let displayName: String // "Claude Code", "Qwen4 Local", ...
    let blurb: String
    let isLocal: Bool

    static let allProviders: [GodTermProviderInfo] = [
        GodTermProviderInfo(id: "claude", displayName: "Claude Code", blurb: "Anthropic subscription login", isLocal: false),
        GodTermProviderInfo(id: "qwen", displayName: "Qwen4 Local", blurb: "Local Apple Silicon MLX (Claude / OpenCode / Qwen Code)", isLocal: true),
        GodTermProviderInfo(id: "grok", displayName: "Grok Build", blurb: "xAI Grok Build login", isLocal: false),
        GodTermProviderInfo(id: "antigravity", displayName: "Antigravity", blurb: "Google login for each account", isLocal: false),
        GodTermProviderInfo(id: "cursor", displayName: "Cursor CLI", blurb: "Cursor login for each account", isLocal: false),
        GodTermProviderInfo(id: "codex", displayName: "Codex CLI", blurb: "OpenAI login for each account", isLocal: false),
        GodTermProviderInfo(id: "opencode", displayName: "OpenCode", blurb: "Shared login on host machine", isLocal: false),
    ]

    static let swatchNames: [String] = [
        "sage", "sand", "slate", "clay", "mauve", "stone", "moss", "teal", "rose", "dusk",
    ]

    static func info(for harness: String) -> GodTermProviderInfo {
        let key = canonicalHarnessId(harness)
        return allProviders.first(where: { $0.id == key })
            ?? GodTermProviderInfo(id: key, displayName: GodTermTheme.harnessDisplayName(key), blurb: "CLI agent", isLocal: false)
    }

    static func canonicalHarnessId(_ raw: String) -> String {
        let lower = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        switch lower {
        case "qwen4", "qwen-claude": return "qwen"
        case "openai": return "codex"
        case "gemini": return "antigravity"
        default: return lower
        }
    }

    static func sortedProviders(
        accounts: [GodTermAccount],
        agentStatuses: [GodTermAgentStatus] = [],
        qwenRunning: Bool = false
    ) -> [GodTermProviderEntry] {
        let statusById = Dictionary(uniqueKeysWithValues: agentStatuses.map { ($0.id.lowercased(), $0) })
        let entries: [GodTermProviderEntry] = allProviders.map { provider in
            let matching = accounts.filter { canonicalHarnessId($0.harness) == provider.id }
            let status = statusById[provider.id]
            let installed = status?.installed ?? true
            let installHint = status?.how
            let hasUsable = matching.contains(where: \.isUsable) || (provider.id == "qwen" && qwenRunning && !matching.isEmpty)
            return GodTermProviderEntry(
                info: provider,
                accounts: matching,
                installed: installed,
                installHint: installHint,
                isActive: hasUsable
            )
        }

        // Active / logged-in providers FIRST (in canonical order),
        // then logged-out / unconfigured providers LAST (in canonical order).
        let active = entries.filter(\.isActive)
        let inactive = entries.filter { !$0.isActive }
        return active + inactive
    }
}

struct GodTermProviderEntry: Identifiable, Equatable {
    var id: String { info.id }
    let info: GodTermProviderInfo
    let accounts: [GodTermAccount]
    let installed: Bool
    let installHint: String?
    let isActive: Bool

    var isGreyedOut: Bool { !isActive }
    var hasAnyAccount: Bool { !accounts.isEmpty }
    var firstLoggedOutAccount: GodTermAccount? { accounts.first(where: { !$0.isUsable }) }
    var usableAccounts: [GodTermAccount] { accounts.filter(\.isUsable) }

    var ctaTitle: String {
        if info.isLocal {
            return isActive ? "Options" : "Set up"
        }
        if firstLoggedOutAccount != nil {
            return "Sign in"
        }
        if isActive {
            return "Add account"
        }
        return "Sign in"
    }

    var statusSubtitle: String {
        if isActive {
            let count = usableAccounts.count
            if count > 1 { return "\(count) accounts connected" }
            if let primary = usableAccounts.first {
                return primary.displayTitle
            }
            return "Connected"
        }
        if !installed {
            return "CLI not installed on host"
        }
        if let loggedOut = firstLoggedOutAccount {
            return loggedOut.loginState == "expired" ? "Session expired — sign in" : "Signed out — tap to sign in"
        }
        return "Not added yet · \(info.blurb)"
    }
}

struct HarnessModelOption: Identifiable, Equatable {
    let id: String
    let label: String
    let subtitle: String
}

enum HarnessModelCatalog {
    static func options(for harness: String) -> [HarnessModelOption] {
        switch harness.lowercased() {
        case "claude":
            return [
                HarnessModelOption(id: "opus", label: "Claude Opus", subtitle: "Deepest reasoning"),
                HarnessModelOption(id: "sonnet", label: "Claude Sonnet", subtitle: "Fast balanced coding"),
                HarnessModelOption(id: "haiku", label: "Claude Haiku", subtitle: "Quickest replies"),
            ]
        case "codex", "openai":
            return [
                HarnessModelOption(id: "gpt-5.3-codex", label: "GPT-5.3 Codex", subtitle: "Flagship agentic coding"),
                HarnessModelOption(id: "gpt-5.4", label: "GPT-5.4", subtitle: "General reasoning"),
                HarnessModelOption(id: "o3", label: "o3", subtitle: "Extended thinking"),
            ]
        case "grok":
            return [
                HarnessModelOption(id: "grok-4.7-build-fast", label: "Grok 4.7 Build Fast", subtitle: "Low-latency builds"),
                HarnessModelOption(id: "grok-4.7", label: "Grok 4.7", subtitle: "Full flagship"),
                HarnessModelOption(id: "grok-4.6", label: "Grok 4.6", subtitle: "Previous generation"),
            ]
        case "antigravity", "gemini":
            return [
                HarnessModelOption(id: "auto", label: "Auto", subtitle: "Recommended routing"),
                HarnessModelOption(id: "gemini-3-pro", label: "Gemini 3 Pro", subtitle: "Deep multi-step"),
                HarnessModelOption(id: "claude-sonnet", label: "Claude Sonnet", subtitle: "Fast coding"),
            ]
        case "opencode":
            return [
                HarnessModelOption(id: "default", label: "Default Provider", subtitle: "Configured in opencode.json"),
                HarnessModelOption(id: "claude-sonnet", label: "Claude Sonnet", subtitle: "Balanced"),
                HarnessModelOption(id: "gpt-5.3-codex", label: "GPT-5.3 Codex", subtitle: "OpenAI Codex"),
            ]
        default:
            return []
        }
    }
}

enum DemoDataset {
    static let accounts: [GodTermAccount] = [
        GodTermAccount(
            id: "acc-1", accountNumber: 1, label: "Claude Pro", harness: "claude",
            email: "dev@studio.local", available: true, loggedIn: true, tabsCount: 2,
            recommended: true, pct5hLeft: 74, pct7dLeft: 62
        ),
        GodTermAccount(
            id: "acc-2", accountNumber: 2, label: "Codex Team", harness: "codex",
            email: "eng@studio.local", available: true, loggedIn: true, tabsCount: 2,
            recommended: true, pct5hLeft: 86, pct7dLeft: 78
        ),
        GodTermAccount(
            id: "acc-3", accountNumber: 3, label: "Antigravity Lab", harness: "antigravity",
            email: "ai@studio.local", available: true, loggedIn: true, tabsCount: 1,
            recommended: true, pct5hLeft: 91, pct7dLeft: 84
        ),
        GodTermAccount(
            id: "acc-4", accountNumber: 4, label: "Grok Build", harness: "grok",
            email: "xai@studio.local", available: true, loggedIn: true, tabsCount: 1,
            recommended: true, pct5hLeft: 28, pct7dLeft: 54
        ),
        GodTermAccount(
            id: "acc-5", accountNumber: 5, label: "Qwen4 Local", harness: "qwen",
            email: "mlx@studio.local", available: true, loggedIn: true, tabsCount: 1,
            recommended: false, pct5hLeft: 100, pct7dLeft: 100
        ),
        GodTermAccount(
            id: "acc-6", accountNumber: 6, label: "OpenCode Studio", harness: "opencode",
            email: "local@opencode.ai", available: true, loggedIn: true, tabsCount: 1,
            recommended: true, pct5hLeft: nil, pct7dLeft: nil
        ),
    ]

    static let initialTabs: [GodTermTab] = [
        GodTermTab(
            uid: 101,
            id: "t101",
            name: "Checkout API Refactor",
            folder: "~/code/payments-api",
            accountNumber: 1,
            accountLabel: "Claude Pro",
            harness: "claude",
            state: "approval",
            label: "approval",
            busy: false,
            pinned: true,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 45,
            preview: "Waiting to run `cargo test --workspace` after updating Stripe webhook idempotency keys.",
            model: "claude-opus-4-6",
            gitFacts: GitFacts(branch: "feat/webhook-idempotency", dirty: 3, unpushed: 1, behind: 0),
            positionIndex: 1,
            queuedPrompts: 1,
            loopsCount: 0,
            scheduledJobsCount: 1,
            sessionId: "sess-demo-101"
        ),
        GodTermTab(
            uid: 102,
            id: "t102",
            name: "iOS Zero-Lag Composer",
            folder: "~/code/godterm",
            accountNumber: 1,
            accountLabel: "Claude Pro",
            harness: "claude",
            state: "working",
            label: "working",
            busy: true,
            pinned: true,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 12,
            preview: "Implementing native Voice Mode + harness logo rings and atomic prompt delivery.",
            model: "claude-sonnet-4-6",
            gitFacts: GitFacts(branch: "feat/ios-app", dirty: 5, unpushed: 2, behind: 0),
            positionIndex: 2,
            queuedPrompts: 2,
            loopsCount: 1,
            sessionId: "sess-demo-102"
        ),
        GodTermTab(
            uid: 103,
            id: "t103",
            name: "SQLite Query Optimizer",
            folder: "~/code/analytics-engine",
            accountNumber: 2,
            accountLabel: "Codex Team",
            harness: "codex",
            state: "ready",
            label: "ready",
            busy: false,
            pinned: false,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 420,
            preview: "Reduced p99 aggregation latency from 184ms to 19ms with covering index on (org_id, created_at).",
            model: "gpt-5.3-codex",
            gitFacts: GitFacts(branch: "perf/covering-indexes", dirty: 0, unpushed: 1, behind: 0),
            positionIndex: 1,
            sessionId: "sess-demo-103"
        ),
        GodTermTab(
            uid: 104,
            id: "t104",
            name: "Landing Page Motion Polish",
            folder: "~/code/godterm-site",
            accountNumber: 3,
            accountLabel: "Antigravity Lab",
            harness: "antigravity",
            state: "approval",
            label: "approval",
            busy: false,
            pinned: false,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 95,
            preview: "Ready to run production Pages deploy script after adding privacy & support routes.",
            model: "gemini-3-pro",
            gitFacts: GitFacts(branch: "main", dirty: 2, unpushed: 0, behind: 0),
            positionIndex: 1,
            sessionId: "sess-demo-104"
        ),
        GodTermTab(
            uid: 105,
            id: "t105",
            name: "E2E Playwright Smoke Suite",
            folder: "~/code/payments-api",
            accountNumber: 2,
            accountLabel: "Codex Team",
            harness: "codex",
            state: "working",
            label: "working",
            busy: true,
            pinned: false,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 28,
            preview: "Running 24 checkout & refund assertions across Safari and Chromium headless.",
            model: "gpt-5.3-codex",
            gitFacts: GitFacts(branch: "feat/webhook-idempotency", dirty: 1, unpushed: 0, behind: 0),
            positionIndex: 2,
            loopsCount: 1,
            sessionId: "sess-demo-105"
        ),
        GodTermTab(
            uid: 106,
            id: "t106",
            name: "Shader Benchmarker",
            folder: "~/code/godterm",
            accountNumber: 4,
            accountLabel: "Grok Build",
            harness: "grok",
            state: "ready",
            label: "ready",
            busy: false,
            pinned: false,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 7200,
            preview: "Benchmarked Metal terminal glyph atlas throughput at 120fps across 6 split panes.",
            model: "grok-4.7-build-fast",
            gitFacts: GitFacts(branch: "perf/metal-atlas", dirty: 0, unpushed: 0, behind: 0),
            positionIndex: 1,
            sessionId: "sess-demo-106"
        ),
        GodTermTab(
            uid: 107,
            id: "t107",
            name: "qwen4_demo",
            folder: "~/code/local-ai",
            accountNumber: 5,
            accountLabel: "Qwen4 Local",
            harness: "qwen",
            state: "working",
            label: "working",
            busy: true,
            pinned: true,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 10,
            preview: "Enhancing island shaders with Looped-Qwen4 T=2 on local Apple Silicon MLX.",
            model: "Qwen4-35B-A3B-oQ6e-mtp",
            gitFacts: GitFacts(branch: "feat/looped-depth", dirty: 2, unpushed: 1, behind: 0),
            positionIndex: 1,
            queuedPrompts: 1,
            queue: [
                QueuedPromptItem(id: 9001, text: "status resume?", ageSeconds: 18)
            ],
            sessionId: "sess-demo-107"
        ),
        GodTermTab(
            uid: 108,
            id: "t108",
            name: "OpenCode Shader Studio",
            folder: "~/code/3d-shooter",
            accountNumber: 6,
            accountLabel: "OpenCode Studio",
            harness: "opencode",
            state: "ready",
            label: "ready",
            busy: false,
            pinned: false,
            running: true,
            activeAt: Date().timeIntervalSince1970 - 180,
            preview: "Three.js cockpit HUD and starfield shaders verified live via OpenCode.",
            model: "qwen4-local",
            gitFacts: GitFacts(branch: "feat/hud-shaders", dirty: 2, unpushed: 0, behind: 0),
            positionIndex: 1,
            sessionId: "ses_demo_108"
        ),
    ]

    static let initialApprovals: [GodTermApproval] = [
        GodTermApproval(
            id: "tab:101",
            kind: "tab",
            tabUid: 101,
            tabName: "Checkout API Refactor",
            folder: "~/code/payments-api",
            tool: "Bash",
            question: "Run `cargo test --workspace -- --nocapture` to verify webhook deduplication",
            choices: ["yes", "always", "no"],
            risk: "safe",
            riskReason: "Read-only test suite command"
        ),
        GodTermApproval(
            id: "tab:104",
            kind: "tab",
            tabUid: 104,
            tabName: "Landing Page Motion Polish",
            folder: "~/code/godterm-site",
            tool: "Bash",
            question: "Run `./scripts/deploy-pages.sh` to publish updated static site to Cloudflare Pages",
            choices: ["yes", "no"],
            risk: "review",
            riskReason: "Deploys to production hosting"
        ),
    ]

    static let initialTranscripts: [String: [TranscriptTurn]] = [
        "t101": [
            TranscriptTurn(
                id: "t101-1",
                user: "Make Stripe webhook processing idempotent so retries never double-credit an account.",
                assistant: "I've added a unique `(provider, event_id)` constraint in `migrations/014_webhook_events.sql` and wrapped the credit ledger insert in an atomic `INSERT ... ON CONFLICT DO NOTHING` transaction in `src/webhooks/stripe.rs`.\n\nNext I'd like to run `cargo test --workspace` to verify all 42 integration tests pass.",
                tools: ["read_file", "read_file", "edit_file", "edit_file", "write_file"]
            )
        ],
        "t102": [
            TranscriptTurn(
                id: "t102-1",
                user: "Mobile typing feels laggy over cellular when every character round-trips to the PTY. Make typing instant.",
                assistant: "Built a native local composer bar with zero-latency text editing on device. Full prompts compose locally with iOS autocorrect, swipe typing, and on-device voice dictation, then dispatch atomically via GodTerm's `send_prompt` API.",
                tools: ["read_file", "edit_file", "run_command"]
            )
        ],
        "t103": [
            TranscriptTurn(
                id: "t103-1",
                user: "Profile why `/v1/metrics/daily` spikes above 150ms for large workspaces.",
                assistant: """
### Covering Index Optimization

`EXPLAIN QUERY PLAN` showed a full table scan on `events` when filtering by `org_id` + `created_at`.

```sql
CREATE INDEX idx_events_org_created_val
  ON events (org_id, created_at DESC, value);
```

- Verified **p99 latency dropped from 184ms → 19ms** on the 2.4M-row fixture.
""",
                thinking: "First run EXPLAIN QUERY PLAN on the daily metrics query to check whether SQLite is using a temp B-tree for ORDER BY created_at. A covering index on (org_id, created_at, value) should eliminate both the scan and row lookup.",
                tools: ["exec_command", "apply_patch", "exec_command"],
                toolCalls: [
                    ToolCallItem(id: "t103-tc1", name: "exec_command", detail: "sqlite3 analytics.db 'EXPLAIN QUERY PLAN ...'"),
                    ToolCallItem(id: "t103-tc2", name: "apply_patch", detail: "migrations/019_events_covering.sql"),
                    ToolCallItem(id: "t103-tc3", name: "exec_command", detail: "cargo test --release metrics_bench"),
                ]
            )
        ],
        "t104": [
            TranscriptTurn(
                id: "t104-1",
                user: "Add `/privacy` and `/support` pages matching the dark GodTerm aesthetic and verify mobile layout.",
                assistant: "Created `privacy.html` and `support.html`, updated `scripts/build-pages.sh`, and confirmed both render cleanly on iPhone widths. Ready to deploy whenever you approve.",
                tools: ["write_file", "write_file", "edit_file"]
            )
        ],
        "t105": [
            TranscriptTurn(
                id: "t105-1",
                user: "Run the checkout E2E suite against the new idempotency branch.",
                assistant: "Running 24 Playwright tests right now — 18/24 passed so far, 0 failures. I'll summarize once the refund replay tests finish.",
                tools: ["run_command"]
            )
        ],
        "t106": [
            TranscriptTurn(
                id: "t106-1",
                user: "Profile Metal glyph atlas rendering with 6 active panes.",
                assistant: "Steady 120fps with 2.4ms frame budget on M3 Max — zero dropped frames during rapid scroll.",
                tools: ["run_command"]
            )
        ],
        "t107": [
            TranscriptTurn(
                id: "t107-1",
                user: "Can you improve the island lighting and add notes that we are using Looped-Qwen4 depth T=2?",
                assistant: """
### Island Lighting & Looped-Qwen4 T=2 Update

I upgraded the coastal water shader and volumetric fog pass, and documented our local **Looped-Qwen4 (`T=2`)** inference setup.

- **Volumetric rim light** added along the cliff ridge for warmer sunset contrast
- **Paged SSD prefix cache** restored `426k / 502k` tokens in `0.7s`
- **Sustained decode**: `37.0 tok/s` with TurboQuant 4-bit KV cache enabled

```swift
struct LoopedDepthConfig {
    let loopDepth: Int = 2        // 56 effective layers (L12..27 x2)
    let loopCdOmega: Double = 0.15
    let turboQuantKV: Bool = true
}
```

| Metric | T=1 Baseline | T=2 + LoopCD |
| --- | --- | --- |
| Effective Layers | 40 | 56 |
| Decode Speed | 46 tok/s | 37 tok/s |
| LiveCodeBench | +0 pp | +18.3 pp |
""",
                thinking: "First I should inspect `src/scene.ts` and `src/waterShader.glsl` to check the directional light vector and fog density. With Looped-Qwen4 T=2 active, I can also include a clean telemetry note in the README without breaking the production build.",
                tools: ["Read", "Edit", "Bash"],
                toolCalls: [
                    ToolCallItem(id: "tc-1", name: "Read", detail: "src/scene.ts"),
                    ToolCallItem(id: "tc-2", name: "Edit", detail: "src/waterShader.glsl"),
                    ToolCallItem(id: "tc-3", name: "Bash", detail: "npm run build && npm test"),
                ],
                userImages: [
                    GodTermChatImage(
                        path: "/Users/dan/.godterm/assistant/images/island-reference-sunset.jpg",
                        filename: "island-reference-sunset.jpg",
                        sender: "user",
                        timestamp: "2026-12-07T06:15:00Z",
                        caption: "Target warm sunset rim-lighting reference",
                        sizeBytes: 284_100
                    )
                ],
                assistantImages: [
                    GodTermChatImage(
                        path: "/Users/dan/code/local-ai/renders/island-volumetric-t2.png",
                        filename: "island-volumetric-t2.png",
                        sender: "agent",
                        timestamp: "2026-12-07T06:18:30Z",
                        caption: "Updated coastal water shader + volumetric fog pass (Looped-Qwen4 T=2)",
                        sizeBytes: 612_400
                    )
                ]
            )
        ],
        "t108": [
            TranscriptTurn(
                id: "t108-1",
                user: "Build the cockpit HUD shader overlay and verify it in Chrome.",
                assistant: """
### Cockpit HUD Shader Live

Created the procedural reticle and thruster gauges in `src/hud.ts` and verified clean 60fps rendering in Chrome.

```ts
export const hudUniforms = {
  uTime: { value: 0 },
  uGlow: { value: 0.85 },
};
```
""",
                thinking: "Attach the HUD canvas plane in camera space so pitch/roll maneuvers keep the reticle aligned with the forward vector.",
                tools: ["write", "bash"],
                toolCalls: [
                    ToolCallItem(id: "t108-tc1", name: "write", detail: "src/hud.ts"),
                    ToolCallItem(id: "t108-tc2", name: "bash", detail: "npm run preview -- --port 8385"),
                ]
            )
        ],
    ]

    static let initialAssistantMessages: [AssistantMessage] = [
        AssistantMessage(
            id: "a1",
            role: "user",
            text: "Give me a quick status across all active repos.",
            tabName: nil,
            done: true
        ),
        AssistantMessage(
            id: "a2",
            role: "assistant",
            text: "You have **7 active agents** across 5 projects:\n\n• **Checkout API Refactor** (`Claude`) — Waiting for your approval to run `cargo test --workspace`.\n• **iOS Zero-Lag Composer** (`Claude`) — Building Voice Mode & harness rings.\n• **SQLite Query Optimizer** (`Codex`) — Finished! p99 dropped from 184ms to 19ms.\n• **Landing Page Motion Polish** (`Antigravity`) — Ready to deploy `/privacy` and `/support`.",
            tabName: "Cross-Tab Summary",
            done: true
        ),
        AssistantMessage(
            id: "a3",
            role: "user",
            text: "Approve the safe test run on Checkout API and let me know when it passes.",
            tabName: nil,
            done: true
        ),
        AssistantMessage(
            id: "a4",
            role: "assistant",
            text: "You can tap **Approve All Safe** in the Approvals tab anytime — or tap the Voice button below to speak hands-free.",
            tabName: "Checkout API Refactor",
            done: true
        ),
    ]

    static func demoGitView(for tab: GodTermTab) -> GitViewData {
        GitViewData(
            isRepo: true,
            dir: tab.folder,
            branch: tab.gitFacts?.branch ?? "main",
            remote: "origin",
            state: (tab.gitFacts?.unpushed ?? 0) > 0 ? "\(tab.gitFacts?.unpushed ?? 0) ahead" : "up to date",
            ahead: tab.gitFacts?.unpushed ?? 0,
            behind: tab.gitFacts?.behind ?? 0,
            fetched: "just now",
            warnings: [],
            stagedCount: 1,
            unstagedCount: max(0, (tab.gitFacts?.dirty ?? 2) - 1),
            addedLines: 142,
            removedLines: 28,
            files: [
                GitFileChange(id: "f1", path: "src/webhooks/stripe.rs", staged: true, added: 88, removed: 19),
                GitFileChange(id: "f2", path: "migrations/014_webhook_events.sql", staged: false, added: 54, removed: 9),
            ],
            untracked: ["tests/webhook_replay.rs"],
            commits: [
                GitCommitItem(id: "c1", hash: "a4c9f12", subject: "Add idempotency key constraint for Stripe events", author: "You", when: "12m ago", unpushed: true),
                GitCommitItem(id: "c2", hash: "7b2e801", subject: "Refactor ledger credit transaction helpers", author: "You", when: "2h ago", unpushed: false),
            ]
        )
    }

    static func demoTabImages(for tabId: String) -> [GodTermChatImage] {
        [
            GodTermChatImage(
                path: "/Users/dan/.godterm/assistant/images/20261207-012711-wireframe.jpg",
                filename: "20261207-012711-wireframe.jpg",
                sender: "user",
                timestamp: "2026-12-07T05:42:10Z",
                caption: "Earlier layout mockup shared before buffer trimmed",
                sizeBytes: 198_420
            ),
            GodTermChatImage(
                path: "/Users/dan/code/local-ai/renders/latency-benchmark-chart.png",
                filename: "latency-benchmark-chart.png",
                sender: "agent",
                timestamp: "2026-12-07T05:55:04Z",
                caption: "Decode throughput & prefix cache hit rate benchmark",
                sizeBytes: 342_880
            ),
            GodTermChatImage(
                path: "/Users/dan/.godterm/assistant/images/island-reference-sunset.jpg",
                filename: "island-reference-sunset.jpg",
                sender: "user",
                timestamp: "2026-12-07T06:15:00Z",
                caption: "Target warm sunset rim-lighting reference",
                sizeBytes: 284_100
            ),
            GodTermChatImage(
                path: "/Users/dan/code/local-ai/renders/island-volumetric-t2.png",
                filename: "island-volumetric-t2.png",
                sender: "agent",
                timestamp: "2026-12-07T06:18:30Z",
                caption: "Updated coastal water shader + volumetric fog pass (Looped-Qwen4 T=2)",
                sizeBytes: 612_400
            ),
        ]
    }
}

// MARK: - Local MLX Model Manager

struct InstalledLocalModel: Identifiable, Equatable {
    let id: String
    let path: String
    let isSymlink: Bool
    let sizeGb: Double
    let modelType: String
    let maxModelLen: Int?
    let quant: String
    var active: Bool
    let loadedInServer: Bool
    let isChatCapable: Bool
    var downloading: Bool = false

    static func parse(_ d: [String: Any]) -> InstalledLocalModel? {
        guard let id = d["id"] as? String, !id.isEmpty else { return nil }
        return InstalledLocalModel(
            id: id,
            path: d["path"] as? String ?? "",
            isSymlink: d["is_symlink"] as? Bool ?? false,
            sizeGb: d["size_gb"] as? Double ?? 0,
            modelType: d["model_type"] as? String ?? "llm",
            maxModelLen: d["max_model_len"] as? Int,
            quant: d["quant"] as? String ?? "MLX",
            active: d["active"] as? Bool ?? false,
            loadedInServer: d["loaded_in_server"] as? Bool ?? false,
            isChatCapable: d["is_chat_capable"] as? Bool ?? true,
            downloading: d["downloading"] as? Bool ?? false
        )
    }
}

struct CatalogLocalModel: Identifiable, Equatable {
    var id: String { repoId }
    let repoId: String
    let localId: String
    let name: String
    let family: String
    let quant: String
    let estGb: Double
    let minRamGb: Int
    let ramFit: String
    let summary: String
    let tag: String
    let hfUrl: String
    var installed: Bool
    let downloads: Int?
    let likes: Int?
    let gated: Bool

    static func parse(_ d: [String: Any]) -> CatalogLocalModel? {
        guard let repoId = d["repo_id"] as? String, !repoId.isEmpty else { return nil }
        let localId = d["local_id"] as? String ?? (repoId.split(separator: "/").last.map(String.init) ?? repoId)
        return CatalogLocalModel(
            repoId: repoId,
            localId: localId,
            name: d["name"] as? String ?? localId,
            family: d["family"] as? String ?? "MLX",
            quant: d["quant"] as? String ?? "MLX",
            estGb: d["est_gb"] as? Double ?? 0,
            minRamGb: d["min_ram_gb"] as? Int ?? 16,
            ramFit: d["ram_fit"] as? String ?? "great",
            summary: d["summary"] as? String ?? "",
            tag: d["tag"] as? String ?? "",
            hfUrl: d["hf_url"] as? String ?? "https://huggingface.co/\(repoId)",
            installed: d["installed"] as? Bool ?? false,
            downloads: d["downloads"] as? Int,
            likes: d["likes"] as? Int,
            gated: d["gated"] as? Bool ?? false
        )
    }
}

struct LocalModelStats: Identifiable, Equatable {
    var id: String { modelId }
    let modelId: String
    let totalTurns: Int
    let successTurns: Int
    let failedTurns: Int
    let oomAborts: Int
    let throttledEvents: Int
    let successRatePct: Double
    let avgTokPerSec: Double
    let peakTokPerSec: Double
    let totalOutputTokens: Int
    let maxContextTokens: Int
    let avgCacheHitPct: Double
    let lastUsed: String
    let installed: Bool
    let active: Bool

    static func parse(_ d: [String: Any]) -> LocalModelStats? {
        guard let modelId = d["model_id"] as? String, !modelId.isEmpty else { return nil }
        return LocalModelStats(
            modelId: modelId,
            totalTurns: d["total_turns"] as? Int ?? 0,
            successTurns: d["success_turns"] as? Int ?? 0,
            failedTurns: d["failed_turns"] as? Int ?? 0,
            oomAborts: d["oom_aborts"] as? Int ?? 0,
            throttledEvents: d["throttled_events"] as? Int ?? 0,
            successRatePct: d["success_rate_pct"] as? Double ?? 0,
            avgTokPerSec: d["avg_tok_per_sec"] as? Double ?? 0,
            peakTokPerSec: d["peak_tok_per_sec"] as? Double ?? 0,
            totalOutputTokens: d["total_output_tokens"] as? Int ?? 0,
            maxContextTokens: d["max_context_tokens"] as? Int ?? 0,
            avgCacheHitPct: d["avg_cache_hit_pct"] as? Double ?? 0,
            lastUsed: d["last_used"] as? String ?? "",
            installed: d["installed"] as? Bool ?? false,
            active: d["active"] as? Bool ?? false
        )
    }
}

struct LocalModelDownloadJob: Equatable {
    let running: Bool
    let done: Bool
    let ok: Bool
    let repoId: String
    let localId: String
    let stage: String
    let progressPct: Int
    let downloadedBytes: Int64
    let totalBytes: Int64
    let speedMbS: Double
    let etaSecs: Int?
    let filesDone: Int
    let filesTotal: Int
    let resumed: Bool
    let cancelled: Bool
    let needsHfToken: Bool
    let error: String?
    let logs: [String]

    static func parse(_ d: [String: Any]) -> LocalModelDownloadJob {
        LocalModelDownloadJob(
            running: d["running"] as? Bool ?? false,
            done: d["done"] as? Bool ?? false,
            ok: d["ok"] as? Bool ?? false,
            repoId: d["repo_id"] as? String ?? "",
            localId: d["local_id"] as? String ?? "",
            stage: d["stage"] as? String ?? "idle",
            progressPct: d["progress_pct"] as? Int ?? 0,
            downloadedBytes: (d["downloaded_bytes"] as? NSNumber)?.int64Value ?? 0,
            totalBytes: (d["total_bytes"] as? NSNumber)?.int64Value ?? 0,
            speedMbS: d["speed_mb_s"] as? Double ?? 0,
            etaSecs: (d["eta_secs"] as? NSNumber)?.intValue,
            filesDone: d["files_done"] as? Int ?? 0,
            filesTotal: d["files_total"] as? Int ?? 0,
            resumed: d["resumed"] as? Bool ?? false,
            cancelled: d["cancelled"] as? Bool ?? false,
            needsHfToken: d["needs_hf_token"] as? Bool ?? false,
            error: d["error"] as? String,
            logs: d["logs"] as? [String] ?? []
        )
    }
}

struct LocalModelsStatus: Equatable {
    var activeModel: String
    var ramGb: Int
    var omlxRunning: Bool
    var hfTokenConfigured: Bool
    var hfTokenMasked: String?
    var installed: [InstalledLocalModel]
    var curated: [CatalogLocalModel]
    var stats: [LocalModelStats]
    var downloadJob: LocalModelDownloadJob?

    static let demo = LocalModelsStatus(
        activeModel: "Qwen4-35B-A3B-oQ6e-mtp",
        ramGb: 128,
        omlxRunning: true,
        hfTokenConfigured: false,
        hfTokenMasked: nil,
        installed: [
            InstalledLocalModel(id: "Qwen4-35B-A3B-oQ6e-mtp", path: "~/models/omlx/models/Qwen4-35B-A3B-oQ6e-mtp", isSymlink: true, sizeGb: 45.0, modelType: "vlm", maxModelLen: 1_048_576, quant: "oQ6e", active: true, loadedInServer: true, isChatCapable: true),
            InstalledLocalModel(id: "Qwen3.8-Flash-Next-oQ4e-mtp", path: "~/models/omlx/models/Qwen3.8-Flash-Next-oQ4e-mtp", isSymlink: true, sizeGb: 107.0, modelType: "vlm", maxModelLen: 262_144, quant: "oQ4e", active: false, loadedInServer: true, isChatCapable: true),
        ],
        curated: [
            CatalogLocalModel(repoId: "mlx-community/Qwen4-35B-A3B-oQ4e-mtp", localId: "Qwen4-35B-A3B-oQ4e-mtp", name: "Qwen4 35B-A3B (oQ4e MTP)", family: "Qwen4", quant: "oQ4e", estGb: 31.0, minRamGb: 48, ramFit: "great", summary: "#1 downloaded Qwen4 MLX quant · fast 4-bit MTP", tag: "Most Popular", hfUrl: "https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ4e-mtp", installed: false, downloads: 66_400, likes: 167, gated: false),
            CatalogLocalModel(repoId: "dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp", localId: "Qwen4-35B-A3B-Uncensored-oQ4e-mtp", name: "Qwen4 35B-A3B Uncensored (oQ4e)", family: "Qwen4 Uncensored", quant: "oQ4e", estGb: 31.0, minRamGb: 48, ramFit: "great", summary: "MLX counterpart to Qwen4-35B-A3B-Uncensored", tag: "Abliterated", hfUrl: "https://huggingface.co/dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp", installed: false, downloads: 9_200, likes: 19, gated: false),
            CatalogLocalModel(repoId: "lmstudio-community/Qwen3.8-27B-MLX-4bit", localId: "Qwen3.8-27B-MLX-4bit", name: "Qwen3.8 27B (MLX 4-bit)", family: "Qwen3.8", quant: "4-bit", estGb: 16.0, minRamGb: 24, ramFit: "great", summary: "2.29M downloads · top dense 27B MLX coder", tag: "2.3M Downloads", hfUrl: "https://huggingface.co/lmstudio-community/Qwen3.8-27B-MLX-4bit", installed: false, downloads: 2_290_000, likes: 119, gated: false),
        ],
        stats: [
            LocalModelStats(modelId: "Qwen4-35B-A3B-oQ6e-mtp", totalTurns: 1540, successTurns: 1537, failedTurns: 3, oomAborts: 3, throttledEvents: 56, successRatePct: 99.8, avgTokPerSec: 35.5, peakTokPerSec: 65.5, totalOutputTokens: 955_533, maxContextTokens: 739_778, avgCacheHitPct: 99.2, lastUsed: "2026-12-06 22:27:52", installed: true, active: true),
            LocalModelStats(modelId: "Qwen3.8-Flash-Next-oQ4e-mtp", totalTurns: 243, successTurns: 241, failedTurns: 2, oomAborts: 0, throttledEvents: 4, successRatePct: 99.2, avgTokPerSec: 44.1, peakTokPerSec: 68.2, totalOutputTokens: 142_800, maxContextTokens: 210_400, avgCacheHitPct: 97.8, lastUsed: "2026-12-04 18:05:00", installed: true, active: false),
        ],
        downloadJob: nil
    )
}

// MARK: - Universal Interactive CLI Choice / Question Prompts

struct InteractivePromptStep: Identifiable, Equatable {
    var id: String { "\(index)-\(label)" }
    let index: Int
    let label: String
    let checked: Bool
    let isSubmit: Bool
}

struct InteractivePromptOption: Identifiable, Equatable {
    var id: Int { index }
    let index: Int
    let number: Int?
    let label: String
    let description: String
    let checked: Bool
    let selected: Bool
    let isFreeText: Bool
    let isSubmit: Bool
    let recommended: Bool
    let hotkey: String?
}

struct InteractivePromptData: Equatable {
    let kind: String
    let title: String
    let question: String
    let detail: String
    let multiSelect: Bool
    let selected: Int
    let steps: [InteractivePromptStep]
    let options: [InteractivePromptOption]
    let canCancel: Bool
    let canSubmit: Bool
    let hasTabs: Bool
    let submitLabel: String
    let footerHint: String

    var badgeLabel: String {
        switch kind {
        case "multi_select": return "Multi-Select"
        case "permission": return "Permission"
        case "plan": return "Plan Review"
        case "trust": return "Workspace Trust"
        case "bypass": return "Confirm Mode"
        default: return "Question"
        }
    }

    static func parse(_ raw: [String: Any]) -> InteractivePromptData? {
        guard let rawOpts = raw["options"] as? [[String: Any]], rawOpts.count >= 2 else { return nil }
        let options: [InteractivePromptOption] = rawOpts.enumerated().compactMap { i, o in
            guard let lbl = o["label"] as? String, !lbl.isEmpty else { return nil }
            return InteractivePromptOption(
                index: (o["index"] as? NSNumber)?.intValue ?? i,
                number: (o["number"] as? NSNumber)?.intValue,
                label: lbl,
                description: o["description"] as? String ?? "",
                checked: o["checked"] as? Bool ?? false,
                selected: o["selected"] as? Bool ?? false,
                isFreeText: o["is_free_text"] as? Bool ?? false,
                isSubmit: o["is_submit"] as? Bool ?? false,
                recommended: o["recommended"] as? Bool ?? false,
                hotkey: o["hotkey"] as? String
            )
        }
        guard options.count >= 2 else { return nil }

        let steps: [InteractivePromptStep] = (raw["steps"] as? [[String: Any]] ?? []).enumerated().compactMap { i, s in
            guard let lbl = s["label"] as? String, !lbl.isEmpty else { return nil }
            return InteractivePromptStep(
                index: i,
                label: lbl,
                checked: s["checked"] as? Bool ?? false,
                isSubmit: s["is_submit"] as? Bool ?? false
            )
        }

        return InteractivePromptData(
            kind: raw["kind"] as? String ?? "question",
            title: raw["title"] as? String ?? "",
            question: (raw["question"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "Choose an option",
            detail: raw["detail"] as? String ?? "",
            multiSelect: raw["multi_select"] as? Bool ?? false,
            selected: (raw["selected"] as? NSNumber)?.intValue ?? 0,
            steps: steps,
            options: options,
            canCancel: raw["can_cancel"] as? Bool ?? true,
            canSubmit: raw["can_submit"] as? Bool ?? false,
            hasTabs: raw["has_tabs"] as? Bool ?? !steps.isEmpty,
            submitLabel: raw["submit_label"] as? String ?? "",
            footerHint: raw["footer_hint"] as? String ?? ""
        )
    }

    /// Lightweight client-side fallback parser so older servers sending only `screen_tail`
    /// still render tappable native multiple-choice / multi-select cards on iOS.
    static func fallbackParse(screenTail: String) -> InteractivePromptData? {
        let lines = screenTail
            .replacingOccurrences(of: "\r\n", with: "\n")
            .components(separatedBy: "\n")
            .map { $0.trimmingCharacters(in: CharacterSet(charactersIn: "│")) }
        guard lines.count >= 2 else { return nil }

        let pointers: [Character] = ["❯", "›", ">", "▶", "→"]
        func stripPointer(_ s: String) -> String? {
            let t = s.trimmingCharacters(in: .whitespaces)
            guard let first = t.first, pointers.contains(first) else { return nil }
            let rest = String(t.dropFirst())
            guard rest.first?.isWhitespace == true else { return nil }
            return rest.trimmingCharacters(in: .whitespaces)
        }
        func parseCheckbox(_ s: String) -> (Bool, String)? {
            for (pat, chk) in [
                ("[ ]", false), ("[x]", true), ("[X]", true), ("[×]", true),
                ("[✓]", true), ("[✔]", true), ("☐", false), ("□", false),
                ("☒", true), ("☑", true), ("■", true),
            ] {
                if s.hasPrefix(pat) {
                    let r = String(s.dropFirst(pat.count)).trimmingCharacters(in: .whitespaces)
                    return (chk, r)
                }
            }
            return nil
        }
        func parseNumber(_ s: String) -> (Int, String)? {
            let digits = s.prefix { $0.isNumber }
            guard !digits.isEmpty, digits.count <= 2, let n = Int(digits) else { return nil }
            let after = s.dropFirst(digits.count)
            guard after.hasPrefix(". ") || after.hasPrefix(") ") else { return nil }
            return (n, String(after.dropFirst(2)).trimmingCharacters(in: .whitespaces))
        }

        // Find last pointer line that begins a numbered or checkbox option
        var selLineIdx: Int? = nil
        for i in stride(from: lines.count - 1, through: 0, by: -1) {
            if let rest = stripPointer(lines[i]) {
                if parseNumber(rest) != nil || parseCheckbox(rest) != nil {
                    selLineIdx = i
                    break
                }
            }
        }
        guard let anchor = selLineIdx else { return nil }
        let ptrCol = lines[anchor].prefix { $0 == " " }.count
        let textCol = ptrCol + 2

        struct RawItem {
            var lineIdx: Int
            var number: Int?
            var label: String
            var desc: String
            var hasCheckbox: Bool
            var checked: Bool
            var selected: Bool
        }

        func parseOpt(_ line: String, lineIdx: Int) -> RawItem? {
            let lead = line.prefix { $0 == " " }.count
            let sel: Bool
            var rest: String
            if let r = stripPointer(line) {
                guard abs(lead - ptrCol) <= 2 else { return nil }
                sel = true
                rest = r
            } else {
                guard abs(lead - textCol) <= 2 else { return nil }
                sel = false
                rest = line.trimmingCharacters(in: .whitespaces)
            }
            var num: Int? = nil
            var hasChk = false
            var chk = false
            if let (c, r) = parseCheckbox(rest) {
                hasChk = true; chk = c; rest = r
            }
            if let (n, r) = parseNumber(rest) {
                num = n; rest = r
                if !hasChk, let (c, r2) = parseCheckbox(rest) {
                    hasChk = true; chk = c; rest = r2
                }
            }
            guard !rest.isEmpty, num != nil || hasChk else { return nil }
            return RawItem(lineIdx: lineIdx, number: num, label: rest, desc: "", hasCheckbox: hasChk, checked: chk, selected: sel)
        }

        guard let first = parseOpt(lines[anchor], lineIdx: anchor) else { return nil }
        var items: [RawItem] = [first]

        // Scan upwards
        var idx = anchor - 1
        var pendingDesc: [String] = []
        while idx >= 0 {
            let trimmed = lines[idx].trimmingCharacters(in: .whitespaces)
            if trimmed.isEmpty || trimmed.allSatisfy({ "─━╌-═".contains($0) }) { break }
            if var opt = parseOpt(lines[idx], lineIdx: idx) {
                if !pendingDesc.isEmpty {
                    opt.desc = pendingDesc.reversed().joined(separator: " ")
                    pendingDesc.removeAll()
                }
                items.insert(opt, at: 0)
            } else if lines[idx].prefix(while: { $0 == " " }).count > textCol + 1 {
                pendingDesc.append(trimmed)
            } else {
                break
            }
            idx -= 1
        }

        // Scan downwards
        idx = anchor + 1
        while idx < lines.count {
            let trimmed = lines[idx].trimmingCharacters(in: .whitespaces)
            if trimmed.isEmpty { break }
            if trimmed.lowercased().contains("enter to select") || trimmed.lowercased().contains("esc to cancel") { break }
            if trimmed.allSatisfy({ "─━╌-═".contains($0) }) { idx += 1; continue }
            if let opt = parseOpt(lines[idx], lineIdx: idx) {
                items.append(opt)
            } else if ["next", "submit", "submit answers", "review"].contains(trimmed.lowercased()) {
                items.append(RawItem(lineIdx: idx, number: nil, label: trimmed, desc: "", hasCheckbox: false, checked: false, selected: false))
            } else if lines[idx].prefix(while: { $0 == " " }).count > textCol {
                if !items.isEmpty {
                    let prev = items[items.count - 1].desc
                    items[items.count - 1].desc = prev.isEmpty ? trimmed : "\(prev) \(trimmed)"
                }
            } else {
                break
            }
            idx += 1
        }

        guard items.count >= 2 else { return nil }
        let firstLine = items[0].lineIdx
        var steps: [InteractivePromptStep] = []
        var qLines: [String] = []
        for k in max(0, firstLine - 10)..<firstLine {
            let t = lines[k].trimmingCharacters(in: .whitespaces)
            if t.isEmpty || t.allSatisfy({ "─━╌-═".contains($0) }) { continue }
            if t.contains("←") || t.contains("→") {
                let inner = t.trimmingCharacters(in: CharacterSet(charactersIn: "←→ "))
                let parts = inner.components(separatedBy: "  ").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                for (si, part) in parts.enumerated() {
                    let checked = part.hasPrefix("✓") || part.hasPrefix("✔") || part.hasPrefix("☑")
                    let clean = part.trimmingCharacters(in: CharacterSet(charactersIn: "□☐☑■✓✔ "))
                    if !clean.isEmpty {
                        steps.append(InteractivePromptStep(index: si, label: clean, checked: checked, isSubmit: clean.lowercased() == "submit"))
                    }
                }
            } else {
                qLines.append(t)
            }
        }

        let multi = items.contains { $0.hasCheckbox }
        let selIdx = items.firstIndex(where: { $0.selected }) ?? 0
        let builtOpts: [InteractivePromptOption] = items.enumerated().map { i, it in
            let low = it.label.lowercased()
            let free = low.hasPrefix("type something") || low == "other" || low.hasPrefix("other ") || low.hasPrefix("chat about this")
            let rec = low.contains("(recommended)")
            let cleanLabel = it.label.replacingOccurrences(of: "(Recommended)", with: "").trimmingCharacters(in: .whitespaces)
            let isSub = ["next", "submit", "submit answers", "review"].contains(low)
            return InteractivePromptOption(
                index: i,
                number: it.number,
                label: cleanLabel.isEmpty ? it.label : cleanLabel,
                description: it.desc,
                checked: it.checked,
                selected: it.selected,
                isFreeText: free,
                isSubmit: isSub,
                recommended: rec,
                hotkey: nil
            )
        }

        let subLbl = builtOpts.first(where: \.isSubmit)?.label ?? (!steps.isEmpty ? "Next" : "Submit")
        return InteractivePromptData(
            kind: multi ? "multi_select" : "question",
            title: "",
            question: qLines.last ?? "Choose an option",
            detail: "",
            multiSelect: multi,
            selected: selIdx,
            steps: steps,
            options: builtOpts,
            canCancel: true,
            canSubmit: multi || !steps.isEmpty || builtOpts.contains(where: \.isSubmit),
            hasTabs: !steps.isEmpty,
            submitLabel: subLbl,
            footerHint: ""
        )
    }
}
