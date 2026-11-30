import CryptoKit
import Foundation

func randomBytes(_ count: Int) -> Bytes {
  var generator = SystemRandomNumberGenerator()
  return (0..<count).map { _ in UInt8.random(in: .min ... .max, using: &generator) }
}

extension Bytes {
  var base64URL: String {
    Data(self).base64EncodedString().replacingOccurrences(of: "+", with: "-")
      .replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
  }

  init?(base64URL text: String) {
    var text = text.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
    while text.hasSuffix("=") { text.removeLast() }
    text += String(repeating: "=", count: (4 - text.count % 4) % 4)
    guard let data = Data(base64Encoded: text) else { return nil }
    self.init(data)
  }
}

enum DataType {
  static let nigori = 47745
  static let passwords = 45873
  static let iloSpace = 500_000_001
}

func clientTagHash(type: Int = DataType.iloSpace, tag: String) -> String {
  var specifics = ProtoWriter()
  specifics.bytes(type, [])
  return Data(Insecure.SHA1.hash(data: specifics.bytes + Bytes(tag.utf8))).base64EncodedString()
}

func protoTime(_ date: Date = Date()) -> Int64 {
  Int64((date.timeIntervalSince1970 * 1000).rounded())
}

struct CommitEntry {
  var id: String
  var hash: String
  var version: Int64
  var created: Int64
  var modified: Int64
  var encrypted: EncryptedData?
  var password: PasswordWrite?

  func write(_ writer: inout ProtoWriter) {
    let deleted = encrypted == nil && password == nil
    writer.string(1, id)
    writer.int(4, version)
    writer.int(5, modified)
    if !deleted { writer.int(6, created) }
    writer.string(7, deleted ? "" : "encrypted")
    writer.bool(18, deleted)
    writer.message(21) { specifics in
      if let password {
        specifics.message(DataType.passwords) { own in
          own.message(1, password.encrypted.write)
          own.message(5, password.notes.write)
        }
        return
      }
      if let encrypted { specifics.message(1, encrypted.write) }
      specifics.bytes(DataType.iloSpace, [])
    }
    writer.string(23, hash)
  }

  static func plaintext(_ entity: SpaceEntity) -> Bytes {
    var specifics = ProtoWriter()
    specifics.message(DataType.iloSpace) { $0.bytes(1, entity.serialized) }
    return specifics.bytes
  }
}

enum SyncMessage {
  static let protocolVersion: UInt64 = 99

  private static func envelope(
    share: String, birthday: String, contents: UInt64, _ body: (inout ProtoWriter) -> Void
  ) -> Bytes {
    var message = ProtoWriter()
    message.string(1, share)
    message.varint(2, protocolVersion)
    message.varint(3, contents)
    body(&message)
    if !birthday.isEmpty { message.string(7, birthday) }
    return message.bytes
  }

  static func commit(share: String, birthday: String, cacheGUID: String, entries: [CommitEntry])
    -> Bytes
  {
    envelope(share: share, birthday: birthday, contents: 1) { message in
      message.message(4) { commit in
        for entry in entries { commit.message(1, entry.write) }
        commit.string(2, cacheGUID)
      }
    }
  }

  static func getUpdates(share: String, birthday: String, markers: [(type: Int, token: Bytes)])
    -> Bytes
  {
    envelope(share: share, birthday: birthday, contents: 2) { message in
      message.message(5) { updates in
        updates.bool(3, true)
        for marker in markers {
          updates.message(6) { each in
            each.int(1, Int64(marker.type))
            each.bytes(2, marker.token)
          }
        }
        updates.varint(9, markers.contains { $0.token.isEmpty } ? 9 : 12)
      }
    }
  }
}

struct SyncUpdate {
  var id = ""
  var version: Int64 = 0
  var created: Int64 = 0
  var deleted = false
  var serverTag: String?
  var hash: String?
  var encrypted: EncryptedData?
  var nigori: Bytes?
  var isSpace = false
  var isPassword = false
  var password: EncryptedData?

  init?(_ bytes: Bytes) {
    guard let fields = protoFields(bytes) else { return nil }
    id = fields.last(1)?.string ?? ""
    version = fields.last(4)?.varint.map(Int64.init(bitPattern:)) ?? 0
    created = fields.last(6)?.varint.map(Int64.init(bitPattern:)) ?? 0
    deleted = fields.last(18)?.varint == 1
    serverTag = fields.last(10)?.string
    hash = fields.last(23)?.string
    if let specifics = fields.last(21)?.bytes.flatMap(protoFields) {
      encrypted = specifics.last(1)?.bytes.flatMap(EncryptedData.init)
      nigori = specifics.last(DataType.nigori)?.bytes
      isSpace = specifics.last(DataType.iloSpace) != nil
      if let own = specifics.last(DataType.passwords) {
        isPassword = true
        password = own.bytes.flatMap(protoFields)?.last(1)?.bytes.flatMap(EncryptedData.init)
      }
    }
  }
}

struct SyncResponse {
  enum ErrorCode: Int {
    case success = 0, notMyBirthday = 2, throttled = 3, transient = 8, obsolete = 13
    case unknown = 100
  }

  struct Entry {
    enum Result: Int { case success = 1, conflict = 2, invalid = 4, overQuota = 5, transient = 6 }
    var result: Result?
    var id = ""
    var version: Int64 = 0
  }

  var error = ErrorCode.unknown
  var message = ""
  var birthday = ""
  var throttle: Int?
  var updates: [SyncUpdate] = []
  var remaining = 0
  var markers: [(type: Int, token: Bytes)] = []
  var entries: [Entry] = []

  init?(_ bytes: Bytes) {
    guard let fields = protoFields(bytes) else { return nil }
    if let code = fields.last(4)?.varint {
      error = ErrorCode(rawValue: Int(truncatingIfNeeded: code)) ?? .unknown
    }
    message = fields.last(5)?.string ?? ""
    birthday = fields.last(6)?.string ?? ""
    if let command = fields.last(7)?.bytes.flatMap(protoFields) {
      throttle = command.last(5)?.varint.map(Int.init(truncatingIfNeeded:))
    }
    if let got = fields.last(2)?.bytes.flatMap(protoFields) {
      for field in got {
        switch field.number {
        case 1:
          if let update = field.bytes.flatMap(SyncUpdate.init) { updates.append(update) }
        case 4:
          remaining = field.varint.map(Int.init(truncatingIfNeeded:)) ?? 0
        case 5:
          if let marker = field.bytes.flatMap(protoFields), let type = marker.last(1)?.varint {
            markers.append((Int(truncatingIfNeeded: type), marker.last(2)?.bytes ?? []))
          }
        default: break
        }
      }
    }
    if let commit = fields.last(1)?.bytes.flatMap(protoFields) {
      for field in commit where field.number == 1 {
        guard let inner = field.message.flatMap(protoFields) else { return nil }
        var entry = Entry()
        entry.result = inner.last(2)?.varint.flatMap { Entry.Result(rawValue: Int(truncatingIfNeeded: $0)) }
        entry.id = inner.last(3)?.string ?? ""
        entry.version = inner.last(6)?.varint.map(Int64.init(bitPattern:)) ?? 0
        entries.append(entry)
      }
    }
  }
}
