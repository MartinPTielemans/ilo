import SwiftUI
import UIKit

nonisolated struct MorphPill: Equatable {
  var size = CGSize.zero
  var drop: CGFloat = 0
  var across: CGFloat = 0
  var reach = CGSize.zero

  var under: CGFloat { max(0, drop + reach.height) }
}

struct Morphed<Name: View, Controls: View>: View {
  var small: CGFloat
  var pill: MorphPill
  var loaded: Double?
  var grow: () -> Void
  var over: UIScrollView?
  @ViewBuilder var name: Name
  @ViewBuilder var controls: Controls

  @Environment(Browser.self) private var browser: Browser?
  @Environment(PhoneAccount.self) private var account: PhoneAccount?
  @Environment(Reading.self) private var reading: Reading?
  @Environment(TabCache.self) private var cache: TabCache?
  @Environment(Favicons.self) private var favicons: Favicons?
  @Environment(\.palette) private var palette
  @Environment(\.glassAway) private var away
  @Environment(\.pageShape) private var pageShape
  @Environment(\.accessibilityReduceMotion) private var reduceMotion

  var body: some View {
    Melted(
      small: small, pill: pill, loaded: loaded, palette: palette, away: away, moving: !reduceMotion, grow: grow, over: over,
      name: inside(name), controls: inside(controls)
    )
    .padding(.bottom, -pill.under)
  }

  private func inside(_ content: some View) -> some View {
    content
      .environment(browser)
      .environment(account)
      .environment(reading)
      .environment(cache)
      .environment(favicons)
      .environment(\.palette, palette)
      .environment(\.glassAway, away)
      .environment(\.pageShape, pageShape)
  }
}

private struct Melted<Name: View, Controls: View>: UIViewControllerRepresentable {
  var small: CGFloat
  var pill: MorphPill
  var loaded: Double?
  var palette: Palette
  var away: Bool
  var moving: Bool
  var grow: () -> Void
  var over: UIScrollView?
  var name: Name
  var controls: Controls

  func makeUIViewController(context: Context) -> MorphController<Name, Controls> {
    let controller = MorphController(name: name, controls: controls)
    set(controller.place)
    return controller
  }

  func updateUIViewController(_ controller: MorphController<Name, Controls>, context: Context) {
    withTransaction(context.transaction) {
      controller.name.rootView.held.content = name
      controller.controls.rootView.held.content = controls
    }
    set(controller.place)
  }

  private func set(_ place: MorphView) {
    place.grow = grow
    place.fade.scrollView = over
    place.set(pill: pill)
    place.set(palette: palette, away: away)
    place.set(loaded: loaded)
    place.set(small: small, moving: moving)
  }
}

@Observable @MainActor final class Held<Content: View> {
  var content: Content

  init(content: Content) {
    self.content = content
  }
}

struct Carried<Content: View>: View {
  let held: Held<Content>

  var body: some View {
    held.content
  }
}

final class MorphView: UIView {
  private let glass = UIVisualEffectView(effect: nil)
  private let line = UIView()
  private var name = UIView()
  private var controls = UIView()
  private(set) var small: CGFloat = 0
  private var pill = MorphPill()
  private var loaded: Double?
  private var away = false
  private var tint: Color?
  private var effect: UIGlassEffect?
  fileprivate var grow: () -> Void = {}
  fileprivate let fade = UIScrollEdgeElementContainerInteraction()

  init() {
    super.init(frame: .zero)
    fade.edge = .bottom
    addInteraction(fade)
    glass.cornerConfiguration = .capsule()
    glass.contentView.cornerConfiguration = .capsule()
    glass.contentView.clipsToBounds = true
    addSubview(glass)
    line.isUserInteractionEnabled = false
    line.isAccessibilityElement = false
    addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
  }

  @available(*, unavailable) required init?(coder: NSCoder) {
    fatalError("made in code")
  }

  fileprivate func hold(name: UIView, controls: UIView) {
    self.name = name
    self.controls = controls
    name.isUserInteractionEnabled = false
    glass.contentView.addSubview(name)
    glass.contentView.addSubview(controls)
    glass.contentView.addSubview(line)
  }

  var bar: CGRect {
    CGRect(x: 0, y: 0, width: bounds.width, height: max(0, bounds.height - pill.under))
  }

  func shape(_ small: CGFloat) -> CGRect {
    let bar = bar
    let size = pill.size
    let middle = pill.across > 0 ? pill.across / 2 : bar.midX
    let end = CGRect(x: middle - size.width / 2, y: bar.maxY + pill.drop - size.height, width: size.width, height: size.height)
    func between(_ from: CGFloat, _ to: CGFloat) -> CGFloat { from + (to - from) * small }
    return CGRect(
      x: between(bar.minX, end.minX), y: between(bar.minY, end.minY),
      width: between(bar.width, end.width), height: between(bar.height, end.height))
  }

  var drawn: CGRect {
    guard let drawn = glass.layer.presentation(), let mine = layer.presentation() else { return glass.frame }
    return mine.convert(drawn.bounds, from: drawn)
  }

  var shown: Bool { glass.effect != nil && name.alpha == 1 }

  var controlsUnheard: Bool { controls.accessibilityElementsHidden }

  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
    guard !isHidden, isUserInteractionEnabled, alpha > 0.01 else { return nil }
    if small == 1 {
      return shape(1).insetBy(dx: -pill.reach.width, dy: -pill.reach.height).contains(point) ? self : nil
    }
    let hit = super.hitTest(point, with: event)
    return hit === self ? nil : hit
  }

  @objc private func tapped() {
    if small == 1 { grow() }
  }

  override func layoutSubviews() {
    super.layoutSubviews()
    let bar = bar
    name.bounds = CGRect(x: 0, y: 0, width: max(0, bar.width - 2 * Bar.nameInset), height: bar.height)
    controls.bounds = CGRect(origin: .zero, size: bar.size)
    place()
  }

  private func place() {
    let shape = shape(small)
    glass.frame = shape
    glass.contentView.frame = CGRect(origin: .zero, size: shape.size)
    let middle = CGPoint(x: shape.width / 2, y: shape.height / 2)
    let scale = 1 + (Bar.smallLabel - 1) * small
    name.center = middle
    name.transform = CGAffineTransform(scaleX: scale, y: scale)
    controls.center = middle
    line.frame = CGRect(x: 0, y: shape.height - Bar.loadedLine, width: shape.width * (loaded ?? 1), height: Bar.loadedLine)
  }

  private func show() {
    glass.effect = away ? nil : effect
    name.alpha = away ? 0 : 1
    controls.alpha = away ? 0 : max(0, 1 - 2 * small)
    line.alpha = away || loaded == nil ? 0 : 1
    accessibilityElementsHidden = away
    controls.accessibilityElementsHidden = small == 1
  }

  fileprivate func set(pill: MorphPill) {
    guard pill != self.pill else { return }
    self.pill = pill
    setNeedsLayout()
  }

  fileprivate func set(palette: Palette, away: Bool) {
    if palette.pageTint != tint {
      tint = palette.pageTint
      effect = palette.pageGlassEffect
      line.backgroundColor = UIColor(palette.glassText.opacity(0.8))
      if !self.away { glass.effect = effect }
    }
    guard away != self.away || glass.effect == nil && !away else { return }
    self.away = away
    guard window != nil else { return show() }
    UIView.animate(withDuration: Motion.quickDuration, delay: 0, options: [.beginFromCurrentState, .allowUserInteraction]) { self.show() }
  }

  fileprivate func set(loaded: Double?) {
    guard loaded != self.loaded else { return }
    self.loaded = loaded
    guard window != nil else { return setNeedsLayout() }
    UIView.animate(withDuration: Motion.quickDuration, delay: 0, options: [.beginFromCurrentState, .curveEaseOut]) {
      if loaded != nil { self.place() }
      self.show()
    }
  }

  fileprivate func set(small: CGFloat, moving: Bool) {
    guard small != self.small else { return }
    self.small = small
    guard small == 0 || small == 1, window != nil else {
      place()
      return show()
    }
    let options: UIView.AnimationOptions = [.beginFromCurrentState, .allowUserInteraction]
    guard moving else {
      let half = Motion.quickDuration / 2
      UIView.animate(withDuration: half, delay: 0, options: options) {
        self.glass.effect = nil
        self.name.alpha = 0
        self.controls.alpha = 0
        self.line.alpha = 0
      } completion: { _ in
        self.place()
        UIView.animate(withDuration: half, delay: 0, options: options) { self.show() }
      }
      return
    }
    UIView.animate(springDuration: Motion.sheetResponse, bounce: 0, options: options) { self.place() }
    let half = Motion.sheetResponse / 2
    UIView.animate(withDuration: small == 0 ? half : half / 2, delay: small == 0 ? half : 0, options: options) { self.show() }
  }
}

final class MorphController<Name: View, Controls: View>: UIViewController {
  let name: UIHostingController<Carried<Name>>
  let controls: UIHostingController<Carried<Controls>>
  let place = MorphView()

  init(name: Name, controls: Controls) {
    self.name = UIHostingController(rootView: Carried(held: Held(content: name)))
    self.controls = UIHostingController(rootView: Carried(held: Held(content: controls)))
    super.init(nibName: nil, bundle: nil)
    self.name.safeAreaRegions = []
    self.controls.safeAreaRegions = []
    for host in [self.name, self.controls] as [UIViewController] {
      host.view.backgroundColor = .clear
      addChild(host)
    }
    place.hold(name: self.name.view, controls: self.controls.view)
    self.name.didMove(toParent: self)
    self.controls.didMove(toParent: self)
  }

  @available(*, unavailable) required init?(coder: NSCoder) {
    fatalError("made in code")
  }

  override func loadView() {
    view = place
  }
}
