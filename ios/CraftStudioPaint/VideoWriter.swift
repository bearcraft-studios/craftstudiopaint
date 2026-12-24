import AVFoundation

/// A timelapse as an MP4 (H.264) made with the system's encoder, a frame at a time.
enum VideoWriter {
    /// How long the encoder may take to want the next frame, or to finish the file (s).
    private static let patience: TimeInterval = 30

    private struct Refused: LocalizedError {
        let why: String
        var errorDescription: String? { why }
    }

    /// Writes all of `film` to `url`, off the main thread; one stopped meanwhile ends early, no file left.
    static func write(_ film: TimelapseFilm, to url: URL) throws {
        let (width, height) = (Int(film.width()), Int(film.height()))
        try? FileManager.default.removeItem(at: url)
        let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
        writer.shouldOptimizeForNetworkUse = true
        let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264,
            AVVideoWidthKey: width,
            AVVideoHeightKey: height,
            AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: Int(film.bitRate())],
            AVVideoColorPropertiesKey: [
                AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
                AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
                AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
            ],
        ])
        input.expectsMediaDataInRealTime = false
        let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey as String: width,
            kCVPixelBufferHeightKey as String: height,
        ])
        guard writer.canAdd(input) else { throw Refused(why: "the encoder doesn't take this video") }
        writer.add(input)
        guard writer.startWriting() else { throw writer.error ?? Refused(why: "the encoder didn't start") }
        writer.startSession(atSourceTime: .zero)
        do {
            var frame: Int64 = 0
            var more = true
            while more {
                try autoreleasepool {
                    guard let rows = film.nextBgrx() else {
                        more = false
                        return
                    }
                    try waitForRoom(input, writer)
                    let picture = try buffer(rows, width, height, adaptor)
                    guard adaptor.append(picture, withPresentationTime: CMTime(value: frame, timescale: CMTimeScale(film.fps()))) else {
                        throw writer.error ?? Refused(why: "a frame wasn't written")
                    }
                    frame += 1
                }
            }
        } catch {
            input.markAsFinished()
            writer.cancelWriting()
            throw error
        }
        input.markAsFinished()
        if film.stopped() {
            writer.cancelWriting()
            return
        }
        let finished = DispatchSemaphore(value: 0)
        writer.finishWriting { finished.signal() }
        if finished.wait(timeout: .now() + patience) == .timedOut {
            writer.cancelWriting()
            throw Refused(why: "the video wasn't finished in time")
        }
        guard writer.status == .completed else { throw writer.error ?? Refused(why: "the video wasn't finished") }
    }

    private static func waitForRoom(_ input: AVAssetWriterInput, _ writer: AVAssetWriter) throws {
        let from = Date()
        while !input.isReadyForMoreMediaData {
            guard writer.status == .writing else { throw writer.error ?? Refused(why: "the encoder stopped") }
            guard Date().timeIntervalSince(from) < patience else { throw Refused(why: "the encoder stopped taking frames") }
            Thread.sleep(forTimeInterval: 0.002)
        }
    }

    /// `rows` (BGRX, top first) in a pixel buffer of the encoder's.
    private static func buffer(_ rows: Data, _ width: Int, _ height: Int, _ adaptor: AVAssetWriterInputPixelBufferAdaptor) throws -> CVPixelBuffer {
        var made: CVPixelBuffer?
        guard let pool = adaptor.pixelBufferPool,
              CVPixelBufferPoolCreatePixelBuffer(nil, pool, &made) == kCVReturnSuccess, let picture = made
        else { throw Refused(why: "no picture for a frame") }
        CVPixelBufferLockBaseAddress(picture, [])
        defer { CVPixelBufferUnlockBaseAddress(picture, []) }
        guard let base = CVPixelBufferGetBaseAddress(picture) else { throw Refused(why: "no picture for a frame") }
        let stride = CVPixelBufferGetBytesPerRow(picture)
        rows.withUnsafeBytes { from in
            guard let start = from.baseAddress else { return }
            for y in 0 ..< min(height, from.count / (width * 4)) {
                memcpy(base + y * stride, start + y * width * 4, min(stride, width * 4))
            }
        }
        return picture
    }
}
