import SwiftUI
import UIKit

@objc(ShareController)
final class ShareController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        let card = Card.load()
        Speech.begun
        if let card, !card.language.isEmpty { speak(code: card.language) }
        Collect.sweep()
        let items = extensionContext?.inputItems.compactMap { $0 as? NSExtensionItem } ?? []
        let page = UIHostingController(rootView: ShareView(items: items, devices: card?.devices ?? []) { [weak self] in
            Collect.sweep()
            self?.extensionContext?.completeRequest(returningItems: nil)
        })
        addChild(page)
        page.view.frame = view.bounds
        page.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(page.view)
        page.didMove(toParent: self)
    }
}
