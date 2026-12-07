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
            XCTAssertEqual(items, ["First bullet", "Second bullet"])
        } else {
            XCTFail("Expected bulletList block at index 2")
        }

        if case .orderedList(_, let items) = blocks[3] {
            XCTAssertEqual(items.count, 2)
            XCTAssertEqual(items[0].0, 1)
            XCTAssertEqual(items[1].1, "Run tests")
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
}
