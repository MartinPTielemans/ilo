import UIKit

enum SelectionMenu {
  static let group = UIMenu.Identifier("app.ilo.browser.lookup")

  static func lookup(_ system: [UIMenuElement], search: @escaping () -> Void) -> UIMenu {
    let ours = UIAction(title: "Search Web", image: UIImage(systemName: "magnifyingglass.circle")) { _ in search() }
    return UIMenu(title: "", identifier: group, options: .displayInline, children: system + [ours])
  }
}
