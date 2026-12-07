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
    @State private var showPhotoPicker = false
    @State private var showQwenSheet = false

    private var canSend: Bool {
        !messageText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !imageDrafts.isEmpty
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                floatingHeader

                ScrollViewReader { proxy in
                    ZStack(alignment: .bottomTrailing) {
                        ScrollView {
                            LazyVStack(alignment: .leading, spacing: 18) {
                                if client.assistantMessages.isEmpty && client.assistantLiveText.isEmpty {
                                    VStack(spacing: 12) {
                                        Image(systemName: "sparkles")
                                            .font(.system(size: 36, weight: .light))
                                            .foregroundStyle(GodTermTheme.orbGlow)
                                        Text("GodTerm Assistant")
                                            .font(.title3.weight(.semibold))
                                            .foregroundStyle(GodTermTheme.fg)
                                        Text("Ask for status across all your agents, speak hands-free, or attach a screenshot.")
                                            .font(.subheadline)
                                            .foregroundStyle(GodTermTheme.dim)
                                            .multilineTextAlignment(.center)
                                            .padding(.horizontal, 28)
                                    }
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 84)
                                } else {
                                    ForEach(client.assistantMessages) { msg in
                                        AssistantMessageRow(
                                            message: msg,
                                            onSpeak: { text in voice.speak(text) }
                                        )
                                    }

                                    if !client.assistantLiveText.isEmpty {
                                        AssistantMessageRow(
                                            message: AssistantMessage(
                                                id: "live",
                                                role: "assistant",
                                                text: client.assistantLiveText,
                                                tabName: nil,
                                                done: false
                                            ),
                                            onSpeak: { text in voice.speak(text) }
                                        )
                                    }
                                }
                                Color.clear.frame(height: 16).id("assistant-bottom")
                            }
                            .padding(.horizontal, 18)
                            .padding(.vertical, 12)
                            .contentShape(Rectangle())
                            .onTapGesture {
                                dismissKeyboard()
                            }
                        }
                        .scrollDismissesKeyboard(.interactively)
                        .defaultScrollAnchor(.bottom)
                        .onAppear {
                            proxy.scrollTo("assistant-bottom", anchor: .bottom)
                        }
                        .onChange(of: client.assistantMessages.count) { _, _ in
                            withAnimation { proxy.scrollTo("assistant-bottom", anchor: .bottom) }
                        }
                        .onChange(of: client.assistantLiveText) { _, _ in
                            withAnimation { proxy.scrollTo("assistant-bottom", anchor: .bottom) }
                        }

                        if !client.assistantMessages.isEmpty {
                            Button {
                                Haptics.light()
                                withAnimation(.easeOut(duration: 0.22)) {
                                    proxy.scrollTo("assistant-bottom", anchor: .bottom)
                                }
                            } label: {
                                Image(systemName: "arrow.down")
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(GodTermTheme.fg)
                                    .frame(width: 36, height: 36)
                                    .background(GodTermTheme.glassFill, in: Circle())
                                    .overlay(Circle().stroke(GodTermTheme.border, lineWidth: 1))
                                    .shadow(color: Color.black.opacity(0.45), radius: 8, y: 3)
                            }
                            .buttonStyle(.plain)
                            .padding(.trailing, 14)
                            .padding(.bottom, 10)
                            .accessibilityLabel("Scroll to Bottom")
                        }
                    }
                }

                floatingComposer
            }
            .background(GodTermTheme.bg.ignoresSafeArea())
            .toolbar(.hidden, for: .navigationBar)
            .photosPicker(isPresented: $showPhotoPicker, selection: $selectedPhotos, maxSelectionCount: 4, matching: .images)
            .sheet(isPresented: $showQwenSheet) {
                Qwen4OptionsSheet()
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

    private var floatingHeader: some View {
        HStack(spacing: 12) {
            Button {
                Haptics.light()
                client.selectedMainTab = 0
            } label: {
                Image(systemName: "line.2.horizontal")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(GodTermTheme.fg)
                    .frame(width: 42, height: 42)
                    .background(GodTermTheme.glassFill, in: Circle())
                    .overlay(Circle().stroke(GodTermTheme.border, lineWidth: 1))
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Show Tabs")

            HStack(spacing: 6) {
                Text("GodTerm")
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(GodTermTheme.fg)
                Text("Assistant")
                    .font(.system(size: 16, weight: .regular))
                    .foregroundStyle(GodTermTheme.dim)
            }

            Spacer()

            HStack(spacing: 0) {
                Button {
                    Haptics.light()
                    if voice.isSpeaking {
                        voice.stopSpeaking()
                    } else {
                        voice.speakReplies.toggle()
                    }
                } label: {
                    Image(systemName: voice.isSpeaking ? "stop.fill" : (voice.speakReplies ? "speaker.wave.2" : "speaker.slash"))
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(voice.isSpeaking ? GodTermTheme.coral : (voice.speakReplies ? GodTermTheme.fg : GodTermTheme.dim))
                        .frame(width: 44, height: 42)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(voice.speakReplies ? "Mute Replies" : "Speak Replies")

                Menu {
                    Button {
                        showQwenSheet = true
                    } label: {
                        Label("Local MLX / Qwen4 Options", systemImage: "cpu")
                    }
                    Button {
                        client.selectedMainTab = 3
                    } label: {
                        Label("Settings", systemImage: "gearshape")
                    }
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(GodTermTheme.fg)
                        .frame(width: 44, height: 42)
                }
                .buttonStyle(.plain)
            }
            .background(GodTermTheme.glassFill, in: Capsule())
            .overlay(Capsule().stroke(GodTermTheme.border, lineWidth: 1))
        }
        .padding(.horizontal, 14)
        .padding(.top, 6)
        .padding(.bottom, 8)
        .background(GodTermTheme.bg)
    }

    private var floatingComposer: some View {
        VStack(spacing: 8) {
            if isVoiceActiveHere && voice.isListening {
                HStack(spacing: 8) {
                    AudioLevelBars(level: voice.audioLevel, color: GodTermTheme.orbGlow)
                    Text(voice.liveTranscript.isEmpty ? "Listening… tap Send when done" : voice.liveTranscript)
                        .font(.caption.weight(.medium))
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(2)
                    Spacer()
                    Button("Cancel") {
                        voice.stopListening(commit: false)
                        isVoiceActiveHere = false
                    }
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(GodTermTheme.dim)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 8)
                .background(GodTermTheme.glassFill, in: Capsule())
                .overlay(Capsule().stroke(GodTermTheme.orbGlow.opacity(0.5), lineWidth: 1))
                .padding(.horizontal, 14)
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
                    Button { voice.errorMessage = nil } label: {
                        Image(systemName: "xmark")
                            .font(.caption2)
                            .foregroundStyle(GodTermTheme.faint)
                    }
                }
                .padding(.horizontal, 16)
            }

            if !imageDrafts.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(imageDrafts) { item in
                            ZStack(alignment: .topTrailing) {
                                Image(uiImage: item.thumbnail)
                                    .resizable()
                                    .scaledToFill()
                                    .frame(width: 50, height: 50)
                                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).stroke(GodTermTheme.border, lineWidth: 1))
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
                    .padding(.horizontal, 16)
                }
            }

            HStack(alignment: .center, spacing: 10) {
                Button {
                    Haptics.light()
                    showPhotoPicker = true
                } label: {
                    ZStack(alignment: .topTrailing) {
                        Image(systemName: "plus")
                            .font(.system(size: 19, weight: .regular))
                            .foregroundStyle(GodTermTheme.fg)
                            .frame(width: 34, height: 34)
                        if !imageDrafts.isEmpty {
                            Circle()
                                .fill(GodTermTheme.orbGlow)
                                .frame(width: 7, height: 7)
                                .offset(x: -2, y: 3)
                        }
                    }
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Attach Image")

                TextField("Ask GodTerm", text: $messageText, axis: .vertical)
                    .lineLimit(1...4)
                    .font(.system(size: 16))
                    .foregroundStyle(GodTermTheme.fg)
                    .tint(GodTermTheme.orbGlow)

                Button {
                    toggleAssistantVoice()
                } label: {
                    Image(systemName: (isVoiceActiveHere && voice.isListening) ? "mic.fill" : "mic")
                        .font(.system(size: 18, weight: .regular))
                        .foregroundStyle((isVoiceActiveHere && voice.isListening) ? GodTermTheme.coral : GodTermTheme.fg.opacity(0.85))
                        .frame(width: 34, height: 34)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Voice Input")

                Button {
                    if canSend {
                        sendCurrentMessage()
                    } else {
                        toggleAssistantVoice()
                    }
                } label: {
                    Image(systemName: canSend ? "arrow.up" : (isVoiceActiveHere && voice.isListening ? "stop.fill" : "waveform"))
                        .font(.system(size: canSend ? 16 : 15, weight: .semibold))
                        .foregroundStyle(.white)
                        .frame(width: 38, height: 38)
                        .background(
                            canSend
                                ? GodTermTheme.orbGlow
                                : (isVoiceActiveHere && voice.isListening ? GodTermTheme.coral : GodTermTheme.orbFill),
                            in: Circle()
                        )
                        .overlay(Circle().stroke(Color.white.opacity(0.14), lineWidth: 0.75))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(canSend ? "Send Message" : "Speak to Assistant")
            }
            .padding(.leading, 12)
            .padding(.trailing, 8)
            .padding(.vertical, 7)
            .frame(minHeight: 54)
            .background(GodTermTheme.glassFill, in: Capsule())
            .overlay(Capsule().stroke(isVoiceActiveHere && voice.isListening ? GodTermTheme.orbGlow.opacity(0.65) : GodTermTheme.border, lineWidth: 1))
            .padding(.horizontal, 14)
            .padding(.top, 4)
            .padding(.bottom, 8)
        }
        .background(GodTermTheme.bg)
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

private struct AssistantMessageRow: View {
    let message: AssistantMessage
    let onSpeak: (String) -> Void
    @State private var expanded = false
    @State private var copied = false

    private var isUser: Bool { message.role == "user" }
    private var isLong: Bool { message.text.count > 160 || message.text.components(separatedBy: "\n").count > 4 }

    var body: some View {
        if isUser {
            HStack {
                Spacer(minLength: 48)
                ZStack(alignment: .bottomTrailing) {
                    Text(message.text)
                        .font(.system(size: 16, weight: .regular))
                        .lineSpacing(4)
                        .foregroundStyle(GodTermTheme.fg)
                        .lineLimit(isLong && !expanded ? 4 : nil)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 13)
                        .padding(.bottom, isLong && !expanded ? 10 : 0)

                    if isLong {
                        Button {
                            Haptics.light()
                            withAnimation(.easeInOut(duration: 0.18)) { expanded.toggle() }
                        } label: {
                            Image(systemName: expanded ? "chevron.up" : "chevron.down")
                                .font(.system(size: 11, weight: .semibold))
                                .foregroundStyle(GodTermTheme.dim)
                                .frame(width: 26, height: 26)
                                .background(GodTermTheme.surfaceElevated.opacity(0.9), in: Circle())
                        }
                        .buttonStyle(.plain)
                        .padding(8)
                    }
                }
                .background(GodTermTheme.userBubble, in: RoundedRectangle(cornerRadius: 22, style: .continuous))
            }
        } else {
            VStack(alignment: .leading, spacing: 10) {
                if let tabName = message.tabName, !tabName.isEmpty {
                    Text(tabName)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(GodTermTheme.dim)
                }

                MarkdownMessageView(text: message.text, fontSize: 16)
                    .frame(maxWidth: .infinity, alignment: .leading)

                if message.done {
                    HStack(spacing: 22) {
                        Button {
                            Haptics.light()
                            UIPasteboard.general.string = message.text
                            copied = true
                            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { copied = false }
                        } label: {
                            Image(systemName: copied ? "checkmark" : "doc.on.doc")
                                .font(.system(size: 15, weight: .regular))
                                .foregroundStyle(copied ? GodTermTheme.sage : GodTermTheme.dim)
                        }
                        .buttonStyle(.plain)

                        ShareLink(item: message.text) {
                            Image(systemName: "square.and.arrow.up")
                                .font(.system(size: 15, weight: .regular))
                                .foregroundStyle(GodTermTheme.dim)
                        }

                        Button {
                            Haptics.light()
                            onSpeak(message.text)
                        } label: {
                            Image(systemName: "speaker.wave.2")
                                .font(.system(size: 15, weight: .regular))
                                .foregroundStyle(GodTermTheme.dim)
                        }
                        .buttonStyle(.plain)

                        Spacer()
                    }
                    .padding(.top, 2)
                }
            }
            .padding(.vertical, 4)
        }
    }
}
