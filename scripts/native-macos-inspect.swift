import AppKit
import ApplicationServices
import CryptoKit
import Darwin
import Foundation

// Read-only native window/pixel evidence, plus an explicit normal application quit.
// This helper never requests Accessibility or Screen Recording consent on CI.
func emit(_ value: Any) throws {
    let data = try JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
    print(String(decoding: data, as: UTF8.self))
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(2)
}

let arguments = Array(CommandLine.arguments.dropFirst())
guard arguments.count == 2 else { fail("Usage: native-macos-inspect inspect|focus|quit|image PID|PNG") }
if arguments[0] == "image" {
    let imageData = try Data(contentsOf: URL(fileURLWithPath: arguments[1]))
    guard let image = NSBitmapImageRep(data: imageData), let pixels = image.bitmapData else {
        fail("Native screenshot is not a readable bitmap")
    }
    var colors = Set<String>()
    var brightness: [Double] = []
    // Exclude the native title bar, including Retina scaling, so a decorated
    // but blank GPU surface cannot pass on title text or traffic-light pixels.
    for y in stride(from: 96, to: image.pixelsHigh - 24, by: 19) {
        for x in stride(from: 24, to: image.pixelsWide - 24, by: 19) {
            guard let color = image.colorAt(x: x, y: y)?.usingColorSpace(NSColorSpace.deviceRGB) else { continue }
            colors.insert("\(Int(color.redComponent * 255)),\(Int(color.greenComponent * 255)),\(Int(color.blueComponent * 255))")
            let red = Double(color.redComponent) * 0.2126
            let green = Double(color.greenComponent) * 0.7152
            let blue = Double(color.blueComponent) * 0.0722
            brightness.append(red + green + blue)
        }
    }
    let average = brightness.reduce(0, +) / Double(max(1, brightness.count))
    let deviation = sqrt(brightness.map { pow($0 - average, 2) }.reduce(0, +) / Double(max(1, brightness.count)))
    let bytes = Data(bytes: pixels, count: image.bytesPerRow * image.pixelsHigh)
    try emit([
        "width": image.pixelsWide, "height": image.pixelsHigh,
        "sampled_colors": colors.count, "brightness_standard_deviation": deviation,
        "sample_top_exclusion_pixels": 96,
        "pixel_sha256": SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined(),
    ])
} else {
    guard let pid = Int32(arguments[1]), pid > 0 else { fail("A positive process identifier is required") }
    switch arguments[0] {
    case "focus":
        guard let application = NSRunningApplication(processIdentifier: pid) else {
            fail("The requested native application is not registered")
        }
        try emit(["activated": application.activate(options: [.activateAllWindows])])
    case "quit":
        guard let application = NSRunningApplication(processIdentifier: pid) else {
            fail("The requested native application is not registered")
        }
        try emit(["normal_quit_requested": application.terminate()])
    case "inspect":
        // A live child process can precede its AppKit/LaunchServices registration.
        // Return the observed state so the caller's bounded startup wait can poll.
        let application = NSRunningApplication(processIdentifier: pid)
        let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        let windows = list.filter { ($0[kCGWindowOwnerPID as String] as? Int32) == pid && ($0[kCGWindowLayer as String] as? Int) == 0 }
        try emit([
            "application_registered": application != nil,
            "accessibility_trusted": AXIsProcessTrusted(),
            "screen_capture_preflight": CGPreflightScreenCaptureAccess(),
            "windows": windows.map { item in [
                "id": item[kCGWindowNumber as String] ?? 0,
                "title": item[kCGWindowName as String] ?? "",
                "bounds": item[kCGWindowBounds as String] ?? [:],
                "owner_pid": pid,
            ] },
        ])
    default:
        fail("Unsupported native inspection operation")
    }
}
