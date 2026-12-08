import SwiftUI
import UIKit

// MARK: - Inline Chat Thumbnail Strip

struct ChatImageThumbStrip: View {
    let images: [GodTermChatImage]
    var alignTrailing: Bool = false
    let onSelect: (GodTermChatImage) -> Void

    var body: some View {
        if !images.isEmpty {
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 8) {
                    if alignTrailing {
                        Spacer(minLength: 0)
                    }
                    ForEach(images) { image in
                        ChatImageThumbnailCard(
                            image: image,
                            isSingle: images.count == 1,
                            onSelect: { onSelect(image) }
                        )
                    }
                }
                .frame(minWidth: alignTrailing ? 1 : 0, alignment: alignTrailing ? .trailing : .leading)
            }
            .frame(maxWidth: .infinity, alignment: alignTrailing ? .trailing : .leading)
        }
    }
}

private struct ChatImageThumbnailCard: View {
    @EnvironmentObject private var client: GodTermClient
    let image: GodTermChatImage
    let isSingle: Bool
    let onSelect: () -> Void

    @State private var loadedImage: UIImage? = nil
    @State private var didFinishLoading = false
    @State private var permanentlyFailed = false
    @State private var retryCount = 0

    private var cardWidth: CGFloat { isSingle ? 210 : 148 }
    private var cardHeight: CGFloat { isSingle ? 138 : 102 }

    var body: some View {
        Group {
            if let uiImage = loadedImage {
                Button {
                    Haptics.light()
                    onSelect()
                } label: {
                    ZStack(alignment: .bottomLeading) {
                        Image(uiImage: uiImage)
                            .resizable()
                            .scaledToFill()
                            .frame(width: cardWidth, height: cardHeight)
                            .clipped()

                        LinearGradient(
                            colors: [.clear, Color.black.opacity(0.68)],
                            startPoint: .center,
                            endPoint: .bottom
                        )

                        HStack(spacing: 5) {
                            Image(systemName: "photo")
                                .font(.system(size: 9, weight: .semibold))
                            Text(image.filename)
                                .font(.system(size: 10.5, weight: .medium))
                                .lineLimit(1)
                            Spacer(minLength: 2)
                            Image(systemName: "arrow.up.left.and.arrow.down.right")
                                .font(.system(size: 9, weight: .bold))
                        }
                        .foregroundStyle(Color.white.opacity(0.92))
                        .padding(.horizontal, 8)
                        .padding(.vertical, 6)
                    }
                    .frame(width: cardWidth, height: cardHeight)
                    .background(GodTermTheme.surface)
                    .clipShape(RoundedRectangle(cornerRadius: 13, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 13, style: .continuous)
                            .stroke(GodTermTheme.border, lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Preview image \(image.filename)")
                .accessibilityIdentifier("chatImageThumb_\(image.filename)")
            } else if !didFinishLoading {
                RoundedRectangle(cornerRadius: 13, style: .continuous)
                    .fill(GodTermTheme.surfaceElevated)
                    .frame(width: cardWidth, height: cardHeight)
                    .overlay(
                        ProgressView()
                            .scaleEffect(0.75)
                            .tint(GodTermTheme.dim)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 13, style: .continuous)
                            .stroke(GodTermTheme.borderSubtle, lineWidth: 1)
                    )
            } else if !permanentlyFailed {
                Button {
                    Haptics.light()
                    didFinishLoading = false
                    retryCount += 1
                } label: {
                    VStack(spacing: 6) {
                        Image(systemName: "arrow.clockwise")
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(GodTermTheme.sage)
                        Text(image.filename)
                            .font(.system(size: 10.5, weight: .medium))
                            .foregroundStyle(GodTermTheme.fg)
                            .lineLimit(1)
                        Text("Tap to retry")
                            .font(.system(size: 9.5))
                            .foregroundStyle(GodTermTheme.dim)
                    }
                    .padding(.horizontal, 10)
                    .frame(width: cardWidth, height: cardHeight)
                    .background(GodTermTheme.surfaceElevated, in: RoundedRectangle(cornerRadius: 13, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 13, style: .continuous)
                            .stroke(GodTermTheme.borderSubtle, lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Retry loading image \(image.filename)")
            }
            // Gracefully hidden when image permanently failed to load (e.g. 404 or deleted file)
        }
        .task(id: "\(image.url)#\(retryCount)") {
            if let cached = client.cachedChatImage(for: image, variant: .thumbnail) {
                loadedImage = cached
                didFinishLoading = true
                permanentlyFailed = false
                return
            }
            let img = await client.fetchChatImage(for: image, variant: .thumbnail, forceRetry: retryCount > 0)
            loadedImage = img
            permanentlyFailed = (img == nil) && client.isPermanentlyFailedChatImage(image)
            didFinishLoading = true
        }
    }
}

// MARK: - Full-Screen Image History Gallery & Lightbox

enum ChatImageSenderFilter: String, CaseIterable, Identifiable {
    case all = "All"
    case user = "You"
    case agent = "Agent"

    var id: String { rawValue }

    var accessibilityKey: String {
        switch self {
        case .all: return "imageFilter_all"
        case .user: return "imageFilter_user"
        case .agent: return "imageFilter_agent"
        }
    }
}

struct ChatImageGallerySheet: View {
    @EnvironmentObject private var client: GodTermClient
    @Environment(\.dismiss) private var dismiss

    let tabId: String
    let tabName: String
    let initialInlineImages: [GodTermChatImage]
    let initialSelectedPath: String?

    @State private var allImages: [GodTermChatImage] = []
    @State private var filter: ChatImageSenderFilter = .all
    @State private var selectedId: String = ""
    @State private var isLoadingHistory = true
    @State private var shareImageItem: ShareableUIImage? = nil

    private var userCount: Int {
        allImages.filter(\.isUser).count
    }

    private var agentCount: Int {
        allImages.filter(\.isAgent).count
    }

    private var filteredImages: [GodTermChatImage] {
        switch filter {
        case .all: return allImages
        case .user: return allImages.filter(\.isUser)
        case .agent: return allImages.filter(\.isAgent)
        }
    }

    private var currentIndex: Int {
        filteredImages.firstIndex(where: { $0.id == selectedId }) ?? 0
    }

    private var currentImage: GodTermChatImage? {
        filteredImages.first(where: { $0.id == selectedId }) ?? filteredImages.first
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                filterPillBar
                    .padding(.horizontal, 16)
                    .padding(.top, 6)
                    .padding(.bottom, 10)

                if filteredImages.isEmpty {
                    emptyGalleryView
                } else {
                    ZStack(alignment: .bottom) {
                        TabView(selection: $selectedId) {
                            ForEach(filteredImages) { image in
                                ZoomableChatImageView(image: image)
                                    .tag(image.id)
                            }
                        }
                        .tabViewStyle(.page(indexDisplayMode: .never))
                        .frame(maxWidth: .infinity, maxHeight: .infinity)

                        if let current = currentImage {
                            captionOverlay(for: current)
                                .padding(.horizontal, 14)
                                .padding(.bottom, 10)
                        }
                    }

                    filmstripBar
                }
            }
            .background(Color.black.ignoresSafeArea())
            .navigationTitle("Session Images")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button {
                        dismiss()
                    } label: {
                        Image(systemName: "xmark")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(GodTermTheme.fg)
                    }
                    .accessibilityLabel("Close Gallery")
                    .accessibilityIdentifier("galleryCloseButton")
                }

                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        shareCurrentImage()
                    } label: {
                        Image(systemName: "square.and.arrow.up")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(currentImage == nil ? GodTermTheme.faint : GodTermTheme.fg)
                    }
                    .disabled(currentImage == nil)
                    .accessibilityLabel("Share or Save Image")
                    .accessibilityIdentifier("galleryShareButton")
                }
            }
            .sheet(item: $shareImageItem) { item in
                ActivityShareSheet(items: [item.image])
                    .ignoresSafeArea()
            }
            .onChange(of: filter) { _, _ in
                syncSelectionAfterFilterChange()
            }
            .task {
                seedInitialImages()
                let history = await client.fetchTabImages(tabId: tabId)
                mergeHistoryImages(history)
                isLoadingHistory = false
            }
        }
        .preferredColorScheme(.dark)
    }

    private var filterPillBar: some View {
        HStack(spacing: 8) {
            filterPill(.all, title: "All (\(allImages.count))", dotColor: nil)
            filterPill(.user, title: "You (\(userCount))", dotColor: GodTermTheme.sage)
            filterPill(.agent, title: "Agent (\(agentCount))", dotColor: GodTermTheme.mauve)
        }
    }

    private func filterPill(_ item: ChatImageSenderFilter, title: String, dotColor: Color?) -> some View {
        let active = filter == item
        return Button {
            Haptics.light()
            withAnimation(.easeInOut(duration: 0.16)) {
                filter = item
            }
        } label: {
            HStack(spacing: 6) {
                if let dotColor {
                    Circle()
                        .fill(dotColor)
                        .frame(width: 7, height: 7)
                }
                Text(title)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(active ? Color.black : GodTermTheme.fg)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 8)
            .background(
                active ? GodTermTheme.fg : GodTermTheme.surface,
                in: Capsule()
            )
            .overlay(
                Capsule().stroke(active ? Color.clear : GodTermTheme.border, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier(item.accessibilityKey)
    }

    private var emptyGalleryView: some View {
        VStack(spacing: 12) {
            Spacer()
            if isLoadingHistory {
                ProgressView()
                    .tint(GodTermTheme.sage)
                Text("Scanning full session history for images…")
                    .font(.subheadline)
                    .foregroundStyle(GodTermTheme.dim)
            } else {
                Image(systemName: "photo.on.rectangle.angled")
                    .font(.system(size: 38))
                    .foregroundStyle(GodTermTheme.faint)
                Text(filter == .all ? "No Images in This Session" : "No Images Shared by \(filter.rawValue)")
                    .font(.headline)
                    .foregroundStyle(GodTermTheme.fg)
                Text(
                    filter == .all
                        ? "Screenshots and images shared by you or the agent in \(tabName) will appear here — even after they scroll out of the chat buffer."
                        : "Switch to All to see images shared by the other side."
                )
                .font(.caption)
                .foregroundStyle(GodTermTheme.dim)
                .multilineTextAlignment(.center)
                .padding(.horizontal, 32)

                if filter != .all && !allImages.isEmpty {
                    Button("Show All (\(allImages.count))") {
                        Haptics.light()
                        filter = .all
                    }
                    .font(.caption.weight(.bold))
                    .foregroundStyle(GodTermTheme.bg)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .background(GodTermTheme.sage, in: Capsule())
                    .padding(.top, 4)
                }
            }
            Spacer()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func captionOverlay(for image: GodTermChatImage) -> some View {
        let senderTint = image.isUser ? GodTermTheme.sage : GodTermTheme.mauve
        return VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 8) {
                HStack(spacing: 5) {
                    Circle()
                        .fill(senderTint)
                        .frame(width: 7, height: 7)
                    Text(image.senderDisplayLabel)
                        .font(.caption2.weight(.bold))
                        .foregroundStyle(senderTint)
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 3)
                .background(senderTint.opacity(0.18), in: Capsule())

                Text(image.filename)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(GodTermTheme.fg)
                    .lineLimit(1)

                Spacer(minLength: 4)

                Text("\(currentIndex + 1) / \(filteredImages.count)")
                    .font(.caption2.monospacedDigit().weight(.semibold))
                    .foregroundStyle(GodTermTheme.dim)
                    .accessibilityIdentifier("galleryIndexCounter")
            }

            if let caption = image.caption, !caption.isEmpty {
                Text(caption)
                    .font(.caption)
                    .foregroundStyle(GodTermTheme.fg.opacity(0.86))
                    .lineLimit(2)
            }

            HStack(spacing: 8) {
                if let ts = image.formattedTimestamp {
                    Text(ts)
                }
                if let size = image.formattedSize {
                    Text("· \(size)")
                }
                Spacer(minLength: 0)
            }
            .font(.caption2.monospaced())
            .foregroundStyle(GodTermTheme.faint)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(GodTermTheme.border, lineWidth: 1)
        )
    }

    private var filmstripBar: some View {
        ScrollViewReader { proxy in
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 8) {
                    ForEach(filteredImages) { item in
                        let selected = item.id == selectedId
                        FilmstripThumbView(image: item, isSelected: selected) {
                            Haptics.light()
                            withAnimation(.easeInOut(duration: 0.18)) {
                                selectedId = item.id
                            }
                        }
                        .id(item.id)
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
            }
            .background(GodTermTheme.surface.opacity(0.92))
            .overlay(
                Rectangle()
                    .fill(GodTermTheme.borderSubtle)
                    .frame(height: 1),
                alignment: .top
            )
            .onChange(of: selectedId) { _, newId in
                withAnimation(.easeOut(duration: 0.2)) {
                    proxy.scrollTo(newId, anchor: .center)
                }
            }
        }
    }

    private func seedInitialImages() {
        var dedup: [GodTermChatImage] = []
        var seenPaths = Set<String>()
        for img in initialInlineImages where seenPaths.insert(img.path).inserted {
            dedup.append(img)
        }
        allImages = dedup
        if let targetPath = initialSelectedPath,
           let match = dedup.first(where: { $0.path == targetPath }) {
            selectedId = match.id
        } else if let last = dedup.last {
            selectedId = last.id
        }
    }

    private func mergeHistoryImages(_ history: [GodTermChatImage]) {
        let previousSelectedPath = currentImage?.path ?? initialSelectedPath
        var merged: [GodTermChatImage] = []
        var seen = Set<String>()
        for img in history where seen.insert(img.path).inserted {
            merged.append(img)
        }
        for img in initialInlineImages where seen.insert(img.path).inserted {
            merged.append(img)
        }
        allImages = merged

        if let targetPath = previousSelectedPath,
           let match = filteredImages.first(where: { $0.path == targetPath }) {
            selectedId = match.id
        } else if !filteredImages.contains(where: { $0.id == selectedId }),
                  let fallback = filteredImages.last {
            selectedId = fallback.id
        }
    }

    private func syncSelectionAfterFilterChange() {
        if !filteredImages.contains(where: { $0.id == selectedId }) {
            selectedId = filteredImages.last?.id ?? ""
        }
    }

    private func shareCurrentImage() {
        guard let current = currentImage else { return }
        Haptics.light()
        Task {
            if let img = await client.fetchChatImage(for: current, variant: .original)
                ?? client.cachedChatImage(for: current, variant: .preview)
                ?? client.placeholderChatImage(for: current) {
                shareImageItem = ShareableUIImage(image: img)
            } else {
                client.showToast("Image not loaded yet")
            }
        }
    }
}

private struct ZoomableChatImageView: View {
    @EnvironmentObject private var client: GodTermClient
    let image: GodTermChatImage

    @State private var uiImage: UIImage? = nil
    @State private var isUpgradingPreview = false
    @State private var didLoad = false
    @State private var retryCount = 0
    @State private var scale: CGFloat = 1.0
    @State private var lastScale: CGFloat = 1.0
    @State private var offset: CGSize = .zero
    @State private var lastOffset: CGSize = .zero

    var body: some View {
        GeometryReader { geo in
            ZStack {
                if let uiImage {
                    Image(uiImage: uiImage)
                        .resizable()
                        .scaledToFit()
                        .frame(width: geo.size.width, height: geo.size.height)
                        .scaleEffect(scale)
                        .offset(offset)
                        .gesture(
                            MagnificationGesture()
                                .onChanged { val in
                                    scale = min(4.0, max(1.0, lastScale * val))
                                }
                                .onEnded { _ in
                                    lastScale = scale
                                    if scale <= 1.02 {
                                        withAnimation(.spring(response: 0.25, dampingFraction: 0.85)) {
                                            scale = 1.0
                                            lastScale = 1.0
                                            offset = .zero
                                            lastOffset = .zero
                                        }
                                    }
                                }
                        )
                        .simultaneousGesture(
                            DragGesture(minimumDistance: scale > 1.05 ? 4 : 9999)
                                .onChanged { val in
                                    guard scale > 1.05 else { return }
                                    offset = CGSize(
                                        width: lastOffset.width + val.translation.width,
                                        height: lastOffset.height + val.translation.height
                                    )
                                }
                                .onEnded { _ in
                                    lastOffset = offset
                                }
                        )
                        .onTapGesture(count: 2) {
                            withAnimation(.spring(response: 0.26, dampingFraction: 0.82)) {
                                if scale > 1.1 {
                                    scale = 1.0
                                    lastScale = 1.0
                                    offset = .zero
                                    lastOffset = .zero
                                } else {
                                    scale = 2.4
                                    lastScale = 2.4
                                }
                            }
                        }

                    if isUpgradingPreview {
                        VStack {
                            HStack {
                                Spacer()
                                ProgressView()
                                    .scaleEffect(0.75)
                                    .tint(GodTermTheme.fg)
                                    .padding(8)
                                    .background(.ultraThinMaterial, in: Circle())
                            }
                            .padding(.top, 12)
                            .padding(.trailing, 14)
                            Spacer()
                        }
                    }
                } else if !didLoad {
                    ProgressView()
                        .tint(GodTermTheme.sage)
                } else {
                    VStack(spacing: 10) {
                        Image(systemName: "photo.badge.exclamationmark")
                            .font(.system(size: 34))
                            .foregroundStyle(GodTermTheme.faint)
                        Text("Could not load \(image.filename)")
                            .font(.caption)
                            .foregroundStyle(GodTermTheme.dim)
                        Button {
                            Haptics.light()
                            didLoad = false
                            retryCount += 1
                        } label: {
                            Label("Retry", systemImage: "arrow.clockwise")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(GodTermTheme.bg)
                                .padding(.horizontal, 14)
                                .padding(.vertical, 7)
                                .background(GodTermTheme.sage, in: Capsule())
                        }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("galleryRetryButton")
                    }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .task(id: "\(image.url)#\(retryCount)") {
            if let cached = client.cachedChatImage(for: image, variant: .preview) {
                uiImage = cached
                isUpgradingPreview = false
                didLoad = true
                return
            }
            if let placeholder = client.placeholderChatImage(for: image) {
                uiImage = placeholder
                isUpgradingPreview = true
            }
            let fetched = await client.fetchChatImage(
                for: image,
                variant: .preview,
                forceRetry: retryCount > 0
            )
            if let fetched {
                uiImage = fetched
            }
            isUpgradingPreview = false
            didLoad = true
        }
    }
}

private struct FilmstripThumbView: View {
    @EnvironmentObject private var client: GodTermClient
    let image: GodTermChatImage
    let isSelected: Bool
    let onTap: () -> Void

    @State private var uiImage: UIImage? = nil

    var body: some View {
        Button(action: onTap) {
            ZStack(alignment: .bottomTrailing) {
                if let uiImage {
                    Image(uiImage: uiImage)
                        .resizable()
                        .scaledToFill()
                        .frame(width: 54, height: 54)
                        .clipped()
                } else {
                    Rectangle()
                        .fill(GodTermTheme.surfaceElevated)
                        .frame(width: 54, height: 54)
                        .overlay(
                            Image(systemName: "photo")
                                .font(.caption2)
                                .foregroundStyle(GodTermTheme.faint)
                        )
                }

                Circle()
                    .fill(image.isUser ? GodTermTheme.sage : GodTermTheme.mauve)
                    .frame(width: 10, height: 10)
                    .overlay(Circle().stroke(Color.black, lineWidth: 1.5))
                    .padding(3)
            }
            .frame(width: 54, height: 54)
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .stroke(isSelected ? GodTermTheme.sage : GodTermTheme.borderSubtle, lineWidth: isSelected ? 2.2 : 1)
            )
            .scaleEffect(isSelected ? 1.05 : 1.0)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(image.senderDisplayLabel): \(image.filename)")
        .accessibilityIdentifier("filmstripThumb_\(image.filename)")
        .task(id: image.url) {
            if let cached = client.cachedChatImage(for: image, variant: .filmstrip) {
                uiImage = cached
                return
            }
            uiImage = await client.fetchChatImage(for: image, variant: .filmstrip)
        }
    }
}

private struct ShareableUIImage: Identifiable {
    let id = UUID()
    let image: UIImage
}

private struct ActivityShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }

    func updateUIViewController(_ uiViewController: UIActivityViewController, context: Context) {}
}
