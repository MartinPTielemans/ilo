import PassKit
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

enum FileKind: Equatable {
  case passes([PKPass])
  case invite(Invite)
  case looked
  case other

  static func of(_ file: URL) -> FileKind {
    switch file.pathExtension.lowercased() {
    case "pkpass", "pkpasses":
      let passes = PKAddPassesViewController.canAddPasses() ? Passes.read(file) : []
      return passes.isEmpty ? .other : .passes(passes)
    case "ics":
      if let invite = (try? Data(contentsOf: file)).flatMap({ Invite.read($0) }) { return .invite(invite) }
    default:
      break
    }
    return QLPreviewController.canPreview(file as NSURL) ? .looked : .other
  }

  nonisolated static func symbol(for name: String) -> String {
    let kind = (name as NSString).pathExtension.lowercased()
    if kind == "pkpass" || kind == "pkpasses" { return "wallet.pass" }
    guard let type = UTType(filenameExtension: kind) else { return "doc" }
    if type.conforms(to: .image) { return "photo" }
    if type.conforms(to: .archive) { return "doc.zipper" }
    if type.conforms(to: .movie) { return "film" }
    if type.conforms(to: .audio) { return "music.note" }
    if type.conforms(to: .calendarEvent) { return "calendar" }
    if type.conforms(to: .vCard) { return "person.crop.square" }
    return "doc"
  }
}

struct PassSheet: UIViewControllerRepresentable {
  let passes: [PKPass]
  let done: () -> Void

  func makeCoordinator() -> Coordinator {
    Coordinator(done: done)
  }

  func makeUIViewController(context: Context) -> UIViewController {
    let sheet = PKAddPassesViewController(passes: passes)
    sheet?.delegate = context.coordinator
    return sheet ?? UIViewController()
  }

  func updateUIViewController(_ controller: UIViewController, context: Context) {}

  final class Coordinator: NSObject, PKAddPassesViewControllerDelegate {
    let done: () -> Void

    init(done: @escaping () -> Void) {
      self.done = done
    }

    func addPassesViewControllerDidFinish(_ controller: PKAddPassesViewController) {
      done()
    }
  }
}

struct CopyPicker: UIViewControllerRepresentable {
  let file: URL

  func makeUIViewController(context: Context) -> UIDocumentPickerViewController {
    UIDocumentPickerViewController(forExporting: [file], asCopy: true)
  }

  func updateUIViewController(_ controller: UIDocumentPickerViewController, context: Context) {}
}

struct FileSheet: UIViewControllerRepresentable {
  let file: URL

  func makeUIViewController(context: Context) -> UIActivityViewController {
    UIActivityViewController(activityItems: [file], applicationActivities: nil)
  }

  func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

enum Printing {
  static func print(_ tab: WebTab, copying downloads: Downloads) async {
    let info = UIPrintInfo.printInfo()
    info.jobName = tab.title.isEmpty ? Site.name(of: tab.url) : tab.title
    let printer = UIPrintInteractionController.shared
    printer.printInfo = info
    var copy: URL?
    if tab.isPDF {
      if let url = tab.url { copy = await downloads.copy(of: url, from: tab.webView) }
      guard let copy, UIPrintInteractionController.canPrint(copy) else { return downloads.discard(copy) }
      printer.printingItem = copy
    } else {
      printer.printFormatter = tab.webView.viewPrintFormatter()
    }
    await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
      if !printer.present(animated: true, completionHandler: { _, _, _ in done.resume() }) { done.resume() }
    }
    downloads.discard(copy)
  }
}

enum FilesApp {
  static func open(_ folder: URL) {
    var address = URLComponents()
    address.scheme = "shareddocuments"
    address.host = ""
    address.path = folder.path
    if let url = address.url { UIApplication.shared.open(url) }
  }
}
