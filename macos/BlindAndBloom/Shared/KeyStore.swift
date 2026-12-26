import Foundation
import Security

#if os(macOS)
/// Stores the API key in a private file under Application Support (mode 0600).
///
/// It used to live in the login keychain, but the app is signed ad hoc, so every rebuild has a new
/// code signature. The keychain ties "Always Allow" to that signature, which meant a password
/// prompt after every reinstall. The key only reaches a server on this Mac, so a file readable by
/// this user alone is enough. A key left in the keychain by an older build is moved over once.
enum KeyStore {
    private static let bundleID = Bundle.main.bundleIdentifier ?? "com.elliot489.BlindAndBloom"

    /// Each bundle id gets its own folder, so a test copy (e.g. a .test bundle id) can never
    /// overwrite the real key.
    private static let fileURL: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return base.appendingPathComponent(bundleID, isDirectory: true).appendingPathComponent("api-key")
    }()

    static func read() -> String? {
        if let d = try? Data(contentsOf: fileURL), let s = String(data: d, encoding: .utf8) {
            let key = s.trimmingCharacters(in: .whitespacesAndNewlines)
            return key.isEmpty ? nil : key
        }
        // One-time move from the keychain (this read may prompt once more on an older install).
        guard let old = LegacyKeychain.read(), !old.isEmpty else { return nil }
        write(old)
        return old
    }

    static func write(_ value: String) {
        let fm = FileManager.default
        let value = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.isEmpty else {
            try? fm.removeItem(at: fileURL)
            return
        }
        let dir = fileURL.deletingLastPathComponent()
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        // Create the file 0600 before any bytes go in, so the key is never briefly world-readable.
        if !fm.fileExists(atPath: fileURL.path) {
            fm.createFile(atPath: fileURL.path, contents: nil, attributes: [.posixPermissions: 0o600])
        }
        try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: fileURL.path)
        if let h = try? FileHandle(forWritingTo: fileURL) {
            try? h.truncate(atOffset: 0)
            try? h.write(contentsOf: Data(value.utf8))
            try? h.close()
        }
    }
}

/// Read-only access to the keychain item older builds wrote, for the one-time move.
private enum LegacyKeychain {
    private static let service: String = {
        let id = Bundle.main.bundleIdentifier ?? "com.elliot489.BlindAndBloom"
        return id == "com.elliot489.BlindAndBloom" ? "BlindAndBloom.api-key" : "\(id).api-key"
    }()

    static func read() -> String? {
        let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword,
                                kSecAttrService as String: service,
                                kSecReturnData as String: true,
                                kSecMatchLimit as String: kSecMatchLimitOne]
        var out: AnyObject?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
        return String(data: d, encoding: .utf8)
    }
}
#else

/// On iPhone the API key lives in the keychain, on this device only. Apps there keep a stable
/// signing identity, so none of the Mac's re-prompting applies.
enum KeyStore {
    private static let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "BlindAndBloom.api-key",
        kSecAttrAccount as String: "api-key",
    ]

    static func read() -> String? {
        var q = query
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var out: AnyObject?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
        return String(data: d, encoding: .utf8)
    }

    static func write(_ value: String) {
        let value = value.trimmingCharacters(in: .whitespacesAndNewlines)
        SecItemDelete(query as CFDictionary)
        guard !value.isEmpty else { return }
        var q = query
        q[kSecValueData as String] = Data(value.utf8)
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        SecItemAdd(q as CFDictionary, nil)
    }
}
#endif
