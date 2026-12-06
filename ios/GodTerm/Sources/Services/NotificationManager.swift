import Foundation
import UserNotifications
import UIKit

@MainActor
final class NotificationManager: NSObject, ObservableObject, UNUserNotificationCenterDelegate {
    static let shared = NotificationManager()

    static let approvalCategoryId = "GODTERM_APPROVAL"
    static let approveActionId = "GODTERM_APPROVE"
    static let denyActionId = "GODTERM_DENY"

    @Published var enabled: Bool {
        didSet {
            UserDefaults.standard.set(enabled, forKey: "godterm.ios.notifications.enabled")
            if enabled {
                requestPermission()
            }
        }
    }
    @Published var authorizationStatus: UNAuthorizationStatus = .notDetermined

    weak var client: GodTermClient?

    private var lastStates: [Int: String] = [:]
    private var notifiedApprovalIds: Set<String> = []

    override init() {
        self.enabled = UserDefaults.standard.object(forKey: "godterm.ios.notifications.enabled") as? Bool ?? true
        super.init()
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        registerCategories()
        refreshAuthorizationStatus()
    }

    func registerCategories() {
        let approve = UNNotificationAction(
            identifier: Self.approveActionId,
            title: "Approve",
            options: [.authenticationRequired]
        )
        let deny = UNNotificationAction(
            identifier: Self.denyActionId,
            title: "Deny",
            options: [.destructive, .authenticationRequired]
        )
        let category = UNNotificationCategory(
            identifier: Self.approvalCategoryId,
            actions: [approve, deny],
            intentIdentifiers: [],
            options: []
        )
        UNUserNotificationCenter.current().setNotificationCategories([category])
    }

    func requestPermission() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { [weak self] _, _ in
            Task { @MainActor in
                self?.refreshAuthorizationStatus()
            }
        }
    }

    func refreshAuthorizationStatus() {
        UNUserNotificationCenter.current().getNotificationSettings { [weak self] settings in
            Task { @MainActor in
                self?.authorizationStatus = settings.authorizationStatus
            }
        }
    }

    /// Observes live tab & approval transitions and schedules local iOS notifications when backgrounded.
    func observe(tabs: [GodTermTab], approvals: [GodTermApproval]) {
        guard enabled else { return }
        let isBackground = UIApplication.shared.applicationState != .active

        for tab in tabs {
            let state = tab.state.lowercased()
            let prev = lastStates[tab.uid]
            lastStates[tab.uid] = state
            guard isBackground, let prev else { continue }

            if prev == "working" && state == "ready" {
                scheduleNotification(
                    id: "done-\(tab.uid)-\(Int(Date().timeIntervalSince1970))",
                    title: "\(tab.name) finished",
                    body: tab.preview.isEmpty ? "\(GodTermTheme.harnessDisplayName(tab.harness)) is ready for your next prompt." : tab.preview,
                    categoryId: nil,
                    userInfo: ["tabId": tab.id, "tabUid": tab.uid]
                )
            }
        }

        let liveIds = Set(approvals.map(\.id))
        notifiedApprovalIds = notifiedApprovalIds.intersection(liveIds)

        guard isBackground else { return }
        for approval in approvals where !notifiedApprovalIds.contains(approval.id) {
            notifiedApprovalIds.insert(approval.id)
            scheduleNotification(
                id: "approval-\(approval.id)",
                title: "Approval needed · \(approval.tabName)",
                body: approval.question.isEmpty ? "Tap to review \(approval.tool)" : approval.question,
                categoryId: Self.approvalCategoryId,
                userInfo: [
                    "approvalId": approval.id,
                    "tabUid": approval.tabUid ?? 0,
                ]
            )
        }
    }

    private func scheduleNotification(
        id: String,
        title: String,
        body: String,
        categoryId: String?,
        userInfo: [AnyHashable: Any]
    ) {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.sound = .default
        content.userInfo = userInfo
        if let categoryId {
            content.categoryIdentifier = categoryId
        }
        let req = UNNotificationRequest(identifier: id, content: content, trigger: nil)
        UNUserNotificationCenter.current().add(req, withCompletionHandler: nil)
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .sound])
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        let actionId = response.actionIdentifier
        let info = response.notification.request.content.userInfo
        let approvalId = info["approvalId"] as? String
        let tabId = info["tabId"] as? String

        Task { @MainActor in
            guard let client = NotificationManager.shared.client else {
                completionHandler()
                return
            }
            if let approvalId,
               let approval = client.approvals.first(where: { $0.id == approvalId }) {
                if actionId == Self.approveActionId {
                    await client.answerApproval(approval, choice: "yes")
                } else if actionId == Self.denyActionId {
                    await client.answerApproval(approval, choice: "no")
                } else {
                    client.selectedMainTab = 1
                }
            } else if let tabId {
                client.pendingOpenTabQuery = tabId
                client.selectedMainTab = 0
            }
            completionHandler()
        }
    }
}
