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
}
