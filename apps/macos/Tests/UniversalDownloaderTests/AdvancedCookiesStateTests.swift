import DownloaderCore
import XCTest
@testable import Dabbler

@MainActor
final class AdvancedCookiesStateTests: XCTestCase {
    func testFirefoxToggleAndAlternateBrowserAreMutuallyExclusive() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        // Starts disabled -> .none
        XCTAssertFalse(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .none)
        XCTAssertEqual(store.effectiveCookieConfig, .none)

        // Enable Firefox cookies -> .firefoxDefault
        store.setUseFirefoxCookies(true)
        XCTAssertTrue(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .none)
        XCTAssertEqual(store.effectiveCookieConfig, .firefoxDefault)

        // Switch to Other Browser -> unchecks Firefox automatically
        store.selectAdvancedCookieMode(.otherBrowser)
        XCTAssertFalse(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .otherBrowser)
        XCTAssertEqual(store.selectedAlternateBrowser, .chrome)
        XCTAssertEqual(store.effectiveCookieConfig, .browser(browser: .chrome))

        // Select Safari explicitly
        store.selectAlternateBrowser(.safari)
        XCTAssertFalse(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .otherBrowser)
        XCTAssertEqual(store.effectiveCookieConfig, .browser(browser: .safari))

        // Re-enable Firefox -> resets Advanced mode back to .none
        store.setUseFirefoxCookies(true)
        XCTAssertTrue(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .none)
        XCTAssertEqual(store.effectiveCookieConfig, .firefoxDefault)
    }

    func testCookieFileSelectionUnchecksFirefoxAndOverridesBrowser() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        spy.pickedCookieFile = "/Users/test/cookies.txt"
        let store = DownloaderStore(client: client, platform: spy)

        store.setUseFirefoxCookies(true)
        XCTAssertEqual(store.effectiveCookieConfig, .firefoxDefault)

        store.chooseCookieFile()
        XCTAssertFalse(store.useFirefoxCookies)
        XCTAssertEqual(store.advancedCookieMode, .cookieFile)
        XCTAssertEqual(store.cookieFilePath, "/Users/test/cookies.txt")
        XCTAssertEqual(store.effectiveCookieConfig, .cookieFile(path: "/Users/test/cookies.txt"))

        // Re-enabling Firefox overrides cookie file mode
        store.setUseFirefoxCookies(true)
        XCTAssertEqual(store.advancedCookieMode, .none)
        XCTAssertEqual(store.effectiveCookieConfig, .firefoxDefault)
    }

    func testEmptyCookieFileModeShowsInlineErrorOnSubmit() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        store.urlInput = "https://youtube.com/watch?v=dQw4w9WgXcQ"
        store.selectAdvancedCookieMode(.cookieFile)
        store.cookieFilePath = "   "
        store.submitDownload()

        XCTAssertNotNil(store.inlineError)
        XCTAssertTrue(client.enqueueRequests.isEmpty)
    }

    func testAlternateBrowsersExcludesFirefoxAndKeepsSafariOnMacOS() {
        let store = DownloaderStore(client: MockDownloaderClient(), platform: SpyPlatformBridge())
        let kinds = store.alternateBrowsers.map(\.kind)

        XCTAssertFalse(kinds.contains(.firefox))
        XCTAssertTrue(kinds.contains(.safari))
        XCTAssertTrue(kinds.contains(.chrome))
    }

    func testAdvancedCookiesButtonTellsVoiceOverTheActiveSource() {
        let store = DownloaderStore(client: MockDownloaderClient(), platform: SpyPlatformBridge())
        XCTAssertEqual(store.advancedCookiesAccessibilityValue, "Collapsed")

        store.selectAlternateBrowser(.brave)
        XCTAssertEqual(store.advancedCookiesAccessibilityValue, "Brave, Collapsed")

        store.isAdvancedCookiesExpanded = true
        XCTAssertEqual(store.advancedCookiesAccessibilityValue, "Brave, Expanded")
    }

    func testSubmitPassesEffectiveCookieConfigToCore() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        store.urlInput = "https://www.instagram.com/reel/abc123/"
        store.selectTarget(.instagram)
        store.selectAlternateBrowser(.safari)
        store.submitDownload()

        XCTAssertEqual(client.enqueueRequests.count, 1)
        XCTAssertEqual(client.enqueueRequests.first?.cookies, .browser(browser: .safari))
    }
}
