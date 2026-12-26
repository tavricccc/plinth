import CryptoKit
import XCTest

/// The app as a whole: settings, coming back, the icon and sync.
final class AppTests: FlowTestCase {
    func testSettingsInTheDark() {
        launch("--theme", "night")
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        capture("20-list-dark")
        app.buttons["小說"].firstMatch.tap()
        settle()
        capture("20-folder-dark")
        back()
        app.buttons["日曆"].tap()
        XCTAssertTrue(app.buttons["寫今天的日記"].waitForExistence(timeout: 5))
        settle()
        capture("20-calendar-dark")
        app.buttons["待辦"].firstMatch.tap()
        XCTAssertTrue(app.buttons["交英文作業"].waitForExistence(timeout: 5))
        settle()
        capture("20-tasks-dark")
        app.buttons["新增"].firstMatch.tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        capture("20-panel-dark")
        at(0.2).tap()
        settle()
        app.buttons["主頁"].firstMatch.tap()
        settle()
        openNote("格式總覽")
        // Right of the middle there is no link to follow, however wide the page is.
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.7, dy: 0.17)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
        settle()
        capture("21-editor-dark")
        back()
        open("設定")
        settle()
        capture("22-settings-dark")
        app.buttons["theme-day"].tap()
        settle()
        capture("23-settings-day")
        app.buttons["完成"].tap()
        settle()
        open("最近刪除")
        settle()
        capture("24-trash-empty")
    }

    /// Another font is in use at once, also in notes that are open.
    func testFonts() {
        launch()
        XCTAssertTrue(app.buttons["格式總覽"].firstMatch.waitForExistence(timeout: 20))
        open("設定")
        settle()
        capture("150-settings")
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH '字體'")).firstMatch.tap()
        XCTAssertTrue(app.buttons["系統字體"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["加入字體檔"].exists)
        settle()
        capture("151-fonts")
        let search = app.searchFields.firstMatch
        search.tap()
        search.typeText("Chalkduster")
        app.buttons["Chalkduster"].tap()
        settle()
        capture("152-found")
        XCTAssertTrue(app.buttons["Chalkduster"].isSelected)
        app.terminate()

        launch("--typeface", "Chalkduster")
        openNote("格式總覽")
        capture("153-editor")
        read()
        settle()
        capture("154-reading")
    }

    /// The icon on the home screen leads straight to the keyboard.
    func testIconOfTheApp() {
        launch()
        XCTAssertTrue(app.buttons["新增"].waitForExistence(timeout: 20))
        for isRunning in [true, false] {
            if isRunning { XCUIDevice.shared.press(.home) } else { app.terminate() }
            let home = XCUIApplication(bundleIdentifier: "com.apple.springboard")
            let icon = home.icons["Dayleaf"].firstMatch
            XCTAssertTrue(icon.waitForExistence(timeout: 10))
            settle()
            if !icon.isHittable { home.swipeLeft() }
            icon.press(forDuration: 1.2)
            XCTAssertTrue(home.buttons["新增待辦"].waitForExistence(timeout: 5))
            settle()
            capture("120-icon")
            home.buttons["新增待辦"].tap()
            XCTAssertTrue(app.buttons["加入"].waitForExistence(timeout: 20))
            XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
            settle()
            capture(isRunning ? "121-from-the-icon" : "122-started-from-the-icon")
        }
    }

    /// What is on screen is still there after the app was in the background.
    func testComingBack() {
        launch()
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        settle()
        leaveAndReturn()
        capture("160-list-again")
        openNote("會議記錄")
        leaveAndReturn()
        capture("161-note-again")
        XCTAssertTrue(app.buttons["分享"].isHittable)
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.4)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        capture("162-writing")
        leaveAndReturn()
        capture("163-writing-again")
        XCTAssertTrue(app.keyboards.firstMatch.exists)
        XCTAssertTrue(app.buttons["收起鍵盤"].isHittable)
        app.typeText("still here")
        app.buttons["收起鍵盤"].tap()
        settle()
        XCTAssertTrue(app.buttons["復原"].isHittable)
        back()

        app.buttons["日曆"].tap()
        app.buttons["寫今天的日記"].tap()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 5))
        settle()
        app.textViews["editor"].coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: 0.6)).tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        settle()
        leaveAndReturn()
        capture("164-day-again")
        XCTAssertTrue(app.buttons["還圖書館的書"].exists)
        XCTAssertTrue(app.buttons["收起鍵盤"].isHittable)
        app.buttons["格式"].tap()
        settle()
        leaveAndReturn()
        capture("165-format-again")
        XCTAssertTrue(app.buttons["關閉格式"].isHittable)
        app.buttons["關閉格式"].tap()
        app.typeText("a walk")

        // The system may end the app while it is in the background.
        XCUIDevice.shared.press(.home)
        Thread.sleep(forTimeInterval: 2.5)
        app.terminate()
        app.launchArguments.removeAll { $0 == "--demo" }
        app.launch()
        XCTAssertTrue(app.textViews["editor"].waitForExistence(timeout: 10))
        settle()
        capture("166-started-again")
        XCTAssertEqual((app.textViews["editor"].value as? String)?.contains("a walk"), true)
        back()
        XCTAssertTrue(app.buttons["寫今天的日記"].waitForExistence(timeout: 5))
    }

    /// Needs the sync worker; see `.github/workflows/ios.yml`.
    func testSyncWithTheWorker() async throws {
        let environment = ProcessInfo.processInfo.environment
        guard let server = environment["DAYLEAF_SYNC_URL"],
              let user = environment["DAYLEAF_SYNC_USER"],
              let pass = environment["DAYLEAF_SYNC_PASS"]
        else { throw XCTSkip("DAYLEAF_SYNC_URL is not set") }

        let redirect = "https://claude.ai/api/mcp/auth_callback"
        var regReq = URLRequest(url: URL(string: server + "/oauth/register")!)
        regReq.httpMethod = "POST"
        regReq.setValue("application/json", forHTTPHeaderField: "Content-Type")
        regReq.httpBody = try JSONSerialization.data(withJSONObject: [
            "client_name": "TestAgent", "redirect_uris": [redirect],
        ])
        let (regData, _) = try await URLSession.shared.data(for: regReq)
        let clientId = (try JSONSerialization.jsonObject(with: regData) as! [String: Any])["client_id"] as! String

        let verifier = "dayleaf-ios-ui-test-pkce-verifier-0123456789abcdef"
        let challenge = Data(SHA256.hash(data: Data(verifier.utf8)))
            .base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")

        var authComps = URLComponents(string: server + "/oauth/authorize")!
        authComps.queryItems = [
            URLQueryItem(name: "response_type", value: "code"),
            URLQueryItem(name: "client_id", value: clientId),
            URLQueryItem(name: "redirect_uri", value: redirect),
            URLQueryItem(name: "code_challenge", value: challenge),
            URLQueryItem(name: "code_challenge_method", value: "S256"),
            URLQueryItem(name: "resource", value: server + "/mcp"),
        ]
        var authReq = URLRequest(url: authComps.url!)
        authReq.httpMethod = "POST"
        authReq.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        var form = URLComponents()
        form.queryItems = [
            URLQueryItem(name: "username", value: user),
            URLQueryItem(name: "password", value: pass),
        ]
        authReq.httpBody = Data((form.percentEncodedQuery ?? "").utf8)

        final class NoRedirect: NSObject, URLSessionTaskDelegate {
            func urlSession(
                _ session: URLSession, task: URLSessionTask,
                willPerformHTTPRedirection response: HTTPURLResponse,
                newRequest request: URLRequest,
                completionHandler: @escaping (URLRequest?) -> Void
            ) { completionHandler(nil) }
        }
        let noRedirect = URLSession(configuration: .ephemeral, delegate: NoRedirect(), delegateQueue: nil)
        let (_, authResp) = try await noRedirect.data(for: authReq)
        let location = (authResp as! HTTPURLResponse).value(forHTTPHeaderField: "Location")!
        let code = URLComponents(string: location)!.queryItems!.first(where: { $0.name == "code" })!.value!

        var tokenReq = URLRequest(url: URL(string: server + "/oauth/token")!)
        tokenReq.httpMethod = "POST"
        tokenReq.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
        var tokenForm = URLComponents()
        tokenForm.queryItems = [
            URLQueryItem(name: "grant_type", value: "authorization_code"),
            URLQueryItem(name: "code", value: code),
            URLQueryItem(name: "client_id", value: clientId),
            URLQueryItem(name: "redirect_uri", value: redirect),
            URLQueryItem(name: "code_verifier", value: verifier),
        ]
        tokenReq.httpBody = Data((tokenForm.percentEncodedQuery ?? "").utf8)
        let (tokenData, _) = try await URLSession.shared.data(for: tokenReq)
        let token = (try JSONSerialization.jsonObject(with: tokenData) as! [String: Any])["access_token"] as! String

        func agent(_ tool: String, _ arguments: [String: String]) async throws -> String {
            var request = URLRequest(url: URL(string: server + "/mcp")!)
            request.httpMethod = "POST"
            request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
            request.httpBody = try JSONSerialization.data(withJSONObject: [
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": ["name": tool, "arguments": arguments],
            ])
            let (data, _) = try await URLSession.shared.data(for: request)
            return String(decoding: data, as: UTF8.self)
        }
        _ = try await agent("create_note", ["path": "來自代理", "content": "# 來自代理\n\n哈囉\n"])

        launch()
        XCTAssertTrue(app.buttons["格式總覽"].waitForExistence(timeout: 20))
        open("設定")
        app.textFields["伺服器"].tap()
        app.textFields["伺服器"].typeText(server)
        app.textFields["帳號"].tap()
        app.textFields["帳號"].typeText(user)
        app.secureTextFields["密碼"].tap()
        app.secureTextFields["密碼"].typeText(pass)
        app.buttons["登入"].tap()
        let done = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH '上次同步'")).firstMatch
        XCTAssertTrue(done.waitForExistence(timeout: 30))
        capture("40-synced")
        app.buttons["完成"].tap()
        // iOS offers to save the key as a password, sometimes half a minute later, and covers the app.
        let notNow = app.buttons["Not Now"]
        if notNow.waitForExistence(timeout: 45) { notNow.tap() }
        XCTAssertTrue(app.buttons["來自代理"].waitForExistence(timeout: 10))
        capture("41-from-agent")
        let found = try await agent("search_notes", ["query": "黑貓踩過去"])
        // The examples stay on the phone until they are changed.
        XCTAssertFalse(found.contains("第三章 雨夜"), found)

        // The versions that the server keeps can be read and brought back.
        openNote("來自代理")
        let editor = app.textViews["editor"]
        replace("哈囉", with: "再見")
        for _ in 0..<20 {
            if try await agent("read_note", ["path": "來自代理.md"]).contains("再見") { break }
            try await Task.sleep(for: .seconds(1))
        }
        openHistory()
        XCTAssertTrue(versions().element(boundBy: 1).waitForExistence(timeout: 10))
        capture("42-history-from-the-server")
        XCTAssertEqual(versions().count, 2)
        XCTAssertFalse(app.staticTexts["只在這支手機"].exists)
        versions().element(boundBy: 1).tap()
        XCTAssertTrue(app.staticTexts["哈囉"].waitForExistence(timeout: 10))
        app.buttons["還原這個版本"].tap()
        settle()
        XCTAssertTrue((editor.value as? String ?? "").contains("哈囉"))
    }
}
