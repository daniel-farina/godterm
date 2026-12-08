import XCTest
@testable import GodTerm

final class GodTermTests: XCTestCase {
    func testMarkdownParserHandlesAllRichBlocks() {
        let md = """
        ### Island Update

        Updated lighting on **Qwen4 T=2**.

        - First bullet
        - Second bullet

        1. Build shaders
        2. Run tests

        > Local MLX zero egress

        ---

        ```swift
        let depth = 2
        print(depth)
        ```

        | Mode | Speed |
        | --- | --- |
        | T=1 | 46 tok/s |
        | T=2 | 37 tok/s |
        """

        let blocks = MarkdownParser.parse(md)
        XCTAssertEqual(blocks.count, 8)

        if case .heading(_, let level, let title) = blocks[0] {
            XCTAssertEqual(level, 3)
            XCTAssertEqual(title, "Island Update")
        } else {
            XCTFail("Expected heading block at index 0")
        }

        if case .paragraph(_, let p) = blocks[1] {
            XCTAssertTrue(p.contains("Qwen4 T=2"))
        } else {
            XCTFail("Expected paragraph block at index 1")
        }

        if case .bulletList(_, let items) = blocks[2] {
            XCTAssertEqual(items.map(\.text), ["First bullet", "Second bullet"])
        } else {
            XCTFail("Expected bulletList block at index 2")
        }

        if case .orderedList(_, let items) = blocks[3] {
            XCTAssertEqual(items.count, 2)
            XCTAssertEqual(items[0].number, 1)
            XCTAssertEqual(items[1].text, "Run tests")
        } else {
            XCTFail("Expected orderedList block at index 3")
        }

        if case .quote(_, let q) = blocks[4] {
            XCTAssertEqual(q, "Local MLX zero egress")
        } else {
            XCTFail("Expected quote block at index 4")
        }

        if case .divider = blocks[5] {
            // ok
        } else {
            XCTFail("Expected divider block at index 5")
        }

        if case .code(_, let lang, let code) = blocks[6] {
            XCTAssertEqual(lang, "swift")
            XCTAssertTrue(code.contains("let depth = 2"))
        } else {
            XCTFail("Expected code block at index 6")
        }

        if case .table(_, let headers, let rows) = blocks[7] {
            XCTAssertEqual(headers, ["Mode", "Speed"])
            XCTAssertEqual(rows.count, 2)
            XCTAssertEqual(rows[1], ["T=2", "37 tok/s"])
        } else {
            XCTFail("Expected table block at index 7")
        }
    }

    func testOmlxLiveActivityParsingAndPrefillProgress() {
        let dict: [String: Any] = [
            "phase": "prefilling",
            "total_tokens": 502_339,
            "cached_tokens": 425_984,
            "suffix_tokens": 76_355,
            "prefill_done": 425_984,
            "prefill_target": 502_339,
            "throttled": true,
            "memory_gb": 88.4,
            "summary": "Prefilling 426k / 502k tokens (76k left) · RAM throttled",
        ]

        let act = OmlxLiveActivity.parse(dict)
        XCTAssertNotNil(act)
        XCTAssertTrue(act?.isPrefilling == true)
        XCTAssertTrue(act?.throttled == true)
        XCTAssertEqual(act?.memoryGb, 88.4)
        let progress = act?.prefillProgress ?? 0
        XCTAssertGreaterThan(progress, 0.84)
        XCTAssertLessThan(progress, 0.86)
    }

    func testQwen4OptionsLoopBadges() {
        var opts = Qwen4OptionsStatus.demo
        XCTAssertEqual(opts.loopBadge, "T=2+CD")

        opts.loopCdOmega = 0.0
        XCTAssertEqual(opts.loopBadge, "T=2")

        opts.restartNeeded = true
        XCTAssertEqual(opts.loopBadge, "Reload oMLX")

        opts.restartNeeded = false
        opts.loopDepth = 1
        opts.activeLoopDepth = 1
        XCTAssertEqual(opts.loopBadge, "T=1")
    }

    func testWorking15mWindowExcludesStaleAndMissingActiveAt() {
        let now = Date().timeIntervalSince1970
        let secs15m = WorkingTimeframe.m15.windowSeconds(customValue: 2, customUnit: .hours)
        XCTAssertEqual(secs15m, 900)

        let recentTab = DemoDataset.initialTabs.first(where: { $0.id == "t107" })!
        let staleTab = DemoDataset.initialTabs.first(where: { $0.id == "t106" })!

        XCTAssertTrue(recentTab.isWorking)
        XCTAssertFalse(staleTab.isWorking)
        XCTAssertGreaterThan(now - staleTab.activeAt, secs15m)
    }

    func testToolCallItemDisplayText() {
        let withDetail = ToolCallItem(id: "1", name: "Read", detail: "src/scene.ts")
        XCTAssertEqual(withDetail.displayText, "Read  src/scene.ts")

        let noDetail = ToolCallItem(id: "2", name: "Status", detail: nil)
        XCTAssertEqual(noDetail.displayText, "Status")
    }

    @MainActor
    func testMarkdownCacheAndTranscriptMemoryTrimming() {
        MarkdownParser.clearCache()
        let md = "### Cached Heading\n\n```swift\nlet x = 1\n```"
        let first = MarkdownParser.parseCached(md)
        let second = MarkdownParser.parseCached(md)
        XCTAssertEqual(first, second)
        XCTAssertEqual(first.count, 2)

        let client = GodTermClient()
        let turns = (0..<12).map { i in
            TranscriptTurn(id: "t1-\(i)", user: "u\(i)", assistant: "a\(i)")
        }
        client.transcripts["t1"] = turns
        client.transcripts["t2"] = turns
        client.transcripts["t3"] = turns
        client.transcripts["t4"] = turns

        client.trimTranscriptMemory(keepingActive: "t4", maxCachedTabs: 2, maxInactiveTurns: 4)
        XCTAssertEqual(client.transcripts["t4"]?.count, 12)
        // Inactive tabs beyond LRU cap or >4 turns are evicted/trimmed
        XCTAssertLessThanOrEqual(client.transcripts.count, 2)
        for (k, v) in client.transcripts where k != "t4" {
            XCTAssertLessThanOrEqual(v.count, 4)
        }

        // iPad Split View regression: old workspace onDisappear with keepingActive: nil
        // must never evict the newly active workspace tab tracked in activeWorkspaceTabId.
        client.transcripts["t5"] = turns
        client.activeWorkspaceTabId = "t5"
        client.trimTranscriptMemory(keepingActive: nil, maxCachedTabs: 2, maxInactiveTurns: 4)
        XCTAssertEqual(client.transcripts["t5"]?.count, 12)
    }

    func testHarnessModelCatalogCoversAllMajorHarnesses() {
        XCTAssertGreaterThanOrEqual(HarnessModelCatalog.options(for: "claude").count, 3)
        XCTAssertGreaterThanOrEqual(HarnessModelCatalog.options(for: "codex").count, 3)
        XCTAssertGreaterThanOrEqual(HarnessModelCatalog.options(for: "grok").count, 3)
        XCTAssertGreaterThanOrEqual(HarnessModelCatalog.options(for: "antigravity").count, 3)
        XCTAssertGreaterThanOrEqual(HarnessModelCatalog.options(for: "opencode").count, 2)
    }

    func testUnifiedDiffLineClassification() {
        XCTAssertEqual(DiffLineKind.classify("diff --git a/foo.rs b/foo.rs"), .fileHeader)
        XCTAssertEqual(DiffLineKind.classify("--- a/foo.rs"), .fileHeader)
        XCTAssertEqual(DiffLineKind.classify("+++ b/foo.rs"), .fileHeader)
        XCTAssertEqual(DiffLineKind.classify("@@ -10,4 +10,8 @@ fn main()"), .hunk)
        XCTAssertEqual(DiffLineKind.classify("+    let x = 42;"), .added)
        XCTAssertEqual(DiffLineKind.classify("-    let x = 0;"), .removed)
        XCTAssertEqual(DiffLineKind.classify("     Ok(())"), .context)
    }

    func testTabModelDuplicateAndAccountHelpers() {
        let tab = DemoDataset.initialTabs.first(where: { $0.id == "t101" })!
        XCTAssertEqual(tab.defaultDuplicateName, "Checkout API Refactor (copy)")
        XCTAssertTrue(tab.hasSessionId)
        XCTAssertEqual(tab.trimmedSessionId, "sess-demo-101")
        XCTAssertEqual(tab.shortSessionId, "sess-demo-10…")

        let noSessionTab = GodTermTab(
            uid: 200,
            id: "t200",
            name: "   ",
            folder: "~/code/app",
            accountNumber: 1,
            accountLabel: "Claude Pro",
            harness: "claude",
            state: "ready",
            label: "ready",
            busy: false,
            pinned: false,
            running: true,
            activeAt: 0,
            preview: "",
            model: "",
            gitFacts: nil,
            sessionId: "   "
        )
        XCTAssertEqual(noSessionTab.defaultDuplicateName, "Session (copy)")
        XCTAssertFalse(noSessionTab.hasSessionId)
        XCTAssertNil(noSessionTab.shortSessionId)

        let accounts = DemoDataset.accounts + [
            GodTermAccount(
                id: "acc-7", accountNumber: 7, label: "Claude Secondary", harness: "claude",
                email: "alt@studio.local", available: true, loggedIn: true, tabsCount: 0,
                recommended: false, pct5hLeft: 95, pct7dLeft: 90
            ),
            GodTermAccount(
                id: "acc-8", accountNumber: 8, label: "Claude Exhausted", harness: "claude",
                email: "out@studio.local", available: false, loggedIn: true, tabsCount: 0,
                recommended: false, pct5hLeft: 0, pct7dLeft: 0
            ),
        ]

        XCTAssertEqual(tab.sameAccount(in: accounts)?.accountNumber, 1)
        let others = tab.otherUsableAccounts(from: accounts)
        XCTAssertFalse(others.contains(where: { $0.accountNumber == 1 }))
        XCTAssertFalse(others.contains(where: { $0.accountNumber == 8 }))
        // Same harness usable account should sort before cross-provider accounts
        XCTAssertEqual(others.first?.accountNumber, 7)
    }

    func testTabActionPayloadBuildersMatchControlSchema() {
        let pinnedTab = DemoDataset.initialTabs.first(where: { $0.id == "t101" })!
        let unpinnedTab = DemoDataset.initialTabs.first(where: { $0.id == "t103" })!

        let renameArgs = GodTermClient.renameTabArgs(tab: pinnedTab, name: "  New Title  ")
        XCTAssertEqual(renameArgs["tab"] as? String, "t101")
        XCTAssertEqual(renameArgs["name"] as? String, "New Title")

        let unpinSpec = GodTermClient.pinTabToolAndArgs(tab: pinnedTab)
        XCTAssertEqual(unpinSpec.tool, "unpin_tab")
        XCTAssertEqual(unpinSpec.args["tab"] as? String, "t101")

        let pinSpec = GodTermClient.pinTabToolAndArgs(tab: unpinnedTab)
        XCTAssertEqual(pinSpec.tool, "pin_tab")
        XCTAssertEqual(pinSpec.args["tab"] as? String, "t103")

        let dupSame = GodTermClient.duplicateTabArgs(tab: pinnedTab, toAccount: 1, name: "Checkout API Refactor (copy)")
        XCTAssertEqual(dupSame["tab"] as? String, "t101")
        XCTAssertEqual(dupSame["to"] as? Int, 1)
        XCTAssertEqual(dupSame["name"] as? String, "Checkout API Refactor (copy)")

        let dupBlankName = GodTermClient.duplicateTabArgs(tab: pinnedTab, toAccount: 2, name: "   ")
        XCTAssertEqual(dupBlankName["tab"] as? String, "t101")
        XCTAssertEqual(dupBlankName["to"] as? Int, 2)
        XCTAssertNil(dupBlankName["name"])

        let moveArgs = GodTermClient.moveTabArgs(tab: pinnedTab, toAccount: 2)
        XCTAssertEqual(moveArgs["tab"] as? String, "t101")
        XCTAssertEqual(moveArgs["to"] as? Int, 2)
        XCTAssertNil(moveArgs["copy"])

        let moveCopyArgs = GodTermClient.moveTabArgs(tab: pinnedTab, toAccount: 2, copy: true, name: "Forked")
        XCTAssertEqual(moveCopyArgs["copy"] as? Bool, true)
        XCTAssertEqual(moveCopyArgs["name"] as? String, "Forked")

        let reloadArgs = GodTermClient.reloadTabArgs(tab: pinnedTab)
        XCTAssertEqual(reloadArgs["id"] as? String, "t101")
        XCTAssertNil(reloadArgs["tab"])

        let reopenArgs = GodTermClient.reopenTabArgs(tab: pinnedTab, name: "Restored")
        XCTAssertEqual(reopenArgs["id"] as? String, "t101")
        XCTAssertEqual(reopenArgs["name"] as? String, "Restored")

        let escArgs = GodTermClient.pressKeyArgs(tab: pinnedTab, key: "escape")
        XCTAssertEqual(escArgs["tab"] as? String, "t101")
        XCTAssertEqual(escArgs["key"] as? String, "escape")

        let ctrlCArgs = GodTermClient.pressKeyArgs(tab: pinnedTab, key: "ctrl_c")
        XCTAssertEqual(ctrlCArgs["tab"] as? String, "t101")
        XCTAssertEqual(ctrlCArgs["key"] as? String, "ctrl_c")
    }

    func testExtractResultTabIdVariants() {
        XCTAssertEqual(GodTermClient.extractResultTabId(from: ["tab": "t201"]), "t201")
        XCTAssertEqual(GodTermClient.extractResultTabId(from: ["new_tab": "t202"]), "t202")
        XCTAssertEqual(GodTermClient.extractResultTabId(from: ["moved": [["from": "t101", "now": "t203"]]]), "t203")
        XCTAssertEqual(GodTermClient.extractResultTabId(from: ["result": ["tab_id": "t204"]]), "t204")
        XCTAssertEqual(GodTermClient.extractResultTabId(from: ["tab": 205]), "t205")
        XCTAssertNil(GodTermClient.extractResultTabId(from: ["ok": true]))
    }

    @MainActor
    func testDemoModeTabActionsDuplicateMovePinRenameReloadPressKey() async {
        let client = GodTermClient()
        client.startDemoMode()

        let orig = client.tabs.first(where: { $0.id == "t101" })!
        let initialCount = client.tabs.count

        // Duplicate onto same account with custom name
        let dupSameId = await client.duplicateTab(orig, toAccount: orig.accountNumber, name: "Checkout Copy")
        XCTAssertNotNil(dupSameId)
        XCTAssertEqual(client.tabs.count, initialCount + 1)
        let dupSameTab = client.tabs.first(where: { $0.id == dupSameId })
        XCTAssertEqual(dupSameTab?.name, "Checkout Copy")
        XCTAssertEqual(dupSameTab?.accountNumber, orig.accountNumber)
        XCTAssertEqual(dupSameTab?.folder, orig.folder)

        // Duplicate onto a different account
        let dupOtherId = await client.duplicateTab(orig, toAccount: 2, name: nil)
        XCTAssertNotNil(dupOtherId)
        let dupOtherTab = client.tabs.first(where: { $0.id == dupOtherId })
        XCTAssertEqual(dupOtherTab?.name, orig.defaultDuplicateName)
        XCTAssertEqual(dupOtherTab?.accountNumber, 2)
        XCTAssertEqual(dupOtherTab?.harness, "codex")

        // Move tab to account 3
        let moveRes = await client.moveTab(dupOtherTab!, toAccount: 3)
        XCTAssertTrue(moveRes.ok)
        let movedTab = client.tabs.first(where: { $0.id == dupOtherId })
        XCTAssertEqual(movedTab?.accountNumber, 3)
        XCTAssertEqual(movedTab?.harness, "antigravity")

        // Pin toggle & rename
        await client.togglePin(tab: movedTab!)
        XCTAssertEqual(client.tabs.first(where: { $0.id == dupOtherId })?.pinned, true)

        await client.renameTab(movedTab!, to: "Moved & Renamed")
        XCTAssertEqual(client.tabs.first(where: { $0.id == dupOtherId })?.name, "Moved & Renamed")

        // Press Ctrl-C on working tab
        let workingTab = client.tabs.first(where: { $0.id == "t102" })!
        XCTAssertTrue(workingTab.isWorking)
        let keyOk = await client.pressKey("ctrl_c", in: workingTab)
        XCTAssertTrue(keyOk)
        XCTAssertEqual(client.tabs.first(where: { $0.id == "t102" })?.isWorking, false)

        // Reload & reopen
        let reloadOk = await client.reloadTab(orig)
        XCTAssertTrue(reloadOk)
        let reopenedId = await client.reopenTab(orig)
        XCTAssertEqual(reopenedId, orig.id)
    }

    func testAuthDetectorCatchesExpiredMessagesAndIgnoresNormalChat() {
        XCTAssertNotNil(GodTermAuthDetector.detectExpiredMessage(in: "Login reached its time limit · Please run /login"))
        XCTAssertNotNil(GodTermAuthDetector.detectExpiredMessage(in: "OAuth token has expired. Please authenticate again."))
        XCTAssertNotNil(GodTermAuthDetector.detectExpiredMessage(in: "API Error 401: Invalid bearer token"))
        XCTAssertNotNil(GodTermAuthDetector.detectExpiredMessage(in: "{\"type\":\"authentication_error\"}"))
        XCTAssertNotNil(GodTermAuthDetector.detectExpiredMessage(in: "Invalid authentication credentials provided"))
        XCTAssertNotNil(GodTermAuthDetector.detectExpiredMessage(in: "Your session expired, please login again."))
        XCTAssertNotNil(GodTermAuthDetector.detectExpiredMessage(in: "Please run /login to reconnect."))

        // Normal coding chat must NOT trigger false positives
        XCTAssertNil(GodTermAuthDetector.detectExpiredMessage(in: "Updated Stripe webhook handler and ran cargo test."))
        XCTAssertNil(GodTermAuthDetector.detectExpiredMessage(in: "Added login form validation to SignInView.swift"))
        XCTAssertNil(GodTermAuthDetector.detectExpiredMessage(in: "Session history restored cleanly."))
        XCTAssertNil(GodTermAuthDetector.detectExpiredMessage(in: "   "))
    }

    func testAccountDisplayTitleAndOptionalNickname() {
        // Default / auto-generated label with email -> email is primary, no duplicate subtitle
        let autoWithEmail = GodTermAccount(
            id: "acc-1", accountNumber: 1, label: "Account 1", harness: "claude",
            email: "dan@example.com", available: true, loggedIn: true, tabsCount: 1,
            recommended: true, pct5hLeft: 80, pct7dLeft: 70
        )
        XCTAssertTrue(autoWithEmail.isDefaultLabel)
        XCTAssertNil(autoWithEmail.customNickname)
        XCTAssertEqual(autoWithEmail.displayTitle, "dan@example.com")
        XCTAssertNil(autoWithEmail.displaySubtitle)

        // Custom nickname with email -> nickname is primary, email is subtitle
        let customWithEmail = GodTermAccount(
            id: "acc-2", accountNumber: 2, label: "Work", harness: "claude",
            email: "dan@example.com", available: true, loggedIn: true, tabsCount: 2,
            recommended: false, pct5hLeft: 60, pct7dLeft: 50
        )
        XCTAssertFalse(customWithEmail.isDefaultLabel)
        XCTAssertEqual(customWithEmail.customNickname, "Work")
        XCTAssertEqual(customWithEmail.displayTitle, "Work")
        XCTAssertEqual(customWithEmail.displaySubtitle, "dan@example.com")

        // Default label with NO email -> falls back to label
        let autoNoEmail = GodTermAccount(
            id: "acc-3", accountNumber: 3, label: "Account 1", harness: "claude",
            email: "", available: true, loggedIn: true, tabsCount: 0,
            recommended: false, pct5hLeft: nil, pct7dLeft: nil
        )
        XCTAssertEqual(autoNoEmail.displayTitle, "Account 1")
        XCTAssertNil(autoNoEmail.displaySubtitle)

        // Verify auto-generated pattern coverage
        for auto in ["Account 1", "Account 2", "Main", "Claude", "Claude 2", "Codex", "Antigravity 1", "account-1", "default"] {
            XCTAssertTrue(GodTermAccount.isAutoGeneratedLabel(auto), "Expected auto-generated: \(auto)")
        }
        for custom in ["Work", "Claude Pro", "Codex Team", "Personal Mac", "Studio"] {
            XCTAssertFalse(GodTermAccount.isAutoGeneratedLabel(custom), "Expected custom nickname: \(custom)")
        }

        // Tab helper resolves displayTitle via matching account
        let tab = GodTermTab(
            uid: 301, id: "t301", name: "API", folder: "~/code", accountNumber: 1,
            accountLabel: "Account 1", harness: "claude", state: "ready", label: "ready",
            busy: false, pinned: false, running: true, activeAt: 0, preview: "",
            model: "", gitFacts: nil
        )
        XCTAssertEqual(tab.displayAccountName(using: [autoWithEmail, customWithEmail]), "dan@example.com")
    }

    @MainActor
    func testClientReloginAndAuthExpiredStateTransitions() async {
        let client = GodTermClient()
        client.startDemoAuthExpiredMode()

        let expiredTab = client.tabs.first(where: { $0.id == "t101" })!
        let initialStatus = client.isAuthExpired(for: expiredTab)
        XCTAssertTrue(initialStatus.expired)
        XCTAssertTrue(initialStatus.message.localizedCaseInsensitiveContains("time limit"))

        // Start re-login flow in demo mode
        let startRes = await client.startAccountRelogin(accountNumber: 1)
        XCTAssertTrue(startRes.ok)
        let activeFlow = client.accounts.first(where: { $0.accountNumber == 1 })?.authFlow
        XCTAssertNotNil(activeFlow)
        XCTAssertEqual(activeFlow?.stage, "code")
        XCTAssertNotNil(activeFlow?.url)
        XCTAssertTrue(activeFlow?.wantsCode == true)

        // Submit sign-in code -> completes flow and clears auth-expired banner
        let codeRes = await client.submitAccountLoginCode(accountNumber: 1, code: "DEMO-CODE-999")
        XCTAssertTrue(codeRes.ok)
        let refreshedAcc = client.accounts.first(where: { $0.accountNumber == 1 })!
        XCTAssertEqual(refreshedAcc.authFlow?.stage, "done")
        XCTAssertEqual(refreshedAcc.loginState, "logged_in")
        XCTAssertFalse(refreshedAcc.authExpired)
        XCTAssertTrue(refreshedAcc.loggedIn)

        let refreshedTab = client.tabs.first(where: { $0.id == "t101" })!
        XCTAssertFalse(client.isAuthExpired(for: refreshedTab).expired)

        // Client-side transcript fallback works even when backend flags are false (older Mac server)
        let fallbackTab = client.tabs.first(where: { $0.id == "t103" })!
        XCTAssertFalse(client.isAuthExpired(for: fallbackTab).expired)
        let expiredTurns = [
            TranscriptTurn(id: "t103-99", user: "continue", assistant: "Login reached its time limit · Please run /login")
        ]
        let fallbackCheck = client.isAuthExpired(for: fallbackTab, turns: expiredTurns)
        XCTAssertTrue(fallbackCheck.expired)
        XCTAssertEqual(fallbackCheck.message, "Login reached its time limit")

        // Verify accounts_view WebSocket payload parsing
        client.applyAccountsView([
            "accounts": [
                [
                    "account": 1,
                    "label": "Account 1",
                    "harness": "claude",
                    "email": "dan@studio.dev",
                    "state": "expired",
                    "is_default_label": true,
                    "flow": [
                        "kind": "login",
                        "stage": "sign_in",
                        "url": "https://claude.ai/login",
                        "open_on_mac": true,
                        "wants_code": false,
                    ],
                ]
            ]
        ])
        let parsedAcc = client.accounts.first(where: { $0.accountNumber == 1 })!
        XCTAssertEqual(parsedAcc.displayTitle, "dan@studio.dev")
        XCTAssertNil(parsedAcc.displaySubtitle)
        XCTAssertEqual(parsedAcc.loginState, "expired")
        XCTAssertTrue(parsedAcc.authExpired)
        XCTAssertEqual(parsedAcc.authFlow?.stage, "sign_in")
        XCTAssertEqual(parsedAcc.authFlow?.url, "https://claude.ai/login")
        XCTAssertTrue(parsedAcc.authFlow?.openOnMac == true)
    }

    func testImageExtractorParsesLocalPathsMarkdownAndFileURIsAndSkipsRemote() {
        let sample = """
        Check out /Users/dan/.godterm/assistant/images/20261207-012711-7.jpg.
        Also see ![chart](/tmp/renders/perf_chart.png) and ![shot](file:///Users/dan/My%20Shots/ui.webp).
        Quoted path: "/Users/dan/Screen Shot 1.jpeg" and Windows C:\\Users\\dan\\diagram.gif.
        Skip remote https://example.com/banner.png and http://cdn.test/logo.jpg and //cdn.test/a.png.
        Skip non-image /Users/dan/code/main.rs and /tmp/notes.txt and /tmp/fake.png.bak.
        Duplicate mention: /tmp/renders/perf_chart.png
        """

        let paths = GodTermImageExtractor.extractPaths(from: sample)
        XCTAssertEqual(paths, [
            "/Users/dan/.godterm/assistant/images/20261207-012711-7.jpg",
            "/tmp/renders/perf_chart.png",
            "/Users/dan/My Shots/ui.webp",
            "/Users/dan/Screen Shot 1.jpeg",
            "C:\\Users\\dan\\diagram.gif",
        ])

        // TranscriptTurn falls back to extracting paths when explicit arrays are empty
        let turn = TranscriptTurn(
            id: "t-img-1",
            user: "Look at /Users/dan/.godterm/assistant/images/user-shot.jpg",
            assistant: "Here is the render: ![out](/tmp/agent-out.png)"
        )
        XCTAssertEqual(turn.resolvedUserImages.map(\.path), ["/Users/dan/.godterm/assistant/images/user-shot.jpg"])
        XCTAssertTrue(turn.resolvedUserImages.first?.isUser == true)
        XCTAssertEqual(turn.resolvedAssistantImages.map(\.path), ["/tmp/agent-out.png"])
        XCTAssertTrue(turn.resolvedAssistantImages.first?.isAgent == true)
    }

    func testProviderCatalogCoversAll7AndSortsInactiveLast() {
        XCTAssertEqual(GodTermProviderInfo.allProviders.count, 7)
        let ids = Set(GodTermProviderInfo.allProviders.map(\.id))
        XCTAssertEqual(ids, ["claude", "qwen", "grok", "antigravity", "cursor", "codex", "opencode"])

        // Only Codex & Claude are logged in; Grok is logged out; the remaining 4 are unconfigured
        let sampleAccounts: [GodTermAccount] = [
            GodTermAccount(
                id: "acc-1", accountNumber: 1, label: "Claude", harness: "claude",
                email: "c@dev.io", available: true, loggedIn: true, tabsCount: 1,
                recommended: true, pct5hLeft: 80, pct7dLeft: 70
            ),
            GodTermAccount(
                id: "acc-2", accountNumber: 2, label: "Grok", harness: "grok",
                email: "g@dev.io", available: false, loggedIn: false, tabsCount: 0,
                recommended: false, pct5hLeft: nil, pct7dLeft: nil,
                loginState: "logged_out", authExpired: true
            ),
            GodTermAccount(
                id: "acc-3", accountNumber: 3, label: "Codex", harness: "codex",
                email: "x@dev.io", available: true, loggedIn: true, tabsCount: 2,
                recommended: true, pct5hLeft: 90, pct7dLeft: 85
            ),
        ]
        let statuses = [
            GodTermAgentStatus(id: "cursor", name: "Cursor CLI", sub: "Cursor login", installed: false, how: "brew install cursor-cli")
        ]

        let sorted = GodTermProviderInfo.sortedProviders(accounts: sampleAccounts, agentStatuses: statuses)
        XCTAssertEqual(sorted.count, 7)

        // Active providers first in canonical order: claude, codex
        XCTAssertEqual(Array(sorted.prefix(2).map(\.info.id)), ["claude", "codex"])
        XCTAssertTrue(sorted[0].isActive && !sorted[0].isGreyedOut)
        XCTAssertTrue(sorted[1].isActive && !sorted[1].isGreyedOut)

        // Remaining 5 providers are last and greyed out
        let inactive = Array(sorted.dropFirst(2))
        XCTAssertEqual(inactive.count, 5)
        XCTAssertTrue(inactive.allSatisfy(\.isGreyedOut))
        let cursorEntry = inactive.first(where: { $0.info.id == "cursor" })
        XCTAssertEqual(cursorEntry?.installed, false)
        XCTAssertEqual(cursorEntry?.installHint, "brew install cursor-cli")
        let grokEntry = inactive.first(where: { $0.info.id == "grok" })
        XCTAssertEqual(grokEntry?.firstLoggedOutAccount?.accountNumber, 2)
    }

    @MainActor
    func testDemoFetchTabImagesAndAddAccount() async {
        let client = GodTermClient()
        client.startDemoMode()

        // Demo tab images include both User and Agent items and render crisp UIImages
        let images = await client.fetchTabImages(tabId: "t107")
        XCTAssertGreaterThanOrEqual(images.count, 4)
        XCTAssertTrue(images.contains(where: \.isUser))
        XCTAssertTrue(images.contains(where: \.isAgent))

        let rendered = await client.fetchChatImage(for: images[0])
        XCTAssertNotNil(rendered)
        XCTAssertGreaterThan(rendered?.size.width ?? 0, 100)

        // Demo sortedProviders has 7 providers with cursor greyed out last
        let providersBefore = client.sortedProviders
        XCTAssertEqual(providersBefore.count, 7)
        XCTAssertEqual(providersBefore.last?.info.id, "cursor")
        XCTAssertTrue(providersBefore.last?.isGreyedOut == true)

        // Adding a Cursor account in demo mode creates it and starts a sign-in flow
        let addRes = await client.addAccount(harness: "cursor", label: "Work Cursor", color: "mauve", folder: "~/code")
        XCTAssertTrue(addRes.ok)
        XCTAssertNotNil(addRes.accountNumber)
        let added = client.accounts.first(where: { $0.accountNumber == addRes.accountNumber })
        XCTAssertEqual(added?.harness, "cursor")
        XCTAssertEqual(added?.label, "Work Cursor")
        XCTAssertEqual(added?.authFlow?.stage, "code")

        // Verify view.agents parsing
        client.applyAccountsView([
            "agents": [
                ["id": "cursor", "name": "Cursor CLI", "sub": "A login for each account", "installed": false, "how": "curl cursor.sh"]
            ],
            "accounts": [],
        ])
        XCTAssertEqual(client.agentStatuses.first(where: { $0.id == "cursor" })?.installed, false)
        XCTAssertEqual(client.agentStatuses.first(where: { $0.id == "cursor" })?.how, "curl cursor.sh")
    }

    func testInteractivePromptParsingServerAndFallbackAndMarkdownUpgrades() {
        // 1. Server structured payload parsing (multi-select wizard)
        let payload: [String: Any] = [
            "kind": "multi_select",
            "question": "What kind of hacking tools should I build?",
            "multi_select": true,
            "selected": 0,
            "has_tabs": true,
            "can_submit": true,
            "can_cancel": true,
            "steps": [
                ["label": "Tool type", "checked": false, "is_submit": false],
                ["label": "Language", "checked": false, "is_submit": false],
                ["label": "Submit", "checked": true, "is_submit": true],
            ],
            "options": [
                ["index": 0, "number": 1, "label": "Security / pentest kit", "description": "CLI tools for recon", "checked": false, "selected": true, "is_free_text": false, "is_submit": false, "recommended": true],
                ["index": 1, "number": 2, "label": "Type something.", "description": "", "checked": false, "selected": false, "is_free_text": true, "is_submit": false, "recommended": false],
            ],
        ]
        let parsed = InteractivePromptData.parse(payload)
        XCTAssertNotNil(parsed)
        XCTAssertEqual(parsed?.multiSelect, true)
        XCTAssertEqual(parsed?.steps.count, 3)
        XCTAssertEqual(parsed?.options.count, 2)
        XCTAssertEqual(parsed?.options[0].recommended, true)
        XCTAssertEqual(parsed?.options[1].isFreeText, true)

        // 2. Fallback screen_tail parser on Dan's exact multi-select screenshot (including [×] checked & standalone Next)
        let rawTail = """
        ← □ Tool type  □ Language  ✓ Submit →
        What kind of hacking tools should I build in /Users/dan/hack?
        > 1. [×] Security / pentest kit
                 CLI tools for recon, port scanning
          2. [ ] Web hacking tools
                 A small web app or single-page tool
          3. Type something
             Next
        """
        let fb = InteractivePromptData.fallbackParse(screenTail: rawTail)
        XCTAssertNotNil(fb)
        XCTAssertEqual(fb?.multiSelect, true)
        XCTAssertEqual(fb?.steps.count, 3)
        XCTAssertEqual(fb?.options.count, 4)
        XCTAssertEqual(fb?.options[0].label, "Security / pentest kit")
        XCTAssertEqual(fb?.options[0].checked, true)
        XCTAssertTrue(fb?.options[0].description.contains("port scanning") == true)
        XCTAssertEqual(fb?.options[2].isFreeText, true)
        XCTAssertEqual(fb?.options[2].description, "")
        XCTAssertEqual(fb?.options[3].label, "Next")
        XCTAssertEqual(fb?.options[3].isSubmit, true)
        XCTAssertEqual(fb?.submitLabel, "Next")

        // 3. Upgraded Markdown parser: task checkboxes, callouts, nested lists, tilde diff fences
        let md = """
        > [!WARNING]
        > Always verify target scope before scanning.

        - [x] Parsed CLI options
        - [ ] Run end-to-end tests
          - Nested sub-item

        ~~~diff
        @@ -1,2 +1,2 @@
        -oldLine()
        +newLine()
        ~~~
        """
        let blocks = MarkdownParser.parse(md)
        XCTAssertTrue(blocks.contains(where: {
            if case .callout(_, .warning, let text) = $0 { return text.contains("target scope") }
            return false
        }))
        XCTAssertTrue(blocks.contains(where: {
            if case .bulletList(_, let items) = $0 {
                return items.count == 3
                    && items[0].checked == true
                    && items[1].checked == false
                    && items[2].indent == 1
            }
            return false
        }))
        XCTAssertTrue(blocks.contains(where: {
            if case .code(_, let lang, let code) = $0 {
                return lang == "diff" && code.contains("+newLine()")
            }
            return false
        }))
    }

    func testChatImageVariantURLs() {
        let img = GodTermChatImage.fromPath("/Users/dan/gamex/samples/real_face_4.png", sender: "agent")
        XCTAssertEqual(img.requestURL(for: .original), img.url)
        XCTAssertEqual(img.requestURL(for: .filmstrip), "\(img.url)&w=180&q=76")
        XCTAssertEqual(img.requestURL(for: .thumbnail), "\(img.url)&w=520&q=82")
        XCTAssertEqual(img.requestURL(for: .preview), "\(img.url)&w=1600&q=85")

        // Non-chat-image URLs are left untouched
        let remote = GodTermChatImage(
            path: "/tmp/a.png",
            url: "https://example.com/a.png",
            filename: "a.png",
            sender: "agent"
        )
        XCTAssertEqual(remote.requestURL(for: .thumbnail), "https://example.com/a.png")
    }

    func testBackgroundTaskTabIsReadyNotWorking() {
        let tab = GodTermTab(
            uid: 11827,
            id: "t11827",
            name: "gamex",
            folder: "~/gamex",
            accountNumber: 1,
            accountLabel: "Antigravity 1",
            harness: "antigravity",
            state: "background",
            label: "background",
            busy: true,
            pinned: false,
            running: true,
            activeAt: 0,
            preview: "",
            model: "Gemini 4 Neon",
            gitFacts: nil
        )
        XCTAssertTrue(tab.hasBackgroundTask)
        XCTAssertFalse(tab.isWorking)
        XCTAssertTrue(tab.isReady)
        XCTAssertEqual(tab.statusText, "Bg task")
    }

    func testFailedDeliveryItemInitAndTabSupport() {
        let fail = FailedDeliveryItem(
            id: 42,
            text: "show me previews",
            error: "typed in, but claude did not start on it",
            ageSeconds: 12
        )
        let tab = GodTermTab(
            uid: 11827,
            id: "t11827",
            name: "gamex",
            folder: "~/gamex",
            accountLabel: "Account 8",
            harness: "antigravity",
            state: "ready",
            label: "ready",
            busy: false,
            pinned: false,
            running: true,
            activeAt: 0,
            preview: "",
            model: "Gemini 4 Neon",
            gitFacts: nil,
            failedDeliveries: [fail]
        )
        XCTAssertEqual(tab.failedDeliveries.count, 1)
        XCTAssertEqual(tab.failedDeliveries.first?.id, 42)
        XCTAssertEqual(tab.failedDeliveries.first?.text, "show me previews")
    }
}
