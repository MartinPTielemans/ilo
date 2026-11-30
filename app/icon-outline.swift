import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count == 3 || (args.count == 4 && args[3] == "lines") else {
  print("usage: icon-outline <knot.svg> <layer.svg> [lines]")
  exit(2)
}
let svg = try! String(contentsOfFile: args[1], encoding: .utf8)

struct Line {
  var path: CGPath
  var width: CGFloat
  var round: Bool
}

func lines(_ text: String) -> [Line] {
  let tag = try! NSRegularExpression(pattern: "<path d=\"([^\"]+)\"([^>]*)/>")
  let command = try! NSRegularExpression(pattern: "([A-Za-z])([^A-Za-z]*)")
  let widthOf = try! NSRegularExpression(pattern: "stroke-width=\"([\\d.]+)\"")
  let whole = text as NSString
  return tag.matches(in: text, range: NSRange(location: 0, length: whole.length)).map { found in
    let d = whole.substring(with: found.range(at: 1)) as NSString
    let rest = whole.substring(with: found.range(at: 2)) as NSString
    let path = CGMutablePath()
    var before: CGPoint?
    for found in command.matches(in: d as String, range: NSRange(location: 0, length: d.length)) {
      let letter = d.substring(with: found.range(at: 1))
      let v = d.substring(with: found.range(at: 2))
        .split(whereSeparator: { $0 == " " || $0 == "," }).map { CGFloat(Double($0)!) }
      func at(_ i: Int) -> CGPoint { CGPoint(x: v[2 * i], y: v[2 * i + 1]) }
      let takes = ["M": 2, "L": 2, "C": 6, "S": 4, "Z": 0][letter]
      precondition(takes == v.count, "a path command other than M, L, C, S, Z, or its numbers")
      switch letter {
      case "M": path.move(to: at(0))
      case "L": path.addLine(to: at(0))
      case "C": path.addCurve(to: at(2), control1: at(0), control2: at(1))
      case "S":
        let from = path.currentPoint
        precondition(before != nil, "an S that follows no curve")
        let mirrored = CGPoint(x: 2 * from.x - before!.x, y: 2 * from.y - before!.y)
        path.addCurve(to: at(1), control1: mirrored, control2: at(0))
      default: path.closeSubpath()
      }
      before = letter == "C" ? at(1) : letter == "S" ? at(0) : nil
    }
    let w = widthOf.firstMatch(in: rest as String, range: NSRange(location: 0, length: rest.length))!
    return Line(
      path: path, width: CGFloat(Double(rest.substring(with: w.range(at: 1)))!),
      round: rest.contains("stroke-linejoin=\"round\""))
  }
}

let parts = svg.components(separatedBy: "</defs>")
precondition(parts.count <= 2, "more than one mask in the drawing")
let gaps = parts.count == 2 ? lines(parts[0]) : []
let drawn = lines(parts[parts.count - 1])
precondition(
  gaps.isEmpty ? drawn.count == 1 : drawn.count > 1,
  "neither a cord with its mask and over-passes nor a cord alone")

func outline(_ line: Line) -> CGPath {
  line.path.copy(
    strokingWithWidth: line.width, lineCap: .butt, lineJoin: line.round ? .round : .miter,
    miterLimit: 4)
}

var cut: CGPath = CGMutablePath()
for gap in gaps { cut = cut.union(outline(gap), using: .winding) }
var shape = outline(drawn[0]).normalized(using: .winding).subtracting(cut, using: .winding)
for over in drawn.dropFirst() { shape = shape.union(outline(over), using: .winding) }

let canvas = 1024.0
let inTile = 1.35
var place = CGAffineTransform.identity
  .translatedBy(x: canvas / 2, y: canvas / 2).scaledBy(x: inTile, y: inTile)
  .translatedBy(x: -canvas / 2, y: -canvas / 2)
  .scaledBy(x: canvas / 232, y: canvas / 232).translatedBy(x: 34.8, y: 32.8)
  .scaledBy(x: 1.3533, y: 1.3533)
let whole = shape.copy(using: &place)!
let placed = args.count == 4 ? whole.flattened(threshold: 0.01) : whole

var d = ""
var pieces = 0
var last = ""
func n(_ v: CGFloat) -> String { String(format: "%.3f", v) }
placed.applyWithBlock { element in
  let p = element.pointee.points
  func at(_ i: Int) -> String { "\(n(p[i].x)) \(n(p[i].y))" }
  switch element.pointee.type {
  case .moveToPoint:
    pieces += 1
    last = at(0)
    d += "M" + last
  case .addLineToPoint:
    if at(0) != last { d += "L" + at(0) }
    last = at(0)
  case .addQuadCurveToPoint:
    last = at(1)
    d += "Q\(at(0)) \(last)"
  case .addCurveToPoint:
    last = at(2)
    d += "C\(at(0)) \(at(1)) \(last)"
  case .closeSubpath: d += "Z"
  @unknown default: break
  }
}
let out =
  "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1024\" height=\"1024\" viewBox=\"0 0 1024 1024\">"
  + "<path fill=\"#000000\" fill-rule=\"evenodd\" d=\"\(d)\"/></svg>\n"
try! out.write(toFile: args[2], atomically: true, encoding: .utf8)

let box = placed.boundingBoxOfPath
print(
  "icon-outline: \(pieces) closed pieces, ink x \(n(box.minX)) to \(n(box.maxX)), "
    + "y \(n(box.minY)) to \(n(box.maxY)) of \(Int(canvas))")
