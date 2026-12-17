import DownloaderCore
import XCTest
@testable import Dabbler

extension AppUpdateInfo {
    static func stub(
        currentVersion: String = "1.2.0",
        latestVersion: String = "1.3.0",
        releaseUrl: String = "https://github.com/moeMohammad/dabbler/releases/tag/v1.3.0",
        assetSize: UInt64? = 200_000_000,
        canAutoInstall: Bool = true
    ) -> AppUpdateInfo {
        AppUpdateInfo(
            currentVersion: currentVersion,
            latestVersion: latestVersion,
            releaseNotes: "Notes",
            releaseUrl: releaseUrl,
            publishedAt: nil,
            assetSize: assetSize,
            canAutoInstall: canAutoInstall
        )
    }
}

@MainActor
final class AppUpdateStoreTests: XCTestCase {
    func testLoadsVersionAndInitialStateAndStartsAutomaticChecksOnce() {
        let client = MockDownloaderClient()
        client.appVersion = "1.2.0"
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        XCTAssertEqual(store.currentAppVersion, "1.2.0")
        XCTAssertEqual(store.appUpdateState, .idle)
        XCTAssertFalse(store.isAppUpdateBannerVisible)

        store.startAutomaticAppUpdateChecks()
        store.startAutomaticAppUpdateChecks()
        XCTAssertEqual(client.startAutomaticAppUpdateChecksCalls, 1)
    }

    func testBannerVisibilityPerState() {
        let store = DownloaderStore(client: MockDownloaderClient(), platform: SpyPlatformBridge())
        let info = AppUpdateInfo.stub()

        let hidden: [AppUpdateState] = [
            .idle,
            .checking,
            .upToDate(currentVersion: "1.2.0"),
            .failed(message: "offline", info: nil),
        ]
        for state in hidden {
            store.handle(.appUpdateStateChanged(state: state))
            XCTAssertFalse(store.isAppUpdateBannerVisible, "Banner should be hidden for \(state)")
            XCTAssertNil(store.visibleAppUpdateBannerState)
        }

        let shown: [AppUpdateState] = [
            .available(info: info),
            .downloading(info: info, downloadedBytes: 10, totalBytes: 100),
            .readyToInstall(info: info),
            .installing(info: info),
            .failed(message: "Checksum mismatch", info: info),
        ]
        for state in shown {
            store.handle(.appUpdateStateChanged(state: state))
            XCTAssertTrue(store.isAppUpdateBannerVisible, "Banner should be visible for \(state)")
            XCTAssertEqual(store.visibleAppUpdateBannerState, state)
        }
    }

    func testBannerAndSettingsCopy() {
        let info = AppUpdateInfo.stub()

        XCTAssertEqual(
            AppUpdateState.available(info: info).bannerMessage,
            "Dabbler 1.3.0 is available"
        )
        XCTAssertEqual(
            AppUpdateState.readyToInstall(info: info).bannerMessage,
            "Dabbler 1.3.0 is ready"
        )
        XCTAssertEqual(AppUpdateState.installing(info: info).bannerMessage, "Installing update…")
        XCTAssertEqual(
            AppUpdateState.failed(message: "Checksum mismatch", info: info).bannerMessage,
            "Update failed: Checksum mismatch"
        )
        XCTAssertNil(AppUpdateState.failed(message: "offline", info: nil).bannerMessage)

        let downloading = AppUpdateState.downloading(info: info, downloadedBytes: 50_000_000, totalBytes: 200_000_000)
        XCTAssertEqual(downloading.downloadFraction ?? -1, 0.25, accuracy: 0.0001)
        let message = downloading.bannerMessage ?? ""
        XCTAssertEqual(message, "Downloading 1.3.0… 25%")
        XCTAssertTrue((downloading.bannerTooltip ?? "").contains("MB of"), downloading.bannerTooltip ?? "")
        XCTAssertEqual(AppUpdateState.available(info: info).bannerTooltip, "You have 1.2.0")

        XCTAssertNil(AppUpdateState.idle.settingsStatusLine)
        XCTAssertEqual(AppUpdateState.checking.settingsStatusLine, "Checking…")
        XCTAssertEqual(AppUpdateState.upToDate(currentVersion: "1.2.0").settingsStatusLine, "Dabbler is up to date.")
        XCTAssertEqual(AppUpdateState.available(info: info).settingsStatusLine, "Version 1.3.0 is available.")
        XCTAssertEqual(AppUpdateState.failed(message: "Rate limited", info: nil).settingsStatusLine, "Rate limited")
    }

    func testDismissHidesForSessionAndManualCheckResurfaces() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())
        let info = AppUpdateInfo.stub()

        store.handle(.appUpdateStateChanged(state: .available(info: info)))
        XCTAssertTrue(store.isAppUpdateBannerVisible)

        store.dismissAppUpdateBanner()
        XCTAssertEqual(store.dismissedAppUpdateVersion, "1.3.0")
        XCTAssertFalse(store.isAppUpdateBannerVisible)

        // Automatic re-check offering the same version stays hidden this session.
        store.handle(.appUpdateStateChanged(state: .available(info: info)))
        XCTAssertFalse(store.isAppUpdateBannerVisible)

        // A newer version is shown again.
        let newer = AppUpdateInfo.stub(latestVersion: "1.4.0")
        store.handle(.appUpdateStateChanged(state: .available(info: newer)))
        XCTAssertTrue(store.isAppUpdateBannerVisible)

        // Dismiss again, then an explicit user check clears the dismissal.
        store.dismissAppUpdateBanner()
        XCTAssertFalse(store.isAppUpdateBannerVisible)
        store.checkForAppUpdates(userInitiated: true)
        XCTAssertEqual(client.checkForAppUpdateCalls, [true])
        XCTAssertNil(store.dismissedAppUpdateVersion)
        XCTAssertTrue(store.isAppUpdateBannerVisible)
    }

    func testSkipCallsClientWithLatestVersionAndHidesBanner() {
        let client = MockDownloaderClient()
        let info = AppUpdateInfo.stub(latestVersion: "1.3.0")
        client.appUpdateState = .available(info: info)
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())
        XCTAssertTrue(store.isAppUpdateBannerVisible)

        store.skipAppUpdateVersion()

        XCTAssertEqual(client.skippedAppVersions, ["1.3.0"])
        XCTAssertEqual(store.appUpdateState, .idle)
        XCTAssertFalse(store.isAppUpdateBannerVisible)
    }

    func testDownloadStartsAndSurfacesBlockedErrorInline() {
        let client = MockDownloaderClient()
        let info = AppUpdateInfo.stub()
        client.appUpdateState = .available(info: info)
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())

        store.downloadAppUpdate()
        XCTAssertEqual(client.downloadAppUpdateCalls, 1)
        XCTAssertEqual(store.appUpdateState, .downloading(info: info, downloadedBytes: 0, totalBytes: info.assetSize))
        XCTAssertNil(store.appUpdateActionError)

        client.appUpdateState = .available(info: info)
        store.handle(.appUpdateStateChanged(state: .available(info: info)))
        client.downloadAppUpdateError = .UpdateBlocked(message: "This copy of Dabbler can't update itself.")
        store.downloadAppUpdate()
        XCTAssertEqual(store.appUpdateActionError, "This copy of Dabbler can't update itself.")
    }

    func testOpenReleasePageUsesReleaseURL() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        let info = AppUpdateInfo.stub(canAutoInstall: false)
        client.appUpdateState = .available(info: info)
        let store = DownloaderStore(client: client, platform: spy)

        store.openAppUpdateReleasePage()
        XCTAssertEqual(spy.openedURLs, [URL(string: info.releaseUrl)!])
    }

    func testInstallSuccessRelaunchesAndBlockedErrorShowsInline() async {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        let info = AppUpdateInfo.stub()
        client.appUpdateState = .readyToInstall(info: info)
        let store = DownloaderStore(client: client, platform: spy)

        // Blocked (active downloads): message shown inline, no relaunch.
        client.installAppUpdateResult = .failure(.UpdateBlocked(message: "Finish or cancel active downloads first."))
        _ = await store.installAppUpdate()?.value
        XCTAssertEqual(client.installAppUpdateCalls, 1)
        XCTAssertFalse(store.isInstallingAppUpdate)
        XCTAssertEqual(store.appUpdateActionError, "Finish or cancel active downloads first.")
        XCTAssertTrue(spy.relaunchRequests.isEmpty)

        // The inline error survives a ReadyToInstall re-emit.
        store.handle(.appUpdateStateChanged(state: .readyToInstall(info: info)))
        XCTAssertEqual(store.appUpdateActionError, "Finish or cancel active downloads first.")

        // Success: relaunch the new bundle and quit.
        client.installAppUpdateResult = .success(AppUpdateInstallResult(relaunchPath: "/Applications/Dabbler.app"))
        _ = await store.installAppUpdate()?.value
        XCTAssertEqual(client.installAppUpdateCalls, 2)
        XCTAssertNil(store.appUpdateActionError)
        XCTAssertEqual(spy.relaunchRequests, ["/Applications/Dabbler.app"])
    }

    func testMenuInitiatedCheckAlertsOnUpToDateAndFailureOnly() {
        let client = MockDownloaderClient()
        let spy = SpyPlatformBridge()
        let store = DownloaderStore(client: client, platform: spy)

        // Up to date -> alert.
        store.checkForAppUpdates(userInitiated: true, reportResultInAlert: true)
        store.handle(.appUpdateStateChanged(state: .checking))
        XCTAssertTrue(spy.infoAlerts.isEmpty)
        store.handle(.appUpdateStateChanged(state: .upToDate(currentVersion: "1.2.0")))
        XCTAssertEqual(spy.infoAlerts.count, 1)
        XCTAssertEqual(spy.infoAlerts.last?.message, "Dabbler 1.2.0 is the latest version.")

        // Failed check -> alert with the core's message.
        store.checkForAppUpdates(userInitiated: true, reportResultInAlert: true)
        store.handle(.appUpdateStateChanged(state: .checking))
        store.handle(.appUpdateStateChanged(state: .failed(message: "GitHub rate limit reached.", info: nil)))
        XCTAssertEqual(spy.infoAlerts.count, 2)
        XCTAssertEqual(spy.infoAlerts.last?.message, "GitHub rate limit reached.")

        // Available -> banner only, no alert.
        store.checkForAppUpdates(userInitiated: true, reportResultInAlert: true)
        store.handle(.appUpdateStateChanged(state: .checking))
        store.handle(.appUpdateStateChanged(state: .available(info: AppUpdateInfo.stub())))
        XCTAssertEqual(spy.infoAlerts.count, 2)
        XCTAssertTrue(store.isAppUpdateBannerVisible)

        // Settings-initiated check never alerts.
        store.handle(.appUpdateStateChanged(state: .idle))
        store.checkForAppUpdates(userInitiated: true)
        store.handle(.appUpdateStateChanged(state: .upToDate(currentVersion: "1.2.0")))
        XCTAssertEqual(spy.infoAlerts.count, 2)

        // A later automatic result does not produce a stale alert.
        store.handle(.appUpdateStateChanged(state: .upToDate(currentVersion: "1.2.0")))
        XCTAssertEqual(spy.infoAlerts.count, 2)
    }

    func testCheckDisabledWhileBusy() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())
        let info = AppUpdateInfo.stub()

        XCTAssertTrue(store.canCheckForAppUpdates)
        store.handle(.appUpdateStateChanged(state: .downloading(info: info, downloadedBytes: 1, totalBytes: 2)))
        XCTAssertFalse(store.canCheckForAppUpdates)

        store.checkForAppUpdates(userInitiated: true)
        XCTAssertTrue(client.checkForAppUpdateCalls.isEmpty)

        store.handle(.appUpdateStateChanged(state: .failed(message: "boom", info: info)))
        XCTAssertTrue(store.canCheckForAppUpdates)
    }

    func testAutoCheckToggleRoundTripsThroughSettings() {
        let client = MockDownloaderClient()
        let store = DownloaderStore(client: client, platform: SpyPlatformBridge())
        XCTAssertTrue(store.settings.autoCheckAppUpdates)

        var updated = store.settings
        updated.autoCheckAppUpdates = false
        store.updateSettings(updated)

        XCTAssertFalse(store.settings.autoCheckAppUpdates)
        XCTAssertFalse(client.settings.autoCheckAppUpdates)
    }
}
