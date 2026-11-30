import Foundation

nonisolated struct VisitWrites {
  struct Reached: Equatable {
    var url: URL
    var typed: Bool
  }

  private enum Next { case typed, opened, restored }
  private enum Coming {
    case page(typed: Bool)
    case reload
    case restored
  }

  private var next: Next?
  private var reloads = false
  private var coming: Coming?
  private var page: URL?

  mutating func load(typed: Bool) {
    next = typed ? .typed : .opened
  }

  mutating func restore() {
    next = .restored
  }

  mutating func ask(reload: Bool) {
    reloads = reload
  }

  mutating func start() {
    coming = begin()
  }

  private mutating func begin() -> Coming {
    defer {
      next = nil
      reloads = false
    }
    return switch next {
    case .typed: .page(typed: true)
    case .opened: .page(typed: false)
    case .restored: .restored
    case nil: reloads ? .reload : .page(typed: false)
    }
  }

  mutating func fail() {
    coming = nil
  }

  mutating func commit(at url: URL?) -> Reached? {
    let came = coming ?? begin()
    defer {
      coming = nil
      page = url
    }
    guard let url else { return nil }
    switch came {
    case .page(let typed): return Reached(url: url, typed: typed)
    case .reload: return url == page ? nil : Reached(url: url, typed: false)
    case .restored: return nil
    }
  }

  mutating func move(to url: URL, inPlace: Bool) -> Reached? {
    page = url
    return inPlace ? nil : Reached(url: url, typed: false)
  }
}
