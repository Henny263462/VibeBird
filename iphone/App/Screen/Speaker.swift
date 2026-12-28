import AVFoundation

final class Speaker {
    private let engine = AVAudioEngine()

    init?(_ screen: Screen) {
        let session = AVAudioSession.sharedInstance()
        try? session.setCategory(.playback, options: .mixWithOthers)
        try? session.setPreferredIOBufferDuration(0.01)
        try? session.setActive(true)
        guard let format = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 2) else { return nil }
        let node = AVAudioSourceNode(format: format) { _, _, count, list in
            let sides = UnsafeMutableAudioBufferListPointer(list)
            let sound = screen.sound(frames: count)
            sound.withUnsafeBytes { raw in
                let samples = raw.bindMemory(to: Int16.self)
                for (side, buffer) in sides.enumerated() {
                    guard let place = buffer.mData?.assumingMemoryBound(to: Float.self) else { continue }
                    for at in 0..<Int(count) {
                        let from = at * 2 + min(side, 1)
                        place[at] = from < samples.count ? Float(samples[from]) / 32768 : 0
                    }
                }
            }
            return noErr
        }
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: format)
        guard (try? engine.start()) != nil else { return nil }
    }

    func stop() {
        engine.stop()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}
