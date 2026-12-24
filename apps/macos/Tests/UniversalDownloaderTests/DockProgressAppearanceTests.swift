import XCTest
@testable import Dabbler

final class DockProgressAppearanceTests: XCTestCase {
    func testInvisibleChangesCompareEqual() {
        XCTAssertEqual(DockProgressAppearance(percent: 40.0), DockProgressAppearance(percent: 40.1))
        XCTAssertEqual(DockProgressAppearance(percent: 100), DockProgressAppearance(percent: 140))
        XCTAssertEqual(DockProgressAppearance(percent: 0), DockProgressAppearance(percent: -5))
    }

    func testVisibleChangesDiffer() {
        XCTAssertNotEqual(DockProgressAppearance(percent: 40), DockProgressAppearance(percent: 40.5))
        XCTAssertNotEqual(DockProgressAppearance(percent: nil), DockProgressAppearance(percent: 0))
    }

    func testMissingOrInvalidPercentIsIndeterminate() {
        XCTAssertEqual(DockProgressAppearance(percent: nil), .indeterminate)
        XCTAssertEqual(DockProgressAppearance(percent: .nan), .indeterminate)
    }
}
