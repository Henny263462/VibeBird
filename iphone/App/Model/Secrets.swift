import Foundation
import Security

struct Secret: Codable, Equatable {
    var password: String?
    var key: String?
}

enum Secrets {
    private static func query(_ address: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "dev.henny.vibebird", kSecAttrAccount: address]
    }

    static func read(_ address: String) -> Secret {
        var found: CFTypeRef?
        let asked = query(address).merging([kSecReturnData: true, kSecMatchLimit: kSecMatchLimitOne]) { $1 }
        guard SecItemCopyMatching(asked as CFDictionary, &found) == errSecSuccess, let data = found as? Data else { return Secret() }
        return (try? JSONDecoder().decode(Secret.self, from: data)) ?? Secret()
    }

    static func write(_ secret: Secret, for address: String) {
        forget(address)
        guard let data = try? JSONEncoder().encode(secret) else { return }
        let entry = query(address).merging([
            kSecValueData: data, kSecAttrAccessible: kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        ]) { $1 }
        SecItemAdd(entry as CFDictionary, nil)
    }

    static func forget(_ address: String) {
        SecItemDelete(query(address) as CFDictionary)
    }
}
