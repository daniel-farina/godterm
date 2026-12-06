import XCTest

final class GodTermUITests: XCTestCase {
    override func setUpWithError() throws {
        continueAfterFailure = false
    }

    func testHubWorking15mFilterExcludesStaleTabs() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-filter", "working", "-timeframe", "15m"]
        app.launch()

        // Active Qwen4 tab must appear
        XCTAssertTrue(app.staticTexts["qwen4_demo"].waitForExistence(timeout: 6))
        // 2-hour-old idle tab must NOT appear in Working -> 15m
        XCTAssertFalse(app.staticTexts["Shader Benchmarker"].exists)
    }

    func testQwen4ChatThinkingToolsMarkdownAndSlashCommands() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "qwen4_demo"]
        app.launch()

        // 1. Live working card with oMLX prefill telemetry is visible
        XCTAssertTrue(app.otherElements["liveWorkingCard"].waitForExistence(timeout: 6)
            || app.staticTexts["Thinking… (Looped-Qwen4 T=2)"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS '426k / 502k'")).firstMatch.exists)

        // 2. Queued tray is visible in Chat mode with Send now
        XCTAssertTrue(app.staticTexts["status resume?"].exists)
        XCTAssertTrue(app.buttons["Send now"].exists)

        // 3. Expand Thinking accordion
        let thinkingBtn = app.buttons["thinkingToggleButton"]
        XCTAssertTrue(thinkingBtn.waitForExistence(timeout: 4))
        thinkingBtn.tap()
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'directional light vector'")).firstMatch.waitForExistence(timeout: 3))

        // 4. Expand Tool Calls trace
        let toolsBtn = app.buttons["toolsToggleButton"]
        XCTAssertTrue(toolsBtn.waitForExistence(timeout: 4))
        toolsBtn.tap()
        XCTAssertTrue(app.staticTexts["src/waterShader.glsl"].waitForExistence(timeout: 3))

        // 5. Peek Live Terminal inline
        let peekBtn = app.buttons["peekLiveTerminalButton"]
        if peekBtn.exists {
            peekBtn.tap()
            XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'paged SSD cache'")).firstMatch.waitForExistence(timeout: 3))
        }

        // 6. Native Markdown code block Copy button exists
        XCTAssertTrue(app.buttons["Copy"].exists)

        // 7. Typing "/" opens Slash Commands bar with /compact
        let composer = app.textFields["composerTextField"]
        let textView = app.textViews["composerTextField"]
        let input = composer.exists ? composer : textView
        XCTAssertTrue(input.waitForExistence(timeout: 4))
        input.tap()
        input.typeText("/")
        XCTAssertTrue(app.buttons["slashCmd_/compact"].waitForExistence(timeout: 4))
    }

    func testQwen4OptionsSheetDisplaysAllControlsAndTelemetry() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "qwen4_demo", "-openQwenOptions"]
        app.launch()

        XCTAssertTrue(app.navigationBars["Local MLX / oMLX"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["Looped Depth"].exists)
        XCTAssertTrue(app.staticTexts["T=2"].exists)
        XCTAssertTrue(app.staticTexts["T=3"].exists)
        XCTAssertTrue(app.staticTexts["TurboQuant 4-bit KV"].exists)
        XCTAssertTrue(app.staticTexts["Memory Guard Tier"].exists)
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS '426k / 502k'")).firstMatch.exists)
    }

    func testSwitchToLiveTerminalFromQwen4Chat() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "qwen4_demo"]
        app.launch()

        let termBtn = app.buttons["switchToTerminalButton"]
        XCTAssertTrue(termBtn.waitForExistence(timeout: 6))
        termBtn.tap()
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'zsh'")).firstMatch.waitForExistence(timeout: 4))
    }

    func testCodexChatThinkingToolTraceAndSQLCodeBlock() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "codex"]
        app.launch()

        XCTAssertTrue(app.staticTexts["SQLite Query Optimizer"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.buttons["Copy"].waitForExistence(timeout: 4))

        let thinkingBtn = app.buttons["thinkingToggleButton"]
        XCTAssertTrue(thinkingBtn.waitForExistence(timeout: 4))
        thinkingBtn.tap()
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'EXPLAIN QUERY PLAN'")).firstMatch.waitForExistence(timeout: 3))

        let toolsBtn = app.buttons["toolsToggleButton"]
        XCTAssertTrue(toolsBtn.waitForExistence(timeout: 4))
        toolsBtn.tap()
        XCTAssertTrue(app.staticTexts["migrations/019_events_covering.sql"].waitForExistence(timeout: 3))
    }

    func testOpenCodeChatThinkingToolsAndTSCodeBlock() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "opencode"]
        app.launch()

        XCTAssertTrue(app.staticTexts["OpenCode Shader Studio"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.buttons["Copy"].waitForExistence(timeout: 4))

        let toolsBtn = app.buttons["toolsToggleButton"]
        XCTAssertTrue(toolsBtn.waitForExistence(timeout: 4))
        toolsBtn.tap()
        XCTAssertTrue(app.staticTexts["src/hud.ts"].waitForExistence(timeout: 3))
    }

    func testNewTabSheetMultiHarnessAndQwen4Backends() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-new-tab"]
        app.launch()

        XCTAssertTrue(app.navigationBars["New Tab"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.buttons["providerPill_codex"].exists)
        XCTAssertTrue(app.buttons["providerPill_opencode"].exists)

        let qwenPill = app.buttons["providerPill_qwen"]
        XCTAssertTrue(qwenPill.waitForExistence(timeout: 4))
        qwenPill.tap()

        XCTAssertTrue(app.buttons["qwenBackend_claude"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["qwenBackend_opencode"].exists)
        XCTAssertTrue(app.buttons["qwenBackend_qwen_code"].exists)
    }

    func testGitStatusAndRedGreenDiffViewer() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "t101", "-open-git"]
        app.launch()

        let fileBtn = app.buttons["gitFileRow_src/webhooks/stripe.rs"]
        XCTAssertTrue(fileBtn.waitForExistence(timeout: 6))
        fileBtn.tap()

        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'webhook_events'")).firstMatch.waitForExistence(timeout: 4))
    }

    func testSessionsAndArchivedTabsSheet() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-sessions"]
        app.launch()

        XCTAssertTrue(app.navigationBars["Sessions & Archive"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.staticTexts["Codex Billing Migration"].waitForExistence(timeout: 4))

        let sessionsSeg = app.buttons["Sessions"]
        XCTAssertTrue(sessionsSeg.exists)
        sessionsSeg.tap()
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'Squadron X'")).firstMatch.waitForExistence(timeout: 4))
    }
}
