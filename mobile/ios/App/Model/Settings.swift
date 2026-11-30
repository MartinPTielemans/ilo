import Foundation
import Observation

@Observable
final class Settings {
  @ObservationIgnored private let defaults: UserDefaults

  var searchEngine: SearchEngine {
    didSet { defaults.set(searchEngine.id, forKey: "searchEngine") }
  }
  var keyboardOnLaunch: Bool {
    didSet { defaults.set(keyboardOnLaunch, forKey: "keyboardOnLaunch") }
  }
  var offersPasswords: Bool {
    didSet { defaults.set(offersPasswords, forKey: "offersPasswords") }
  }
  var offersToSave: Bool {
    didSet { defaults.set(offersToSave, forKey: "offersToSave") }
  }
  private(set) var neverSaves: Set<String> {
    didSet { defaults.set(neverSaves.sorted(), forKey: "neverSaves") }
  }
  var swipeAnywhere: Bool {
    didSet { defaults.set(swipeAnywhere, forKey: "swipeAnywhere") }
  }
  var offersSignIn: Bool {
    didSet { defaults.set(offersSignIn, forKey: "offersSignIn") }
  }
  var archiveAfter: ArchiveAfter {
    didSet { defaults.set(archiveAfter.rawValue, forKey: "archiveAfter") }
  }
  var awayTabs: Set<String> {
    didSet { defaults.set(awayTabs.sorted(), forKey: "awayTabs") }
  }
  private(set) var archiveNote: Int {
    didSet { defaults.set(archiveNote, forKey: "archiveNote") }
  }
  private(set) var favourites: [Favourite] {
    didSet { defaults.set(try? JSONEncoder().encode(favourites), forKey: "favourites") }
  }
  private(set) var hiddenTiles: Set<String> {
    didSet { defaults.set(hiddenTiles.sorted(), forKey: "hiddenTiles") }
  }
  @ObservationIgnored private var hiddenMarks: [String: String] {
    get { defaults.dictionary(forKey: "hiddenMarks") as? [String: String] ?? [:] }
    set { defaults.set(newValue.isEmpty ? nil : newValue, forKey: "hiddenMarks") }
  }
  @ObservationIgnored private var tilesSeen: Set<String>? {
    get { defaults.stringArray(forKey: "tilesSeen").map(Set.init) }
    set { defaults.set(newValue?.sorted(), forKey: "tilesSeen") }
  }
  @ObservationIgnored var space: String? {
    get { defaults.string(forKey: "space") }
    set { defaults.set(newValue, forKey: "space") }
  }

  init(defaults: UserDefaults = .standard) {
    self.defaults = defaults
    searchEngine = SearchEngine.named(defaults.string(forKey: "searchEngine"))
    keyboardOnLaunch = Self.flag("keyboardOnLaunch", in: defaults)
    offersPasswords = Self.flag("offersPasswords", in: defaults)
    offersToSave = Self.flag("offersToSave", in: defaults)
    neverSaves = Set(defaults.stringArray(forKey: "neverSaves") ?? [])
    swipeAnywhere = Self.flag("swipeAnywhere", in: defaults)
    offersSignIn = Self.flag("offersSignIn", in: defaults)
    archiveAfter = (defaults.object(forKey: "archiveAfter") as? Double).flatMap(ArchiveAfter.init) ?? .hours12
    awayTabs = Set(defaults.stringArray(forKey: "awayTabs") ?? [])
    archiveNote = defaults.integer(forKey: "archiveNote")
    favourites = defaults.data(forKey: "favourites")
      .flatMap { try? JSONDecoder().decode([Favourite].self, from: $0) } ?? []
    hiddenTiles = Set(defaults.stringArray(forKey: "hiddenTiles") ?? [])
    defaults.removeObject(forKey: "siteSearches")
  }

  private static func flag(_ key: String, in defaults: UserDefaults) -> Bool {
    defaults.object(forKey: key) == nil ? true : defaults.bool(forKey: key)
  }

  func isFavourite(_ url: URL?) -> Bool {
    favourites.contains { $0.url == url }
  }

  func addFavourite(_ url: URL, title: String) {
    guard !isFavourite(url) else { return }
    favourites.append(Favourite(url: url, title: title))
  }

  func removeFavourite(_ url: URL) {
    favourites.removeAll { $0.url == url }
    showTile(DockSlot.id(of: url))
  }

  func neverSave(for origin: String) {
    neverSaves.insert(origin)
  }

  func offerToSave(for origin: String) {
    if neverSaves.contains(origin) { neverSaves.remove(origin) }
  }

  func hideTile(_ id: String, knownBy mark: String? = nil) {
    hiddenTiles.insert(id)
    if let mark { hiddenMarks[id] = mark }
  }

  func showTile(_ id: String) {
    if hiddenTiles.contains(id) { hiddenTiles.remove(id) }
    if hiddenMarks[id] != nil { hiddenMarks[id] = nil }
  }

  func movedTile(_ id: String, to new: String) {
    guard hiddenTiles.contains(id) else { return }
    hiddenTiles = hiddenTiles.subtracting([id]).union([new])
    if let mark = hiddenMarks.removeValue(forKey: id) { hiddenMarks[new] = mark }
  }

  func keepHidden(among tiles: [String: String], forgetting: Bool = true) {
    let known = hiddenMarks
    let kept = DockTiles.kept(hiddenTiles, knownBy: known, since: tilesSeen, among: tiles, forgetting: forgetting)
    if kept != hiddenTiles { hiddenTiles = kept }
    let marks = known.filter { kept.contains($0.key) }.merging(tiles.filter { kept.contains($0.key) }) { _, now in now }
    if marks != hiddenMarks { hiddenMarks = marks }
    let seen = Set(tiles.keys)
    if seen != tilesSeen { tilesSeen = seen }
  }

  func archivedUnseen(_ count: Int) {
    if count > 0, !defaults.bool(forKey: "archiveNoted") { archiveNote += count }
  }

  func answerArchiveNote() {
    defaults.set(true, forKey: "archiveNoted")
    archiveNote = 0
  }

  func leftPage(_ id: String?, at date: Date = .now) {
    defaults.set(id, forKey: "openTab")
    defaults.set(date, forKey: "leftAt")
  }

  func pageToResume(at date: Date = .now, within interval: TimeInterval = 15 * 60) -> String? {
    guard let left = defaults.object(forKey: "leftAt") as? Date, date.timeIntervalSince(left) < interval else { return nil }
    return defaults.string(forKey: "openTab")
  }
}

nonisolated struct Favourite: Codable, Identifiable, Hashable, Sendable {
  var url: URL
  var title: String
  var id: URL { url }
}
