import SwiftUI

struct LibraryGridView: View {
    @Bindable var model: AppModel

    private let columns = [
        GridItem(.adaptive(minimum: 220, maximum: 300), spacing: 24, alignment: .top)
    ]

    private var sidebarCollapsed: Bool {
        model.columnVisibility == .detailOnly
    }

    var body: some View {
        ZStack {
            background
            content
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay(alignment: .top) {
            if sidebarCollapsed {
                LinearGradient(
                    colors: [Theme.background, Theme.background.opacity(0.85), .clear],
                    startPoint: .top,
                    endPoint: .bottom
                )
                .frame(height: sidebarCollapsed ? 54 : 36)
                .allowsHitTesting(false)
            }
        }
    }

    @ViewBuilder
    private var content: some View {
        if let collection = model.selectedCollection, !collection.isAvailable {
            UnavailableCollectionView(
                name: collection.name,
                path: collection.directoryURL.path,
                isChecking: model.scanningCollectionIDs.contains(collection.id),
                onRetry: { model.scan(collectionID: collection.id) },
                onRemove: { model.removeCollection(collection.id) },
                onReveal: { model.reveal(collection: collection) }
            )
        } else if model.isLoadingSelectedCollection {
            loadingView
        } else if model.selectedCollection == nil {
            selectCollectionView
        } else if model.mangas.isEmpty {
            EmptyCollectionView(
                onRefresh: { model.refresh() },
                onAddCollection: { model.addCollections() },
                onReveal: { model.revealProject() }
            )
        } else {
            libraryScroll
        }
    }

    private var background: some View {
        ZStack {
            Theme.background.ignoresSafeArea()
            RadialGradient(
                colors: [Theme.accent.opacity(0.085), .clear],
                center: .topLeading,
                startRadius: 40,
                endRadius: 760
            )
            .ignoresSafeArea()
            RadialGradient(
                colors: [Color(red: 0.24, green: 0.48, blue: 0.78).opacity(0.045), .clear],
                center: .bottomTrailing,
                startRadius: 40,
                endRadius: 700
            )
            .ignoresSafeArea()
            LinearGradient(
                colors: [.clear, Color.black.opacity(0.28)],
                startPoint: .center,
                endPoint: .bottom
            )
            .ignoresSafeArea()
        }
    }

    private var loadingView: some View {
        VStack(spacing: 14) {
            ProgressView()
                .controlSize(.small)
            Text(t(.scanningCollection))
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(Theme.textSecondary)
        }
    }

    private var selectCollectionView: some View {
        VStack(spacing: 12) {
            Image(systemName: "folder")
                .font(.system(size: 30, weight: .light))
                .foregroundStyle(Theme.textTertiary)
            Text(t(.selectCollection))
                .font(.system(size: 18, weight: .semibold, design: .serif))
                .foregroundStyle(Theme.textSecondary)
            Button(t(.addCollection)) { model.addCollections() }
                .buttonStyle(SecondaryButtonStyle())
        }
    }

    // MARK: - Main scroll content

    /// Changing the filter, search, sort, collection or page rebuilds the
    /// scroll view. This guarantees a clean top position even when the previous
    /// content was shorter than the old scroll offset (otherwise the grid can
    /// show a blank area after filtering while scrolled down).
    /// Item count is intentionally excluded so background folder rescans during
    /// active downloads never reset the user's scroll position.
    private var libraryResetID: String {
        let collection = model.selectedCollectionID?.uuidString ?? "none"
        return [
            collection,
            model.filter.rawValue,
            model.searchText,
            model.sort.rawValue,
            model.sortOrder.rawValue,
            String(model.currentPage),
        ].joined(separator: "|")
    }

    private var libraryScroll: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 24) {
                    topBar
                    header

                    if model.currentPage == 0,
                        let target = model.continueTarget,
                        model.searchText.isEmpty,
                        model.filter == .all
                    {
                        ContinueBanner(
                            manga: target.manga,
                            chapter: target.chapter,
                            pageIndex: target.pageIndex,
                            fraction: model.progressFraction(for: target.manga),
                            onOpen: { model.continueReading() }
                        )
                    }

                    gridSection
                    footer
                }
                .padding(.horizontal, 30)
                .padding(.top, sidebarCollapsed ? 54 : 38)
                .padding(.bottom, 34)
            }
            .scrollIndicators(.never)
            .id(libraryResetID)
            .onChange(of: model.searchText) { _, _ in
                model.resetPage()
            }
            .onChange(of: model.filter) { _, _ in
                model.resetPage()
            }
            .onChange(of: model.selectedCollectionID) { _, _ in
                model.resetPage()
            }
            .onChange(of: model.filteredMangas.count) { _, _ in
                model.clampPage()
            }
            .onChange(of: model.selectedMangaID) { _, id in
                guard let id else { return }
                withAnimation(.smooth(duration: 0.18)) {
                    proxy.scrollTo(id, anchor: .center)
                }
            }
        }
    }

    // MARK: - Top bar

    private var topBar: some View {
        HStack(spacing: 10) {
            if sidebarCollapsed {
                SidebarToggleButton(isCollapsed: true) {
                    model.toggleSidebar()
                }
                .padding(.leading, 30)
                Rectangle()
                    .fill(Theme.stroke)
                    .frame(width: 1, height: 18)
            }

            HStack(spacing: 6) {
                Text("MANGLA")
                    .font(.system(size: 9, weight: .bold, design: .rounded))
                    .tracking(1.8)
                    .foregroundStyle(Theme.textTertiary)
                Text("/")
                    .font(.system(size: 9, weight: .medium))
                    .foregroundStyle(Theme.textTertiary.opacity(0.6))
                Text(t(.collectionsHeader))
                    .font(.system(size: 9, weight: .bold, design: .rounded))
                    .tracking(1.4)
                    .foregroundStyle(Theme.textSecondary)
            }

            Spacer()

            ProgressView()
                .controlSize(.mini)
                .scaleEffect(0.7)
                .frame(width: 18, height: 18)
                .opacity(model.isScanning ? 1 : 0)
                .accessibilityHidden(!model.isScanning)

            Menu {
                ForEach(LibrarySort.allCases) { sort in
                    Button {
                        withAnimation(Theme.snappy) {
                            model.selectSort(sort)
                        }
                    } label: {
                        Label(
                            sort.title,
                            systemImage: model.sort == sort ? "checkmark" : sort.symbol
                        )
                    }
                }
                Divider()
                ForEach(LibrarySortOrder.allCases, id: \.self) { order in
                    Button {
                        withAnimation(Theme.snappy) {
                            model.sortOrder = order
                        }
                    } label: {
                        Label(
                            order.title,
                            systemImage: model.sortOrder == order ? "checkmark" : order.symbol
                        )
                    }
                }
            } label: {
                HStack(spacing: 5) {
                    Image(systemName: "arrow.up.arrow.down")
                        .font(.system(size: 10, weight: .semibold))
                    Text(model.sort.title)
                        .font(.system(size: 11, weight: .semibold))
                    Image(systemName: model.sortOrder.symbol)
                        .font(.system(size: 9, weight: .bold))
                        .foregroundStyle(Theme.textTertiary)
                }
                .foregroundStyle(Theme.textSecondary)
                .padding(.horizontal, 10)
                .frame(height: 28)
                .background(Capsule().fill(Color.white.opacity(0.05)))
                .overlay(Capsule().strokeBorder(Theme.stroke, lineWidth: 1))
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            .help(t(.sortByHelp))
            .accessibilityLabel(Text(t(.sortByHelp)))

            Button {
                model.refresh()
            } label: {
                Image(systemName: "arrow.triangle.2.circlepath")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(Theme.textSecondary)
                    .frame(width: 28, height: 28)
                    .background(Circle().fill(Color.white.opacity(0.05)))
                    .overlay(Circle().strokeBorder(Theme.stroke, lineWidth: 1))
            }
            .buttonStyle(.plain)
            .help(t(.refreshCollectionHelp))
            .accessibilityLabel(Text(t(.refreshCollection)))

            Menu {
                Button(t(.menuAddCollection)) { model.addCollections() }
                Button(t(.refreshCollection)) { model.refresh() }
                Divider()
                Button(t(.revealInFinder)) { model.revealProject() }
                Button(t(.removeFromApp), role: .destructive) {
                    model.removeSelectedCollection()
                }
            } label: {
                Image(systemName: "ellipsis")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(Theme.textSecondary)
                    .frame(width: 28, height: 28)
                    .background(Circle().fill(Color.white.opacity(0.05)))
                    .overlay(Circle().strokeBorder(Theme.stroke, lineWidth: 1))
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            .accessibilityLabel(Text(t(.collectionActions)))
        }
        .frame(height: 30)
    }

    // MARK: - Header

    private var header: some View {
        HStack(alignment: .bottom, spacing: 20) {
            VStack(alignment: .leading, spacing: 5) {
                Text(t(.collectionHeader))
                    .font(.system(size: 9, weight: .bold, design: .rounded))
                    .tracking(1.6)
                    .foregroundStyle(Theme.accentSoft)

                Text(model.projectName)
                    .font(.system(size: 42, weight: .regular, design: .serif))
                    .tracking(-0.8)
                    .foregroundStyle(Theme.textPrimary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .minimumScaleFactor(0.7)

                HStack(spacing: 8) {
                    Text(Format.mangas(model.mangas.count))
                    Text("·")
                    Text(Format.chapters(model.mangas.reduce(0) { $0 + $1.chapterCount }))
                    Text("·")
                    Text(Format.pages(model.mangas.reduce(0) { $0 + $1.pageCount }))
                }
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(Theme.textTertiary)
            }

            Spacer(minLength: 0)

            VStack(alignment: .trailing, spacing: 10) {
                if model.pageCount > 1 {
                    PaginationBar(
                        page: model.currentPage,
                        pageCount: model.pageCount,
                        onPrevious: { model.previousPage() },
                        onNext: { model.nextPage() }
                    )
                }

                if sidebarCollapsed {
                    FilterBar(model: model)
                }
            }
            .padding(.bottom, 4)
        }
    }

    // MARK: - Grid

    @ViewBuilder
    private var gridSection: some View {
        if model.filteredMangas.isEmpty {
            VStack(spacing: 12) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 26, weight: .light))
                    .foregroundStyle(Theme.textTertiary)
                Text(t(.nothingFound))
                    .font(.system(size: 16, weight: .semibold, design: .serif))
                    .foregroundStyle(Theme.textSecondary)
                Text(t(.tryAnotherQuery))
                    .font(.system(size: 11))
                    .foregroundStyle(Theme.textTertiary)
                Button(t(.resetFilters)) {
                    withAnimation(Theme.snappy) { model.clearFilters() }
                }
                .buttonStyle(SecondaryButtonStyle())
                .padding(.top, 2)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 70)
        } else {
            LazyVGrid(columns: columns, alignment: .leading, spacing: 26) {
                ForEach(model.pageMangas) { manga in
                    MangaGridCard(
                        manga: manga,
                        status: model.status(for: manga),
                        fraction: model.progressFraction(for: manga),
                        isActive: model.lastMangaID == manga.id,
                        isSelected: model.selectedMangaID == manga.id,
                        onOpen: { model.openReader(manga: manga) },
                        onRestart: { model.restartManga(manga) },
                        onToggleRead: {
                            model.setMangaRead(manga, read: model.status(for: manga) != .completed)
                        },
                        onReveal: { model.reveal(manga: manga) },
                        onOpenChapter: { chapter in
                            model.openChapter(chapter, manga: manga)
                        }
                    )
                    .id(manga.id)
                }
            }
            .background {
                GeometryReader { proxy in
                    Color.clear
                        .onAppear { updateColumns(width: proxy.size.width) }
                        .onChange(of: proxy.size.width) { _, width in
                            updateColumns(width: width)
                        }
                }
            }
        }
    }

    private func updateColumns(width: CGFloat) {
        let spacing: CGFloat = 24
        let minimum: CGFloat = 220
        let count = max(1, Int((width + spacing) / (minimum + spacing)))
        if model.libraryColumns != count {
            model.libraryColumns = count
        }
    }

    private var footer: some View {
        HStack(spacing: 12) {
            Text(tf(.showingRange, model.pageRangeText))
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(Theme.textTertiary)

            Spacer()

            if !model.searchText.isEmpty {
                HStack(spacing: 5) {
                    Image(systemName: "magnifyingglass")
                    Text(tf(.searchQuote, model.searchText))
                }
                .font(.system(size: 10, weight: .medium))
                .foregroundStyle(Theme.accentSoft.opacity(0.8))
            }

            if model.pageCount > 1 {
                PaginationBar(
                    page: model.currentPage,
                    pageCount: model.pageCount,
                    onPrevious: { model.previousPage() },
                    onNext: { model.nextPage() }
                )
            }
        }
        .padding(.top, 8)
    }
}

// MARK: - Pagination

struct PaginationBar: View {
    let page: Int
    let pageCount: Int
    let onPrevious: () -> Void
    let onNext: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Button(action: onPrevious) {
                Image(systemName: "chevron.left")
                    .font(.system(size: 9, weight: .bold))
                    .foregroundStyle(page > 0 ? Theme.textSecondary : Theme.textTertiary.opacity(0.4))
                    .frame(width: 22, height: 22)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(page <= 0)
            .help(t(.previousPage))
            .accessibilityLabel(Text(t(.previousPage)))

            Text("\(page + 1) / \(pageCount)")
                .font(.system(size: 10, weight: .semibold, design: .monospaced))
                .foregroundStyle(Theme.textSecondary)
                .frame(minWidth: 48)

            Button(action: onNext) {
                Image(systemName: "chevron.right")
                    .font(.system(size: 9, weight: .bold))
                    .foregroundStyle(page < pageCount - 1 ? Theme.textSecondary : Theme.textTertiary.opacity(0.4))
                    .frame(width: 22, height: 22)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(page >= pageCount - 1)
            .help(t(.nextPage))
            .accessibilityLabel(Text(t(.nextPage)))
        }
        .padding(.horizontal, 7)
        .frame(height: 30)
        .background(
            RoundedRectangle(cornerRadius: 9, style: .continuous)
                .fill(Color.white.opacity(0.05))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 9, style: .continuous)
                .strokeBorder(Theme.stroke, lineWidth: 1)
        )
    }
}
