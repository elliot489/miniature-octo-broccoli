import Foundation
import Security

/// Stores the API key in the login keychain.
enum Keychain {
    /// The shipping app keeps its original item; other builds (e.g. a .test bundle id) get their own,
    /// so a test copy can never overwrite the real key.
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

    static func write(_ value: String) {
        let base: [String: Any] = [kSecClass as String: kSecClassGenericPassword,
                                   kSecAttrService as String: service]
        SecItemDelete(base as CFDictionary)
        guard !value.isEmpty else { return }
        var add = base
        add[kSecValueData as String] = Data(value.utf8)
        SecItemAdd(add as CFDictionary, nil)
    }
}
