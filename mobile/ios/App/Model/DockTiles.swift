import CoreGraphics
import Foundation
import IloSync
import Observation
import SwiftUI

nonisolated enum DockSlot: Identifiable, Hashable, Sendable {
  case favourite(Favourite)
  case pin(SyncedNode)

  var id: String {
    switch self {
    case .favourite(let favourite): Self.id(of: favourite.url)
    case .pin(let node): node.id
    }
  }

  var label: String {
    switch self {
    case .favourite(let favourite): favourite.title.isEmpty ? Site.name(of: favourite.url) : favourite.title
    case .pin(let node): node.label
    }
  }

  static func id(of favourite: URL) -> String {
    "favourite:\(favourite.absoluteString)"
  }
}

nonisolated struct DockTiles: Equatable, Sendable {
  var shown: [DockSlot]
  var more: [DockSlot]

  init(favourites: [Favourite], pinned: [SyncedNode], hidden: Set<String>, room: Int = Dock.across * 2) {
    let slots = (favourites.map(DockSlot.favourite) + pinned.map(DockSlot.pin)).filter { !hidden.contains($0.id) }
    if slots.count > room {
      shown = Array(slots.prefix(room - 1))
      more = Array(slots.dropFirst(room - 1))
    } else {
      shown = slots
      more = []
    }
  }

  var count: Int {
    shown.count + (more.isEmpty ? 0 : 1)
  }

  static func mark(of node: SyncedNode) -> String {
    node.kind == .folder ? "folder \(node.name)" : "pin \(node.url?.absoluteString ?? "")"
  }

  static func kept(
    _ hidden: Set<String>, knownBy marks: [String: String] = [:], since seen: Set<String>? = nil, among tiles: [String: String],
    forgetting: Bool = true
  ) -> Set<String> {
    var kept = hidden.filter { tiles[$0] != nil }
    for id in hidden.subtracting(kept).sorted() {
      let moved = marks[id].flatMap { mark in
        seen.flatMap { seen in tiles.filter { $0.value == mark && !seen.contains($0.key) && !kept.contains($0.key) }.keys.min() }
      }
      if let moved {
        kept.insert(moved)
      } else if !forgetting {
        kept.insert(id)
      }
    }
    return kept
  }
}

nonisolated enum SpaceSwipe {
  static func pull(from index: Int, of count: Int, moved: CGFloat, width: CGFloat) -> CGFloat {
    let atEnd = moved < 0 ? index >= count - 1 : index <= 0
    return atEnd ? Motion.resist(moved, over: width / 4) : max(-width, min(width, moved))
  }

  static func neighbour(of index: Int, in count: Int, moved: CGFloat) -> Int? {
    let next = moved < 0 ? index + 1 : moved > 0 ? index - 1 : index
    return next != index && (0..<count).contains(next) ? next : nil
  }

  static func landing(from index: Int, of count: Int, moved: CGFloat, speed: CGFloat) -> Int {
    let heading = moved + speed * 0.15
    let step = heading < -Dock.swipe ? 1 : heading > Dock.swipe ? -1 : 0
    return max(0, min(count - 1, index + step))
  }
}

@Observable
final class SpaceTurn {
  var pull: CGFloat = 0
  var toward: String?
  @ObservationIgnored var width: CGFloat = 0

  var progress: CGFloat {
    toward == nil || width <= 0 ? 0 : min(1, abs(pull) / width)
  }

  func moved(_ distance: CGFloat, on space: String?, among spaces: [String]) {
    guard width > 0, let index = spaces.firstIndex(where: { $0 == space }) else { return }
    pull = SpaceSwipe.pull(from: index, of: spaces.count, moved: distance, width: width)
    let next = SpaceSwipe.neighbour(of: index, in: spaces.count, moved: distance).map { spaces[$0] }
    if toward != next { toward = next }
  }

  func rest() {
    pull = 0
    toward = nil
  }

  func landing(_ distance: CGFloat, speed: CGFloat, on space: String?, among spaces: [String]) -> String? {
    guard let index = spaces.firstIndex(where: { $0 == space }) else { return space }
    return spaces[SpaceSwipe.landing(from: index, of: spaces.count, moved: distance, speed: speed)]
  }
}
