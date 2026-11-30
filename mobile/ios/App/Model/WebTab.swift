import Observation
import UIKit
import WebKit

nonisolated struct PageFailure: Equatable, Sendable {
  var title: String
  var reason: String
  var certificate: CertificateFault?
}

@Observable
final class WebTab: NSObject, Identifiable {
  enum Role: Equatable {
    case today
    case pinned(home: URL)
    case peek
    case `private`
  }

  var id: String
  var role: Role
  let webView: WKWebView

  var isPrivate: Bool { role == .private }
  private(set) var hasPage = false
  var icon: UIImage?

  private(set) var url: URL?
  private(set) var title = ""
  private(set) var progress = 0.0
  private(set) var isLoading = false
  private(set) var canGoBack = false
  private(set) var canGoForward = false
  private(set) var ground: UIColor = .systemBackground
  private(set) var failure: PageFailure?
  private(set) var exception: CertificateException?
  private(set) var signIn: SiteSignIn?
  private(set) var wantsDesktopSite = false
  private(set) var barHidden = false {
    didSet { if barHidden != oldValue { barChanged() } }
  }

  @ObservationIgnored weak var browser: Browser?
  @ObservationIgnored private(set) weak var opener: WebTab?
  @ObservationIgnored private var observations: [NSKeyValueObservation] = []
  @ObservationIgnored private var reloadedAfterCrash = false
  @ObservationIgnored private var failed: (url: URL, users: Bool)?
  @ObservationIgnored private var again: URL?
  @ObservationIgnored private var asked: URL?
  @ObservationIgnored private var turnedAway = false
  @ObservationIgnored private var before: WKBackForwardListItem?
  @ObservationIgnored private var attempt = 0
  @ObservationIgnored private var refused: [Server: SecTrust] = [:]
  @ObservationIgnored let exceptions: CertificateExceptions
  @ObservationIgnored private var given: (door: SiteSignIn.Door, name: String)?
  @ObservationIgnored private var writes = NavigationWrites()
  @ObservationIgnored private let history: History?
  @ObservationIgnored private var visits = VisitWrites()
  @ObservationIgnored private var visit: Int64?
  @ObservationIgnored private var entry: WKBackForwardListItem?
  @ObservationIgnored private var shrink = BarShrink()
  @ObservationIgnored private var rest = BarRest()
  @ObservationIgnored private var resting: Task<Void, Never>?
  @ObservationIgnored private var band: CGFloat = 0
  @ObservationIgnored private let swipe: PageSwipe
  @ObservationIgnored private var unsent = Unsent()
  @ObservationIgnored private var committed: URL?
  var committedURL: URL? { committed }
  let loginState = LoginState()
  let loginSave = LoginSave()
  @ObservationIgnored private let posted = PostedPages()
  private(set) var isPDF = false
  var canPrint: Bool { hasPage && failure == nil }
  @ObservationIgnored private var mayPrint = true
  @ObservationIgnored private var closesAfterPrint = false
  @ObservationIgnored private var answered: String?

  init(
    id: String, role: Role, browser: Browser, window: WKWebViewConfiguration? = nil, opener: WebTab? = nil, from parent: WebTab? = nil
  ) {
    self.id = id
    self.role = role
    self.browser = browser
    self.opener = opener
    history = role == .private ? nil : browser.history
    exceptions = role == .private ? CertificateExceptions() : browser.exceptions
    hasPage = window != nil

    let configuration = window ?? WKWebViewConfiguration()
    if role == .private, window == nil {
      let family = parent?.webView.configuration.websiteDataStore
      configuration.websiteDataStore = family.flatMap { $0.isPersistent ? nil : $0 } ?? .nonPersistent()
    }
    if window != nil {
      configuration.userContentController = WKUserContentController()
    } else {
      configuration.allowsInlineMediaPlayback = true
      configuration.applicationNameForUserAgent = "Version/\(Self.safariVersion) Mobile/15E148 Safari/604.1"
    }
    let page = PageWebView(frame: .zero, configuration: configuration)
    webView = page
    swipe = PageSwipe(webView: webView) { [weak browser] in browser?.settings.swipeAnywhere ?? false }
    super.init()
    page.seated = { [weak self] in self?.seated() }
    page.searches = { [weak self] in Task { await self?.searchSelection() } }
    PageScripts.add(to: webView.configuration, handler: PageMessages(tab: self))

    webView.navigationDelegate = self
    webView.uiDelegate = self
    webView.allowsBackForwardNavigationGestures = true
    webView.isFindInteractionEnabled = true
    Blocker.shared.attach(webView)
    fitBar()
    fitPage()
    webView.scrollView.delegate = self
    observations.append(
      webView.scrollView.observe(\.contentOffset) { [weak self] _, _ in
        MainActor.assumeIsolated { self?.scrolled() }
      })
    let touch = UILongPressGestureRecognizer(target: self, action: #selector(touched))
    touch.minimumPressDuration = 0
    touch.cancelsTouchesInView = false
    touch.delegate = self
    webView.addGestureRecognizer(touch)
    let refresh = UIRefreshControl()
    refresh.addTarget(self, action: #selector(pulled), for: .valueChanged)
    webView.scrollView.refreshControl = refresh
    #if DEBUG
      webView.isInspectable = true
    #endif

    observe(\.url) { tab, view in
      if tab.turnedAway, view.url?.scheme == "about" { return }
      tab.url = view.url
      Task { tab.moved() }
    }
    observe(\.title) { tab, view in
      tab.title = view.title ?? ""
      tab.settle(finished: false)
      tab.titled()
    }
    observe(\.estimatedProgress) { $0.progress = $1.estimatedProgress }
    observe(\.canGoBack) { $0.canGoBack = $1.canGoBack }
    observe(\.canGoForward) { $0.canGoForward = $1.canGoForward }
    observe(\.themeColor) { $0.ground = $1.themeColor ?? $1.underPageBackgroundColor }
    observe(\.underPageBackgroundColor) { $0.ground = $1.themeColor ?? $1.underPageBackgroundColor }
  }

  private func observe<Value>(_ path: KeyPath<WKWebView, Value>, _ apply: @escaping @MainActor @Sendable (WebTab, WKWebView) -> Void) {
    observations.append(
      webView.observe(path, options: [.initial]) { [weak self] view, _ in
        MainActor.assumeIsolated {
          guard let self else { return }
          apply(self, view)
        }
      })
  }

  func load(_ url: URL, entered: Bool = false, typed: Bool = false) {
    if again != url { failure = nil }
    loginSave.loads()
    if entered { writes.enter() } else { writes.own() }
    unsent.load(entered: entered)
    visits.load(typed: typed)
    webView.load(URLRequest(url: url))
  }

  func restore(_ state: Data, else url: URL) {
    writes.own()
    unsent.load(entered: false)
    visits.restore()
    webView.interactionState = state
    if webView.backForwardList.currentItem == nil {
      load(url)
      visits.restore()
    }
  }


  var state: Data? {
    webView.isLoading || turnedAway ? nil : webView.interactionState as? Data
  }

  var stateHoldsPost: Bool {
    posted.holds(in: webView.backForwardList)
  }

  func reload() {
    if let failed, failed.url != shown {
      again = failed.url
      load(failed.url, entered: failed.users)
    } else if webView.url == nil, let url {
      failure = nil
      writes.own()
      unsent.load(entered: false)
      visits.load(typed: false)
      webView.load(URLRequest(url: url))
    } else {
      again = failure == nil ? nil : webView.url
      webView.reload()
    }
  }

  var canLeaveFailure: Bool {
    if turnedAway { return before != nil }
    if let failed, let shown, failed.url != shown { return true }
    return webView.canGoBack
  }

  private var shown: URL? { webView.backForwardList.currentItem?.url }

  func leaveFailure() {
    if turnedAway {
      if let before { webView.go(to: before) }
    } else if let failed, let shown, failed.url != shown {
      webView.stopLoading()
      failure = nil
      self.failed = nil
      url = shown
    } else if webView.canGoBack {
      webView.goBack()
    }
  }

  func visitAnyway() {
    guard let fault = failure?.certificate else { return }
    exceptions.trust(fault.exception)
    reload()
  }

  func stopTrusting() {
    guard let exception else { return }
    exceptions.stop(exception)
    webView.reload()
  }

  var distrusted: Bool { exception != nil || failure?.certificate != nil }

  var pageState: PageState? {
    if let failure { return failure.certificate == nil ? .failed : .distrusted }
    return signIn == nil ? nil : .signIn
  }

  func answer(_ request: SiteSignIn, name: String, password: String) {
    guard signIn === request else { return }
    signIn = nil
    given = (request.door, name)
    request.give(.useCredential, URLCredential(user: name, password: password, persistence: .forSession))
  }

  func cancelSignIn() {
    guard let request = signIn else { return }
    signIn = nil
    given = nil
    request.give(.performDefaultHandling)
  }

  private static var safariVersion: String {
    UIDevice.current.systemVersion.split(separator: ".").prefix(2).joined(separator: ".")
  }

  static var desktopAgent: String {
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/\(safariVersion) Safari/605.1.15"
  }

  func requestDesktopSite(_ wanted: Bool) {
    wantsDesktopSite = wanted
    webView.customUserAgent = wanted ? Self.desktopAgent : nil
    webView.reload()
  }

  func find() {
    webView.findInteraction?.presentFindNavigator(showingReplace: false)
  }

  func isPlaying() async -> Bool {
    await webView.requestMediaPlaybackState() == .playing
  }

  func picture() async -> UIImage? {
    let width = webView.bounds.width
    guard width > 0, webView.window != nil, failure == nil else { return nil }
    let configuration = WKSnapshotConfiguration()
    let card = Card.width(in: width - webView.safeAreaInsets.left - webView.safeAreaInsets.right)
    let tall = Card.picture(width: card, page: webView.bounds.size)
    configuration.rect = CGRect(x: 0, y: 0, width: width, height: width * tall / card)
    configuration.snapshotWidth = NSNumber(value: Double(card))
    return try? await webView.takeSnapshot(configuration: configuration)
  }

  func iconLink() async -> URL? {
    let script = """
      const links = [...document.querySelectorAll('link[rel~="icon"], link[rel^="apple-touch-icon"]')]
        .filter(link => !/svg/.test(link.type) && !/\\.svg($|\\?)/.test(link.href));
      const touch = links.find(link => link.rel.includes('apple-touch-icon'));
      return (touch || links[links.length - 1] || {}).href || null;
      """
    let link = try? await webView.callAsyncJavaScript(script, in: nil, contentWorld: .defaultClient) as? String
    return link.flatMap { URL(string: $0) }
  }

  func settle(finished: Bool) {
    if let write = writes.settle(url: url, title: title, finished: finished) { browser?.navigated(self, to: write) }
  }

  private func moved() {
    guard !turnedAway, let now = webView.url, now != committed, !webView.isLoading else { return }
    committed = now
    writes.move()
    swipe.arrived()
    let inPlace = webView.backForwardList.currentItem === entry
    entry = webView.backForwardList.currentItem
    if let page = visits.move(to: now, inPlace: inPlace) { reached(page, title: title) }
  }

  private func reached(_ page: VisitWrites.Reached, title: String) {
    visit = history?.visited(page.url, title: title, typed: page.typed)
  }

  private func titled() {
    Task {
      if let visit { history?.titled(visit, title) }
    }
  }

  var holdsText: Bool {
    unsent.holdsText
  }

  func bringBack(_ typed: TypedText?) {
    unsent = Unsent(held: typed)
  }

  fileprivate func typed(_ body: Any) {
    guard let message = body as? [String: Any], let address = message["url"] as? String, let url = URL(string: address),
      let fields = message["fields"] as? [[String: Any]]
    else { return }
    let text = TypedText(
      url: url,
      fields: fields.compactMap { field in
        guard let key = field["key"] as? String, let value = field["value"] as? String, let was = field["was"] as? String
        else { return nil }
        return TypedText.Field(key: key, value: value, was: was)
      })
    keep(unsent.typed(text, on: url == webView.url ? url : committed))
  }

  private func keep(_ change: Unsent.Change?) {
    guard let change, role != .peek, role != .private else { return }
    switch change {
    case .keep(let text): browser?.cache.keep(text, of: id)
    case .forget: browser?.cache.keep(nil, of: id)
    }
  }

  private func putBackTyped() {
    guard let fields = unsent.restores(at: webView.url) else { return }
    let list = fields.map { ["key": $0.key, "value": $0.value, "was": $0.was] }
    webView.callAsyncJavaScript("iloTyped.restore(fields)", arguments: ["fields": list], in: nil, in: .defaultClient)
  }

  fileprivate func touchVerdict(_ body: Any) {
    swipe.pageSaid(free: body as? Bool ?? false)
  }

  @objc private func touched(_ press: UILongPressGestureRecognizer) {
    guard press.state == .began else { return }
    writes.touch()
    touchedPage()
  }

  func touchedPage() {
    mayPrint = true
  }

  fileprivate func heardPrint() {
    guard mayPrint, canPrint else { return }
    mayPrint = false
    browser?.print(self)
  }

  func printed() {
    guard closesAfterPrint else { return }
    closesAfterPrint = false
    browser?.closedItself(self)
  }

  private func scrolled() {
    let scroll = webView.scrollView
    let insets = scroll.adjustedContentInset
    shrink.scrolled(
      to: scroll.contentOffset.y + insets.top,
      of: scroll.contentSize.height + insets.top + insets.bottom - scroll.bounds.height,
      freed: Bar.height + Bar.clear - smallFoot,
      byUser: scroll.isTracking || scroll.isDecelerating)
    if barHidden != shrink.shrunk { barHidden = shrink.shrunk }
  }

  func growBar() {
    shrink.grow(at: webView.scrollView.contentOffset.y + webView.scrollView.adjustedContentInset.top)
    if barHidden { barHidden = false }
  }

  func tuckBar() {
    shrink.tuck(at: webView.scrollView.contentOffset.y + webView.scrollView.adjustedContentInset.top)
    if !barHidden { barHidden = true }
  }

  private func seated() {
    guard let window = webView.window else { return }
    settlePage(scrolling: webView.scrollView.isDragging || webView.scrollView.isDecelerating)
    guard window.safeAreaInsets.bottom != band else { return }
    band = window.safeAreaInsets.bottom
    fitBar()
    fitPage()
  }

  private func barChanged() {
    fitBar()
    rest.changed()
    resting?.cancel()
    resting = Task { [weak self] in
      try? await Task.sleep(for: .seconds(Motion.sheetRest))
      guard !Task.isCancelled, let self else { return }
      rest.rested()
      settlePage(scrolling: webView.scrollView.isDragging || webView.scrollView.isDecelerating)
    }
  }

  private func settlePage(scrolling: Bool) {
    if rest.fits(scrolling: scrolling) { fitPage() }
  }

  private var smallFoot: CGFloat {
    max(Bar.gap, Bar.smallFoot(band: band) + Bar.small + Bar.smallClear - band)
  }

  private func fitBar() {
    let foot = barHidden ? smallFoot : Bar.height + Bar.clear
    webView.scrollView.contentInset.bottom = foot
    webView.scrollView.verticalScrollIndicatorInsets.bottom = foot
    webView.scrollView.bottomEdgeEffect.isHidden = barHidden
  }

  private func fitPage() {
    let whole = Bar.height + Bar.clear
    let foot = barHidden ? smallFoot : whole
    let most = UIEdgeInsets(top: 0, left: 0, bottom: whole + band, right: 0)
    if most != webView.maximumViewportInset {
      webView.setMinimumViewportInset(UIEdgeInsets(top: 0, left: 0, bottom: smallFoot + band, right: 0), maximumViewportInset: most)
    }
    let covered = UIEdgeInsets(top: 0, left: 0, bottom: foot + band, right: 0)
    if covered != webView.obscuredContentInsets { webView.obscuredContentInsets = covered }
  }

  @objc private func pulled(_ refresh: UIRefreshControl) {
    reload()
    refresh.endRefreshing()
  }
}

private final class PageWebView: WKWebView {
  var seated: () -> Void = {}
  var searches: () -> Void = {}

  override func buildMenu(with builder: any UIMenuBuilder) {
    super.buildMenu(with: builder)
    guard let lookup = builder.menu(for: .lookup) else { return }
    let ours = SelectionMenu.lookup(lookup.children) { [weak self] in self?.searches() }
    builder.remove(menu: .lookup)
    builder.insertSibling(ours, beforeMenu: .learn)
  }

  override var frame: CGRect {
    willSet { if Self.turns(from: frame.size, to: newValue.size) { keepPlace() } }
  }

  override var bounds: CGRect {
    willSet { if Self.turns(from: bounds.size, to: newValue.size) { keepPlace() } }
  }

  static func turns(from old: CGSize, to new: CGSize) -> Bool {
    old.width > 0 && old.height > 0 && new.width > 0 && new.height > 0 && (old.width > old.height) != (new.width > new.height)
  }

  private var turning: CGSize?
  private var sizes: NSKeyValueObservation?

  private func keepPlace() {
    callAsyncJavaScript(PageScripts.markPlace, arguments: [:], in: nil, in: .defaultClient)
    turning = scrollView.contentSize
    if sizes == nil {
      sizes = scrollView.observe(\.contentSize) { [weak self] scroll, _ in
        MainActor.assumeIsolated { self?.sized(scroll.contentSize) }
      }
    }
  }

  private func sized(_ size: CGSize) {
    guard let turning, size.width != turning.width else { return }
    self.turning = nil
    callAsyncJavaScript(PageScripts.putPlace, arguments: [:], in: nil, in: .defaultClient)
  }

  override func didMoveToWindow() {
    super.didMoveToWindow()
    seated()
  }

  override func safeAreaInsetsDidChange() {
    super.safeAreaInsetsDidChange()
    seated()
  }
}

extension WebTab: UIScrollViewDelegate {
  func scrollViewDidEndDragging(_ scrollView: UIScrollView, willDecelerate decelerate: Bool) {
    if !decelerate { settlePage(scrolling: false) }
  }

  func scrollViewDidEndDecelerating(_ scrollView: UIScrollView) {
    settlePage(scrolling: false)
  }
}

extension WebTab: UIGestureRecognizerDelegate {
  func gestureRecognizer(_ recognizer: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
    true
  }
}

extension WebTab: WKNavigationDelegate {
  func webView(
    _ webView: WKWebView, decidePolicyFor action: WKNavigationAction, preferences: WKWebpagePreferences
  ) async -> (WKNavigationActionPolicy, WKWebpagePreferences) {
    preferences.preferredContentMode = wantsDesktopSite ? .desktop : .recommended
    guard let url = action.request.url else { return (.cancel, preferences) }
    let inMainFrame = action.targetFrame?.isMainFrame ?? true
    if inMainFrame { loginSave.asked(action.navigationType) }
    if let frame = action.targetFrame {
      posted.asked(posts: action.request.httpMethod == "POST", mainFrame: frame.isMainFrame, on: webView.backForwardList.currentItem)
    }

    switch url.scheme?.lowercased() {
    case "http", "https":
      break
    case "about", "blob", "data":
      return (action.shouldPerformDownload ? .download : .allow, preferences)
    default:
      if inMainFrame, await browser?.ask(.leave(url), from: self) == true {
        await UIApplication.shared.open(url)
      }
      return (.cancel, preferences)
    }

    if action.shouldPerformDownload { return (.download, preferences) }
    if inMainFrame, action.navigationType == .formResubmitted, await browser?.ask(.resend, from: self) != true {
      return (.cancel, preferences)
    }
    if action.targetFrame == nil { return (.allow, preferences) }
    if inMainFrame, action.navigationType == .linkActivated, let clean = Blocker.shared.withoutTracking(url, from: webView.url, in: webView) {
      if browser?.peeks(clean, from: self) != true { webView.load(URLRequest(url: clean)) }
      return (.cancel, preferences)
    }
    if inMainFrame, action.navigationType == .linkActivated, browser?.peeks(url, from: self) == true {
      return (.cancel, preferences)
    }
    if inMainFrame {
      let cause: NavigationWrites.Cause =
        switch action.navigationType {
        case .linkActivated: .link
        case .formSubmitted, .formResubmitted: .form
        case .backForward: .backForward
        case .reload: .reload
        default: .other
        }
      writes.ask(cause)
      unsent.ask(cause == .reload ? .reload : .leaves)
      visits.ask(reload: cause == .reload)
    }
    return (.allow, preferences)
  }

  func webView(_ webView: WKWebView, decidePolicyFor response: WKNavigationResponse) async -> WKNavigationResponsePolicy {
    let disposition = (response.response as? HTTPURLResponse)?.value(forHTTPHeaderField: "Content-Disposition") ?? ""
    if response.isForMainFrame, isHanded(response.response) {
      return browser?.isUp(self) == true ? .download : .cancel
    }
    if response.canShowMIMEType, !disposition.lowercased().hasPrefix("attachment") {
      if response.isForMainFrame { answered = response.response.mimeType?.lowercased() }
      return .allow
    }
    guard response.isForMainFrame else { return .cancel }
    let name = response.response.suggestedFilename ?? "file"
    return await browser?.ask(.download(name: name), from: self) == true ? .download : .cancel
  }

  private func isHanded(_ response: URLResponse) -> Bool {
    Handed(type: response.mimeType, name: response.suggestedFilename ?? "") != nil
  }

  private var question: (String) async -> Bool {
    { [weak self] name in
      guard let self, let browser = self.browser else { return false }
      return await browser.ask(.download(name: name), from: self)
    }
  }

  private var hands: (URL?) -> Void {
    { [weak self] file in
      guard let self, let browser = self.browser else { return }
      browser.hand(file, from: self)
    }
  }

  func webView(_ webView: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) {
    browser?.downloads.take(download, listed: !isPrivate, asks: question, hands: hands)
  }

  func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) {
    let handed = isHanded(navigationResponse.response)
    browser?.downloads.take(download, listed: !isPrivate, asks: handed ? question : nil, hands: handed ? hands : nil)
  }

  func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
    if again == nil || again != webView.url {
      failure = nil
      failed = nil
      turnedAway = false
    }
    if !turnedAway { before = webView.backForwardList.currentItem }
    asked = webView.url
    again = nil
    attempt += 1
    refused = [:]
    signIn?.give(.cancelAuthenticationChallenge)
    signIn = nil
    answered = nil
    shrink.grow()
    barHidden = false
    isLoading = true
    writes.start()
    unsent.start()
    visits.start()
  }

  func webView(_ webView: WKWebView, didReceiveServerRedirectForProvisionalNavigation navigation: WKNavigation!) {
    writes.redirect()
    unsent.redirect()
  }

  func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
    if let asked, ["http", "https"].contains(asked.scheme?.lowercased()), webView.url?.scheme == "about" {
      visits.fail()
      turnedAway = true
      refused = [:]
      attempt += 1
      swipe.arrived()
      url = asked
      failed = (asked, writes.fail())
      return show(.unopened)
    }
    failed = nil
    given = nil
    mark()
    isPDF = answered == "application/pdf"
    committed = webView.url
    hasPage = true
    loginState.committed()
    loginSave.committed(at: committed)
    posted.committed(webView.backForwardList.currentItem)
    writes.commit()
    keep(unsent.commit())
    swipe.arrived()
    entry = webView.backForwardList.currentItem
    if let page = visits.commit(at: webView.url) { reached(page, title: "") }
  }

  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    reloadedAfterCrash = false
    isLoading = false
    if turnedAway { return }
    refused = [:]
    settle(finished: true)
    titled()
    putBackTyped()
    browser?.finished(self)
  }

  func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: any Error) {
    visits.fail()
    fail(error, users: writes.fail())
  }

  func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: any Error) {
    fail(error)
  }

  private func fail(_ error: any Error, users: Bool = false) {
    isLoading = false
    swipe.arrived()
    let turnedDown = refused
    refused = [:]
    let error = error as NSError
    if error.domain == NSURLErrorDomain, error.code == NSURLErrorCancelled { return }
    if error.domain == "WebKitErrorDomain", error.code == 102 { return }
    attempt += 1
    let address = error.userInfo[NSURLErrorFailingURLErrorKey] as? URL
    if let address {
      url = address
      failed = (address, users)
    }
    if PageFailure.isCertificate(error), let address, let host = address.host(), let trust = turnedDown[Server(host: host, port: address.port ?? 443)] {
      let attempt = attempt
      Task {
        let fault = await Certificates.fault(of: ServerTrust(trust), host: host, port: address.port ?? 443)
        guard attempt == self.attempt else { return }
        show(fault.map { PageFailure(distrusted: $0) } ?? PageFailure(error))
      }
    } else {
      show(PageFailure(error))
    }
  }

  private func show(_ failure: PageFailure) {
    self.failure = failure
    browser?.stateBegan(in: self)
  }

  private func mark() {
    exception = nil
    guard let url = webView.url, url.scheme == "https", let host = url.host(), exceptions.knows(host: host, port: url.port ?? 443),
      let trust = webView.serverTrust
    else {
      failure = nil
      return
    }
    if failure?.certificate == nil { failure = nil }
    let attempt = attempt
    Task {
      let fault = await Certificates.fault(of: ServerTrust(trust), host: host, port: url.port ?? 443)
      guard committed == url else { return }
      if let fault, exceptions.trusts(fault.exception) {
        exception = fault.exception
      } else if let fault, exceptions.marks(fault.exception) {
        return show(PageFailure(distrusted: fault))
      }
      if attempt == self.attempt, failure?.certificate != nil { failure = nil }
    }
  }

  func webView(
    _ webView: WKWebView, didReceive challenge: URLAuthenticationChallenge,
    completionHandler: @escaping @MainActor @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
  ) {
    respond(to: challenge, ChallengeAnswer(completionHandler))
  }

  func respond(to challenge: URLAuthenticationChallenge, _ answer: ChallengeAnswer) {
    let space = challenge.protectionSpace
    switch space.authenticationMethod {
    case NSURLAuthenticationMethodServerTrust:
      guard let trust = space.serverTrust else { return answer.give(.performDefaultHandling) }
      let server = Server(host: space.host, port: space.port)
      guard exceptions.knows(host: server.host, port: server.port) else {
        refused[server] = trust
        return answer.give(.performDefaultHandling)
      }
      Task {
        let sent = await Certificates.exception(for: ServerTrust(trust), host: server.host, port: server.port)
        if let sent, exceptions.trusts(sent) {
          answer.give(.useCredential, URLCredential(trust: trust))
        } else {
          refused[server] = trust
          answer.give(.performDefaultHandling)
        }
      }
    case NSURLAuthenticationMethodHTTPBasic, NSURLAuthenticationMethodHTTPDigest, NSURLAuthenticationMethodNTLM:
      ask(challenge, answer)
    case NSURLAuthenticationMethodNegotiate:
      answer.give(.rejectProtectionSpace)
    default:
      answer.give(.performDefaultHandling)
    }
  }

  private func ask(_ challenge: URLAuthenticationChallenge, _ answer: ChallengeAnswer) {
    let door = SiteSignIn.Door(challenge.protectionSpace)
    if let signIn {
      if signIn.door == door { signIn.add(answer) } else { answer.give(.performDefaultHandling) }
      return
    }
    let name = given.flatMap { $0.door == door ? $0.name : nil } ?? ""
    signIn = SiteSignIn(challenge, on: webView.url, name: name, answer: answer)
  }

  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    isLoading = false
    if reloadedAfterCrash {
      show(PageFailure(title: "This page stopped", reason: "It stopped twice in a row. Try again to load it afresh."))
    } else {
      reloadedAfterCrash = true
      webView.reload()
    }
  }
}

private final class PageMessages: NSObject, WKScriptMessageHandler {
  weak var tab: WebTab?

  init(tab: WebTab) {
    self.tab = tab
  }

  func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
    switch message.name {
    case PageScripts.touchMessage: tab?.touchVerdict(message.body)
    case PageScripts.typedMessage where message.frameInfo.isMainFrame: tab?.typed(message.body)
    case PageScripts.printMessage: tab?.heardPrint()
    case LoginScript.message: tab?.heardLogin(message)
    case LoginScript.usedMessage: tab?.heardLoginUsed(message)
    default: break
    }
  }
}

extension WebTab: WKUIDelegate {
  func webView(
    _ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for action: WKNavigationAction,
    windowFeatures: WKWindowFeatures
  ) -> WKWebView? {
    guard action.navigationType == .linkActivated else {
      return browser?.opensWindow(at: action.request.url, from: self, with: configuration)?.webView
    }
    if let url = action.request.url, ["http", "https"].contains(url.scheme?.lowercased()) {
      browser?.opensWindow(Blocker.shared.withoutTracking(url, in: webView) ?? url, from: self)
    }
    return nil
  }

  func webViewDidClose(_ webView: WKWebView) {
    if browser?.printing === self {
      closesAfterPrint = true
    } else {
      browser?.closedItself(self)
    }
  }

  func webView(_ webView: WKWebView, contextMenuConfigurationFor element: WKContextMenuElementInfo) async -> UIContextMenuConfiguration? {
    let link = element.linkURL
    if let link, !["http", "https"].contains(link.scheme?.lowercased()) { return nil }
    return UIContextMenuConfiguration(actionProvider: { [weak self] suggested in
      PressMenu.menu(link: link, suggested: suggested, privately: self?.isPrivate == true) { choice in
        if let link { self?.chose(choice, for: link) }
      }
    })
  }

  func webView(
    _ webView: WKWebView, contextMenuForElement element: WKContextMenuElementInfo,
    willCommitWithAnimator animator: any UIContextMenuInteractionCommitAnimating
  ) {
    guard let link = element.linkURL else { return }
    animator.addCompletion { [weak self] in self?.chose(.open, for: link) }
  }

  func selection() async -> String {
    let script = """
      const field = document.activeElement
      const text = String(getSelection())
      if (text || !field || typeof field.selectionStart !== 'number') return text
      return field.value.substring(field.selectionStart, field.selectionEnd)
      """
    if let text = try? await webView.callAsyncJavaScript(script, in: nil, contentWorld: .defaultClient) as? String, !text.isEmpty {
      return text
    }
    let content = webView.scrollView.subviews.lazy.compactMap { $0 as? any UITextInput }.first
    return content.flatMap { input in input.selectedTextRange.flatMap { input.text(in: $0) } } ?? ""
  }

  func searchSelection() async {
    let text = await selection().trimmingCharacters(in: .whitespacesAndNewlines)
    if !text.isEmpty { browser?.search(text, from: self) }
  }

  func chose(_ choice: PressMenu.Choice, for link: URL) {
    let opened = Blocker.shared.handedOn(link, from: webView.url, in: webView)
    switch choice {
    case .open: follow(link)
    case .openInNewTab: browser?.openBehind(opened, from: self)
    case .openPrivately: browser?.openPrivateBehind(opened)
    case .copy: UIPasteboard.general.url = opened
    case .share: browser?.shared = opened
    }
  }

  func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo) async {
    _ = await browser?.ask(.says(message), from: self)
  }

  func webView(
    _ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo
  ) async -> Bool {
    await browser?.ask(.asks(message), from: self) == true
  }

  func webView(
    _ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?, initiatedByFrame frame: WKFrameInfo
  ) async -> String? {
    await browser?.ask(prompt, suggesting: defaultText ?? "", from: self)
  }

  func webView(
    _ webView: WKWebView, decideMediaCapturePermissionsFor origin: WKSecurityOrigin, initiatedBy frame: WKFrameInfo,
    type: WKMediaCaptureType
  ) async -> WKPermissionDecision {
    .prompt
  }
}

nonisolated struct Server: Hashable, Sendable {
  let host: String
  let port: Int

  init(host: String, port: Int) {
    self.host = host.lowercased()
    self.port = port
  }
}

nonisolated enum PageState: Equatable, Sendable {
  case failed, distrusted, signIn
}

extension PageFailure {
  static let unopened = PageFailure(title: "This address can't be opened", reason: "Check it in the bar.")

  static func isCertificate(_ error: NSError) -> Bool {
    let codes = [
      NSURLErrorSecureConnectionFailed, NSURLErrorServerCertificateHasBadDate, NSURLErrorServerCertificateUntrusted,
      NSURLErrorServerCertificateHasUnknownRoot, NSURLErrorServerCertificateNotYetValid,
    ]
    return error.domain == NSURLErrorDomain && codes.contains(error.code)
  }

  init(distrusted fault: CertificateFault) {
    self.init(
      title: "This connection isn't private",
      reason:
        "\(fault.exception.host) couldn't prove it is who it says, so ilo didn't load it. Someone between you and the site could read or change what you see.",
      certificate: fault)
  }

  init(_ error: NSError) {
    if error.domain == "WebKitErrorDomain", error.code == 103 {
      self = .unopened
      return
    }
    guard error.domain == NSURLErrorDomain else {
      self.init(title: "This page didn't load", reason: "Something went wrong on the way. Try again.")
      return
    }
    switch error.code {
    case NSURLErrorNotConnectedToInternet, NSURLErrorDataNotAllowed, NSURLErrorInternationalRoamingOff:
      self.init(title: "You're offline", reason: "Try again once the phone is back on a network.")
    case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed:
      self.init(title: "No site at this address", reason: "Nothing answers to that name. Check its spelling in the bar.")
    case NSURLErrorTimedOut:
      self.init(title: "The site took too long", reason: "It didn't answer in time. It may be down, or the network slow. Try again in a moment.")
    case NSURLErrorCannotConnectToHost:
      self.init(title: "The site isn't answering", reason: "Nothing there took the connection. It may be down. Try again later.")
    case NSURLErrorNetworkConnectionLost:
      self.init(title: "The connection was lost", reason: "It dropped while the page was on its way. Try again.")
    case NSURLErrorHTTPTooManyRedirects:
      self.init(title: "The site sends you in circles", reason: "It passed the page on too many times to load it. Try again later.")
    case NSURLErrorBadURL, NSURLErrorUnsupportedURL:
      self = .unopened
    case NSURLErrorClientCertificateRejected, NSURLErrorClientCertificateRequired:
      self.init(title: "The site wants a certificate from you", reason: "ilo has none to give it, so the page can't load here.")
    case _ where Self.isCertificate(error):
      self.init(
        title: "A secure connection couldn't be made",
        reason: "ilo didn't load the page, since what you send could be read on its way. Try again, or check the address in the bar.")
    default:
      self.init(title: "This page didn't load", reason: "Something went wrong on the way. Try again.")
    }
  }
}
