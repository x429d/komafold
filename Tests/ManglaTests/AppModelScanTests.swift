import Foundation
import XCTest

@testable import Mangla

final class AppModelScanTests: XCTestCase {
    @MainActor
    func testFailedScanMarksCollectionUnavailable() async {
        let model = AppModel()
        model.persistenceEnabled = false

        let id = UUID()
        model.collections = [
            MangaCollection(
                id: id,
                name: "Missing",
                directoryURL: URL(fileURLWithPath: "/tmp/mangla-missing-\(UUID().uuidString)"),
                mangas: [],
                isAvailable: true,
                lastMangaID: nil,
                bookmark: nil
            )
        ]
        model.selectedCollectionID = id

        model.scan(collectionID: id)
        await model.waitForScans()

        XCTAssertFalse(model.collections[0].isAvailable)
        XCTAssertNotNil(model.errorMessage)
        XCTAssertFalse(model.isScanning)
    }

    @MainActor
    func testRescanTracksContentChangesAndPreventsLoadingFlashOnEmptyFolder() async throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("ManglaScanTests-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }

        let model = AppModel()
        model.persistenceEnabled = false

        let id = UUID()
        model.collections = [
            MangaCollection(
                id: id,
                name: "Library",
                directoryURL: root,
                mangas: [],
                isAvailable: true,
                lastMangaID: nil,
                bookmark: nil
            )
        ]
        model.selectedCollectionID = id

        model.scan(collectionID: id)
        XCTAssertTrue(model.isLoadingSelectedCollection)
        await model.waitForScans()
        XCTAssertFalse(model.isLoadingSelectedCollection)
        XCTAssertTrue(model.scannedCollectionIDs.contains(id))

        // Subsequent rescans of an already-scanned empty folder do not revert to the loading spinner.
        model.scan(collectionID: id)
        XCTAssertFalse(model.isLoadingSelectedCollection)
        await model.waitForScans()

        let mangaFolder = root.appendingPathComponent("Berserk", isDirectory: true)
        let chapter1 = mangaFolder.appendingPathComponent("Chapter 1", isDirectory: true)
        try FileManager.default.createDirectory(at: chapter1, withIntermediateDirectories: true)
        try Data().write(to: chapter1.appendingPathComponent("001.jpg"))

        model.scan(collectionID: id)
        await model.waitForScans()

        let firstSnapshot = try XCTUnwrap(model.collections[0].mangas.first)
        XCTAssertEqual(firstSnapshot.chapterCount, 1)
        XCTAssertEqual(firstSnapshot.pageCount, 1)
        XCTAssertNotNil(firstSnapshot.modifiedAt)

        let chapter2 = mangaFolder.appendingPathComponent("Chapter 2", isDirectory: true)
        try FileManager.default.createDirectory(at: chapter2, withIntermediateDirectories: true)
        try Data().write(to: chapter2.appendingPathComponent("001.jpg"))

        model.scan(collectionID: id)
        await model.waitForScans()

        let secondSnapshot = try XCTUnwrap(model.collections[0].mangas.first)
        XCTAssertFalse(firstSnapshot.hasSameContent(as: secondSnapshot))
        XCTAssertEqual(secondSnapshot.chapterCount, 2)
    }

    @MainActor
    func testSelectSortTogglesOrderAndResetsDefaultOnNewSort() {
        let model = AppModel()
        model.persistenceEnabled = false

        model.sort = .name
        XCTAssertEqual(model.sortOrder, .ascending)

        model.selectSort(.name)
        XCTAssertEqual(model.sortOrder, .descending)

        model.selectSort(.dateModified)
        XCTAssertEqual(model.sort, .dateModified)
        XCTAssertEqual(model.sortOrder, .descending)

        model.selectSort(.dateModified)
        XCTAssertEqual(model.sortOrder, .ascending)
    }
}
