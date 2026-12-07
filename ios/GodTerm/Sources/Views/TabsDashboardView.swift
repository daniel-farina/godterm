import SwiftUI

struct TabsDashboardView: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.horizontalSizeClass) private var sizeClass
    @State private var searchText = ""
    @State private var selectedFilter: TabFilter = .all
    @State private var workingTimeframe: WorkingTimeframe = .now
    @State private var customTimeValue: Int = 2
    @State private var customTimeUnit: CustomTimeUnit = .hours
    @State private var showCustomTimePicker = false
    @State private var selectedHarness: String? = nil
    @State private var grouping: TabGrouping = .account
    @State private var sortOrder: TabSort = .tabOrder
    @State private var navPath = NavigationPath()
    @State private var splitSelectedTabId: String? = nil
    @State private var didHandleLaunchTab = false

    @State private var showNewTabSheet = false
    @State private var showSessionsSheet = false
    @State private var showQwenSheet = false
    @State private var addingProvider: GodTermProviderInfo? = nil
    @State private var reloginAccountNumber: Int? = nil
    @State private var newTabPresetDir: String? = nil
    @State private var actionSheetTab: GodTermTab? = nil
    @State private var reloginTab: GodTermTab? = nil
    @State private var duplicatingTab: GodTermTab? = nil
    @State private var movingTab: GodTermTab? = nil
    @State private var reloadingTab: GodTermTab? = nil
    @State private var closingPinnedTab: GodTermTab? = nil
    @State private var renamingTab: GodTermTab? = nil
    @State private var renameDraft: String = ""
    @State private var forceArchiveTab: GodTermTab? = nil
    @State private var forceArchiveReason: String = ""

    private var harnessRingItems: [HarnessFilterRingBar.HarnessRingItem] {
        var tabsByH: [String: [GodTermTab]] = [:]
        for tab in client.tabs {
            let k = GodTermProviderInfo.canonicalHarnessId(tab.harness)
            tabsByH[k, default: []].append(tab)
        }

        return client.sortedProviders.map { entry in
            let k = entry.info.id
            let tabs = tabsByH[k] ?? []
            let bestLeft = entry.accounts.compactMap(\.bestLeftPct).max()
            let hasLivePresence = entry.isActive || !tabs.isEmpty
            return HarnessFilterRingBar.HarnessRingItem(
                id: k,
                harness: k,
                tabCount: tabs.count,
                bestLeftPct: bestLeft,
                isWorking: tabs.contains(where: \.isWorking),
                needsAttention: tabs.contains(where: \.needsAttention),
                isInactive: !hasLivePresence
            )
        }
    }

    private func handleInactiveProviderTap(_ harnessId: String) {
        let canonical = GodTermProviderInfo.canonicalHarnessId(harnessId)
        guard let entry = client.sortedProviders.first(where: { $0.info.id == canonical }) else { return }
        if entry.info.isLocal {
            showQwenSheet = true
        } else if let loggedOut = entry.firstLoggedOutAccount {
            reloginAccountNumber = loggedOut.accountNumber
        } else {
            addingProvider = entry.info
        }
    }

    private var filteredTabs: [GodTermTab] {
        client.tabs.filter { tab in
            if let h = selectedHarness, tab.harness.lowercased() != h.lowercased() {
                return false
            }
            switch selectedFilter {
            case .all: break
            case .needsYou: if !tab.needsAttention { return false }
            case .working:
                let secs = workingTimeframe.windowSeconds(customValue: customTimeValue, customUnit: customTimeUnit)
                if secs <= 0 {
                    if !tab.isWorking { return false }
                } else if !tab.isWorking {
                    if tab.state.lowercased() == "not started" { return false }
                    let now = Date().timeIntervalSince1970
                    if tab.activeAt <= 0 || (now - tab.activeAt) > secs { return false }
                }
            case .ready: if !tab.isReady { return false }
            case .pinned: if !tab.pinned { return false }
            }
            if !searchText.isEmpty {
                let q = searchText.lowercased()
                let displayAcc = tab.displayAccountName(using: client.accounts)
                let accEmail = tab.sameAccount(in: client.accounts)?.email ?? ""
                let hay = "\(tab.name) \(tab.folder) \(tab.accountLabel) \(displayAcc) \(accEmail) \(tab.harness) \(tab.model) \(tab.preview) \(tab.gitFacts?.branch ?? "")".lowercased()
                if !hay.contains(q) { return false }
            }
            return true
        }
    }

    private func sortTabs(_ list: [GodTermTab]) -> [GodTermTab] {
        list.sorted { a, b in
            if sortOrder != .recent && a.pinned != b.pinned {
                return a.pinned && !b.pinned
            }
            switch sortOrder {
            case .tabOrder:
                if a.positionIndex != b.positionIndex { return a.positionIndex < b.positionIndex }
                return a.uid < b.uid
            case .recent:
                if a.activeAt != b.activeAt { return a.activeAt > b.activeAt }
                return a.positionIndex < b.positionIndex
            case .status:
                if a.stateSortRank != b.stateSortRank { return a.stateSortRank < b.stateSortRank }
                return a.activeAt > b.activeAt
            case .name:
                return a.name.localizedCaseInsensitiveCompare(b.name) == .orderedAscending
            case .project:
                let cmp = a.projectName.localizedCaseInsensitiveCompare(b.projectName)
                if cmp != .orderedSame { return cmp == .orderedAscending }
                return a.name.localizedCaseInsensitiveCompare(b.name) == .orderedAscending
            }
        }
    }

    private struct SectionGroup: Identifiable {
        let id: String
        let title: String
        let account: GodTermAccount?
        let harness: String?
        let folder: String?
        let tabs: [GodTermTab]
    }

    private var groupedSections: [SectionGroup] {
        if grouping == .none {
            return [SectionGroup(id: "all", title: "", account: nil, harness: nil, folder: nil, tabs: sortTabs(filteredTabs))]
        }

        let grouped = Dictionary(grouping: filteredTabs) { tab -> String in
            switch grouping {
            case .account:
                if let num = tab.accountNumber { return "acc-\(num)" }
                return tab.displayAccountName(using: client.accounts)
            case .project: return tab.projectName
            case .harness: return tab.harness.lowercased()
            case .status:
                if tab.needsAttention { return "Needs You" }
                if tab.isWorking { return "Working" }
                return "Ready"
            case .none: return ""
            }
        }

        let sortedKeys = grouped.keys.sorted { lhs, rhs in
            if grouping == .status {
                let order = ["Needs You": 0, "Working": 1, "Ready": 2]
                return (order[lhs] ?? 9) < (order[rhs] ?? 9)
            }
            if grouping == .account {
                let la = grouped[lhs]?.first?.accountNumber
                    ?? client.accounts.first(where: { $0.displayTitle == lhs || $0.label == lhs })?.accountNumber
                    ?? 999
                let ra = grouped[rhs]?.first?.accountNumber
                    ?? client.accounts.first(where: { $0.displayTitle == rhs || $0.label == rhs })?.accountNumber
                    ?? 999
                if la != ra { return la < ra }
            }
            return lhs.localizedCaseInsensitiveCompare(rhs) == .orderedAscending
        }

        return sortedKeys.map { key in
            let sectionTabs = sortTabs(grouped[key] ?? [])
            let matchedAccount: GodTermAccount? = grouping == .account
                ? (sectionTabs.first?.sameAccount(in: client.accounts)
                    ?? client.accounts.first(where: { $0.displayTitle == key || $0.label == key }))
                : nil
            let title: String = {
                switch grouping {
                case .harness: return GodTermTheme.harnessDisplayName(key)
                case .account: return matchedAccount?.displayTitle ?? sectionTabs.first?.displayAccountName(using: client.accounts) ?? key
                default: return key
                }
            }()
            let folder: String? = grouping == .project ? sectionTabs.first?.folder : nil
            return SectionGroup(
                id: "\(grouping.rawValue)-\(key)",
                title: title,
                account: matchedAccount,
                harness: grouping == .harness ? key : matchedAccount?.harness,
                folder: folder,
                tabs: sectionTabs
            )
        }
    }

    var body: some View {
        Group {
            if sizeClass == .regular {
                NavigationSplitView {
                    hubContent(isSplit: true)
                        .navigationSplitViewColumnWidth(min: 330, ideal: 375, max: 440)
                } detail: {
                    if let selectedId = splitSelectedTabId ?? client.tabs.first?.id {
                        TabWorkspaceView(tabId: selectedId)
                            .id(selectedId)
                    } else {
                        ContentUnavailableView(
                            "Select a Tab",
                            systemImage: "square.grid.2x2",
                            description: Text("Pick any agent tab from the sidebar or tap + to launch a new one.")
                        )
                        .background(GodTermTheme.bg.ignoresSafeArea())
                    }
                }
                .navigationSplitViewStyle(.balanced)
            } else {
                NavigationStack(path: $navPath) {
                    hubContent(isSplit: false)
                        .navigationDestination(for: String.self) { tabId in
                            TabWorkspaceView(tabId: tabId)
                        }
                }
            }
        }
        .sheet(isPresented: $showNewTabSheet) {
            NewTabSheet(
                presetHarness: selectedHarness,
                presetDir: newTabPresetDir
            ) { openedId in
                if let openedId, !openedId.isEmpty {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) {
                        navigateToTab(openedId)
                    }
                }
            }
        }
        .sheet(isPresented: $showSessionsSheet) {
            SessionsSheet { openedId in
                if let openedId, !openedId.isEmpty {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                        navigateToTab(openedId)
                    }
                }
            }
        }
        .sheet(item: $actionSheetTab) { tab in
            TabActionsSheet(
                tabId: tab.id,
                onOpenTab: { openedId in
                    navigateToTab(openedId)
                },
                onSwitchToTerminal: {
                    client.pendingOpenMode = "terminal"
                    navigateToTab(tab.id)
                }
            )
        }
        .sheet(item: $reloginTab) { tab in
            let accNum = tab.accountNumber ?? tab.sameAccount(in: client.accounts)?.accountNumber ?? 1
            ReloginAccountSheet(
                accountNumber: accNum,
                tab: tab,
                onSwitchToTerminal: {
                    client.pendingOpenMode = "terminal"
                    navigateToTab(tab.id)
                }
            )
        }
        .sheet(item: $addingProvider) { provider in
            AddProviderAccountSheet(
                provider: provider,
                agentStatus: client.agentStatuses.first(where: { $0.id == provider.id })
            )
        }
        .sheet(isPresented: Binding(
            get: { reloginAccountNumber != nil },
            set: { if !$0 { reloginAccountNumber = nil } }
        )) {
            if let accNum = reloginAccountNumber {
                ReloginAccountSheet(accountNumber: accNum)
            }
        }
        .sheet(isPresented: $showQwenSheet) {
            Qwen4OptionsSheet()
        }
        .sheet(item: $duplicatingTab) { tab in
            DuplicateTabSheet(tab: tab) { openedId in
                if let openedId, !openedId.isEmpty {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                        navigateToTab(openedId)
                    }
                }
            }
        }
        .sheet(item: $movingTab) { tab in
            MoveTabSheet(tab: tab) { movedId in
                if let movedId, !movedId.isEmpty, sizeClass == .regular && splitSelectedTabId == tab.id {
                    splitSelectedTabId = movedId
                }
            }
        }
        .alert("Rename Tab", isPresented: Binding(
            get: { renamingTab != nil },
            set: { if !$0 { renamingTab = nil } }
        )) {
            TextField("Tab name", text: $renameDraft)
            Button("Save") {
                if let tab = renamingTab {
                    let target = renameDraft
                    Task { await client.renameTab(tab, to: target) }
                }
                renamingTab = nil
            }
            Button("Cancel", role: .cancel) { renamingTab = nil }
        }
        .alert("Reload Working Tab?", isPresented: Binding(
            get: { reloadingTab != nil },
            set: { if !$0 { reloadingTab = nil } }
        )) {
            Button("Reload Tab", role: .destructive) {
                if let tab = reloadingTab {
                    Task { _ = await client.reloadTab(tab) }
                }
                reloadingTab = nil
            }
            Button("Cancel", role: .cancel) { reloadingTab = nil }
        } message: {
            Text("This tab is currently working. Reloading stops its current turn and restarts the session here.")
        }
        .alert("Close Pinned Tab?", isPresented: Binding(
            get: { closingPinnedTab != nil },
            set: { if !$0 { closingPinnedTab = nil } }
        )) {
            Button("Close Tab", role: .destructive) {
                if let tab = closingPinnedTab {
                    Task { await client.closeTab(tab) }
                }
                closingPinnedTab = nil
            }
            Button("Cancel", role: .cancel) { closingPinnedTab = nil }
        } message: {
            Text("\"\(closingPinnedTab?.name ?? "This tab")\" is pinned. Are you sure you want to close it?")
        }
        .alert("Archive Working Tab?", isPresented: Binding(
            get: { forceArchiveTab != nil },
            set: { if !$0 { forceArchiveTab = nil } }
        )) {
            Button("Archive Anyway", role: .destructive) {
                if let tab = forceArchiveTab {
                    Task { _ = await client.archiveTab(tab, force: true) }
                }
                forceArchiveTab = nil
            }
            Button("Cancel", role: .cancel) { forceArchiveTab = nil }
        } message: {
            Text(forceArchiveReason.isEmpty ? "This tab is still working. Archiving stops what it is doing." : forceArchiveReason)
        }
        .onAppear {
            if sizeClass == .regular && splitSelectedTabId == nil {
                splitSelectedTabId = client.tabs.first?.id
            }
            handleLaunchArgsIfReady()
        }
        .onChange(of: client.tabs.count) { _, _ in
            if sizeClass == .regular && splitSelectedTabId == nil {
                splitSelectedTabId = client.tabs.first?.id
            }
            handleLaunchArgsIfReady()
        }
        .onChange(of: client.pendingOpenTabQuery) { _, query in
            if let query, !query.isEmpty {
                openTabMatching(query)
                client.pendingOpenTabQuery = nil
            }
        }
    }

    private func navigateToTab(_ id: String) {
        if sizeClass == .regular {
            splitSelectedTabId = id
        } else {
            navPath.append(id)
        }
    }

    private func hubContent(isSplit: Bool) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 14) {
                statusSummaryHeader

                if !harnessRingItems.isEmpty {
                    HarnessFilterRingBar(
                        items: harnessRingItems,
                        totalTabs: client.tabs.count,
                        anyNeedsAttention: client.tabs.contains(where: \.needsAttention),
                        selectedHarness: $selectedHarness,
                        onTapInactive: { harness in
                            handleInactiveProviderTap(harness)
                        }
                    )
                }

                filterStrip

                if selectedFilter == .working {
                    workingTimeframeStrip
                        .transition(.opacity.combined(with: .move(edge: .top)))
                }

                if filteredTabs.isEmpty {
                    emptyState
                } else {
                    ForEach(groupedSections) { section in
                        VStack(alignment: .leading, spacing: 8) {
                            if !section.title.isEmpty {
                                sectionHeader(section)
                            }

                            ForEach(section.tabs) { tab in
                                let authExpired = client.isAuthExpired(for: tab).expired
                                let isSelectedSplit = isSplit && splitSelectedTabId == tab.id
                                VStack(spacing: 0) {
                                    Group {
                                        if isSplit {
                                            Button {
                                                Haptics.light()
                                                splitSelectedTabId = tab.id
                                            } label: {
                                                TabRowCard(
                                                    tab: tab,
                                                    accountDisplayName: grouping == .account ? nil : tab.displayAccountName(using: client.accounts)
                                                )
                                            }
                                            .buttonStyle(.plain)
                                        } else {
                                            NavigationLink(value: tab.id) {
                                                TabRowCard(
                                                    tab: tab,
                                                    accountDisplayName: grouping == .account ? nil : tab.displayAccountName(using: client.accounts)
                                                )
                                            }
                                            .buttonStyle(.plain)
                                        }
                                    }

                                    if authExpired {
                                        Divider().overlay(GodTermTheme.sand.opacity(0.28))
                                        Button {
                                            Haptics.medium()
                                            reloginTab = tab
                                        } label: {
                                            HStack(spacing: 6) {
                                                Image(systemName: "exclamationmark.triangle.fill")
                                                    .font(.caption2.weight(.bold))
                                                Text("Sign in needed")
                                                    .font(.caption2.weight(.bold))
                                                Spacer()
                                                Text("Re-login")
                                                    .font(.caption2.weight(.bold))
                                                    .foregroundStyle(Color.black)
                                                    .padding(.horizontal, 9)
                                                    .padding(.vertical, 3)
                                                    .background(GodTermTheme.sand, in: Capsule())
                                            }
                                            .foregroundStyle(GodTermTheme.sand)
                                            .padding(.horizontal, 14)
                                            .padding(.vertical, 8)
                                            .background(GodTermTheme.sand.opacity(0.12))
                                            .contentShape(Rectangle())
                                        }
                                        .buttonStyle(.plain)
                                        .accessibilityIdentifier("signInNeededBadge_\(tab.id)")
                                    }
                                }
                                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                                        .stroke(
                                            isSelectedSplit
                                                ? GodTermTheme.sage.opacity(0.6)
                                                : (authExpired
                                                    ? GodTermTheme.sand.opacity(0.65)
                                                    : (tab.needsAttention ? GodTermTheme.sand.opacity(0.45) : GodTermTheme.border)),
                                            lineWidth: (isSelectedSplit || authExpired) ? 1.4 : 1
                                        )
                                )
                                .overlay(alignment: .topTrailing) {
                                    Button {
                                        Haptics.light()
                                        actionSheetTab = tab
                                    } label: {
                                        Image(systemName: "ellipsis")
                                            .font(.caption.weight(.semibold))
                                            .foregroundStyle(GodTermTheme.dim)
                                            .frame(width: 30, height: 28)
                                            .contentShape(Rectangle())
                                    }
                                    .buttonStyle(.plain)
                                    .padding(.top, 12)
                                    .padding(.trailing, 10)
                                    .accessibilityLabel("Tab Actions for \(tab.name)")
                                    .accessibilityIdentifier("tabActionsButton_\(tab.id)")
                                }
                                .contextMenu {
                                    tabContextMenuButtons(for: tab)
                                }
                            }
                        }
                    }
                }
            }
            .padding(.horizontal, 16)
            .padding(.top, 8)
            .padding(.bottom, 28)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(GodTermTheme.bg.ignoresSafeArea())
        .navigationTitle("")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $searchText, prompt: "Filter tabs, repos, models, or branches")
        .toolbar {
            ToolbarItem(placement: .topBarLeading) {
                connectionPill
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                Button {
                    Haptics.light()
                    showSessionsSheet = true
                } label: {
                    Image(systemName: "clock.arrow.circlepath")
                        .foregroundStyle(GodTermTheme.fg)
                }
                .accessibilityLabel("Sessions and Archive")
                .accessibilityIdentifier("sessionsToolbarButton")

                Menu {
                    Section("Group By") {
                        Picker("Group By", selection: $grouping) {
                            ForEach(TabGrouping.allCases) { g in
                                Text(g.rawValue).tag(g)
                            }
                        }
                    }
                    Section("Sort By") {
                        Picker("Sort By", selection: $sortOrder) {
                            ForEach(TabSort.allCases) { s in
                                Text(s.rawValue).tag(s)
                            }
                        }
                    }
                    Section("Accounts & Providers") {
                        Menu {
                            ForEach(client.sortedProviders) { entry in
                                Button {
                                    if entry.info.isLocal {
                                        showQwenSheet = true
                                    } else {
                                        addingProvider = entry.info
                                    }
                                } label: {
                                    Label(
                                        entry.isActive ? "\(entry.info.displayName) (Add another)" : "\(entry.info.displayName) (Sign in)",
                                        systemImage: entry.isActive ? "checkmark.circle" : "plus.circle"
                                    )
                                }
                            }
                        } label: {
                            Label("Add Account / Provider…", systemImage: "person.badge.plus")
                        }
                    }
                } label: {
                    Image(systemName: "line.3.horizontal.decrease.circle")
                        .foregroundStyle(GodTermTheme.fg)
                }

                Button {
                    Haptics.light()
                    newTabPresetDir = nil
                    showNewTabSheet = true
                } label: {
                    Image(systemName: "plus.circle.fill")
                        .foregroundStyle(GodTermTheme.sage)
                }
                .accessibilityLabel("New Tab")
                .accessibilityIdentifier("newTabToolbarButton")
            }
        }
    }

    private func openTabMatching(_ query: String) {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return }
        let matched: GodTermTab?
        if q == "first" {
            matched = client.tabs.first
        } else if q == "qwen" {
            matched = client.tabs.first(where: { $0.isQwen })
        } else if q == "codex" {
            matched = client.tabs.first(where: { $0.harness.lowercased() == "codex" })
        } else if q == "opencode" {
            matched = client.tabs.first(where: { $0.harness.lowercased() == "opencode" })
        } else {
            matched = client.tabs.first(where: { $0.id.lowercased() == q })
                ?? client.tabs.first(where: { $0.name.lowercased() == q })
                ?? client.tabs.first(where: { $0.name.lowercased().contains(q) })
        }
        if let matched {
            navigateToTab(matched.id)
        }
    }

    private func handleLaunchArgsIfReady() {
        let args = ProcessInfo.processInfo.arguments
        if let fIdx = args.firstIndex(of: "-filter"), fIdx + 1 < args.count {
            let fVal = args[fIdx + 1].lowercased()
            if let f = TabFilter.allCases.first(where: { $0.rawValue.lowercased() == fVal }) {
                selectedFilter = f
            }
        }
        if let tfIdx = args.firstIndex(of: "-timeframe"), tfIdx + 1 < args.count {
            let tfVal = args[tfIdx + 1].lowercased()
            if let tf = WorkingTimeframe.allCases.first(where: { $0.rawValue.lowercased() == tfVal }) {
                workingTimeframe = tf
            }
        }
        guard !didHandleLaunchTab else { return }
        if args.contains("-open-new-tab") {
            didHandleLaunchTab = true
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                showNewTabSheet = true
            }
            return
        }
        if args.contains("-open-sessions") {
            didHandleLaunchTab = true
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                showSessionsSheet = true
            }
            return
        }
        if let pending = client.pendingOpenTabQuery, !pending.isEmpty, !client.tabs.isEmpty {
            didHandleLaunchTab = true
            openTabMatching(pending)
            client.pendingOpenTabQuery = nil
            return
        }
        if let idx = args.firstIndex(of: "-open-tab"),
           idx + 1 < args.count,
           !client.tabs.isEmpty {
            let target = args[idx + 1]
            let prevCount = navPath.count
            let prevSplit = splitSelectedTabId
            openTabMatching(target)
            if navPath.count > prevCount || splitSelectedTabId != prevSplit {
                didHandleLaunchTab = true
            }
        }
    }

    @ViewBuilder
    private func sectionHeader(_ section: SectionGroup) -> some View {
        HStack(spacing: 8) {
            if let h = section.harness {
                HarnessLogoView(harness: h, size: 13)
            }

            Text(section.title)
                .font(.caption.weight(.bold))
                .textCase(section.title.contains("@") ? nil : .uppercase)
                .foregroundStyle(GodTermTheme.faint)
                .lineLimit(1)

            if let accSub = section.account?.displaySubtitle {
                Text("· \(accSub)")
                    .font(.caption2)
                    .foregroundStyle(GodTermTheme.faint.opacity(0.8))
                    .lineLimit(1)
            }

            Spacer(minLength: 4)

            if let acc = section.account, let left = acc.bestLeftPct {
                HStack(spacing: 5) {
                    QuotaMeterBar(leftPct: left, width: 44, height: 4)
                    Text("\(left)%")
                        .font(.caption2.monospacedDigit().weight(.semibold))
                        .foregroundStyle(GodTermTheme.quotaColor(leftPct: left))
                }
            }

            Text("\(section.tabs.count)")
                .font(.caption2.monospacedDigit().weight(.semibold))
                .foregroundStyle(GodTermTheme.dim)
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(GodTermTheme.surfaceElevated, in: Capsule())

            if grouping == .project, let folder = section.folder {
                Button {
                    Haptics.light()
                    newTabPresetDir = folder
                    showNewTabSheet = true
                } label: {
                    Image(systemName: "plus")
                        .font(.caption2.weight(.bold))
                        .foregroundStyle(GodTermTheme.sage)
                        .padding(4)
                        .background(GodTermTheme.sage.opacity(0.14), in: Circle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 4)
        .padding(.top, 2)
    }

    @ViewBuilder
    private func tabContextMenuButtons(for tab: GodTermTab) -> some View {
        Button {
            Haptics.light()
            actionSheetTab = tab
        } label: {
            Label("All Tab Actions…", systemImage: "slider.horizontal.3")
        }

        if client.isAuthExpired(for: tab).expired || ["claude", "grok"].contains(tab.harness.lowercased()) {
            Button {
                Haptics.light()
                reloginTab = tab
            } label: {
                Label("Re-login Account", systemImage: "person.badge.key.fill")
            }
        }

        Divider()

        Button {
            Task { await client.togglePin(tab: tab) }
        } label: {
            Label(tab.pinned ? "Unpin" : "Pin", systemImage: tab.pinned ? "pin.slash" : "pin")
        }

        Button {
            renamingTab = tab
            renameDraft = tab.name
        } label: {
            Label("Rename", systemImage: "pencil")
        }

        Button {
            Haptics.light()
            duplicatingTab = tab
        } label: {
            Label("Duplicate Session…", systemImage: "doc.on.doc")
        }

        if !tab.otherUsableAccounts(from: client.accounts).isEmpty {
            Button {
                Haptics.light()
                movingTab = tab
            } label: {
                Label("Move to Account…", systemImage: "arrow.right.arrow.left")
            }
        }

        Button {
            if tab.isWorking {
                reloadingTab = tab
            } else {
                Task { _ = await client.reloadTab(tab) }
            }
        } label: {
            Label("Reload Tab", systemImage: "arrow.clockwise")
        }

        Button {
            Task {
                if let reopened = await client.reopenTab(tab), reopened != tab.id {
                    navigateToTab(reopened)
                }
            }
        } label: {
            Label("Reopen Tab", systemImage: "arrow.counterclockwise.circle")
        }

        Menu {
            Button {
                Task { _ = await client.pressKey("escape", in: tab) }
            } label: {
                Label("Esc (Interrupt)", systemImage: "stop.circle")
            }
            Button {
                Task { _ = await client.pressKey("ctrl_c", in: tab) }
            } label: {
                Label("Ctrl-C", systemImage: "bolt.slash.circle")
            }
        } label: {
            Label("Send Keys", systemImage: "keyboard")
        }

        Menu {
            Button {
                client.copyFolderPath(of: tab)
            } label: {
                Label("Copy Folder Path", systemImage: "folder")
            }
            if tab.hasSessionId {
                Button {
                    client.copySessionId(of: tab)
                } label: {
                    Label("Copy Session ID", systemImage: "number.square")
                }
            }
        } label: {
            Label("Copy", systemImage: "doc.on.clipboard")
        }

        Divider()

        Button(role: .destructive) {
            requestArchive(tab)
        } label: {
            Label("Archive Tab", systemImage: "archivebox")
        }

        Button(role: .destructive) {
            if tab.pinned {
                closingPinnedTab = tab
            } else {
                Task { await client.closeTab(tab) }
            }
        } label: {
            Label("Close Tab", systemImage: "xmark.circle")
        }
    }

    private func requestArchive(_ tab: GodTermTab) {
        Task {
            let res = await client.archiveTab(tab, force: false)
            if res.needsForce {
                forceArchiveTab = tab
                forceArchiveReason = res.error ?? "This tab is working. Archiving stops what it is doing."
            }
        }
    }

    private var connectionPill: some View {
        HStack(spacing: 6) {
            Circle()
                .fill(
                    client.isDemo || client.status.isReconnecting
                        ? GodTermTheme.sand
                        : GodTermTheme.sage
                )
                .frame(width: 7, height: 7)
            Text(client.isDemo ? "Demo" : (client.status.isReconnecting ? "Offline" : "Live"))
                .font(.caption.weight(.semibold))
                .foregroundStyle(GodTermTheme.fg)
                .lineLimit(1)
        }
        .fixedSize()
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
    }

    private var statusSummaryHeader: some View {
        HStack(spacing: 10) {
            summaryTile(
                value: "\(client.tabs.count)",
                label: "Active Tabs",
                color: GodTermTheme.slate
            )
            summaryTile(
                value: "\(client.tabs.filter(\.isWorking).count)",
                label: "Working",
                color: GodTermTheme.sage
            )
            Button {
                Haptics.light()
                client.selectedMainTab = 1
            } label: {
                summaryTile(
                    value: "\(client.approvals.count)",
                    label: "Approvals",
                    color: client.approvals.isEmpty ? GodTermTheme.dim : GodTermTheme.sand
                )
            }
            .buttonStyle(.plain)
        }
    }

    private func summaryTile(value: String, label: String, color: Color) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(value)
                .font(.title2.monospacedDigit().weight(.bold))
                .foregroundStyle(color)
            Text(label)
                .font(.caption2.weight(.medium))
                .foregroundStyle(GodTermTheme.dim)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(12)
        .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(GodTermTheme.border, lineWidth: 1))
    }

    private var filterStrip: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(TabFilter.allCases) { filter in
                    let active = selectedFilter == filter
                    Button {
                        Haptics.light()
                        withAnimation(.easeInOut(duration: 0.16)) {
                            selectedFilter = filter
                            if filter != .working { showCustomTimePicker = false }
                        }
                    } label: {
                        Text(filter.rawValue)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(active ? .white : GodTermTheme.dim)
                            .padding(.horizontal, 13)
                            .padding(.vertical, 7)
                            .background(active ? GodTermTheme.surfaceElevated : GodTermTheme.surface, in: Capsule())
                            .overlay(Capsule().stroke(active ? GodTermTheme.orbGlow.opacity(0.65) : GodTermTheme.border, lineWidth: 1))
                    }
                }
            }
        }
    }

    private var workingTimeframeStrip: some View {
        VStack(alignment: .leading, spacing: 8) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(WorkingTimeframe.allCases) { tf in
                        let isCustom = tf == .custom
                        let active = workingTimeframe == tf || (isCustom && showCustomTimePicker)
                        let label = isCustom
                            ? (workingTimeframe == .custom ? tf.chipLabel(customValue: customTimeValue, customUnit: customTimeUnit) : "Custom")
                            : tf.rawValue
                        Button {
                            Haptics.light()
                            withAnimation(.easeInOut(duration: 0.15)) {
                                if isCustom {
                                    showCustomTimePicker.toggle()
                                } else {
                                    workingTimeframe = tf
                                    showCustomTimePicker = false
                                }
                            }
                        } label: {
                            Text(label)
                                .font(.caption2.weight(active ? .bold : .medium))
                                .foregroundStyle(active ? .white : GodTermTheme.dim)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(
                                    active ? GodTermTheme.orbFill : GodTermTheme.surface,
                                    in: Capsule()
                                )
                                .overlay(
                                    Capsule().stroke(
                                        active ? GodTermTheme.orbGlow.opacity(0.7) : GodTermTheme.border,
                                        style: isCustom && !active
                                            ? StrokeStyle(lineWidth: 1, dash: [3, 2])
                                            : StrokeStyle(lineWidth: 1)
                                    )
                                )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            if showCustomTimePicker {
                HStack(spacing: 8) {
                    Text("Last")
                        .font(.caption.weight(.medium))
                        .foregroundStyle(GodTermTheme.dim)

                    Stepper(value: $customTimeValue, in: 1...365) {
                        Text("\(customTimeValue)")
                            .font(.caption.monospacedDigit().weight(.bold))
                            .foregroundStyle(GodTermTheme.fg)
                            .frame(minWidth: 28, alignment: .trailing)
                    }
                    .fixedSize()

                    Picker("Unit", selection: $customTimeUnit) {
                        ForEach(CustomTimeUnit.allCases) { u in
                            Text(u.rawValue).tag(u)
                        }
                    }
                    .pickerStyle(.segmented)
                    .frame(maxWidth: 165)

                    Button("Apply") {
                        Haptics.light()
                        withAnimation(.easeInOut(duration: 0.15)) {
                            workingTimeframe = .custom
                            showCustomTimePicker = false
                        }
                    }
                    .font(.caption.weight(.bold))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 11)
                    .padding(.vertical, 6)
                    .background(GodTermTheme.orbGlow, in: Capsule())
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(GodTermTheme.surface, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
            }
        }
    }

    private var emptyState: some View {
        VStack(spacing: 12) {
            Image(systemName: "tray")
                .font(.largeTitle)
                .foregroundStyle(GodTermTheme.faint)
            Text("No matching tabs")
                .font(.headline)
                .foregroundStyle(GodTermTheme.fg)
            Text(selectedHarness != nil
                 ? "No \(GodTermTheme.harnessDisplayName(selectedHarness!)) tabs match this filter."
                 : "Adjust your filter or tap + to open a new agent tab.")
                .font(.caption)
                .foregroundStyle(GodTermTheme.dim)
            if selectedHarness != nil || selectedFilter != .all || !searchText.isEmpty {
                Button("Reset Filters") {
                    selectedHarness = nil
                    selectedFilter = .all
                    searchText = ""
                }
                .font(.caption.weight(.semibold))
                .foregroundStyle(GodTermTheme.sage)
                .padding(.top, 2)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 48)
    }
}

private struct TabRowCard: View {
    let tab: GodTermTab
    var accountDisplayName: String? = nil

    private var statusColor: Color {
        if tab.needsAttention { return GodTermTheme.sand }
        if tab.isWorking { return GodTermTheme.sage }
        return GodTermTheme.dim
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center, spacing: 8) {
                HarnessBadgeView(harness: tab.harness, boxSize: 26, cornerRadius: 7)

                Text(tab.name)
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(1)

                if tab.pinned {
                    Image(systemName: "pin.fill")
                        .font(.system(size: 10))
                        .foregroundStyle(GodTermTheme.faint)
                }

                if tab.queuedPrompts > 0 {
                    Text("+\(tab.queuedPrompts)")
                        .font(.system(size: 10, weight: .bold, design: .monospaced))
                        .foregroundStyle(GodTermTheme.slate)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 2)
                        .background(GodTermTheme.slate.opacity(0.16), in: Capsule())
                }

                Spacer(minLength: 4)

                // Active loops / scheduled jobs dots matching GodTerm Web
                if tab.activeIndicatorCount > 0 || tab.pausedIndicatorCount > 0 {
                    HStack(spacing: 3) {
                        ForEach(0..<tab.activeIndicatorCount, id: \.self) { _ in
                            Circle()
                                .fill(GodTermTheme.sage)
                                .frame(width: 5, height: 5)
                        }
                        ForEach(0..<tab.pausedIndicatorCount, id: \.self) { _ in
                            Circle()
                                .fill(GodTermTheme.faint)
                                .frame(width: 5, height: 5)
                        }
                    }
                }

                HStack(spacing: 5) {
                    Circle()
                        .fill(statusColor)
                        .frame(width: 6, height: 6)
                    Text(tab.statusText)
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(statusColor)
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 3)
                .background(statusColor.opacity(0.13), in: Capsule())

                // Reserve space for the overlaid Tab Actions button so status pill never collides
                Color.clear
                    .frame(width: 26, height: 24)
            }

            if !tab.preview.isEmpty {
                Text(Self.cleanPreview(tab.preview))
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.dim)
                    .lineLimit(2)
            }

            HStack(spacing: 7) {
                Label(tab.folder, systemImage: "folder")
                    .font(.caption2)
                    .foregroundStyle(GodTermTheme.faint)
                    .lineLimit(1)

                if let git = tab.gitFacts {
                    HStack(spacing: 3) {
                        Image(systemName: "arrow.triangle.branch")
                            .font(.system(size: 9))
                        Text(git.branch)
                            .lineLimit(1)
                        if git.dirty > 0 {
                            Text("+\(git.dirty)")
                                .foregroundStyle(GodTermTheme.sand)
                        }
                        if git.unpushed > 0 {
                            Text("↑\(git.unpushed)")
                                .foregroundStyle(GodTermTheme.sage)
                        }
                        if git.behind > 0 {
                            Text("↓\(git.behind)")
                                .foregroundStyle(GodTermTheme.coral)
                        }
                        if tab.isGitHazard {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .font(.system(size: 9))
                                .foregroundStyle(GodTermTheme.coral)
                        }
                    }
                    .font(.caption2.monospacedDigit())
                    .foregroundStyle(GodTermTheme.slate)
                }

                Spacer(minLength: 4)

                if let accountDisplayName, !accountDisplayName.isEmpty {
                    Text(accountDisplayName)
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(GodTermTheme.dim)
                        .lineLimit(1)
                } else if !tab.model.isEmpty {
                    Text(tab.model)
                        .font(.system(size: 10, weight: .medium, design: .monospaced))
                        .foregroundStyle(GodTermTheme.faint)
                        .lineLimit(1)
                } else {
                    Text(GodTermTheme.harnessDisplayName(tab.harness))
                        .font(.caption2.weight(.medium))
                        .foregroundStyle(GodTermTheme.harnessColor(tab.harness).opacity(0.85))
                }
            }
        }
        .padding(14)
        .contentShape(Rectangle())
    }

    private static func cleanPreview(_ raw: String) -> String {
        var s = raw
        s = s.replacingOccurrences(of: "**", with: "")
        s = s.replacingOccurrences(of: "__", with: "")
        s = s.replacingOccurrences(of: "`", with: "")
        s = s.replacingOccurrences(of: "### ", with: "")
        s = s.replacingOccurrences(of: "## ", with: "")
        s = s.replacingOccurrences(of: "# ", with: "")
        return s.components(separatedBy: .whitespacesAndNewlines)
            .filter { !$0.isEmpty }
            .joined(separator: " ")
    }
}
