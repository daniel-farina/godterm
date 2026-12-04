import PhotosUI
import SwiftUI
import UIKit

private struct AssistantImageDraft: Identifiable {
    let id = UUID()
    let thumbnail: UIImage
    let dataURL: String
}

struct AssistantView: View {
    @EnvironmentObject private var client: GodTermClient
    @EnvironmentObject private var voice: VoiceManager
    @State private var messageText = ""
    @State private var selectedPhotos: [PhotosPickerItem] = []
    @State private var imageDrafts: [AssistantImageDraft] = []
    @State private var isVoiceActiveHere = false

    private var canSend: Bool {
        !messageText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !imageDrafts.isEmpty
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 12) {
                            if client.assistantMessages.isEmpty && client.assistantLiveText.isEmpty {
                                VStack(spacing: 10) {
                                    Image(systemName: "bubble.left.and.sparkles.fill")
                                        .font(.system(size: 40))
                                        .foregroundStyle(GodTermTheme.sage)
                                    Text("GodTerm Assistant")
                                        .font(.headline)
                                        .foregroundStyle(GodTermTheme.fg)
                                    Text("Ask for status across all your coding agents, speak hands-free with Voice Mode, or attach a screenshot.")
                                        .font(.caption)
                                        .foregroundStyle(GodTermTheme.dim)
                                        .multilineTextAlignment(.center)
                                        .padding(.horizontal, 28)
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 64)
                            } else {
                                ForEach(client.assistantMessages) { msg in
                                    AssistantBubble(message: msg)
                                }

                                if !client.assistantLiveText.isEmpty {
                                    AssistantBubble(
                                        message: AssistantMessage(
                                            id: "live",
                                            role: "assistant",
                                            text: client.assistantLiveText,
                                            tabName: nil,
                                            done: false
                                        )
                                    )
                                }
                            }
                            Color.clear.frame(height: 1).id("assistant-bottom")
                        }
                        .padding(14)
                    }
                    .onChange(of: client.assistantMessages.count) { _, _ in
                        withAnimation { proxy.scrollTo("assistant-bottom", anchor: .bottom) }
                    }
                    .onChange(of: client.assistantLiveText) { _, _ in
                        withAnimation { proxy.scrollTo("assistant-bottom", anchor: .bottom) }
                    }
                }

                Divider().overlay(GodTermTheme.border)

                voiceModeBar

                if !imageDrafts.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(imageDrafts) { item in
                                ZStack(alignment: .topTrailing) {
                                    Image(uiImage: item.thumbnail)
                                        .resizable()
                                        .scaledToFill()
                                        .frame(width: 50, height: 50)
                                        .clipShape(RoundedRectangle(cornerRadius: 8))
                                        .overlay(RoundedRectangle(cornerRadius: 8).stroke(GodTermTheme.border, lineWidth: 1))
                                    Button {
                                        imageDrafts.removeAll { $0.id == item.id }
                                    } label: {
                                        Image(systemName: "xmark.circle.fill")
                                            .font(.system(size: 16))
                                            .foregroundStyle(.white, GodTermTheme.bg)
                                    }
                                    .offset(x: 4, y: -4)
                                }
                            }
                        }
                        .padding(.horizontal, 12)
                        .padding(.top, 8)
                    }
                    .background(GodTermTheme.surface)
                }

                HStack(alignment: .bottom, spacing: 8) {
                    PhotosPicker(
                        selection: $selectedPhotos,
                        maxSelectionCount: 4,
                        matching: .images
                    ) {
                        Image(systemName: "photo.badge.plus")
                            .font(.system(size: 18, weight: .medium))
                            .foregroundStyle(GodTermTheme.dim)
                            .frame(width: 34, height: 36)
                    }
                    .accessibilityLabel("Attach Image")

                    TextField("Ask GodTerm across all tabs…", text: $messageText, axis: .vertical)
                        .lineLimit(1...4)
                        .font(.subheadline)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 9)
                        .background(GodTermTheme.bg, in: RoundedRectangle(cornerRadius: 16))
                        .overlay(RoundedRectangle(cornerRadius: 16).stroke(GodTermTheme.border, lineWidth: 1))

                    Button {
                        sendCurrentMessage()
                    } label: {
                        Image(systemName: "arrow.up.circle.fill")
                            .font(.system(size: 32))
                            .foregroundStyle(canSend ? GodTermTheme.sage : GodTermTheme.faint)
                    }
                    .disabled(!canSend)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background(GodTermTheme.surface)
            }
            .background(GodTermTheme.bg.ignoresSafeArea())
            .navigationTitle("Assistant")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        Haptics.light()
                        voice.speakReplies.toggle()
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: voice.speakReplies ? "speaker.wave.2.fill" : "speaker.slash")
                                .font(.caption.weight(.semibold))
                            Text(voice.speakReplies ? "Speak On" : "Muted")
                                .font(.caption2.weight(.semibold))
                        }
                        .foregroundStyle(voice.speakReplies ? GodTermTheme.sage : GodTermTheme.dim)
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(
                            (voice.speakReplies ? GodTermTheme.sage.opacity(0.14) : GodTermTheme.surfaceElevated),
                            in: Capsule()
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
            .onChange(of: client.latestAssistantReply) { _, reply in
                guard voice.speakReplies, let reply, reply.role == "assistant", !reply.text.isEmpty else { return }
                voice.speak(reply.text)
            }
            .onChange(of: selectedPhotos) { _, items in
                guard !items.isEmpty else { return }
                selectedPhotos = []
                Task { await loadPickedPhotos(items) }
            }
            .onDisappear {
                if isVoiceActiveHere {
                    voice.stopListening(commit: false)
                    isVoiceActiveHere = false
                }
            }
        }
    }

    private var voiceModeBar: some View {
        VStack(spacing: 6) {
            HStack(spacing: 10) {
                Button {
                    toggleAssistantVoice()
                } label: {
                    HStack(spacing: 8) {
                        if isVoiceActiveHere && voice.isListening {
                            AudioLevelBars(level: voice.audioLevel, color: GodTermTheme.bg)
                            Text("Listening… Tap to Send")
                                .font(.caption.weight(.bold))
                        } else {
                            Image(systemName: "mic.fill")
                                .font(.subheadline.weight(.semibold))
                            Text("Tap to Speak to Assistant")
                                .font(.caption.weight(.bold))
                        }
                    }
                    .foregroundStyle(GodTermTheme.bg)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 10)
                    .background(
                        (isVoiceActiveHere && voice.isListening) ? GodTermTheme.coral : GodTermTheme.sage,
                        in: RoundedRectangle(cornerRadius: 12, style: .continuous)
                    )
                }
                .buttonStyle(.plain)

                if voice.isSpeaking {
                    Button {
                        Haptics.light()
                        voice.stopSpeaking()
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: "stop.fill")
                                .font(.caption2)
                            Text("Hush")
                                .font(.caption.weight(.bold))
                        }
                        .foregroundStyle(GodTermTheme.coral)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 10)
                        .background(GodTermTheme.coral.opacity(0.15), in: RoundedRectangle(cornerRadius: 12))
                        .overlay(RoundedRectangle(cornerRadius: 12).stroke(GodTermTheme.coral.opacity(0.35), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
            }

            if isVoiceActiveHere && voice.isListening && !voice.liveTranscript.isEmpty {
                HStack(spacing: 6) {
                    Text(voice.liveTranscript)
                        .font(.caption)
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(2)
                    Spacer()
                    Button("Cancel") {
                        voice.stopListening(commit: false)
                        isVoiceActiveHere = false
                    }
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(GodTermTheme.dim)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(GodTermTheme.bg, in: RoundedRectangle(cornerRadius: 10))
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(GodTermTheme.coral.opacity(0.35), lineWidth: 1))
            } else if let err = voice.errorMessage, !err.isEmpty {
                HStack(spacing: 6) {
                    Image(systemName: "mic.slash.fill")
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.sand)
                    Text(err)
                        .font(.caption2)
                        .foregroundStyle(GodTermTheme.dim)
                        .lineLimit(2)
                    Spacer()
                    Button {
                        voice.errorMessage = nil
                    } label: {
                        Image(systemName: "xmark")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.faint)
                    }
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.top, 8)
        .padding(.bottom, 2)
        .background(GodTermTheme.surface)
    }

    private func toggleAssistantVoice() {
        if isVoiceActiveHere && voice.isListening {
            voice.stopListening(commit: true)
            isVoiceActiveHere = false
            return
        }
        isVoiceActiveHere = true
        voice.startListening(
            onPartial: { _ in },
            onFinal: { spoken in
                isVoiceActiveHere = false
                let trimmed = spoken.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !trimmed.isEmpty else { return }
                client.sendAssistantMessage(trimmed)
            }
        )
    }

    private func sendCurrentMessage() {
        let text = messageText.trimmingCharacters(in: .whitespacesAndNewlines)
        let imgs = imageDrafts.map(\.dataURL)
        guard !text.isEmpty || !imgs.isEmpty else { return }
        client.sendAssistantMessage(text, imageDataURLs: imgs)
        messageText = ""
        imageDrafts = []
    }

    private func loadPickedPhotos(_ items: [PhotosPickerItem]) async {
        for item in items {
            guard let rawData = try? await item.loadTransferable(type: Data.self),
                  let jpeg = GodTermClient.prepareJPEGData(from: rawData),
                  let thumb = UIImage(data: jpeg) else {
                client.showToast("Could not load selected image")
                continue
            }
            let dataURL = "data:image/jpeg;base64,\(jpeg.base64EncodedString())"
            imageDrafts.append(AssistantImageDraft(thumbnail: thumb, dataURL: dataURL))
        }
    }
}

private struct AssistantBubble: View {
    let message: AssistantMessage

    private var isUser: Bool {
        message.role == "user"
    }

    var body: some View {
        HStack {
            if isUser { Spacer(minLength: 42) }
            VStack(alignment: .leading, spacing: 4) {
                if let tabName = message.tabName, !tabName.isEmpty {
                    Text(tabName)
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(GodTermTheme.slate)
                }
                Text(LocalizedStringKey(message.text))
                    .font(.subheadline)
                    .foregroundStyle(GodTermTheme.fg)
                    .textSelection(.enabled)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(
                isUser ? GodTermTheme.sage.opacity(0.18) : GodTermTheme.surface,
                in: RoundedRectangle(cornerRadius: 16)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 16)
                    .stroke(isUser ? GodTermTheme.sage.opacity(0.35) : GodTermTheme.border, lineWidth: 1)
            )
            if !isUser { Spacer(minLength: 32) }
        }
    }
}
