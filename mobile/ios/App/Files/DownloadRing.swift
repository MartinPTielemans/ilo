import SwiftUI

struct DownloadRing: View {
  let fraction: Double?
  let size: CGFloat
  var width = Ring.width
  var colour: Color?

  @Environment(\.palette) private var palette
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @State private var turned = false

  var body: some View {
    let turns = fraction == nil && !reduceMotion
    ZStack {
      Circle()
        .stroke(ForegroundStyle().opacity(Ring.track), lineWidth: width)
      Circle()
        .trim(from: 0, to: fraction ?? 0.25)
        .stroke(colour ?? palette.accent, style: StrokeStyle(lineWidth: width, lineCap: .round))
        .rotationEffect(.degrees(turned ? 270 : -90))
        .animation(turns ? .linear(duration: Ring.turn).repeatForever(autoreverses: false) : nil, value: turned)
        .animation(Motion.quick, value: fraction)
    }
    .padding(Ring.inset + width / 2)
    .frame(width: size, height: size)
    .onChange(of: turns, initial: true) { turned = turns }
    .allowsHitTesting(false)
    .accessibilityHidden(true)
  }
}

struct MarkRing: View {
  let mark: DownloadMark
  let size: CGFloat
  var width = Ring.width
  var waits = false

  @Environment(\.palette) private var palette

  var body: some View {
    switch mark {
    case .running(let fraction): DownloadRing(fraction: fraction, size: size, width: width)
    case .tick: DownloadRing(fraction: 1, size: size, width: width)
    case .waiting where waits: DownloadRing(fraction: 1, size: size, width: width)
    case .trouble where waits: DownloadRing(fraction: 1, size: size, width: width, colour: palette.alarm)
    case .none, .waiting, .trouble: EmptyView()
    }
  }
}

struct MarkGlyph: View {
  let mark: DownloadMark
  let ticking: Bool
  let resting: String

  var body: some View {
    Image(systemName: ticking ? "checkmark" : mark == .trouble ? "exclamationmark" : resting)
      .contentTransition(.symbolEffect(.replace))
  }
}

extension DownloadMark {
  var spoken: String {
    switch self {
    case .none: ""
    case .running(let fraction): fraction.map { "Downloading, \(Int($0 * 100)) percent" } ?? "Downloading"
    case .tick, .waiting: "A file has downloaded"
    case .trouble: "A file didn't finish"
    }
  }
}
