import AVFoundation
import Foundation
import Speech
import SwiftUI

enum VoiceAuthState: Equatable {
    case notDetermined
    case authorized
    case denied(String)
    case unavailable(String)
}

@MainActor
final class VoiceManager: NSObject, ObservableObject {
    @Published var isListening = false
    @Published var isSpeaking = false
    @Published var liveTranscript = ""
    @Published var audioLevel: Float = 0.0
    @Published var authState: VoiceAuthState = .notDetermined
    @Published var errorMessage: String?
    @Published var speakReplies: Bool {
        didSet {
            UserDefaults.standard.set(speakReplies, forKey: "godterm.voice.speakReplies")
            if !speakReplies {
                stopSpeaking()
            }
        }
    }

    private var audioEngine: AVAudioEngine?
    private var recognitionRequest: SFSpeechAudioBufferRecognitionRequest?
    private var recognitionTask: SFSpeechRecognitionTask?
    private var speechRecognizer: SFSpeechRecognizer?
    private let synthesizer = AVSpeechSynthesizer()

    private var onPartialHandler: ((String) -> Void)?
    private var onFinalHandler: ((String) -> Void)?
    private var didEmitFinal = false

    override init() {
        self.speakReplies = UserDefaults.standard.object(forKey: "godterm.voice.speakReplies") as? Bool ?? false
        super.init()
        synthesizer.delegate = self
        refreshAuthState()
    }

    func refreshAuthState() {
        let speechStatus = SFSpeechRecognizer.authorizationStatus()
        let micPermission = AVAudioApplication.shared.recordPermission

        if speechStatus == .denied || speechStatus == .restricted {
            authState = .denied("Enable Speech Recognition in iOS Settings to use Voice Mode.")
            return
        }
        if micPermission == .denied {
            authState = .denied("Enable Microphone access in iOS Settings to use Voice Mode.")
            return
        }
        if speechStatus == .authorized && micPermission == .granted {
            authState = .authorized
        } else {
            authState = .notDetermined
        }
    }

    /// Requests both Speech Recognition & Microphone permissions cleanly.
    func requestPermissions() async -> Bool {
        let micGranted: Bool = await withCheckedContinuation { cont in
            AVAudioApplication.requestRecordPermission { granted in
                cont.resume(returning: granted)
            }
        }
        guard micGranted else {
            authState = .denied("Microphone permission denied — enable it in iOS Settings.")
            errorMessage = "Microphone permission is required for voice input."
            return false
        }

        let speechStatus: SFSpeechRecognizerAuthorizationStatus = await withCheckedContinuation { cont in
            SFSpeechRecognizer.requestAuthorization { status in
                cont.resume(returning: status)
            }
        }
        switch speechStatus {
        case .authorized:
            authState = .authorized
            errorMessage = nil
            return true
        case .denied, .restricted:
            authState = .denied("Speech Recognition denied — enable it in iOS Settings.")
            errorMessage = "Speech Recognition permission is required for voice input."
            return false
        default:
            authState = .notDetermined
            return false
        }
    }

    /// Starts live on-device/streaming speech recognition with instant barge-in (stops any active TTS).
    func startListening(
        onPartial: @escaping (String) -> Void,
        onFinal: @escaping (String) -> Void
    ) {
        errorMessage = nil
        stopSpeaking() // Instant barge-in!

        if isListening {
            stopListening(commit: true)
            return
        }

        Task { [weak self] in
            guard let self else { return }
            let ok = await self.requestPermissions()
            guard ok else { return }
            self.beginRecognitionSession(onPartial: onPartial, onFinal: onFinal)
        }
    }

    private func beginRecognitionSession(
        onPartial: @escaping (String) -> Void,
        onFinal: @escaping (String) -> Void
    ) {
        cleanupRecognition()

        let recognizer = SFSpeechRecognizer(locale: Locale.current) ?? SFSpeechRecognizer(locale: Locale(identifier: "en-US"))
        guard let recognizer, recognizer.isAvailable else {
            authState = .unavailable("Speech recognition is not available on this device right now.")
            errorMessage = "Speech recognition unavailable (Simulator or offline without speech model)."
            Haptics.warning()
            return
        }
        speechRecognizer = recognizer

        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(
                .playAndRecord,
                mode: .measurement,
                options: [.defaultToSpeaker, .allowBluetoothHFP, .duckOthers]
            )
            try session.setActive(true, options: .notifyOthersOnDeactivation)
        } catch {
            errorMessage = "Could not configure microphone session: \(error.localizedDescription)"
            Haptics.warning()
            return
        }

        let engine = AVAudioEngine()
        let inputNode = engine.inputNode
        let format = inputNode.outputFormat(forBus: 0)

        // Guard against Simulator or hardware states with 0 channels / 0 Hz sample rate
        guard format.channelCount > 0, format.sampleRate > 0 else {
            authState = .unavailable("No active microphone input detected.")
            errorMessage = "No microphone input available (on iPhone Simulator, enable Audio Input or test on a physical iPhone)."
            Haptics.warning()
            return
        }

        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        if recognizer.supportsOnDeviceRecognition {
            request.requiresOnDeviceRecognition = false
        }
        if #available(iOS 16.0, *) {
            request.addsPunctuation = true
        }

        self.audioEngine = engine
        self.recognitionRequest = request
        self.onPartialHandler = onPartial
        self.onFinalHandler = onFinal
        self.didEmitFinal = false
        self.liveTranscript = ""
        self.audioLevel = 0.0

        inputNode.removeTap(onBus: 0)
        inputNode.installTap(onBus: 0, bufferSize: 1024, format: format) { [weak self, weak request] buffer, _ in
            request?.append(buffer)
            let level = Self.computeNormalizedRMS(buffer: buffer)
            Task { @MainActor [weak self] in
                guard let self, self.isListening else { return }
                self.audioLevel = self.audioLevel * 0.65 + level * 0.35
            }
        }

        engine.prepare()
        do {
            try engine.start()
        } catch {
            cleanupRecognition()
            errorMessage = "Microphone could not start: \(error.localizedDescription)"
            Haptics.warning()
            return
        }

        isListening = true
        Haptics.medium()

        recognitionTask = recognizer.recognitionTask(with: request) { [weak self] result, error in
            Task { @MainActor [weak self] in
                guard let self else { return }
                if let result {
                    let text = result.bestTranscription.formattedString
                    self.liveTranscript = text
                    self.onPartialHandler?(text)
                    if result.isFinal {
                        self.finishAndEmit(commit: true)
                        return
                    }
                }
                if let error {
                    // Ignore benign cancellation errors when user explicitly stopped listening
                    if self.isListening {
                        let ns = error as NSError
                        if ns.domain != "kAFAssistantErrorDomain" || (ns.code != 216 && ns.code != 209) {
                            if self.liveTranscript.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                                self.errorMessage = error.localizedDescription
                            }
                        }
                        self.finishAndEmit(commit: !self.liveTranscript.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            }
        }
    }

    func stopListening(commit: Bool = true) {
        guard isListening else { return }
        Haptics.light()
        finishAndEmit(commit: commit)
    }

    private func finishAndEmit(commit: Bool) {
        let finalText = liveTranscript.trimmingCharacters(in: .whitespacesAndNewlines)
        let handler = onFinalHandler
        let shouldEmit = commit && !didEmitFinal && !finalText.isEmpty
        didEmitFinal = true

        cleanupRecognition()

        if shouldEmit {
            handler?(finalText)
        }
    }

    private func cleanupRecognition() {
        isListening = false
        audioLevel = 0.0
        if let engine = audioEngine {
            engine.inputNode.removeTap(onBus: 0)
            if engine.isRunning {
                engine.stop()
            }
        }
        recognitionRequest?.endAudio()
        recognitionTask?.cancel()
        audioEngine = nil
        recognitionRequest = nil
        recognitionTask = nil
        onPartialHandler = nil
        onFinalHandler = nil
    }

    // MARK: - Text-to-Speech (AVSpeechSynthesizer)

    func speak(_ text: String) {
        let cleaned = Self.sanitizeForSpeech(text)
        guard !cleaned.isEmpty else { return }

        if isListening {
            stopListening(commit: false)
        }
        if synthesizer.isSpeaking {
            synthesizer.stopSpeaking(at: .immediate)
        }

        do {
            let session = AVAudioSession.sharedInstance()
            try session.setCategory(.playback, mode: .spokenAudio, options: [.duckOthers])
            try session.setActive(true)
        } catch {
            // Continue attempting playback even if category update fails on simulator
        }

        let utterance = AVSpeechUtterance(string: cleaned)
        utterance.rate = AVSpeechUtteranceDefaultSpeechRate * 1.04
        utterance.pitchMultiplier = 1.0
        utterance.voice = AVSpeechSynthesisVoice(language: Locale.current.identifier)
            ?? AVSpeechSynthesisVoice(language: "en-US")

        isSpeaking = true
        synthesizer.speak(utterance)
    }

    func stopSpeaking() {
        if synthesizer.isSpeaking || isSpeaking {
            synthesizer.stopSpeaking(at: .immediate)
        }
        isSpeaking = false
    }

    // MARK: - Helpers

    nonisolated private static func computeNormalizedRMS(buffer: AVAudioPCMBuffer) -> Float {
        guard let channelData = buffer.floatChannelData else { return 0 }
        let frameLength = Int(buffer.frameLength)
        guard frameLength > 0 else { return 0 }
        let samples = channelData[0]
        var sum: Float = 0
        for i in 0..<frameLength {
            let s = samples[i]
            sum += s * s
        }
        let rms = sqrt(sum / Float(frameLength))
        let db = 20.0 * log10(max(rms, 1e-6))
        // Normalize roughly from -50 dB .. -8 dB -> 0 .. 1
        return max(0.0, min(1.0, (db + 50.0) / 42.0))
    }

    private static func sanitizeForSpeech(_ raw: String) -> String {
        var text = raw
        // Strip fenced code blocks to avoid reading walls of syntax aloud
        if let regex = try? NSRegularExpression(pattern: "```[\\s\\S]*?```", options: []) {
            text = regex.stringByReplacingMatches(
                in: text,
                range: NSRange(text.startIndex..., in: text),
                withTemplate: " code block "
            )
        }
        // Strip inline markdown formatting
        text = text.replacingOccurrences(of: "`", with: "")
        text = text.replacingOccurrences(of: "**", with: "")
        text = text.replacingOccurrences(of: "__", with: "")
        text = text.replacingOccurrences(of: "• ", with: "")
        text = text.replacingOccurrences(of: "### ", with: "")
        text = text.replacingOccurrences(of: "## ", with: "")
        text = text.replacingOccurrences(of: "# ", with: "")
        // Collapse whitespace and keep utterances concise
        let collapsed = text
            .components(separatedBy: .whitespacesAndNewlines)
            .filter { !$0.isEmpty }
            .joined(separator: " ")
        if collapsed.count > 700 {
            return String(collapsed.prefix(700)) + "…"
        }
        return collapsed
    }
}

extension VoiceManager: AVSpeechSynthesizerDelegate {
    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        Task { @MainActor in
            self.isSpeaking = false
        }
    }

    nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
        Task { @MainActor in
            self.isSpeaking = false
        }
    }
}
