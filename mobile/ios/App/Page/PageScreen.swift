import SwiftUI
import WebKit

struct PageScreen: View {
  let tab: WebTab

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @Environment(\.low) private var low
  @State private var held: CGFloat?
  @State private var flying = false
  @State private var catchable = false
  @State private var caught = false
  @State private var lift = PageLift()

  var body: some View {
    GeometryReader { safe in
      let insets = safe.safeAreaInsets
      let screen = CGSize(
        width: safe.size.width + insets.leading + insets.trailing, height: safe.size.height + insets.top + insets.bottom)
      let full = CGRect(x: 0, y: insets.top, width: screen.width, height: screen.height - insets.top)
      let foot = max(insets.bottom, Bar.gap) + Bar.gap
      let open = browser.pageOpen
      let peek = browser.peek
      let progress = held ?? (open ? 1 : 0)
      let lifted = held != nil || flying
      let card = card(in: full)
      let _ = bind(full: full, card: card)

      ZStack(alignment: .top) {
        Palette.dim
          .opacity(progress)
          .allowsHitTesting(false)

        band
          .frame(height: insets.top + CardZoom.radius)
          .frame(maxHeight: .infinity, alignment: .top)
          .modifier(BandFade(progress: progress))
          .allowsHitTesting(false)

        ZStack {
          WebPage(tab: tab, foot: foot + Bar.height)
            .id(tab.id)
            .transition(turn)
        }
        .overlay(alignment: .top) {
          if let cover = browser.cover {
            Image(uiImage: cover)
              .resizable()
              .aspectRatio(contentMode: .fit)
              .opacity(open ? 0 : 1)
              .transition(.identity)
              .allowsHitTesting(false)
              .accessibilityHidden(true)
          }
        }
        .allowsHitTesting(open && !lifted)
        .modifier(
          CardZoom(
            progress: progress, card: card, full: full,
            fade: reduceMotion ? .even : browser.zoom.ontoCard ? .none : .late, lift: lift, passed: { catchable = false })
        )

        if let peek {
          Color.black.opacity(0.58)
            .onTapGesture { browser.closePeek() }
            .accessibilityHidden(true)
            .transition(.opacity)
          PeekSheet(peek: peek, top: low ? Bar.side : insets.top + 88, status: insets.top, foot: foot)
            .transition(.move(edge: .bottom))
        }

        PageBar(tab: tab, foot: foot, band: insets.bottom, lift: lift)
          .barShown(
            open && !lifted && browser.sheet != .actions && !browser.searchingPage && peek == nil,
            touch: open && browser.sheet != .actions && !browser.searchingPage && peek == nil)
          .privateChrome(tab.isPrivate)
          .id(tab.isPrivate)
          .transition(.identity)

        LoginLayer(tab: tab, foot: foot, band: insets.bottom)

        if catchable || caught {
          Color.clear
            .contentShape(.rect)
            .gesture(catching)
            .accessibilityHidden(true)
        }
      }
      .animation(reduceMotion ? Motion.quick : Motion.page, value: tab.id)
      .animation(Motion.sheet, value: peek == nil)
      .animation(Motion.quick, value: browser.sheet)
      .animation(lifted ? nil : Motion.quick, value: lifted)
      .frame(width: screen.width, height: screen.height)
      .ignoresSafeArea()
    }
    .ignoresSafeArea(.keyboard)
    .allowsHitTesting(browser.pageOpen || catchable || caught)
  }

  private var band: Color {
    if tab.isPrivate, tab.failure != nil || !tab.hasPage { return Palette.ink }
    return tab.failure == nil ? Color(uiColor: tab.ground) : palette.groundTop
  }

  private func card(in full: CGRect) -> CGRect {
    let rect = browser.zoom.rect
    if reduceMotion { return full }
    return rect.isEmpty ? CGRect(x: full.midX - 98, y: full.maxY - 200, width: 196, height: 100) : rect
  }

  private var turn: AnyTransition {
    if reduceMotion { return .opacity }
    let forward = browser.slide >= 0
    return .asymmetric(
      insertion: .move(edge: forward ? .trailing : .leading), removal: .move(edge: forward ? .leading : .trailing))
  }

  private func bind(full: CGRect, card: CGRect) {
    lift.full = full
    lift.began = hold
    lift.moved = drag
    lift.ended = release
  }

  private func hold() {
    lift.trip += 1
    let now = min(1, max(0, lift.now))
    withAnimation(Motion.finger) {
      if !browser.pageOpen { browser.opened() }
      browser.aim()
      held = now
      flying = false
      catchable = false
    }
    lift.path = SpacePull.Path(full: lift.full, card: card(in: lift.full))
    lift.start = lift.path.distance(at: 1 - now)
  }

  private func drag(_ moved: CGFloat) {
    guard held != nil else { return }
    withAnimation(Motion.finger) { held = 1 - lift.path.away(at: lift.start - moved) }
  }

  private func release(_ velocity: CGFloat) {
    guard let progress = held else { return }
    let path = lift.path
    let lands = SpacePull.lands(progress: 1 - path.distance(at: 1 - progress) / max(path.length, 1), velocity: velocity)
    lift.trip += 1
    let trip = lift.trip
    let id = tab.id
    flying = true
    catchable = lands && !reduceMotion
    withAnimation(reduceMotion ? Motion.quick : Motion.page) {
      held = nil
      if lands { browser.leave() }
    } completion: {
      guard trip == lift.trip else { return }
      flying = false
      catchable = false
      if lands { browser.left(id) }
    }
  }

  private var catching: some Gesture {
    DragGesture(minimumDistance: 0, coordinateSpace: .global)
      .onChanged { value in
        if !caught {
          caught = true
          hold()
        }
        drag(value.translation.height)
      }
      .onEnded { value in
        caught = false
        release(value.velocity.height)
      }
  }
}

private struct BandFade: ViewModifier, Animatable {
  var progress: CGFloat

  var animatableData: CGFloat {
    get { progress }
    set { progress = newValue }
  }

  func body(content: Content) -> some View {
    content.opacity(min(1, max(0, (progress - 0.8) * 5)))
  }
}

final class PageLift {
  var now: CGFloat = 1
  var start: CGFloat = 0
  var path = SpacePull.Path(full: .zero, card: .zero)
  var full = CGRect.zero
  var trip = 0
  var began: () -> Void = {}
  var moved: (CGFloat) -> Void = { _ in }
  var ended: (CGFloat) -> Void = { _ in }
}

private struct CardZoom: ViewModifier, Animatable {
  enum Fade {
    case none
    case late
    case even
  }

  var progress: CGFloat
  let card: CGRect
  let full: CGRect
  let fade: Fade
  let lift: PageLift
  let passed: () -> Void

  static let radius: CGFloat = 44

  var animatableData: CGFloat {
    get { progress }
    set {
      progress = newValue
      lift.now = newValue
    }
  }

  func body(content: Content) -> some View {
    let small = card.width / full.width
    let away = 1 - progress
    let scale = 1 - (1 - small) * away
    let cut = max(0, full.height - card.height / small) * away
    let radius = progress > 0.998 ? 0 : min(Card.radius / small, Self.radius)
    let _ = (lift.now = progress)
    content
      .frame(width: full.width, height: full.height)
      .offset(y: cut)
      .clipShape(.rect(bottomLeadingRadius: radius, bottomTrailingRadius: radius, style: .continuous))
      .offset(y: -cut)
      .clipShape(.rect(topLeadingRadius: radius, topTrailingRadius: radius, style: .continuous))
      .scaleEffect(scale, anchor: .topLeading)
      .offset(x: card.minX * away, y: full.minY + (card.minY - full.minY) * away)
      .opacity(opacity)
      .onChange(of: progress < 0.4) { if progress < 0.4 { passed() } }
  }

  private var opacity: CGFloat {
    switch fade {
    case .none: 1
    case .late: min(1, progress * 3)
    case .even: min(1, max(0, progress))
    }
  }
}

struct WebPage: View {
  let tab: WebTab
  let foot: CGFloat

  var body: some View {
    WebViewHost(webView: tab.webView)
      .overlay {
        if let failure = tab.failure {
          StatePage(failure: failure, tab: tab, foot: foot)
        } else if tab.isPrivate, !tab.hasPage {
          PrivateWords()
            .padding(.bottom, foot + PrivateMark.overField)
            .frame(maxHeight: .infinity, alignment: .bottom)
            .background(Palette.ink)
        }
      }
      .privateChrome(tab.isPrivate)
  }
}

private struct WebViewHost: UIViewRepresentable {
  let webView: WKWebView

  func makeUIView(context: Context) -> UIView {
    UIView()
  }

  func updateUIView(_ view: UIView, context: Context) {
    guard webView.superview !== view else { return }
    view.subviews.forEach { $0.removeFromSuperview() }
    webView.frame = view.bounds
    webView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    view.addSubview(webView)
  }
}

struct HostLabel: View {
  let url: URL?
  var isPrivate = false
  var distrusted = false

  static func name(of url: URL?, isPrivate: Bool) -> String {
    isPrivate && url == nil ? "Private tab" : Site.name(of: url)
  }

  var body: some View {
    HStack(spacing: isPrivate ? PrivateMark.barGap : 5) {
      if isPrivate {
        Image(systemName: PrivateMark.symbol)
          .font(.system(size: PrivateMark.onBar, weight: .semibold))
          .accessibilityLabel("Private")
      }
      if distrusted || url?.scheme == "http" {
        Image(systemName: States.brokenLock)
          .font(.system(size: States.onBar, weight: .semibold))
          .accessibilityLabel(distrusted ? "Certificate not trusted" : "Not secure")
      }
      Text(Self.name(of: url, isPrivate: isPrivate))
        .lineLimit(1)
        .truncationMode(.head)
    }
  }
}

private struct PageBar: View {
  let tab: WebTab
  let foot: CGFloat
  let band: CGFloat
  let lift: PageLift

  @Environment(Browser.self) private var browser
  @Environment(\.low) private var low
  @State private var turned = false
  @State private var tuck: CGFloat = 0
  @State private var drag: CGFloat = 0
  @State private var nameWidth: CGFloat = 80
  @State private var across: CGFloat = 0

  var body: some View {
    let shrunk = tab.barHidden
    let pill = MorphPill(
      size: CGSize(width: nameWidth * Bar.smallLabel + 2 * Bar.smallInset, height: Bar.small),
      drop: foot - Bar.gap - Bar.smallFoot(band: band), across: across, reach: Bar.smallReach)
    let pulled = min(1, tuck / (Bar.height + pill.drop - pill.size.height))
    HStack(alignment: .bottom, spacing: Bar.gap) {
      Morphed(small: shrunk ? 1 : pulled, pill: pill, loaded: tab.isLoading ? tab.progress : nil, grow: { tab.growBar() }, over: tab.webView.scrollView) {
        BarName(tab: tab, shrunk: shrunk, drag: drag, width: $nameWidth)
      } controls: {
        PagePill(tab: tab, lift: lift, tuck: $tuck, drag: $drag)
      }
      .frame(height: Bar.height)
      GlassGroup { ContextButtons(tab: tab) }
        .barShown(!shrunk)
        .animation(Motion.quick, value: shrunk)
    }
    .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { across = $0 }
    .onChange(of: shrunk) { if !shrunk { tuck = 0 } }
    .padding(.horizontal, Bar.side)
    .footColumn()
    .padding(.bottom, foot - Bar.gap)
    .frame(maxHeight: .infinity, alignment: .bottom)
    .sensoryFeedback(.selection, trigger: tab.id)
    .onChange(of: browser.sheet) { if browser.sheet != nil { tab.growBar() } }
    .onChange(of: browser.searchingPage) { if browser.searchingPage { tab.growBar() } }
    .onChange(of: browser.peek == nil) { tab.growBar() }
    .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in tab.growBar() }
    .onChange(of: low) {
      if low {
        turned = !tab.barHidden && browser.sheet == nil && !browser.searchingPage && browser.peek == nil
        if turned { tab.tuckBar() }
      } else if turned {
        turned = false
        tab.growBar()
      }
    }
  }
}

private struct BarName: View {
  let tab: WebTab
  let shrunk: Bool
  let drag: CGFloat
  @Binding var width: CGFloat

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @Environment(\.accessibilityReduceMotion) private var reduceMotion

  var body: some View {
    HostLabel(url: tab.url, isPrivate: tab.isPrivate, distrusted: tab.distrusted)
      .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
      .offset(x: drag)
      .scaled(17, Bar.labelWeight)
      .foregroundStyle(palette.glassText)
      .dynamicTypeSize(...DynamicTypeSize.accessibility1)
      .accessibilityElement(children: .combine)
      .accessibilityAddTraits(.isButton)
      .accessibilityLabel(shrunk ? "Show the bar" : (tab.isPrivate ? "Private, " : "") + HostLabel.name(of: tab.url, isPrivate: tab.isPrivate))
      .accessibilityHint(shrunk ? "" : "Search or enter an address")
      .accessibilityAction { if shrunk { tab.growBar() } else { browser.searchingPage = true } }
      .accessibilityAction(named: "Next Tab") { step(1) }
      .accessibilityAction(named: "Previous Tab") { step(-1) }
      .accessibilityAction(named: shrunk ? "Show the Bar" : "Hide the Bar") { if shrunk { tab.growBar() } else { tab.tuckBar() } }
  }

  private func step(_ offset: Int) {
    withAnimation(reduceMotion ? Motion.quick : Motion.page) { _ = browser.step(offset) }
  }
}

private struct PagePill: View {
  let tab: WebTab
  let lift: PageLift
  @Binding var tuck: CGFloat
  @Binding var drag: CGFloat

  @Environment(Browser.self) private var browser
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @State private var axis: SpacePull.Axis?
  @State private var origin: CGFloat = 0
  @State private var pulled: CGFloat = 0
  @GestureState private var touching = false

  var body: some View {
    Color.clear
      .frame(maxWidth: .infinity)
      .frame(height: Bar.height)
      .overlay {
        HStack(spacing: 10) {
          Button(action: leave) {
            TabsGlyph()
              .frame(width: 44, height: Bar.height)
              .contentShape(.rect)
          }
          .buttonStyle(PressStyle())
          .padding(.horizontal, -5)
          .accessibilityLabel("Tabs")
          Spacer(minLength: 0)
          RoundButton(symbol: "chevron.up", label: "Page actions") { browser.sheet = .actions }
        }
        .padding(.horizontal, 10)
        .fixedSize(horizontal: false, vertical: true)
      }
      .dynamicTypeSize(...DynamicTypeSize.accessibility1)
      .contentShape(.rect)
      .onTapGesture { browser.searchingPage = true }
      .gesture(swipe)
      .onChange(of: touching) {
        guard !touching else { return }
        Task { @MainActor in
          guard !touching, let axis else { return }
          self.axis = nil
          if axis == .up { lift.ended(0) }
          if axis == .down { settle(0) }
          withAnimation(Motion.settle) { drag = 0 }
        }
      }
  }

  private var swipe: some Gesture {
    DragGesture(minimumDistance: SpacePull.slop, coordinateSpace: .global)
      .updating($touching) { _, touching, _ in touching = true }
      .onChanged { value in
        if axis == nil {
          axis = SpacePull.axis(of: value.translation)
          if axis == .up || axis == .down { origin = value.translation.height }
          if axis == .up { lift.began() }
        }
        switch axis {
        case .up: lift.moved(value.translation.height - origin)
        case .sideways: drag = Motion.resist(value.translation.width, over: 160)
        case .down:
          pulled = max(0, value.translation.height - origin)
          if !reduceMotion { withAnimation(Motion.finger) { tuck = pulled } }
        case nil: break
        }
      }
      .onEnded { value in
        let axis = axis
        self.axis = nil
        switch axis {
        case .up:
          lift.ended(value.velocity.height)
        case .sideways:
          if abs(value.predictedEndTranslation.width) > 90 {
            step(value.predictedEndTranslation.width < 0 ? 1 : -1)
          }
        case .down:
          settle(value.velocity.height)
        case nil:
          break
        }
        withAnimation(Motion.settle) { drag = 0 }
      }
  }

  private func settle(_ velocity: CGFloat) {
    let tucks = BarShrink.tucks(progress: pulled / Bar.height, velocity: velocity)
    pulled = 0
    if tucks { return tab.tuckBar() }
    withAnimation(Motion.settle) { tuck = 0 }
  }

  private func step(_ offset: Int) {
    withAnimation(reduceMotion ? Motion.quick : Motion.page) { _ = browser.step(offset) }
  }

  private func leave() {
    let id = tab.id
    withAnimation(reduceMotion ? Motion.quick : Motion.page) {
      browser.leave()
    } completion: {
      browser.left(id)
    }
  }
}

private struct PeekSheet: View {
  let peek: WebTab
  let top: CGFloat
  let status: CGFloat
  let foot: CGFloat

  @Environment(Browser.self) private var browser
  @Environment(\.palette) private var palette
  @State private var pull: CGFloat = 0
  @State private var keeping = false

  var body: some View {
    ZStack(alignment: .bottom) {
      VStack(spacing: 0) {
        Capsule()
          .fill(.gray.opacity(0.5))
          .frame(width: 36, height: 5)
          .opacity(keeping ? 0 : 1)
          .frame(maxWidth: .infinity)
          .frame(height: keeping ? status : 26)
        WebPage(tab: peek, foot: foot + Bar.height)
      }
      .background(Color(uiColor: peek.ground))
      .clipShape(.rect(topLeadingRadius: keeping ? 0 : 24, topTrailingRadius: keeping ? 0 : 24, style: .continuous))
      .overlay(alignment: .top) {
        Color.clear
          .frame(height: 44)
          .contentShape(.rect)
          .gesture(Pull(moved: { pull = $0 }, ended: release))
          .accessibilityLabel("Close Peek")
          .accessibilityAddTraits(.isButton)
          .accessibilityAction { browser.closePeek() }
      }
      .padding(.top, keeping ? 0 : top)
      .offset(y: pull > 0 ? pull : Motion.resist(pull))

      Pill(tinted: true) {
        RoundButton(symbol: "xmark", label: "Close") { browser.closePeek() }
        HostLabel(url: peek.url, distrusted: peek.distrusted)
          .frame(maxWidth: .infinity)
        Button("Open as tab", action: keep)
          .scaled(14, .semibold, relativeTo: .footnote)
          .foregroundStyle(palette.glassText)
          .padding(.horizontal, 12)
          .frame(height: 34)
          .background(palette.button, in: .rect(cornerRadius: 11, style: .continuous))
          .frame(height: Bar.height)
          .contentShape(.rect)
          .buttonStyle(PressStyle())
      }
      .padding(.horizontal, Bar.side)
      .footColumn()
      .padding(.bottom, foot - Bar.gap)
    }
    .accessibilityElement(children: .contain)
    .accessibilityAddTraits(.isModal)
    .accessibilityAction(.escape) { browser.closePeek() }
  }

  private func release(_ distance: CGFloat, _ speed: CGFloat) {
    if distance + speed * 0.15 > 140 {
      browser.closePeek()
    } else {
      withAnimation(Motion.settle) { pull = 0 }
    }
  }

  private func keep() {
    withAnimation(Motion.sheet) {
      keeping = true
    } completion: {
      var still = Transaction()
      still.disablesAnimations = true
      withTransaction(still) { browser.keepPeek() }
    }
  }
}
