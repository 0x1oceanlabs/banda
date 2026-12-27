import ExpoModulesCore
import Foundation
import Security

private func failed(_ description: String) -> Exception {
  Exception(name: "LinkError", description: description, code: "ERR_LINK_FAILED")
}

private func coded(_ error: Error) -> Exception {
  guard let link = error as? LinkError else { return failed("\(error)") }
  switch link {
  case .NotStarted:
    return Exception(name: "LinkError", description: "the link is not started", code: "ERR_LINK_NOT_STARTED")
  case .Failed(let reason):
    return failed(reason)
  }
}

private func linked<T>(_ call: () throws -> T) throws -> T {
  do { return try call() } catch { throw coded(error) }
}

/// What the link's sockets hear, handed to JavaScript as `onLink`.
private final class Heard: Hears, @unchecked Sendable {
  let say: (UInt64, String, String, String) -> Void
  init(_ say: @escaping (UInt64, String, String, String) -> Void) { self.say = say }
  func onOpen(socket: UInt64, road: String) { say(socket, "open", "road", road) }
  func onText(socket: UInt64, text: String) { say(socket, "text", "text", text) }
  func onClosed(socket: UInt64, why: String) { say(socket, "closed", "why", why) }
}

/// The device's Ed25519 seed (ADR 0202, decision 5): an item of the
/// Keychain, this device's alone, readable once the phone was unlocked
/// after its start. The Secure Enclave holds no Ed25519 key. A new one
/// is made only where the Keychain has none, or has what is no seed: any
/// other answer of the Keychain fails the start and keeps the seed there
/// is, as a passing fault must not make the phone another device.
private enum DeviceSeed {
  static let query: [String: Any] = [
    kSecClass as String: kSecClassGenericPassword,
    kSecAttrService as String: "so.banda.device-seed",
    kSecAttrAccount as String: "device",
  ]

  static func get() throws -> Data {
    var found: CFTypeRef?
    var read = query
    read[kSecReturnData as String] = true
    let status = SecItemCopyMatching(read as CFDictionary, &found)
    if status == errSecSuccess, let seed = found as? Data, seed.count == 32 {
      return seed
    }
    guard status == errSecSuccess || status == errSecItemNotFound else {
      throw failed("the device's seed could not be read (\(status))")
    }
    var seed = Data(count: 32)
    let made = seed.withUnsafeMutableBytes { SecRandomCopyBytes(kSecRandomDefault, 32, $0.baseAddress!) }
    guard made == errSecSuccess else {
      throw failed("no random bytes for the device's seed")
    }
    SecItemDelete(query as CFDictionary)
    var add = query
    add[kSecValueData as String] = seed
    add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    let added = SecItemAdd(add as CFDictionary, nil)
    guard added == errSecSuccess else {
      throw failed("the device's seed could not be kept (Keychain \(added))")
    }
    return seed
  }
}

/// The Expo module around `banda-link-ffi`'s UniFFI bindings. It owns no
/// rule: each function is one call of the crate. What is the phone's own
/// is here: where the device's seed is kept, and a text kept by name.
public class BandaLinkModule: Module {
  private func kept(_ name: String) throws -> URL {
    guard name.range(of: "^[\\w.-]+$", options: .regularExpression) != nil else {
      throw failed("no such name: \(name)")
    }
    return FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
      .appendingPathComponent(name)
  }

  public func definition() -> ModuleDefinition {
    Name("BandaLink")

    Events("onLink")

    Function("start") { (origin: String) -> String in
      let hears = Heard { [weak self] socket, ev, key, value in
        self?.sendEvent("onLink", ["socket": Double(socket), "ev": ev, key: value])
      }
      return try linked { try linkStart(seed: try DeviceSeed.get(), origin: origin, hears: hears) }
    }

    Function("machine") { (hostKey: String, relay: String) -> String in
      try linked { try linkMachine(hostKey: hostKey, relay: relay) }
    }

    Function("open") { (socket: Int, address: String, invitation: String?) in
      try linked { try linkOpen(socket: UInt64(socket), address: address, invitation: invitation) }
    }

    Function("send") { (socket: Int, text: String) in linkSend(socket: UInt64(socket), text: text) }

    Function("close") { (socket: Int) in linkClose(socket: UInt64(socket)) }

    // Off the JavaScript thread: it waits on the network a second at most.
    AsyncFunction("pause") { linkPause() }

    Function("sign") { (message: String) -> String in try linked { try linkSign(message: message) } }

    Function("verify") { (key: String, message: String, sig: String) -> Bool in
      linkVerify(key: key, message: message, sig: sig)
    }

    Function("hmac") { (secret: String, message: String) -> String in
      try linked { try linkHmac(secret: secret, message: message) }
    }

    Function("random") { (length: Int) -> String in try linked { try linkRandom(length: UInt32(length)) } }

    Function("read") { (name: String) -> String? in
      do {
        return try String(contentsOf: try self.kept(name), encoding: .utf8)
      } catch CocoaError.fileReadNoSuchFile {
        return nil
      }
    }

    Function("write") { (name: String, text: String) in
      let file = try self.kept(name)
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try text.write(to: file, atomically: true, encoding: .utf8)
    }
  }
}
