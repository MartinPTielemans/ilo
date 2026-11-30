import IloSync
import SwiftUI
import Testing
import UIKit
import WebKit

@testable import ilo

private enum Room {
  static let upright = CGSize(width: 402, height: 874)
  static let side = CGSize(width: 874, height: 402)
  static let uprightEdges = EdgeInsets(top: 62, leading: 0, bottom: 34, trailing: 0)
  static let sideEdges = EdgeInsets(top: 0, leading: 62, bottom: 20, trailing: 62)
}

@Suite struct LandscapeRuleTests {
  @Test func `the grid takes as many cards across as the room holds, and never fewer than two`() {
    let safe = Room.side.width - Room.sideEdges.leading - Room.sideEdges.trailing
    #expect(Card.across(in: Room.upright.width) == 2)
    #expect(Card.across(in: safe) == 3)
    #expect(Card.across(in: 200) == 2)
    let widths: [CGFloat] = [Room.upright.width, safe, 808]
    for width in widths {
      let across = CGFloat(Card.across(in: width))
      let cards: CGFloat = across * Card.width(in: width)
      let gaps: CGFloat = (across - 1) * Card.columnGap + 2 * Card.side
      #expect(cards + gaps == width)
      #expect(Card.width(in: width) >= Card.least)
    }
  }

  @Test func `a card's picture is the page's shape on its side, and no taller than upright`() {
    let wide = Card.width(in: Room.side.width - 124)
    let low = Card.picture(width: wide, page: Room.side)
    #expect(abs(low / wide - Room.side.height / Room.side.width) < 0.001)
    #expect(low < Card.pictureHeight)
    #expect(Card.picture(width: Card.width(in: Room.upright.width), page: Room.upright) == Card.pictureHeight)
    #expect(Card.picture(width: wide, page: .zero) == Card.pictureHeight)
  }

  @Test func `the small pill stands as far over the home indicator on its side as upright`() {
    #expect(Bar.smallFoot(band: Room.sideEdges.bottom) == Bar.smallFoot(band: Room.uprightEdges.bottom))
    #expect(Bar.smallFoot(band: Room.sideEdges.bottom) + Bar.small <= Room.side.height)
    #expect(Bar.smallFoot(band: 0) < Bar.smallFoot(band: Room.sideEdges.bottom))
  }

  @Test func `the dock on its side is one row, whose last place is More when the pins don't fit`() {
    let pins = DockTilesTests.pins(7)
    let row = DockTiles(favourites: [], pinned: pins, hidden: [], room: Dock.across)
    #expect(row.count == Dock.across)
    #expect(row.shown.map(\.id) == pins.prefix(Dock.across - 1).map(\.id))
    #expect(row.more.map(\.id) == pins.dropFirst(Dock.across - 1).map(\.id))
    #expect(DockTiles(favourites: [], pinned: DockTilesTests.pins(Dock.across), hidden: [], room: Dock.across).more.isEmpty)
    #expect(DockTiles(favourites: [], pinned: pins, hidden: []).more.isEmpty)
    let tiles = Dock.pitch * CGFloat(Dock.across)
    #expect(tiles < (Room.side.width - Room.sideEdges.leading - Room.sideEdges.trailing) / 2)
  }
}

@Observable @MainActor private final class Phone {
  var side = false
}

@Observable @MainActor private final class Place {
  var frame = CGRect.null
}

extension View {
  fileprivate func placed(_ place: Place) -> some View {
    onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { place.frame = $0 }
  }
}

@MainActor private final class Stage {
  let phone = Phone()
  let window: UIWindow

  init(_ browser: Browser, @ViewBuilder content: @escaping () -> some View) throws {
    let scene = try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
    window = UIWindow(windowScene: scene)
    let phone = phone
    let host = UIHostingController(rootView: Turned(phone: phone, browser: browser, content: content))
    host.safeAreaRegions = []
    window.rootViewController = host
    window.frame = CGRect(origin: .zero, size: Room.upright)
    window.isHidden = false
  }

  func turn(side: Bool) {
    phone.side = side
    window.frame = CGRect(origin: .zero, size: side ? Room.side : Room.upright)
    window.layoutIfNeeded()
  }

  var screen: CGSize { phone.side ? Room.side : Room.upright }

  func first<Kind: UIView>(_ kind: Kind.Type) -> Kind? {
    func find(in view: UIView) -> Kind? {
      if let found = view as? Kind { return found }
      for child in view.subviews {
        if let found = find(in: child) { return found }
      }
      return nil
    }
    return find(in: window)
  }

  func all<Kind: UIView>(_ kind: Kind.Type) -> [Kind] {
    func find(in view: UIView) -> [Kind] {
      ((view as? Kind).map { [$0] } ?? []) + view.subviews.flatMap { find(in: $0) }
    }
    return find(in: window)
  }

  func read(_ name: String) -> CGRect? {
    hear()
    func find(in element: NSObject) -> CGRect? {
      if element.accessibilityLabel?.hasPrefix(name) == true { return element.accessibilityFrame }
      for child in element.accessibilityElements ?? [] {
        if let child = child as? NSObject, let found = find(in: child) { return found }
      }
      for child in (element as? UIView)?.subviews ?? [] {
        if let found = find(in: child) { return found }
      }
      return nil
    }
    return find(in: window)
  }

  func close() {
    window.isHidden = true
    window.rootViewController = nil
    if let unheard { Stage.ears?.set(unheard ? 1 : 0) }
    unheard = nil
  }

  private var unheard: Bool?

  private func hear() {
    guard unheard == nil, let ears = Stage.ears else { return }
    unheard = ears.get() != 0
    ears.set(1)
  }

  private static let ears: (get: @convention(c) () -> UInt8, set: @convention(c) (Int32) -> Void)? = {
    let root = ProcessInfo.processInfo.environment["IPHONE_SIMULATOR_ROOT"] ?? ""
    guard let library = dlopen(root + "/usr/lib/libAccessibility.dylib", RTLD_NOW),
      let get = dlsym(library, "_AXSAutomationEnabled"),
      let set = dlsym(library, "_AXSSetAutomationEnabled")
    else { return nil }
    return (
      unsafeBitCast(get, to: (@convention(c) () -> UInt8).self),
      unsafeBitCast(set, to: (@convention(c) (Int32) -> Void).self)
    )
  }()
}

private struct Turned<Content: View>: View {
  let phone: Phone
  let browser: Browser
  @ViewBuilder var content: () -> Content

  var body: some View {
    content()
      .frame(maxWidth: .infinity, maxHeight: .infinity)
      .safeAreaPadding(phone.side ? Room.sideEdges : Room.uprightEdges)
      .environment(\.verticalSizeClass, phone.side ? .compact : .regular)
      .environment(\.horizontalSizeClass, .compact)
      .environment(\.palette, Palette(.light, space: browser.currentSpace))
      .environment(browser)
      .environment(browser.cache)
      .environment(browser.favicons)
      .environment(Reading())
      .environment(browser.account as! PhoneAccount)
  }
}

@MainActor private func stageBrowser(signedIn: Bool = true) -> Browser {
  let directory = URL.temporaryDirectory.appending(path: "landscape-tests-\(UUID().uuidString)")
  return Browser(
    account: PhoneAccount(account: FixtureAccount(signedIn: signedIn, pages: 8, pins: 7), directory: directory.appending(path: "phone")),
    settings: Settings(defaults: UserDefaults(suiteName: "landscape-tests-\(UUID().uuidString)")!),
    cache: TabCache(directory: directory.appending(path: "tabs")),
    favicons: Favicons(directory: directory.appending(path: "favicons")), downloads: testDownloads(in: directory),
    history: History(store: HistoryStore(file: directory.appending(path: "history.sqlite"))),
    archive: Archive(file: directory.appending(path: "archive.json")))
}

@Suite(.serialized, .timeLimit(.minutes(5))) @MainActor struct LandscapeSheetTests {
  private struct TallSheet: View {
    let whole: Place
    let rows: Place
    let buttons: Place
    let made: () -> Void

    var body: some View {
      BottomSheet(isPresented: true, dismiss: {}) {
        VStack(spacing: 0) {
          SheetRows {
            ForEach(0..<10, id: \.self) { _ in Color.clear.frame(height: 48) }
          }
          .placed(rows)
          Color.clear.frame(height: 64).placed(buttons)
            .onAppear(perform: made)
        }
        .placed(whole)
      }
    }
  }

  @Test func `a sheet taller than the screen keeps its buttons at the foot, and its rows scroll above them`() async throws {
    let (whole, rows, buttons) = (Place(), Place(), Place())
    var made = 0
    let stage = try Stage(stageBrowser()) { TallSheet(whole: whole, rows: rows, buttons: buttons) { made += 1 } }
    defer { stage.close() }

    #expect(await eventually { rows.frame.height == 480 })
    #expect(buttons.frame.maxY <= Room.upright.height - Room.uprightEdges.bottom)
    #expect(whole.frame.minY > Room.uprightEdges.top)

    stage.turn(side: true)
    let foot = Room.side.height - Room.sideEdges.bottom
    #expect(await eventually { rows.frame.height < 480 && buttons.frame.maxY <= foot && whole.frame.maxX <= Room.side.width })
    #expect(buttons.frame.height == 64)
    #expect(buttons.frame.maxY > foot - 2 * Bar.gap - 1)
    #expect(rows.frame.height > 48)
    #expect(whole.frame.minY >= 0)
    #expect(whole.frame.width <= Column.widest)
    #expect(abs(whole.frame.midX - Room.side.width / 2) < 1)
    #expect(whole.frame.minX >= Room.sideEdges.leading)
    let scroll = try #require(stage.first(UIScrollView.self))
    #expect(await eventually { scroll.contentOffset.y > 0 && scroll.contentOffset.y + scroll.bounds.height >= scroll.contentSize.height - 1 })

    stage.turn(side: false)
    #expect(await eventually { rows.frame.height == 480 })
    #expect(made == 1)
  }

  @Test func `a list in a sheet is as tall as its rows, and scrolls once they pass the most it may stand`() async throws {
    let browser = stageBrowser()
    let folder = try #require(browser.account.node("folder-1"))
    #expect(browser.account.pinned(in: folder.space, folder: folder.id).count == 2)
    let sheet = Place()
    let stage = try Stage(browser) {
      BottomSheet(isPresented: true, dismiss: {}) { FolderSheet(folder: folder.id).placed(sheet) }
    }
    defer { stage.close() }
    #expect(await eventually { !sheet.frame.isNull && sheet.frame.height > 0 })
    let upright = sheet.frame.height
    #expect(upright < Dock.listHeight / 2)
    stage.turn(side: true)
    #expect(await eventually { sheet.frame.height == upright && sheet.frame.maxY <= Room.side.height - Room.sideEdges.bottom })
    stage.close()

    let rows = Place()
    let long = try Stage(browser) {
      BottomSheet(isPresented: true, dismiss: {}) {
        SheetRows(most: 6 * 48) {
          ForEach(0..<10, id: \.self) { _ in Color.clear.frame(height: 48) }
        }
        .placed(rows)
      }
    }
    defer { long.close() }
    #expect(await eventually { rows.frame.height == 6 * 48 })
    #expect(long.first(UIScrollView.self)?.isScrollEnabled == true)
  }

  @Test func `a sheet over the keyboard that wants more than its room leaves the screen around it where it was`() async throws {
    let (layer, sheet) = (Place(), Place())
    let stage = try Stage(stageBrowser()) {
      BottomSheet(isPresented: true, dismiss: {}) { Color.clear.frame(height: 300).placed(sheet) }
        .modifier(OverKeyboard())
        .placed(layer)
    }
    defer { stage.close() }
    stage.turn(side: true)
    let keyboard = CGRect(x: 0, y: Room.side.height - 200, width: Room.side.width, height: 200)
    let lifted = await eventually {
      NotificationCenter.default.post(
        name: UIResponder.keyboardWillChangeFrameNotification, object: nil, userInfo: [UIResponder.keyboardFrameEndUserInfoKey: keyboard])
      return sheet.frame.maxY <= keyboard.minY && sheet.frame.height == 300
    }
    #expect(lifted)
    #expect(layer.frame.minY >= 0)
    #expect(layer.frame.maxY <= Room.side.height)
  }

  @Test func `a site's question keeps the field being typed in over its buttons, once the keyboard has its room on a phone on its side`() async throws {
    let server = try await Loopback { _ in
      var refusal = Loopback.Response.html("<title>refused</title>", headers: ["WWW-Authenticate": "Basic realm=\"Camera\""])
      refusal.status = 401
      return refusal
    }
    let browser = stageBrowser()
    browser.openNew(server.url("/door"))
    browser.opened()
    let page = try #require(browser.page)
    #expect(await eventually { page.signIn != nil })
    let stage = try Stage(browser) { SiteSignInLayer() }
    defer { stage.close() }
    stage.turn(side: true)
    #expect(await eventually { stage.first(UITextField.self)?.isFirstResponder == true })
    let field = try #require(stage.first(UITextField.self))
    let rows = try #require(stage.first(UIScrollView.self))

    let keyboard = CGRect(x: 0, y: Room.side.height - 240, width: Room.side.width, height: 240)
    let seen = await eventually {
      NotificationCenter.default.post(
        name: UIResponder.keyboardWillChangeFrameNotification, object: nil, userInfo: [UIResponder.keyboardFrameEndUserInfoKey: keyboard])
      let typed = field.convert(field.bounds, to: stage.window)
      let room = rows.convert(rows.bounds, to: stage.window)
      return room.maxY <= keyboard.minY - Bar.height && room.height < rows.contentSize.height - 1
        && room.minY >= Bar.side && typed.minY >= room.minY - 1 && typed.maxY <= room.maxY + 1
    }
    #expect(seen)
  }

  @Test func `each of the app's sheets fits a phone on its side, between its head and the home indicator`() async throws {
    let browser = stageBrowser()
    let signedOut = stageBrowser(signedIn: false)
    let tab = WebTab(id: "tab", role: .today, browser: browser)
    let sheets: [(name: String, browser: Browser, ground: SheetGround, view: AnyView)] = [
      ("actions", browser, .glass, AnyView(ActionSheet(tab: tab))),
      ("settings", browser, .plain, AnyView(SettingsSheet())),
      ("more", browser, .plain, AnyView(MoreSheet())),
      ("downloads", browser, .plain, AnyView(DownloadsSheet())),
      ("history", browser, .solid, AnyView(HistorySheet(history: browser.history))),
      ("archive", browser, .solid, AnyView(ArchiveSheet(archive: browser.archive))),
      ("sign in", signedOut, .solid, AnyView(SignInSheet())),
    ]
    for sheet in sheets {
      let place = Place()
      let stage = try Stage(sheet.browser) {
        BottomSheet(isPresented: true, ground: sheet.ground, headroom: Listed.headroom, dismiss: {}) {
          sheet.view.placed(place)
        }
      }
      defer { stage.close() }
      stage.turn(side: true)
      let fits = await eventually(seconds: 10) {
        !place.frame.isNull && place.frame.height > 0 && place.frame.minY >= 0
          && place.frame.maxY <= Room.side.height - Room.sideEdges.bottom
          && place.frame.minX >= Room.sideEdges.leading && place.frame.maxX <= Room.side.width - Room.sideEdges.trailing
      }
      #expect(fits, "\(sheet.name)")
    }
  }
}

@MainActor private final class DrawnFrames: NSObject {
  private(set) var count = 0
  private var link: CADisplayLink?

  override init() {
    super.init()
    link = CADisplayLink(target: self, selector: #selector(drew))
    link?.add(to: .main, forMode: .common)
  }

  @objc private func drew() { count += 1 }

  func stop() { link?.invalidate() }
}

@Suite(.serialized, .timeLimit(.minutes(5))) @MainActor struct LandscapeSpaceTests {
  @Test func `the search field is inside the clear edges on its side, and keeps the keyboard through the turn and back`() async throws {
    let stage = try Stage(stageBrowser()) { SpaceScreen() }
    defer { stage.close() }
    #expect(await eventually { stage.first(UITextField.self)?.isFirstResponder == true })
    let upright = try #require(stage.first(UITextField.self))
    func place() -> CGRect { upright.convert(upright.bounds, to: stage.window) }
    let frames = DrawnFrames()
    defer { frames.stop() }
    var last = place()
    var since = frames.count
    let rested = await eventually {
      if place() != last {
        last = place()
        since = frames.count
      }
      return frames.count - since > 18
    }
    #expect(rested)
    let before = last
    #expect(before.maxY <= Room.upright.height - Bar.gap)

    stage.turn(side: true)
    let inside = await eventually {
      let frame = place()
      return frame.minX >= Room.sideEdges.leading && frame.maxX <= Room.side.width - Room.sideEdges.trailing
        && frame.maxY <= Room.side.height - Bar.gap && frame.minY >= Room.side.height - 2 * Dock.pitch
    }
    #expect(inside)
    #expect(stage.first(UITextField.self) === upright)
    #expect(upright.isFirstResponder)

    stage.turn(side: false)
    #expect(await eventually { place() == before })
    #expect(stage.first(UITextField.self) === upright)
    #expect(upright.isFirstResponder)
  }

  @Test func `a grid that stands on the dock stands on it after a turn, and after the turn back`() async throws {
    let browser = stageBrowser()
    browser.wantsKeyboard = false
    let stage = try Stage(browser) { SpaceScreen() }
    defer { stage.close() }
    func grid() -> (tall: CGFloat, short: CGFloat)? {
      stage.all(UIScrollView.self).first { $0.contentSize.height > $0.bounds.height }.map {
        ($0.contentSize.height, $0.contentSize.height + $0.adjustedContentInset.bottom - $0.bounds.height - $0.contentOffset.y)
      }
    }
    #expect(await eventually { grid().map { abs($0.short) < 1 } ?? false })
    let upright = try #require(grid()).tall

    stage.turn(side: true)
    #expect(await eventually { grid().map { $0.tall < upright && abs($0.short) < 1 } ?? false })

    stage.turn(side: false)
    #expect(await eventually { grid().map { $0.tall == upright && abs($0.short) < 1 } ?? false })
  }
}

@Suite(.serialized, .timeLimit(.minutes(5))) @MainActor struct LandscapePageTests {
  private static let article = page()

  private static let slowArticle = page(script: """
    let laid = 0;
    new ResizeObserver(() => {
      const width = document.documentElement.clientWidth;
      if (width === laid) return;
      const first = laid === 0;
      laid = width;
      if (first) return;
      for (const end = performance.now() + 600; performance.now() < end; ) {}
    }).observe(document.documentElement);
    """)

  private static func page(script: String = "") -> String {
    let words = String(repeating: "Tea leaves are withered and rolled before they are dried. ", count: 6)
    let paragraphs = (0..<80).map { "<p id=\"p\($0)\">\(words)</p>" }.joined()
    return """
      <html data-mark="article"><head><meta name="viewport" content="width=device-width, initial-scale=1">
      <style>html { -webkit-text-size-adjust: 100% } body { margin: 16px; font: 17px/1.4 -apple-system } p { margin: 0 0 12px }</style></head>
      <body>\(paragraphs)<script>\(script)</script></body></html>
      """
  }

  private func top(of id: String, in tab: WebTab) async -> CGFloat? {
    let script = "return document.getElementById(id).getBoundingClientRect().top"
    return (try? await tab.webView.callAsyncJavaScript(script, arguments: ["id": id], contentWorld: .defaultClient) as? Double).map { CGFloat($0) }
  }

  @Test func `the paragraph at the top of the page is still there after a turn, and after the turn back`() async throws {
    try await turns(Self.article)
  }

  @Test func `the paragraph at the top of a page slow to lay out a new width is still there after a turn, and after the turn back`() async throws {
    try await turns(Self.slowArticle)
  }

  private func turns(_ page: String) async throws {
    let tab = WebTab(id: "tab", role: .today, browser: stageBrowser())
    let scene = try #require(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
    let window = UIWindow(windowScene: scene)
    let controller = UIViewController()
    window.rootViewController = controller
    window.isHidden = false
    defer { window.isHidden = true }
    tab.webView.frame = CGRect(origin: .zero, size: Room.upright)
    controller.view.addSubview(tab.webView)

    tab.webView.loadHTMLString(page, baseURL: URL(string: "https://example.org/"))
    #expect(
      await eventually {
        (try? await tab.webView.callAsyncJavaScript("return document.documentElement.dataset.mark || ''", contentWorld: .defaultClient))
          as? String == "article"
      })
    _ = try await tab.webView.callAsyncJavaScript(
      "scrollTo(0, document.getElementById('p40').getBoundingClientRect().top + scrollY)", contentWorld: .defaultClient)
    #expect(await eventually { await rests(tab, wide: Room.upright.width, within: 1) })
    let upright = tab.webView.scrollView.contentOffset.y

    tab.webView.frame = CGRect(origin: .zero, size: Room.side)
    #expect(await eventually { await rests(tab, wide: Room.side.width, within: 2) })
    #expect(abs(tab.webView.scrollView.contentOffset.y - upright) > 200)

    tab.webView.frame = CGRect(origin: .zero, size: Room.upright)
    #expect(await eventually { await rests(tab, wide: Room.upright.width, within: 2) })
    #expect(abs(tab.webView.scrollView.contentOffset.y - upright) < 2)

    tab.webView.frame = CGRect(origin: .zero, size: Room.side)
    #expect(await eventually { await rests(tab, wide: Room.side.width, within: 2) })
    _ = try await tab.webView.callAsyncJavaScript(
      "scrollTo(0, document.getElementById('p60').getBoundingClientRect().top + scrollY)", contentWorld: .defaultClient)
    #expect(await eventually { await rests(tab, at: "p60", wide: Room.side.width, within: 1) })
    tab.webView.frame = CGRect(origin: .zero, size: Room.upright)
    #expect(await eventually { await rests(tab, at: "p60", wide: Room.upright.width, within: 30) })
  }

  private func rests(_ tab: WebTab, at id: String = "p40", wide: CGFloat, within slack: CGFloat) async -> Bool {
    let said =
      try? await tab.webView.callAsyncJavaScript("return [document.documentElement.clientWidth, scrollY]", contentWorld: .defaultClient)
      as? [Double]
    guard let said, said.count == 2, CGFloat(said[0]) == wide else { return false }
    guard abs(CGFloat(said[1]) - tab.webView.scrollView.contentOffset.y) < 1, let top = await top(of: id, in: tab) else { return false }
    return abs(top) < slack
  }

  @Test func `a turn onto its side tucks a whole bar and the turn back brings it back, and a tucked bar stays tucked`() async throws {
    let browser = stageBrowser()
    let tab = WebTab(id: "tab", role: .today, browser: browser)
    let stage = try Stage(browser) { PageScreen(tab: tab) }
    defer { stage.close() }
    #expect(await eventually { tab.webView.window != nil })
    #expect(!tab.barHidden)

    stage.turn(side: true)
    #expect(await eventually { tab.barHidden })
    stage.turn(side: false)
    #expect(await eventually { !tab.barHidden })

    tab.tuckBar()
    stage.turn(side: true)
    stage.turn(side: false)
    #expect(await eventually { tab.webView.bounds.width == Room.upright.width })
    #expect(tab.barHidden)

    tab.growBar()
    browser.sheet = .actions
    stage.turn(side: true)
    #expect(await eventually { tab.webView.bounds.width == Room.side.width })
    #expect(!tab.barHidden)
    #expect(browser.sheet == .actions)
  }
}

@Suite(.serialized, .timeLimit(.minutes(5))) @MainActor struct LandscapePrivateTests {
  @Test func `a new private tab's words start where its open field does, on its side as upright`() async throws {
    let browser = stageBrowser()
    browser.openPrivate()
    let tab = try #require(browser.page)
    #expect(tab.isPrivate)
    let stage = try Stage(browser) { PageSearch(tab: tab).privateChrome(true) }
    defer { stage.close() }
    #expect(await eventually { stage.first(UITextField.self)?.isFirstResponder == true })
    let field = try #require(stage.first(UITextField.self))
    func aligned(from edge: CGFloat) -> Bool {
      guard let words = stage.read("Private tab"), words.width > 0 else { return false }
      let typed = field.convert(field.bounds, to: stage.window)
      return abs(words.minX - edge - PrivateMark.side) < 1 && words.minX <= typed.minX
        && words.width <= Column.widest && words.maxY <= typed.minY
    }
    #expect(await eventually { aligned(from: Room.uprightEdges.leading) })

    stage.turn(side: true)
    #expect(await eventually { aligned(from: Room.sideEdges.leading) })

    stage.turn(side: false)
    #expect(await eventually { aligned(from: Room.uprightEdges.leading) })
  }
}
