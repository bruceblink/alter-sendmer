import AppKit
import ApplicationServices
import Darwin
import Foundation

// Probe only: no host messages, clipboard writes, input, display changes, or
// permission requests. The only mutation is an explicit normal application quit.
// Public API references:
// https://developer.apple.com/documentation/applicationservices/axuielement_h
// https://developer.apple.com/documentation/coregraphics/quartz-display-services
struct ProbeError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

func emit(_ value: Any) throws {
    let data = try JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
    FileHandle.standardOutput.write(data + Data([10]))
}

func attribute(_ element: AXUIElement, _ name: String) -> (AXError, CFTypeRef?) {
    var value: CFTypeRef?
    let result = AXUIElementCopyAttributeValue(element, name as CFString, &value)
    return (result, value)
}

func elements(_ value: CFTypeRef?) -> [AXUIElement] {
    guard let value else { return [] }
    if CFGetTypeID(value) == AXUIElementGetTypeID() {
        return [value as! AXUIElement]
    }
    return value as? [AXUIElement] ?? []
}

func bounds(_ element: AXUIElement) -> [String: Double]? {
    guard let position = attribute(element, "AXPosition").1,
          let size = attribute(element, "AXSize").1,
          CFGetTypeID(position) == AXValueGetTypeID(),
          CFGetTypeID(size) == AXValueGetTypeID() else { return nil }
    var point = CGPoint.zero
    var dimensions = CGSize.zero
    guard AXValueGetValue(position as! AXValue, .cgPoint, &point),
          AXValueGetValue(size as! AXValue, .cgSize, &dimensions) else { return nil }
    return ["x": Double(point.x), "y": Double(point.y),
            "width": Double(dimensions.width), "height": Double(dimensions.height)]
}

func rectangle(_ value: CGRect) -> [String: Double] {
    ["x": Double(value.origin.x), "y": Double(value.origin.y),
     "width": Double(value.width), "height": Double(value.height)]
}

func stringList(_ element: AXUIElement, actions: Bool) -> (AXError, [String]) {
    var values: CFArray?
    let error = actions
        ? AXUIElementCopyActionNames(element, &values)
        : AXUIElementCopyAttributeNames(element, &values)
    return (error, values as? [String] ?? [])
}

func describe(_ element: AXUIElement, index: Int, parent: Int?, relation: String) -> [String: Any] {
    let (attributeError, names) = stringList(element, actions: false)
    let (actionError, actions) = stringList(element, actions: true)
    var row: [String: Any] = [
        "index": index, "parent": parent.map { $0 as Any } ?? NSNull(),
        "relation": relation, "attributes": names, "actions": actions,
        "attributes_error": attributeError.rawValue, "actions_error": actionError.rawValue,
        "bounds": bounds(element).map { $0 as Any } ?? NSNull(),
    ]
    var errors: [String: Int32] = [:]
    for (name, key) in [
        ("AXRole", "role"), ("AXSubrole", "subrole"), ("AXTitle", "title"),
        ("AXDescription", "description"), ("AXHelp", "help"), ("AXIdentifier", "identifier"),
        ("AXEnabled", "enabled"), ("AXFocused", "focused"), ("AXValue", "value"),
    ] where names.contains(name) {
        let (error, value) = attribute(element, name)
        if error != .success { errors[name] = error.rawValue; continue }
        if let text = value as? String {
            row[key] = String(text.prefix(4096))
            if text.count > 4096 { row[key + "_truncated"] = true }
        } else if let number = value as? NSNumber {
            row[key] = number
        }
    }
    if names.contains("AXValue") {
        var settable = DarwinBoolean(false)
        let error = AXUIElementIsAttributeSettable(element, "AXValue" as CFString, &settable)
        row["value_settable"] = error == .success ? settable.boolValue as Any : NSNull()
        row["value_settable_error"] = error.rawValue
    }
    row["read_errors"] = errors
    return row
}

struct AXTree {
    var elements: [AXUIElement]
    var rows: [[String: Any]]
    var truncated: Bool
    var reason: String
}

func collectTree(_ pid: pid_t) -> AXTree {
    let root = AXUIElementCreateApplication(pid)
    var found: [AXUIElement] = [root]
    var parents: [Int?] = [nil]
    var relations = ["application"]
    var depths = [0]
    var buckets: [CFHashCode: [Int]] = [CFHash(root): [0]]
    var rows: [[String: Any]] = []
    let deadline = Date().addingTimeInterval(15)
    var reason = ""
    var cursor = 0
    while cursor < found.count {
        if Date() >= deadline { reason = "AX traversal exceeded 15 seconds"; break }
        var row = describe(found[cursor], index: cursor, parent: parents[cursor], relation: relations[cursor])
        var edges: [[String: Any]] = []
        let names = row["attributes"] as? [String] ?? []
        for name in ["AXWindows", "AXChildren", "AXContents", "AXSheets"] where names.contains(name) {
            let (error, value) = attribute(found[cursor], name)
            if error != .success {
                edges.append(["attribute": name, "error": error.rawValue])
                continue
            }
            for child in elements(value) {
                let hash = CFHash(child)
                if let existing = (buckets[hash] ?? []).first(where: { CFEqual(found[$0], child) }) {
                    edges.append(["attribute": name, "index": existing])
                    continue
                }
                if found.count >= 3000 || depths[cursor] >= 40 {
                    reason = "AX traversal reached its node or depth bound"
                    continue
                }
                let next = found.count
                found.append(child)
                parents.append(cursor)
                depths.append(depths[cursor] + 1)
                relations.append(name)
                buckets[hash, default: []].append(next)
                edges.append(["attribute": name, "index": next])
            }
        }
        row["edges"] = edges
        rows.append(row)
        cursor += 1
    }
    return AXTree(elements: found, rows: rows, truncated: !reason.isEmpty, reason: reason)
}

func windowInspection(_ pid: pid_t) -> [String: Any] {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    let windows = all.filter {
        ($0[kCGWindowOwnerPID as String] as? NSNumber)?.int32Value == pid
            && ($0[kCGWindowLayer as String] as? NSNumber)?.intValue == 0
    }.map { item -> [String: Any] in
        let raw = item[kCGWindowBounds as String] as? [String: Any] ?? [:]
        var frame: [String: Double] = [:]
        for (source, target) in [("X", "x"), ("Y", "y"), ("Width", "width"), ("Height", "height")] {
            if let number = raw[source] as? NSNumber { frame[target] = number.doubleValue }
        }
        return [
            "id": item[kCGWindowNumber as String] ?? NSNull(),
            "title": item[kCGWindowName as String] ?? "", "owner_pid": pid,
            "bounds": frame.count == 4 ? frame as Any : NSNull(),
        ]
    }
    let trusted = AXIsProcessTrusted()
    let (axError, axWindows) = trusted
        ? attribute(AXUIElementCreateApplication(pid), "AXWindows")
        : (AXError.apiDisabled, nil)
    return [
        "application_registered": NSRunningApplication(processIdentifier: pid) != nil,
        "accessibility_trusted": trusted,
        "ax_window_count": elements(axWindows).count, "ax_windows_error": axError.rawValue,
        "screen_capture_preflight": CGPreflightScreenCaptureAccess(), "windows": windows,
    ]
}

func displayMode(_ mode: CGDisplayMode) -> [String: Any] {
    [
        "width": mode.width, "height": mode.height,
        "pixel_width": mode.pixelWidth, "pixel_height": mode.pixelHeight,
        "refresh_rate": mode.refreshRate, "io_display_mode_id": mode.ioDisplayModeID,
        "io_flags": mode.ioFlags, "usable_for_desktop_gui": mode.isUsableForDesktopGUI(),
    ]
}

func displayInventory() throws -> [String: Any] {
    var count: UInt32 = 0
    guard CGGetActiveDisplayList(0, nil, &count) == .success else {
        throw ProbeError(message: "Cannot enumerate active displays")
    }
    var ids = [CGDirectDisplayID](repeating: 0, count: Int(count))
    guard CGGetActiveDisplayList(count, &ids, &count) == .success else {
        throw ProbeError(message: "Cannot read active displays")
    }
    let displays = ids.prefix(Int(count)).map { id -> [String: Any] in
        let options = [kCGDisplayShowDuplicateLowResolutionModes as String: true] as CFDictionary
        let modes = CGDisplayCopyAllDisplayModes(id, options) as? [CGDisplayMode] ?? []
        return [
            "id": id, "bounds": rectangle(CGDisplayBounds(id)),
            "pixels_wide": CGDisplayPixelsWide(id), "pixels_high": CGDisplayPixelsHigh(id),
            "current_mode": CGDisplayCopyDisplayMode(id).map { displayMode($0) as Any } ?? NSNull(),
            "available_modes": modes.map(displayMode),
        ]
    }
    let screens = NSScreen.screens.map { screen -> [String: Any] in
        [
            "display_id": screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] ?? NSNull(),
            "frame": rectangle(screen.frame), "visible_frame": rectangle(screen.visibleFrame),
            "backing_scale_factor": screen.backingScaleFactor,
        ]
    }
    return ["displays": displays, "screens": screens, "display_modes_changed": false,
            "screen_coordinates": "NSScreen uses bottom-left; CGWindow and AX use top-left screen coordinates"]
}

func processID(_ request: [String: Any]) throws -> pid_t {
    guard let number = request["pid"] as? NSNumber, number.int32Value > 0 else {
        throw ProbeError(message: "A positive pid is required")
    }
    return number.int32Value
}

func dispatch(_ request: [String: Any]) throws -> Any {
    let operation = request["op"] as? String ?? ""
    if operation == "display_inventory" { return try displayInventory() }
    let pid = try processID(request)
    if operation == "probe" { return windowInspection(pid) }
    if operation == "close" {
        guard let application = NSRunningApplication(processIdentifier: pid) else {
            throw ProbeError(message: "The requested application is not registered")
        }
        return ["normal_quit_requested": application.terminate(), "mechanism": "NSRunningApplication.terminate"]
    }
    guard AXIsProcessTrusted() else {
        throw ProbeError(message: "AX access is unavailable; this helper does not request permission")
    }
    let tree = collectTree(pid)
    if operation == "tree" {
        return ["nodes": tree.rows, "truncated": tree.truncated, "truncation_reason": tree.reason]
    }
    guard ["find", "value"].contains(operation) else {
        throw ProbeError(message: "This probe does not implement operation \(operation)")
    }
    if tree.truncated { throw ProbeError(message: tree.reason) }
    guard let identifier = request["identifier"] as? String, !identifier.isEmpty else {
        throw ProbeError(message: "Probe find/value requires a nonempty AXIdentifier")
    }
    let matches = tree.rows.filter { ($0["identifier"] as? String) == identifier }
    if operation == "find" { return matches }
    guard matches.count == 1, let index = matches[0]["index"] as? Int else {
        throw ProbeError(message: "Expected one native element for identifier \(identifier), found \(matches.count)")
    }
    let (error, value) = attribute(tree.elements[index], "AXValue")
    guard error == .success, let text = value as? String else {
        throw ProbeError(message: "AXValue is not an available string (error \(error.rawValue))")
    }
    return text
}

// This timeout is local to the helper process. It does not modify the target app.
_ = AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), 1)
while let line = readLine() {
    do {
        guard let request = try JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else {
            throw ProbeError(message: "Expected a JSON request object")
        }
        try emit(["ok": true, "value": try dispatch(request)])
    } catch {
        let message = error.localizedDescription
        FileHandle.standardError.write(Data((message + "\n").utf8))
        do { try emit(["ok": false, "error": message]) }
        catch { exit(2) }
    }
}
