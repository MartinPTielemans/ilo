import UIKit

enum PressMenu {
  enum Choice: CaseIterable {
    case open, openInNewTab, openPrivately, copy, share

    var title: String {
      switch self {
      case .open: "Open"
      case .openInNewTab: "Open in New Tab"
      case .openPrivately: "Open in Private Tab"
      case .copy: "Copy Link"
      case .share: "Share…"
      }
    }

    var symbol: String {
      switch self {
      case .open: "arrow.right"
      case .openInNewTab: "plus.square.on.square"
      case .openPrivately: PrivateMark.symbol
      case .copy: "link"
      case .share: "square.and.arrow.up"
      }
    }
  }

  static let savesPicture = "WKElementActionTypeSaveImage"
  static let forPicture: Set<String> = [savesPicture, "WKElementActionTypeCopy", "WKElementActionTypeShare"]

  static func menu(link: URL?, suggested: [UIMenuElement], privately: Bool = false, chose: @escaping (Choice) -> Void) -> UIMenu? {
    let named = suggested.compactMap { $0 as? UIAction }
    guard let link else {
      let kept = named.filter { forPicture.contains($0.identifier.rawValue) }
      return kept.isEmpty ? nil : UIMenu(children: kept)
    }
    let choices = Choice.allCases.filter { !privately || $0 != .openPrivately }.map { choice in
      UIAction(title: choice.title, image: UIImage(systemName: choice.symbol)) { _ in chose(choice) }
    }
    let picture = named.filter { $0.identifier.rawValue == savesPicture }
    return UIMenu(title: link.absoluteString, children: choices + picture)
  }
}
