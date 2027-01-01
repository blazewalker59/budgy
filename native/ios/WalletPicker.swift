// Apple's own list of Wallet transactions, which only Swift can show. The person ticks purchases in it, and Budgy is
// handed those and no others. `src/wallet.rs` calls this; `build.rs` compiles it.

import FinanceKit
import FinanceKitUI
import SwiftUI
import UIKit

/// Told what happens, as JSON: {"at":"open"}, then one of "picked", "closed" or "failed".
public typealias Tell = @convention(c) (UnsafePointer<CChar>) -> Void

/// What a test build says of what came back: how many, when, and nothing about any one of them.
private struct Said: Encodable {
    var at: String
    var code: String?
    var count = 0
    var pending = 0
    var accounts = 0
    var from: String?
    var to: String?
    /// How many were in an earlier pick, by Apple's own id, since the app opened.
    var again = 0
    /// Whether the phone says it has financial data at all.
    var has = true
}

@available(iOS 18, *)
@MainActor
private final class Picking: ObservableObject {
    static var now: Picking?
    static var seen: Set<UUID> = []

    @Published var open = false
    @Published var chosen: [FinanceKit.Transaction] = []
    weak var host: UIViewController?
    private var rose = false
    private let tell: Tell

    init(tell: @escaping Tell) { self.tell = tell }

    private func say(_ s: Said) {
        guard let d = try? JSONEncoder().encode(s), let words = String(data: d, encoding: .utf8) else { return }
        words.withCString { tell($0) }
    }

    func start() {
        open = true
        watch(20)
    }

    /// The picker reports no errors, so look for whether it came up.
    private func watch(_ left: Int) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { [self] in
            guard Picking.now === self, !rose else { return }
            if host?.presentedViewController != nil {
                rose = true
                say(Said(at: "open"))
            } else if left > 0 {
                watch(left - 1)
            } else {
                end(Said(at: "failed", code: "W-NOLIST", has: FinanceStore.isDataAvailable(.financialData)))
            }
        }
    }

    /// The list closed. What was chosen can be handed over just after.
    func closed() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [self] in
            guard Picking.now === self else { return }
            let has = FinanceStore.isDataAvailable(.financialData)
            guard !chosen.isEmpty else { return end(Said(at: "closed", has: has)) }
            let day = DateFormatter()
            day.locale = Locale(identifier: "en_US_POSIX")
            day.dateFormat = "yyyy-MM-dd"
            let dates = chosen.map(\.transactionDate)
            let ids = Set(chosen.map(\.id))
            let again = ids.intersection(Picking.seen).count
            Picking.seen.formUnion(ids)
            end(Said(
                at: "picked", count: chosen.count, pending: chosen.filter { $0.status != .booked }.count,
                accounts: Set(chosen.map(\.accountID)).count, from: dates.min().map(day.string), to: dates.max().map(day.string),
                again: again, has: has))
        }
    }

    private func end(_ s: Said) {
        Picking.now = nil
        // Clear first: a view left behind would take every touch.
        host?.presentingViewController?.dismiss(animated: false)
        say(s)
    }
}

@available(iOS 18, *)
private struct Holder: View {
    @ObservedObject var picking: Picking

    var body: some View {
        Color.clear
            .transactionPicker(isPresented: $picking.open, selection: $picking.chosen)
            .onAppear { picking.start() }
            .onChange(of: picking.open) { was, now in if was, !now { picking.closed() } }
    }
}

/// Whether this iOS has the picker.
@_cdecl("budgy_wallet_offered")
public func offered() -> Bool {
    if #available(iOS 18, *) { true } else { false }
}

/// Show it over `window`, on the main thread. False if it couldn't be tried.
@_cdecl("budgy_wallet_pick")
public func pick(_ window: UnsafeRawPointer, _ tell: @escaping Tell) -> Bool {
    guard #available(iOS 18, *) else { return false }
    let window = Unmanaged<UIWindow>.fromOpaque(window).takeUnretainedValue()
    return MainActor.assumeIsolated {
        guard Picking.now == nil, let root = window.rootViewController, root.presentedViewController == nil else { return false }
        let picking = Picking(tell: tell)
        let host = UIHostingController(rootView: Holder(picking: picking))
        host.view.backgroundColor = .clear
        host.modalPresentationStyle = .overFullScreen
        picking.host = host
        Picking.now = picking
        root.present(host, animated: false)
        return true
    }
}
