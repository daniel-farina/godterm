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

    func testDashboardTabActionsSheetAndDuplicateSessionFlow() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo"]
        app.launch()

        // Tap the Tab Actions button on Checkout API Refactor (t101)
        let actionsBtn = app.buttons["tabActionsButton_t101"]
        XCTAssertTrue(actionsBtn.waitForExistence(timeout: 6))
        actionsBtn.tap()

        // Verify Tab Actions sheet opens with full parity controls
        XCTAssertTrue(app.navigationBars["Tab Actions"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["tabActionQuickRename"].exists)
        XCTAssertTrue(app.buttons["tabActionQuickPin"].exists)
        XCTAssertTrue(app.buttons["tabActionQuickDuplicate"].exists)
        XCTAssertTrue(app.buttons["tabActionQuickMove"].exists)
        XCTAssertTrue(app.buttons["tabActionEscButton"].exists)
        XCTAssertTrue(app.buttons["tabActionCtrlCButton"].exists)
        XCTAssertTrue(app.buttons["tabActionCopyFolderRow"].exists)
        XCTAssertTrue(app.buttons["tabActionCopySessionRow"].exists)

        // Tap Copy Folder Path and verify subtle toast confirmation banner appears
        app.buttons["tabActionCopyFolderRow"].tap()
        XCTAssertTrue(app.staticTexts["Copied folder path"].waitForExistence(timeout: 3))

        // Open Duplicate Session sheet
        app.buttons["tabActionQuickDuplicate"].tap()
        XCTAssertTrue(app.navigationBars["Duplicate Session"].waitForExistence(timeout: 5))

        let nameField = app.textFields["duplicateSessionNameField"]
        XCTAssertTrue(nameField.waitForExistence(timeout: 4))
        XCTAssertEqual(nameField.value as? String, "Checkout API Refactor (copy)")

        // Prominent "Same account" option is visible at top alongside other accounts
        XCTAssertTrue(app.buttons["duplicateSameAccountButton"].exists)
        XCTAssertTrue(app.staticTexts["Same account (Claude Pro)"].exists)
        XCTAssertTrue(app.buttons["duplicateAccount_2"].exists)

        // Confirm duplicate -> navigates directly to the duplicated tab
        app.buttons["duplicateConfirmButton"].tap()
        XCTAssertTrue(app.staticTexts["Checkout API Refactor (copy)"].waitForExistence(timeout: 6))
    }

    func testWorkspaceTabActionsAndMoveToAccountSheet() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "t101", "-open-tab-actions"]
        app.launch()

        XCTAssertTrue(app.navigationBars["Tab Actions"].waitForExistence(timeout: 6))
        XCTAssertTrue(app.buttons["tabActionReloadRow"].exists)
        XCTAssertTrue(app.buttons["tabActionReopenRow"].exists)

        app.buttons["tabActionMoveRow"].tap()
        XCTAssertTrue(app.navigationBars["Move to Account"].waitForExistence(timeout: 5))
        // Current account (acc 1) is excluded; Codex Team (acc 2) is shown with Move button
        XCTAssertFalse(app.buttons["moveAccount_1"].exists)
        XCTAssertTrue(app.buttons["moveAccount_2"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["moveConfirmButton"].exists)
    }

    func testAuthExpiredBannerAndReloginSheetFlow() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo-auth-expired", "-open-tab", "t101"]
        app.launch()

        // 1. "Claude signed out" banner renders above composer in TabWorkspaceView
        XCTAssertTrue(app.staticTexts["Claude signed out"].waitForExistence(timeout: 6))
        let reloginBtn = app.buttons["authExpiredReloginButton"]
        XCTAssertTrue(reloginBtn.waitForExistence(timeout: 4))
        XCTAssertTrue(app.buttons["authExpiredSlashLoginButton"].exists)

        // 2. Tapping Re-login opens ReloginAccountSheet cleanly
        reloginBtn.tap()
        XCTAssertTrue(app.navigationBars["Re-login Account"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["reloginOpenSignInButton"].waitForExistence(timeout: 4))
        XCTAssertTrue(app.buttons["reloginSendSlashLoginButton"].exists)

        // 3. Submit a demo code -> completes flow and clears the auth-expired banner
        let codeField = app.textFields["reloginCodeField"]
        XCTAssertTrue(codeField.waitForExistence(timeout: 4))
        codeField.tap()
        codeField.typeText("DEMO-CODE-42")

        let submitBtn = app.buttons["reloginSubmitCodeButton"]
        XCTAssertTrue(submitBtn.exists)
        submitBtn.tap()

        let returnBtn = app.buttons["reloginReturnToChatButton"]
        XCTAssertTrue(returnBtn.waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Signed in!"].exists)
        returnBtn.tap()

        // Banner is dismissed after returning to chat
        XCTAssertTrue(app.staticTexts["Checkout API Refactor"].waitForExistence(timeout: 4))
        XCTAssertFalse(app.staticTexts["Claude signed out"].exists)
    }

    func testDashboardSignInNeededBadgeOpensReloginSheet() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo-auth-expired"]
        app.launch()

        let badgeBtn = app.buttons["signInNeededBadge_t101"]
        XCTAssertTrue(badgeBtn.waitForExistence(timeout: 6))
        badgeBtn.tap()

        XCTAssertTrue(app.navigationBars["Re-login Account"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["reloginOpenSignInButton"].waitForExistence(timeout: 4))
    }

    func testChatImageGallerySheetAndSenderFilterToggle() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-tab", "qwen4_demo"]
        app.launch()

        // Open Session Images gallery via header button
        let galleryBtn = app.buttons["openImageGalleryButton"]
        XCTAssertTrue(galleryBtn.waitForExistence(timeout: 6))
        galleryBtn.tap()

        XCTAssertTrue(app.navigationBars["Session Images"].waitForExistence(timeout: 5))
        let allBtn = app.buttons["imageFilter_all"]
        let youBtn = app.buttons["imageFilter_user"]
        let agentBtn = app.buttons["imageFilter_agent"]
        XCTAssertTrue(allBtn.waitForExistence(timeout: 4))
        XCTAssertTrue(youBtn.exists)
        XCTAssertTrue(agentBtn.exists)

        // Toggle to "You" filter -> shows only user-shared images
        youBtn.tap()
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'island-reference-sunset.jpg' OR label CONTAINS 'wireframe.jpg'")).firstMatch.waitForExistence(timeout: 4))

        // Toggle to "Agent" filter -> shows agent-shared images
        agentBtn.tap()
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'island-volumetric-t2.png' OR label CONTAINS 'latency-benchmark-chart.png'")).firstMatch.waitForExistence(timeout: 4))

        // Switch back to All and close
        allBtn.tap()
        let closeBtn = app.buttons["galleryCloseButton"]
        XCTAssertTrue(closeBtn.exists)
        closeBtn.tap()
        XCTAssertTrue(app.buttons["openImageGalleryButton"].waitForExistence(timeout: 4))
    }

    func testSettingsDisplaysAll7ProvidersAndOpensAddProviderAccountSheet() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-tab", "3"]
        app.launch()

        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 6))

        // Scroll down to All Providers section and verify greyed-out Cursor CLI row appears
        let cursorRow = app.buttons["settingsProviderRow_cursor"]
        for _ in 0..<8 where !cursorRow.exists || !cursorRow.isHittable {
            app.swipeUp()
        }
        XCTAssertTrue(cursorRow.waitForExistence(timeout: 5))
        cursorRow.tap()

        // AddProviderAccountSheet opens for Cursor CLI
        XCTAssertTrue(app.navigationBars["Add Cursor CLI"].waitForExistence(timeout: 5))
        let submitBtn = app.buttons["addAccountSubmitButton"]
        XCTAssertTrue(submitBtn.waitForExistence(timeout: 4))
        submitBtn.tap()

        // Transitions directly into Sign-In sheet with Safari URL & paste-code controls
        XCTAssertTrue(app.buttons["reloginOpenSignInButton"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.textFields["reloginCodeField"].exists)
    }

    func testNewTabSheetShowsMoreProvidersAndOpensAddAccount() {
        let app = XCUIApplication()
        app.launchArguments = ["-demo", "-open-new-tab"]
        app.launch()

        XCTAssertTrue(app.navigationBars["New Tab"].waitForExistence(timeout: 6))

        // Scroll down to More Providers section where greyed-out Cursor CLI is shown
        let inactiveCursor = app.buttons["newTabInactiveProvider_cursor"]
        for _ in 0..<5 where !inactiveCursor.exists {
            app.swipeUp()
        }
        XCTAssertTrue(inactiveCursor.waitForExistence(timeout: 5))
        inactiveCursor.tap()

        XCTAssertTrue(app.navigationBars["Add Cursor CLI"].waitForExistence(timeout: 5))
    }
}
