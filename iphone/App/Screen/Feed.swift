import AVFoundation
import CoreMedia
import QuartzCore

final class Feed: @unchecked Sendable {
    let layer = AVSampleBufferDisplayLayer()
    var first: (() -> Void)?
    var stuck: (() -> Void)?
    private let renderer: AVSampleBufferVideoRenderer
    private let guarded = NSLock()
    private var sets: [Data] = []
    private var format: CMVideoFormatDescription?
    private var hasShown = false
    private var needsKey = true
    private var asked = 0.0

    init() {
        renderer = layer.sampleBufferRenderer
        layer.videoGravity = .resize
        layer.preventsDisplaySleepDuringVideoPlayback = true
    }

    func reset() {
        guarded.withLock { (sets, format, hasShown, needsKey) = ([], nil, false, true) }
        renderer.flush()
    }

    func show(_ frame: Frame) {
        let (calls, asks): (Bool, Bool) = guarded.withLock {
            if renderer.status == .failed || renderer.requiresFlushToResumeDecoding {
                renderer.flush()
                needsKey = true
            }
            if !frame.sets.isEmpty, frame.sets != sets {
                format = Feed.format(frame.sets, hevc: frame.hevc)
                sets = frame.sets
            }
            guard !needsKey || frame.key else { return (false, true) }
            guard let format, let sample = Feed.sample(frame.body, format: format, key: frame.key) else { return (false, true) }
            needsKey = false
            renderer.enqueue(sample)
            defer { hasShown = true }
            return (!hasShown, false)
        }
        if calls { first?() }
        let now = CACurrentMediaTime()
        if asks, now - asked > 0.4 {
            asked = now
            stuck?()
        }
    }

    static func format(_ sets: [Data], hevc: Bool) -> CMVideoFormatDescription? {
        let sizes = sets.map(\.count)
        let bytes = sets.reduce(into: [UInt8]()) { $0.append(contentsOf: $1) }
        var made: CMVideoFormatDescription?
        bytes.withUnsafeBufferPointer { all in
            guard let start = all.baseAddress else { return }
            var at = 0
            let places = sizes.map { size in
                defer { at += size }
                return start + at
            }
            if hevc {
                CMVideoFormatDescriptionCreateFromHEVCParameterSets(
                    allocator: nil, parameterSetCount: sets.count, parameterSetPointers: places, parameterSetSizes: sizes,
                    nalUnitHeaderLength: 4, extensions: nil, formatDescriptionOut: &made
                )
            } else {
                CMVideoFormatDescriptionCreateFromH264ParameterSets(
                    allocator: nil, parameterSetCount: sets.count, parameterSetPointers: places, parameterSetSizes: sizes,
                    nalUnitHeaderLength: 4, formatDescriptionOut: &made
                )
            }
        }
        return made
    }

    static func sample(_ body: Data, format: CMVideoFormatDescription, key: Bool) -> CMSampleBuffer? {
        var block: CMBlockBuffer?
        let made = CMBlockBufferCreateWithMemoryBlock(
            allocator: nil, memoryBlock: nil, blockLength: body.count, blockAllocator: nil, customBlockSource: nil, offsetToData: 0,
            dataLength: body.count, flags: kCMBlockBufferAssureMemoryNowFlag, blockBufferOut: &block
        )
        guard made == noErr, let block else { return nil }
        let filled = body.withUnsafeBytes {
            CMBlockBufferReplaceDataBytes(with: $0.baseAddress!, blockBuffer: block, offsetIntoDestination: 0, dataLength: body.count)
        }
        guard filled == noErr else { return nil }
        var timing = CMSampleTimingInfo(
            duration: .invalid, presentationTimeStamp: CMClockGetTime(CMClockGetHostTimeClock()), decodeTimeStamp: .invalid
        )
        var size = body.count
        var sample: CMSampleBuffer?
        CMSampleBufferCreateReady(
            allocator: nil, dataBuffer: block, formatDescription: format, sampleCount: 1, sampleTimingEntryCount: 1,
            sampleTimingArray: &timing, sampleSizeEntryCount: 1, sampleSizeArray: &size, sampleBufferOut: &sample
        )
        guard let sample else { return nil }
        if let notes = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: true) as? [NSMutableDictionary] {
            notes.first?[kCMSampleAttachmentKey_DisplayImmediately] = true
            notes.first?[kCMSampleAttachmentKey_NotSync] = !key
        }
        return sample
    }
}
