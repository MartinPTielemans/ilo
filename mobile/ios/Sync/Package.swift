// swift-tools-version: 6.0
import PackageDescription

let package = Package(
  name: "IloSync",
  platforms: [.iOS(.v18), .macOS(.v15)],
  products: [.library(name: "IloSync", targets: ["IloSync"])],
  targets: [
    .target(name: "IloSync"),
    .testTarget(name: "IloSyncTests", dependencies: ["IloSync"]),
  ]
)
