import WebKit

final class PostedPages {
  private var posts = false
  private let brought = NSHashTable<WKBackForwardListItem>.weakObjects()

  func asked(posts: Bool, mainFrame: Bool, on entry: WKBackForwardListItem?) {
    if mainFrame { self.posts = posts } else if posts, let entry { brought.add(entry) }
  }

  func committed(_ entry: WKBackForwardListItem?) {
    if posts, let entry { brought.add(entry) }
    posts = false
  }

  func holds(in list: WKBackForwardList) -> Bool {
    (list.backList + [list.currentItem].compactMap { $0 } + list.forwardList).contains(where: brought.contains)
  }
}
