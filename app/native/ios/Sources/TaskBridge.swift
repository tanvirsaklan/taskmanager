import Foundation
import UIKit
import UniformTypeIdentifiers
import UserNotifications

/// The single entry point called from Rust: one JSON request, one JSON reply.
///
/// Replies are `{"ok": ...}` or `{"error": "message"}`. Nothing here blocks:
/// UI work is dispatched to the main queue and Rust polls for the outcome.
@objc(TaskBridge)
public class TaskBridge: NSObject {
    @objc public func invoke(_ request: String) -> String {
        Notifications.install()
        do {
            guard let data = request.data(using: .utf8),
                  let json = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let op = json["op"] as? String
            else { throw BridgeError("Invalid request") }
            return reply(["ok": try handle(op, json)])
        } catch let error as BridgeError {
            return reply(["error": error.message])
        } catch {
            return reply(["error": error.localizedDescription])
        }
    }

    private func reply(_ object: [String: Any]) -> String {
        guard let data = try? JSONSerialization.data(withJSONObject: object),
              let text = String(data: data, encoding: .utf8)
        else { return "{\"error\":\"Could not encode the reply\"}" }
        return text
    }

    private func handle(_ op: String, _ json: [String: Any]) throws -> Any {
        switch op {
        case "data_dir":
            return try Files.dataDirectory().path
        case "now":
            let parts = Calendar(identifier: .gregorian)
                .dateComponents([.year, .month, .day, .hour, .minute], from: Date())
            return [
                "year": parts.year ?? 1970, "month": parts.month ?? 1, "day": parts.day ?? 1,
                "hour": parts.hour ?? 0, "minute": parts.minute ?? 0,
            ]
        case "system_theme":
            // WKWebView already follows the system appearance through CSS.
            return ["dark": NSNull()]
        case "set_theme":
            let style: UIUserInterfaceStyle
            switch json["theme"] as? String ?? "system" {
            case "light": style = .light
            case "dark": style = .dark
            default: style = .unspecified
            }
            DispatchQueue.main.async {
                UIApplication.shared.connectedScenes
                    .compactMap { $0 as? UIWindowScene }
                    .flatMap { $0.windows }
                    .forEach { $0.overrideUserInterfaceStyle = style }
                UIApplication.shared.windows.forEach { $0.overrideUserInterfaceStyle = style }
            }
            return true
        case "notify_status":
            Notifications.refresh()
            return ["permission": Notifications.permission, "exact": true] as [String: Any]
        case "notify_request":
            Notifications.request()
            return true
        case "exact_settings":
            return true
        case "notify_sync":
            guard let items = json["items"] as? [[String: Any]] else {
                throw BridgeError("Missing items")
            }
            return Notifications.sync(items)
        case "notify_test":
            Notifications.test()
            return true
        case "export_file":
            guard let path = json["path"] as? String else { throw BridgeError("Missing path") }
            try Picker.export(URL(fileURLWithPath: path))
            return true
        case "import_file":
            let max = (json["max_bytes"] as? NSNumber)?.intValue ?? 0
            try Picker.importFile(maxBytes: max)
            return true
        case "picker_result":
            return Picker.take()
        default:
            throw BridgeError("Unknown operation \(op)")
        }
    }
}

struct BridgeError: Error {
    let message: String
    init(_ message: String) { self.message = message }
}

enum Files {
    /// Private storage, left out of iCloud and computer backups: data leaves the
    /// phone only through the encrypted export.
    static func dataDirectory() throws -> URL {
        let base = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask,
            appropriateFor: nil, create: true)
        var directory = base.appendingPathComponent("TaskManager", isDirectory: true)
        try FileManager.default.createDirectory(
            at: directory, withIntermediateDirectories: true,
            attributes: [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication])
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try directory.setResourceValues(values)
        return directory
    }
}

/// Shows alerts while the app is open too.
final class NotificationPresenter: NSObject, UNUserNotificationCenterDelegate {
    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification,
        withCompletionHandler completionHandler:
            @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .list, .sound])
    }
}

enum Notifications {
    private static let presenter = NotificationPresenter()
    private static let lock = NSLock()
    private static var cachedPermission = "unknown"
    private static var center: UNUserNotificationCenter { .current() }

    static func install() {
        center.delegate = presenter
    }

    static var permission: String {
        lock.lock()
        defer { lock.unlock() }
        return cachedPermission
    }

    /// The system answers asynchronously; the next poll sees the new value.
    static func refresh() {
        center.getNotificationSettings { settings in
            let value: String
            switch settings.authorizationStatus {
            case .authorized, .provisional, .ephemeral: value = "granted"
            case .notDetermined: value = "prompt"
            default: value = "denied"
            }
            lock.lock()
            cachedPermission = value
            lock.unlock()
        }
    }

    static func request() {
        center.getNotificationSettings { settings in
            if settings.authorizationStatus == .denied {
                // iOS asks only once; afterwards the switch lives in Settings.
                DispatchQueue.main.async {
                    if let url = URL(string: UIApplication.openSettingsURLString) {
                        UIApplication.shared.open(url)
                    }
                }
            } else {
                center.requestAuthorization(options: [.alert, .sound, .badge]) { _, _ in
                    refresh()
                }
            }
        }
    }

    static func sync(_ items: [[String: Any]]) -> Int {
        center.removeAllPendingNotificationRequests()
        var count = 0
        for item in items {
            guard let id = item["id"] as? String,
                  let title = item["title"] as? String,
                  let body = item["body"] as? String,
                  let year = item["year"] as? Int,
                  let month = item["month"] as? Int,
                  let day = item["day"] as? Int,
                  let hour = item["hour"] as? Int,
                  let minute = item["minute"] as? Int
            else { continue }
            // No fixed time zone: fires at this wall-clock time wherever the user is.
            let when = DateComponents(
                calendar: Calendar(identifier: .gregorian),
                year: year, month: month, day: day, hour: hour, minute: minute)
            let trigger = UNCalendarNotificationTrigger(dateMatching: when, repeats: false)
            center.add(UNNotificationRequest(
                identifier: id, content: content(title, body), trigger: trigger))
            count += 1
        }
        return count
    }

    static func test() {
        center.add(UNNotificationRequest(
            identifier: "test",
            content: content(
                "Notifications work", "Reminders and deadlines will appear like this."),
            trigger: UNTimeIntervalNotificationTrigger(timeInterval: 1, repeats: false)))
    }

    private static func content(_ title: String, _ body: String) -> UNMutableNotificationContent {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.sound = .default
        return content
    }
}

/// State of the system "save to Files" and "open" dialogs, polled by Rust.
enum Picker {
    private static let lock = NSLock()
    private static var state = "idle"
    private static var path = ""
    private static var message = ""

    private static func begin() throws {
        lock.lock()
        defer { lock.unlock() }
        if state == "pending" { throw BridgeError("A file dialog is already open.") }
        state = "pending"
        path = ""
        message = ""
    }

    static func finish(_ newState: String, path newPath: String = "", message text: String = "") {
        lock.lock()
        defer { lock.unlock() }
        state = newState
        path = newPath
        message = text
    }

    static func take() -> [String: String] {
        lock.lock()
        defer { lock.unlock() }
        let result = ["state": state, "path": path, "message": message]
        if state != "pending" { state = "idle" }
        return result
    }

    static func export(_ source: URL) throws {
        let root = try Files.dataDirectory().resolvingSymlinksInPath().path + "/"
        guard source.resolvingSymlinksInPath().path.hasPrefix(root) else {
            throw BridgeError("Only files owned by the app can be exported.")
        }
        try begin()
        DispatchQueue.main.async {
            PickerDelegate.present(
                UIDocumentPickerViewController(forExporting: [source], asCopy: true),
                delegate: PickerDelegate(exportSource: source, maxBytes: 0))
        }
    }

    static func importFile(maxBytes: Int) throws {
        try begin()
        DispatchQueue.main.async {
            PickerDelegate.present(
                UIDocumentPickerViewController(
                    forOpeningContentTypes: [.zip, .data], asCopy: true),
                delegate: PickerDelegate(exportSource: nil, maxBytes: maxBytes))
        }
    }
}

final class PickerDelegate: NSObject, UIDocumentPickerDelegate {
    /// The dialog holds its delegate weakly, so keep it alive here.
    private static var current: PickerDelegate?

    private let exportSource: URL?
    private let maxBytes: Int

    init(exportSource: URL?, maxBytes: Int) {
        self.exportSource = exportSource
        self.maxBytes = maxBytes
        super.init()
    }

    static func present(_ picker: UIDocumentPickerViewController, delegate: PickerDelegate) {
        let windows = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap { $0.windows }
        // Apps without a scene manifest have no window scenes.
        let all = windows.isEmpty ? UIApplication.shared.windows : windows
        var top = (all.first { $0.isKeyWindow } ?? all.first)?.rootViewController
        while let next = top?.presentedViewController { top = next }
        guard let presenter = top else {
            Picker.finish("error", message: "Could not open the file dialog.")
            return
        }
        current = delegate
        picker.delegate = delegate
        picker.allowsMultipleSelection = false
        // A swipe-to-dismiss must not lose the result.
        picker.isModalInPresentation = true
        presenter.present(picker, animated: true)
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        if let source = exportSource { try? FileManager.default.removeItem(at: source) }
        Picker.finish("cancelled")
    }

    func documentPicker(
        _ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]
    ) {
        guard let url = urls.first else {
            Picker.finish("cancelled")
            return
        }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }

        if let source = exportSource {
            defer { try? FileManager.default.removeItem(at: source) }
            // Compare when the destination is readable.
            if let saved = try? Data(contentsOf: url),
               let original = try? Data(contentsOf: source),
               saved != original {
                Picker.finish("error", message: "The saved file does not match the backup.")
            } else {
                Picker.finish("done")
            }
            return
        }

        do {
            let tooLarge = BridgeError("The file is too large to be a backup.")
            let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
            guard size <= maxBytes else { throw tooLarge }
            let bytes = try Data(contentsOf: url)
            guard bytes.count <= maxBytes else { throw tooLarge }
            let copy = try Files.dataDirectory().appendingPathComponent("import.zip")
            try bytes.write(to: copy, options: .atomic)
            Picker.finish("done", path: copy.path)
        } catch let error as BridgeError {
            Picker.finish("error", message: error.message)
        } catch {
            Picker.finish("error", message: error.localizedDescription)
        }
    }
}
