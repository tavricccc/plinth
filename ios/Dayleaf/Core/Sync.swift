import Foundation
import Security
import UIKit

/// Keeps the vault in step with the user's Cloudflare worker.
@MainActor
@Observable
final class SyncService {
    enum State: Equatable {
        case off
        case idle(Date?)
        case running
        case failed(String)
    }

    private(set) var state: State = .off
    /// Address of the worker as the user typed it.
    private(set) var server: String
    /// Signed-in account name.
    private(set) var username: String
    private(set) var token: String
    private(set) var isSigningIn = false

    @ObservationIgnored private let library: Library
    @ObservationIgnored private var isRunning = false
    @ObservationIgnored private var runAgain = false
    @ObservationIgnored private var scheduled: Task<Void, Never>?
    /// Files that are too large for the server; everything else is synced.
    private(set) var oversized: [String] = []
    /// Files that could not be synced for another reason of their own.
    private(set) var blocked: [String] = []

    init(library: Library) {
        self.library = library
        server = UserDefaults.standard.string(forKey: "syncServer") ?? ""
        username = UserDefaults.standard.string(forKey: "syncUsername") ?? ""
        token = Keychain.token ?? ""
        if vault != nil {
            state = .idle(UserDefaults.standard.object(forKey: "syncedAt") as? Date)
        }
        library.onChange = { [weak self] in self?.schedule() }
    }

    /// Address of the vault, or `nil` as long as sync is not set up.
    private var vault: URL? {
        token.isEmpty ? nil : Self.vaultURL(from: server)
    }

    /// Reads the history of notes; `nil` as long as sync is not set up.
    var client: HistoryClient? { vault.map { HistoryClient(vault: $0, token: token) } }

    /// Whether the server has the notes of this phone.
    static var hasSynced: Bool { UserDefaults.standard.object(forKey: "syncedAt") != nil }

    static func vaultURL(from text: String) -> URL? {
        var text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return nil }
        if !text.contains("://") { text = "https://" + text }
        guard let url = URL(string: text), url.host() != nil else { return nil }
        let path = url.path()
        return path.isEmpty || path == "/" ? url.appending(path: "v1/vaults/default") : url
    }

    static func originURL(from text: String) -> URL? {
        guard let vault = vaultURL(from: text),
              var parts = URLComponents(url: vault, resolvingAgainstBaseURL: false)
        else { return nil }
        parts.path = ""
        parts.query = nil
        parts.fragment = nil
        return parts.url
    }

    func signIn(server: String, username: String, password: String) async -> Bool {
        let trimmedServer = server.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedUser = username.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let origin = Self.originURL(from: trimmedServer), !trimmedUser.isEmpty, !password.isEmpty else {
            state = .failed("網址、帳號或密碼不完整")
            return false
        }
        isSigningIn = true
        defer { isSigningIn = false }

        var request = URLRequest(url: origin.appending(path: "v1/auth/login"), timeoutInterval: 20)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try? JSONSerialization.data(withJSONObject: [
            "username": trimmedUser,
            "password": password,
            "device": UIDevice.current.name,
        ])

        guard let (data, response) = try? await URLSession.shared.data(for: request),
              let http = response as? HTTPURLResponse
        else {
            state = .failed("連不上伺服器，請檢查網址和網路")
            return false
        }
        switch http.statusCode {
        case 200:
            struct Reply: Decodable { let token: String; let username: String? }
            guard let reply = try? JSONDecoder().decode(Reply.self, from: data), !reply.token.isEmpty else {
                state = .failed("伺服器回應格式不正確")
                return false
            }
            if !self.token.isEmpty, let oldOrigin = Self.originURL(from: self.server) {
                let oldToken = self.token
                Task { await Self.revokeDevice(origin: oldOrigin, token: oldToken) }
            }
            self.server = trimmedServer
            self.username = reply.username ?? trimmedUser
            self.token = reply.token
            UserDefaults.standard.set(self.server, forKey: "syncServer")
            UserDefaults.standard.set(self.username, forKey: "syncUsername")
            UserDefaults.standard.removeObject(forKey: "syncedAt")
            Keychain.token = self.token
            state = .idle(nil)
            Task { await sync() }
            return true
        case 401, 403:
            state = .failed("帳號或密碼不正確")
            return false
        case 409:
            state = .failed("請先用瀏覽器打開伺服器網址建立帳號")
            return false
        default:
            state = .failed("伺服器發生問題（\(http.statusCode)）")
            return false
        }
    }

    func signOut() async {
        let oldToken = token
        let oldOrigin = Self.originURL(from: server)
        scheduled?.cancel()
        token = ""
        Keychain.token = nil
        UserDefaults.standard.removeObject(forKey: "syncedAt")
        state = .off
        if !oldToken.isEmpty, let oldOrigin {
            await Self.revokeDevice(origin: oldOrigin, token: oldToken)
        }
    }

    private static func revokeDevice(origin: URL, token: String) async {
        var request = URLRequest(url: origin.appending(path: "v1/auth/logout"), timeoutInterval: 10)
        request.httpMethod = "POST"
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        _ = try? await URLSession.shared.data(for: request)
    }

    /// Syncs soon, once for many changes in a row.
    func schedule() {
        guard vault != nil else { return }
        scheduled?.cancel()
        scheduled = Task { [weak self] in
            try? await Task.sleep(for: .seconds(3))
            if !Task.isCancelled { await self?.sync() }
        }
    }

    /// Syncs now, or right after the current sync. Returns when it is done.
    func sync() async {
        guard vault != nil else { return }
        if isRunning {
            runAgain = true
            return
        }
        // Half a word is not worth syncing, and must not be interrupted.
        guard !isComposing else { return schedule() }
        isRunning = true
        scheduled?.cancel()
        // Lets an upload finish when the app is left right after typing.
        let background = UIApplication.shared.beginBackgroundTask()
        defer { UIApplication.shared.endBackgroundTask(background) }

        repeat {
            runAgain = false
            // The address and the token belong together; the user may change both meanwhile.
            guard let vault else { break }
            let (server, token) = (self.server, self.token)
            state = .running
            if !isComposing { library.document?.save() }
            scheduled?.cancel()
            let start = Date.now
            let outcome = await VaultClient(vault: vault, token: token).sync()
            if outcome.error == nil {
                let trashed = Trash.items()
                Vault.locked { LocalVersions.prune(syncedAt: start, trashed: trashed) }
            }
            if outcome.localChanged { await library.reload() }
            if (server, token) == (self.server, self.token) { finish(outcome) } else { runAgain = true }
        } while runAgain
        isRunning = false
    }

    /// In the background nobody finishes the word any more.
    private var isComposing: Bool {
        library.document?.isComposing == true && UIApplication.shared.applicationState == .active
    }

    private func finish(_ outcome: SyncOutcome) {
        if outcome.conflicts > 0 {
            library.notice = .init(text: "有 \(outcome.conflicts) 則筆記有兩個版本，打開筆記就能選擇")
        }
        if outcome.error == nil {
            if !Set(outcome.oversized).isSubset(of: oversized) {
                library.notice = .init(text: "檔案太大，未同步：\(outcome.oversized.joined(separator: "、"))")
            }
            if !Set(outcome.blocked).isSubset(of: blocked) {
                library.notice = .init(text: "無法同步：\(outcome.blocked.joined(separator: "、"))")
            }
            (oversized, blocked) = (outcome.oversized, outcome.blocked)
        }
        guard let error = outcome.error else {
            if outcome.swept { schedule() }
            state = .idle(.now)
            UserDefaults.standard.set(Date.now, forKey: "syncedAt")
            return
        }
        let reason = switch error {
        case .offline: "連不上伺服器，恢復連線後會自動同步"
        case .unauthorized: "登入已失效，請重新登入"
        case .busy: "檔案正在變動，稍後會再試一次"
        case .server: "伺服器發生問題：\(outcome.message ?? "")"
        case .local: "無法讀寫筆記：\(outcome.message ?? "")"
        }
        state = .failed(reason)
        if error == .busy { schedule() }
    }
}

/// Performs the requests of the sync engine.
private final class VaultClient: @unchecked Sendable {
    private static let queue = DispatchQueue(label: "sync", qos: .utility)

    private let vault: URL
    private let token: String
    private let session: URLSession

    init(vault: URL, token: String) {
        self.vault = vault
        self.token = token
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 20
        configuration.urlCache = nil
        session = URLSession(configuration: configuration)
    }

    func sync() async -> SyncOutcome {
        await withCheckedContinuation { done in
            Self.queue.async {
                let outcome = Vault.locked {
                    DayleafCore.sync(
                        root: Vault.root,
                        support: Vault.support,
                        vault: self.vault,
                        send: self.send
                    )
                }
                self.session.finishTasksAndInvalidate()
                done.resume(returning: outcome)
            }
        }
    }

    /// Blocks until the reply is there. The vault is free for saves in the meantime.
    private func send(_ request: SyncRequest) -> SyncReply {
        Vault.lock.unlock()
        defer { Vault.lock.lock() }

        var http = URLRequest(url: vault.appending(path: request.key))
        http.httpMethod = request.method
        http.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        if let etag = request.ifMatch {
            http.setValue("\"\(etag)\"", forHTTPHeaderField: request.method == "GET" ? "If-None-Match" : "If-Match")
        }
        if request.method == "PUT" { http.httpBody = request.body }

        let finished = DispatchSemaphore(value: 0)
        var reply = SyncReply(status: 0, etag: nil, body: Data())
        session.dataTask(with: http) { data, response, error in
            if let response = response as? HTTPURLResponse {
                reply.status = UInt16(clamping: response.statusCode)
                reply.etag = response.value(forHTTPHeaderField: "ETag")
                reply.body = data ?? Data()
            }
            if let error {
                reply.status = 0
                reply.body = Data(error.localizedDescription.utf8)
            }
            finished.signal()
        }.resume()
        finished.wait()
        return reply
    }
}

/// The access token, readable only on this device.
private enum Keychain {
    private static let query: [CFString: Any] = [
        kSecClass: kSecClassGenericPassword,
        kSecAttrService: "dayleaf-sync",
        kSecAttrAccount: "token",
    ]

    static var token: String? {
        get {
            var result: CFTypeRef?
            let request = query.merging([kSecReturnData: true]) { $1 }
            SecItemCopyMatching(request as CFDictionary, &result)
            return (result as? Data).map { String(decoding: $0, as: UTF8.self) }
        }
        set {
            SecItemDelete(query as CFDictionary)
            guard let newValue else { return }
            let item = query.merging([
                kSecValueData: Data(newValue.utf8),
                kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
            ]) { $1 }
            SecItemAdd(item as CFDictionary, nil)
        }
    }
}
