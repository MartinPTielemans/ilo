import Observation
import UIKit

@Observable
final class TabCache {
  nonisolated struct Saved: Codable, Sendable {
    var url: URL?
    var state: Data
  }

  private var pictures: [String: UIImage] = [:]
  @ObservationIgnored private var asked: Set<String> = []
  @ObservationIgnored private let directory: URL
  @ObservationIgnored private var typedWrite: Task<Void, Never>?

  init(directory: URL = URL.cachesDirectory.appending(path: "tabs", directoryHint: .isDirectory)) {
    self.directory = directory
  }

  func picture(of id: String) -> UIImage? {
    pictures[id]
  }

  func load(_ id: String) async {
    guard pictures[id] == nil, asked.insert(id).inserted else { return }
    if let picture = await Self.read(file(id, "jpg")) {
      if pictures[id] == nil { pictures[id] = picture }
    }
  }

  func keep(_ picture: UIImage, of id: String) {
    pictures[id] = picture
    let file = file(id, "jpg")
    Task { await Self.write(picture, to: file) }
  }

  func forgetPicture(of id: String) {
    pictures[id] = nil
    asked.insert(id)
    let file = file(id, "jpg")
    Task { await Self.remove([file]) }
  }

  func keep(_ saved: Saved, of id: String) {
    let file = file(id, "state")
    Task { await Self.write(saved, to: file) }
  }

  func saved(of id: String) async -> Saved? {
    await Self.readSaved(file(id, "state"))
  }

  func keep(_ typed: TypedText?, of id: String) {
    let file = file(id, "typed")
    let before = typedWrite
    typedWrite = Task {
      await before?.value
      await Self.write(typed, to: file)
    }
  }

  func typed(of id: String) async -> TypedText? {
    await typedWrite?.value
    return await Self.readTyped(file(id, "typed"))
  }

  func rename(_ id: String, to new: String) {
    pictures[new] = pictures.removeValue(forKey: id)
    let moves = ["jpg", "state", "typed"].map { (file(id, $0), file(new, $0)) }
    let before = typedWrite
    typedWrite = Task {
      await before?.value
      await Self.move(moves)
    }
  }

  func forget(_ id: String) {
    pictures[id] = nil
    asked.remove(id)
    let files = ["jpg", "state", "typed"].map { file(id, $0) }
    Task { await Self.remove(files) }
  }

  func prune(keeping ids: some Sequence<String>) {
    let names = Set(ids.map(Self.name))
    for id in pictures.keys where !names.contains(Self.name(id)) { pictures[id] = nil }
    let directory = directory
    Task { await Self.prune(directory, keeping: names) }
  }

  private func file(_ id: String, _ ending: String) -> URL {
    directory.appending(path: Self.name(id) + "." + ending)
  }

  private nonisolated static func name(_ id: String) -> String {
    String(id.map { $0.isLetter || $0.isNumber || $0 == "-" ? $0 : "_" })
  }

  @concurrent private nonisolated static func read(_ file: URL) async -> UIImage? {
    guard let data = try? Data(contentsOf: file) else { return nil }
    return await UIImage(data: data)?.byPreparingForDisplay()
  }

  @concurrent private nonisolated static func write(_ picture: UIImage, to file: URL) async {
    guard let data = picture.jpegData(compressionQuality: 0.8) else { return }
    try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? data.write(to: file, options: .atomic)
  }

  @concurrent private nonisolated static func write(_ saved: Saved, to file: URL) async {
    guard let data = try? PropertyListEncoder().encode(saved) else { return }
    try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? data.write(to: file, options: .atomic)
  }

  @concurrent private nonisolated static func write(_ typed: TypedText?, to file: URL) async {
    guard let typed, let data = try? PropertyListEncoder().encode(typed) else {
      try? FileManager.default.removeItem(at: file)
      return
    }
    try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? data.write(to: file, options: [.atomic, .completeFileProtection])
  }

  @concurrent private nonisolated static func readTyped(_ file: URL) async -> TypedText? {
    guard let data = try? Data(contentsOf: file) else { return nil }
    if let typed = try? PropertyListDecoder().decode(TypedText.self, from: data) { return typed }
    try? FileManager.default.removeItem(at: file)
    return nil
  }

  @concurrent private nonisolated static func readSaved(_ file: URL) async -> Saved? {
    guard let data = try? Data(contentsOf: file) else { return nil }
    return try? PropertyListDecoder().decode(Saved.self, from: data)
  }

  @concurrent private nonisolated static func move(_ moves: [(URL, URL)]) async {
    for (from, to) in moves {
      try? FileManager.default.removeItem(at: to)
      try? FileManager.default.moveItem(at: from, to: to)
    }
  }

  @concurrent private nonisolated static func remove(_ files: [URL]) async {
    for file in files { try? FileManager.default.removeItem(at: file) }
  }

  @concurrent private nonisolated static func prune(_ directory: URL, keeping names: Set<String>) async {
    let files = (try? FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)) ?? []
    for file in files where !names.contains(file.deletingPathExtension().lastPathComponent) {
      try? FileManager.default.removeItem(at: file)
    }
  }
}
