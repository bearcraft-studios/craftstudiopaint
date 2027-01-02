//! A timelapse as an MP4 (H.264) through the system's own encoder: Media Foundation on Windows,
//! AVFoundation on a Mac, elsewhere the system's ffmpeg with the frames piped to it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use craftstudiopaint_core::Session;
use craftstudiopaint_core::timelapse::TimelapseFilm;

/// What is said where videos are made with ffmpeg and it isn't installed.
#[cfg(not(any(windows, target_os = "macos")))]
const NO_FFMPEG: &str = "making videos needs ffmpeg: install it from your system's packages.";

/// Makes the canvas's timelapse at `path` on a thread of its own (files may be saved and opened
/// meanwhile), then tells the core how it went and calls `wake`.
pub fn export(session: &Arc<Session>, path: PathBuf, wake: impl Fn() + Send + 'static) {
    let session = Arc::clone(session);
    let name = crate::files::file_name(&path);
    let told = (Arc::clone(&session), name.clone());
    let work = move || {
        if let Some(film) = session.timelapse_begin() {
            wake();
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make(&film, &path)))
                .unwrap_or_else(|_| Err("the encoder failed".to_owned()));
            if let Err(e) = &made {
                log::warn!("the timelapse wasn't made: {e}");
            }
            session.timelapse_ends(name, made.err());
        }
        wake();
    };
    if let Err(e) = std::thread::Builder::new().name("timelapse video".into()).spawn(work) {
        log::warn!("no thread for the timelapse: {e}");
        told.0.timelapse_ends(told.1, Some(e.to_string()));
    }
}

/// The video at `path`: made in a file beside it, which takes its place only when whole (a disk that
/// fills up, or a stop, leaves what was there as it was).
fn make(film: &TimelapseFilm, path: &Path) -> Result<(), String> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let part = path.with_file_name(format!(".{stem}.part.mp4"));
    let made = write(film, &part).and_then(|()| match film.stopped() {
        true => Err("stopped".to_owned()),
        false => craftstudiopaint_core::saving::rename_soon(&part, path).map_err(|e| e.to_string()),
    });
    if made.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    made
}

/// Every frame of `film`, encoded into `out`.
fn write(film: &TimelapseFilm, out: &Path) -> Result<(), String> {
    let mut writer = system::Writer::new(out, film.width(), film.height(), film.fps(), film.bit_rate())?;
    while let Some(bgrx) = film.next_bgrx() {
        writer.frame(&bgrx)?;
    }
    if film.stopped() {
        return Err("stopped".to_owned());
    }
    writer.finish()
}

/// Media Foundation's calls, unsafe as the system's COM interfaces are.
#[cfg(windows)]
#[allow(unsafe_code)]
mod system {
    use std::path::Path;

    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::core::{GUID, HSTRING, Result as Said};

    /// Media Foundation, started for as long as it is held.
    struct Started;

    impl Started {
        fn new() -> Said<Started> {
            // (this thread may already be in COM in another way: Media Foundation works either way)
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            unsafe { MFStartup((MF_SDK_VERSION << 16) | MF_API_VERSION, MFSTARTUP_FULL)? };
            Ok(Started)
        }
    }

    impl Drop for Started {
        fn drop(&mut self) {
            let _ = unsafe { MFShutdown() };
        }
    }

    fn video_type(subtype: &GUID, width: u32, height: u32, fps: u32) -> Said<IMFMediaType> {
        let t = unsafe { MFCreateMediaType()? };
        unsafe {
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, (u64::from(width) << 32) | u64::from(height))?;
            t.SetUINT64(&MF_MT_FRAME_RATE, (u64::from(fps) << 32) | 1)?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
        }
        Ok(t)
    }

    /// The least side a video is offered to a GPU's encoder at: one may take a smaller size on and
    /// then fail as the video is finished.
    const GPU_ENCODER_FROM: u32 = 256;

    pub struct Writer {
        writer: IMFSinkWriter,
        stream: u32,
        len: u32,
        fps: u32,
        written: u64,
        // (last: Media Foundation stops once the writer is gone)
        _started: Started,
    }

    impl Writer {
        pub fn new(out: &Path, width: u32, height: u32, fps: u32, bits: u32) -> Result<Writer, String> {
            let gpu = width.min(height) >= GPU_ENCODER_FROM;
            // where the one kind of encoder doesn't take it, the other may
            Self::with(out, (width, height), fps, bits, gpu)
                .or_else(|e| {
                    log::info!("no {} encoder for {width} x {height} ({e})", if gpu { "GPU's" } else { "own" });
                    Self::with(out, (width, height), fps, bits, !gpu)
                })
                .map_err(|e| e.message())
        }

        fn with(out: &Path, (width, height): (u32, u32), fps: u32, bits: u32, gpu: bool) -> Said<Writer> {
            let started = Started::new()?;
            let mut attributes = None;
            unsafe { MFCreateAttributes(&mut attributes, 1)? };
            if let Some(a) = &attributes {
                unsafe { a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, u32::from(gpu))? };
            }
            let url = HSTRING::from(out.as_os_str());
            let writer = unsafe { MFCreateSinkWriterFromURL(&url, None, attributes.as_ref())? };
            let output = video_type(&MFVideoFormat_H264, width, height, fps)?;
            // the frames as 32-bit BGRX rows, top first: the writer converts them for the encoder
            let input = video_type(&MFVideoFormat_RGB32, width, height, fps)?;
            let stream = unsafe {
                output.SetUINT32(&MF_MT_AVG_BITRATE, bits)?;
                input.SetUINT32(&MF_MT_DEFAULT_STRIDE, width * 4)?;
                let stream = writer.AddStream(&output)?;
                writer.SetInputMediaType(stream, &input, None)?;
                writer.BeginWriting()?;
                stream
            };
            Ok(Writer { writer, stream, len: width * height * 4, fps, written: 0, _started: started })
        }

        /// The next frame, BGRX rows top first.
        pub fn frame(&mut self, bgrx: &[u8]) -> Result<(), String> {
            self.put(bgrx).map_err(|e| e.message())
        }

        fn put(&mut self, bgrx: &[u8]) -> Said<()> {
            // when a frame starts, in 100 ns units
            let at = |i: u64| (i * 10_000_000 / u64::from(self.fps)) as i64;
            unsafe {
                let buffer = MFCreateMemoryBuffer(self.len)?;
                let mut data = std::ptr::null_mut();
                buffer.Lock(&mut data, None, None)?;
                // SAFETY: the buffer made holds `len` bytes
                std::ptr::copy_nonoverlapping(bgrx.as_ptr(), data, bgrx.len().min(self.len as usize));
                buffer.Unlock()?;
                buffer.SetCurrentLength(self.len)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                sample.SetSampleTime(at(self.written))?;
                sample.SetSampleDuration(at(self.written + 1) - at(self.written))?;
                self.writer.WriteSample(self.stream, &sample)?;
            }
            self.written += 1;
            Ok(())
        }

        pub fn finish(self) -> Result<(), String> {
            unsafe { self.writer.Finalize() }.map_err(|e| e.message())
        }
    }
}

/// AVFoundation's writer: unsafe as the system's calls are.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod system {
    use std::path::Path;
    use std::ptr::NonNull;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_av_foundation::{
        AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus, AVFileTypeMPEG4,
        AVMediaTypeVideo, AVVideoAverageBitRateKey, AVVideoCodecKey, AVVideoCodecTypeH264,
        AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPrimariesKey, AVVideoColorPropertiesKey,
        AVVideoCompressionPropertiesKey, AVVideoHeightKey, AVVideoTransferFunction_ITU_R_709_2,
        AVVideoTransferFunctionKey, AVVideoWidthKey, AVVideoYCbCrMatrix_ITU_R_709_2, AVVideoYCbCrMatrixKey,
    };
    use objc2_core_foundation::{CFRetained, CFString};
    use objc2_core_media::CMTime;
    use objc2_core_video::{
        CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
        CVPixelBufferGetHeight, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
        CVPixelBufferPool, CVPixelBufferUnlockBaseAddress, kCVPixelBufferHeightKey, kCVPixelBufferPixelFormatTypeKey,
        kCVPixelBufferWidthKey, kCVPixelFormatType_32BGRA, kCVReturnSuccess,
    };
    use objc2_foundation::{NSDictionary, NSError, NSNumber, NSString, NSURL};

    /// How long the encoder may take to want the next frame, or to finish the file.
    const WAIT: Duration = Duration::from_secs(30);

    /// What went wrong, as the system says it, else `what`.
    fn said(error: Option<Retained<NSError>>, what: &str) -> String {
        error.map_or_else(|| what.to_owned(), |e| e.localizedDescription().to_string())
    }

    /// One of the system's names (a setting's key, a codec's), which an old system may lack.
    fn name(known: Option<&'static NSString>) -> Result<&'static NSString, String> {
        known.ok_or_else(|| "this system lacks a video setting".to_owned())
    }

    /// A Core Foundation string as the Foundation one it is the same as.
    fn bridged(s: &'static CFString) -> &'static NSString {
        // SAFETY: the two are one type to the system (toll-free bridged)
        unsafe { &*(s as *const CFString).cast::<NSString>() }
    }

    /// Pixel buffers of 32-bit BGRA, `width` x `height`.
    fn bgra(width: u32, height: u32) -> Retained<NSDictionary<NSString, AnyObject>> {
        // SAFETY: the system's own constant keys, there for as long as the app runs
        let keys = unsafe { [kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey, kCVPixelBufferHeightKey] };
        let values = [kCVPixelFormatType_32BGRA, width, height].map(NSNumber::new_u32);
        let values: Vec<&AnyObject> = values.iter().map(|v| v.as_ref()).collect();
        NSDictionary::from_slices(&keys.map(bridged), &values)
    }

    pub struct Writer {
        writer: Retained<AVAssetWriter>,
        input: Retained<AVAssetWriterInput>,
        adaptor: Retained<AVAssetWriterInputPixelBufferAdaptor>,
        width: u32,
        height: u32,
        fps: i32,
        written: i64,
    }

    impl Writer {
        pub fn new(out: &Path, width: u32, height: u32, fps: u32, bits: u32) -> Result<Writer, String> {
            // (the system's writer won't write over a file)
            let _ = std::fs::remove_file(out);
            let url = NSURL::from_file_path(out).ok_or_else(|| format!("{} isn't a file's path", out.display()))?;
            let fps = i32::try_from(fps.max(1)).map_err(|e| e.to_string())?;
            // SAFETY: the system's constant names; the settings are checked before the input is made,
            // which would throw on ones it can't apply
            unsafe {
                let (file, video) = (name(AVFileTypeMPEG4)?, name(AVMediaTypeVideo)?);
                let writer =
                    AVAssetWriter::assetWriterWithURL_fileType_error(&url, file).map_err(|e| said(Some(e), ""))?;
                writer.setShouldOptimizeForNetworkUse(true);
                let rate = NSNumber::new_u32(bits);
                let compression = NSDictionary::<NSString, AnyObject>::from_slices(
                    &[name(AVVideoAverageBitRateKey)?],
                    &[rate.as_ref()],
                );
                // HD video's colours (BT.709), as players take an untagged one
                let colours = NSDictionary::from_slices(
                    &[name(AVVideoColorPrimariesKey)?, name(AVVideoTransferFunctionKey)?, name(AVVideoYCbCrMatrixKey)?],
                    &[
                        name(AVVideoColorPrimaries_ITU_R_709_2)?,
                        name(AVVideoTransferFunction_ITU_R_709_2)?,
                        name(AVVideoYCbCrMatrix_ITU_R_709_2)?,
                    ],
                );
                let codec = name(AVVideoCodecTypeH264)?;
                let (w, h) = (NSNumber::new_u32(width), NSNumber::new_u32(height));
                let settings = NSDictionary::<NSString, AnyObject>::from_slices(
                    &[
                        name(AVVideoCodecKey)?,
                        name(AVVideoWidthKey)?,
                        name(AVVideoHeightKey)?,
                        name(AVVideoCompressionPropertiesKey)?,
                        name(AVVideoColorPropertiesKey)?,
                    ],
                    &[codec.as_ref(), w.as_ref(), h.as_ref(), compression.as_ref(), colours.as_ref()],
                );
                if !writer.canApplyOutputSettings_forMediaType(Some(&settings), video) {
                    return Err("the system's encoder doesn't take this video".into());
                }
                let input = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(video, Some(&settings));
                input.setExpectsMediaDataInRealTime(false);
                let adaptor = AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(
                    &input,
                    Some(&bgra(width, height)),
                );
                if !writer.canAddInput(&input) {
                    return Err(said(writer.error(), "the writer takes no such video"));
                }
                writer.addInput(&input);
                if !writer.startWriting() {
                    return Err(said(writer.error(), "the writer didn't start"));
                }
                writer.startSessionAtSourceTime(CMTime::new(0, fps));
                Ok(Writer { writer, input, adaptor, width, height, fps, written: 0 })
            }
        }

        /// A pixel buffer for the next frame: one of the adaptor's, else a new one.
        fn buffer(&self) -> Result<CFRetained<CVPixelBuffer>, String> {
            let mut made: *mut CVPixelBuffer = std::ptr::null_mut();
            // SAFETY: `made` is where the buffer made goes, owned by the caller from then on
            let done = unsafe {
                match self.adaptor.pixelBufferPool() {
                    Some(pool) => CVPixelBufferPool::create_pixel_buffer(None, &pool, NonNull::from(&mut made)),
                    None => CVPixelBufferCreate(
                        None,
                        self.width as usize,
                        self.height as usize,
                        kCVPixelFormatType_32BGRA,
                        None,
                        NonNull::from(&mut made),
                    ),
                }
            };
            let made = NonNull::new(made).filter(|_| done == kCVReturnSuccess).ok_or("no pixel buffer for a frame")?;
            // SAFETY: made for this call, which owns it
            Ok(unsafe { CFRetained::from_raw(made) })
        }

        /// The next frame, BGRX rows top first.
        pub fn frame(&mut self, bgrx: &[u8]) -> Result<(), String> {
            let started = Instant::now();
            // SAFETY: the writer and its input are this one's own
            while !unsafe { self.input.isReadyForMoreMediaData() } {
                if unsafe { self.writer.status() } != AVAssetWriterStatus::Writing {
                    return Err(said(unsafe { self.writer.error() }, "the writer stopped"));
                }
                if started.elapsed() > WAIT {
                    return Err("the encoder stopped taking frames".into());
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let buffer = self.buffer()?;
            // SAFETY: the buffer is locked while its rows are written, each within its row's bytes
            unsafe {
                if CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::empty()) != kCVReturnSuccess {
                    return Err("a frame's pixel buffer can't be written".into());
                }
                let base = CVPixelBufferGetBaseAddress(&buffer).cast::<u8>();
                let stride = CVPixelBufferGetBytesPerRow(&buffer);
                let row = (self.width as usize * 4).min(CVPixelBufferGetWidth(&buffer) * 4).min(stride);
                let rows = (self.height as usize).min(CVPixelBufferGetHeight(&buffer));
                if !base.is_null() {
                    for (y, src) in bgrx.chunks(self.width as usize * 4).take(rows).enumerate() {
                        std::ptr::copy_nonoverlapping(src.as_ptr(), base.add(y * stride), row.min(src.len()));
                    }
                }
                CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::empty());
                if !self.adaptor.appendPixelBuffer_withPresentationTime(&buffer, CMTime::new(self.written, self.fps)) {
                    return Err(said(self.writer.error(), "a frame wasn't written"));
                }
            }
            self.written += 1;
            Ok(())
        }

        pub fn finish(self) -> Result<(), String> {
            let (done, finished) = mpsc::channel();
            let handler = RcBlock::new(move || {
                let _ = done.send(());
            });
            // SAFETY: every frame's append has returned; the handler only says it is done
            unsafe {
                self.input.markAsFinished();
                self.writer.finishWritingWithCompletionHandler(&handler);
            }
            finished.recv_timeout(WAIT).map_err(|_| "the video wasn't finished in time")?;
            if unsafe { self.writer.status() } != AVAssetWriterStatus::Completed {
                return Err(said(unsafe { self.writer.error() }, "the video wasn't finished"));
            }
            Ok(())
        }
    }
}

/// The system's ffmpeg, the frames piped to it.
#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use std::io::{ErrorKind, Write};
    use std::path::Path;
    use std::process::{Child, Command, Stdio};

    /// What goes before the input (a device to open), the encoder, and the filter taking the frames to it.
    type Encoder = (&'static [&'static str], &'static str, &'static str);
    /// The encoders tried in turn: the GPU's (NVIDIA's, then VAAPI's for AMD and Intel), then ffmpeg's
    /// first one for H.264, whichever it was built with.
    const ENCODERS: [Encoder; 3] = [
        (&[], "h264_nvenc", "scale=out_color_matrix=bt709,format=yuv420p"),
        (&["-vaapi_device", "/dev/dri/renderD128"], "h264_vaapi", "scale=out_color_matrix=bt709,format=nv12,hwupload"),
        (&[], "h264", "scale=out_color_matrix=bt709,format=yuv420p"),
    ];

    fn ffmpeg() -> Command {
        let mut c = Command::new("ffmpeg");
        c.args(["-hide_banner", "-nostats", "-loglevel", "error"]);
        c
    }

    /// The first encoder that makes a moment of a video this size here.
    fn encoder(width: u32, height: u32) -> Encoder {
        let works = |(device, codec, filter): &Encoder| {
            ffmpeg()
                .args(*device)
                .args(["-f", "lavfi", "-i", &format!("color=size={width}x{height}:rate=30"), "-frames:v", "2"])
                .args(["-vf", filter, "-c:v", codec, "-f", "null", "-"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        let [.., last] = ENCODERS;
        ENCODERS.into_iter().find(works).unwrap_or(last)
    }

    pub struct Writer {
        /// (none: finished)
        child: Option<Child>,
    }

    impl Writer {
        pub fn new(out: &Path, width: u32, height: u32, fps: u32, bits: u32) -> Result<Writer, String> {
            let (device, codec, filter) = encoder(width, height);
            log::info!("making a {width} x {height} video with {codec}");
            let child = ffmpeg()
                .args(device)
                .args(["-y", "-f", "rawvideo", "-pix_fmt", "bgr0"])
                .args(["-s", &format!("{width}x{height}"), "-r", &fps.to_string(), "-i", "-"])
                .args(["-vf", filter, "-c:v", codec, "-b:v", &bits.to_string()])
                .args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"])
                .args(["-movflags", "+faststart"])
                .arg(out)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| match e.kind() {
                    ErrorKind::NotFound => super::NO_FFMPEG.to_owned(),
                    _ => e.to_string(),
                })?;
            Ok(Writer { child: Some(child) })
        }

        /// The next frame, BGRX rows top first.
        pub fn frame(&mut self, bgrx: &[u8]) -> Result<(), String> {
            let input = self.child.as_mut().and_then(|c| c.stdin.as_mut()).ok_or("ffmpeg took no input")?;
            if let Err(e) = input.write_all(bgrx) {
                // it ended early: what it said of why, rather than of the pipe
                return self.end().and(Err(e.to_string()));
            }
            Ok(())
        }

        fn end(&mut self) -> Result<(), String> {
            let Some(child) = self.child.take() else { return Ok(()) };
            // (its input closed by this, it finishes the file)
            let done = child.wait_with_output().map_err(|e| e.to_string())?;
            if done.status.success() {
                return Ok(());
            }
            Err(format!("ffmpeg: {}", String::from_utf8_lossy(&done.stderr).trim()))
        }

        pub fn finish(mut self) -> Result<(), String> {
            self.end()
        }
    }

    impl Drop for Writer {
        fn drop(&mut self) {
            // a video given up on
            if let Some(child) = &mut self.child {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boxes of an MP4 from `bytes`, a kind and its body each.
    fn boxes(mut bytes: &[u8]) -> Vec<(String, &[u8])> {
        let mut v = Vec::new();
        while bytes.len() >= 8 {
            let short = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
            let kind = String::from_utf8_lossy(&bytes[4..8]).into_owned();
            let (head, len) = match short {
                0 => (8, bytes.len()),
                1 => (16, u64::from_be_bytes(bytes[8..16].try_into().unwrap()) as usize),
                n => (8, n),
            };
            assert!(len >= head && len <= bytes.len(), "a broken box {kind}");
            v.push((kind, &bytes[head..len]));
            bytes = &bytes[len..];
        }
        v
    }

    fn inside<'a>(bytes: &'a [u8], path: &[&str]) -> &'a [u8] {
        path.iter().fold(bytes, |at, kind| boxes(at).into_iter().find(|(k, _)| k == kind).unwrap().1)
    }

    fn film(name: &str) -> (TimelapseFilm, PathBuf) {
        let film = TimelapseFilm::sample(400, 300, 45).expect("a film");
        let dir = std::env::temp_dir().join(format!("craft-lapse-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        (film, dir)
    }

    #[test]
    #[cfg_attr(not(any(windows, target_os = "macos")), ignore = "needs ffmpeg")]
    fn a_recorded_canvas_becomes_an_mp4_with_every_frame_and_takes_its_place_whole() {
        let (film, dir) = film("whole");
        let path = dir.join("drawing.mp4");
        std::fs::write(&path, b"an older file").unwrap();
        make(&film, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let sizes = inside(&bytes, &["moov", "trak", "mdia", "minf", "stbl", "stsz"]);
        let samples = u32::from_be_bytes(sizes[8..12].try_into().unwrap());
        assert_eq!(samples, film.frames(), "a sample a frame");
        assert_eq!(film.frames(), 45);
        let track = inside(&bytes, &["moov", "trak", "tkhd"]);
        let side = |at: usize| u32::from_be_bytes(track[at..at + 4].try_into().unwrap()) >> 16;
        assert_eq!((side(track.len() - 8), side(track.len() - 4)), (film.width(), film.height()));
        println!("{} frames of {} x {}: {} bytes", samples, film.width(), film.height(), bytes.len());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing left beside it");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stopped_or_failed_video_leaves_what_was_there() {
        let (film, dir) = film("stopped");
        let path = dir.join("drawing.mp4");
        std::fs::write(&path, b"an older file").unwrap();
        // a folder that isn't there: said, not a panic
        assert!(make(&film, &dir.join("nowhere").join("drawing.mp4")).is_err());
        film.stop();
        assert!(make(&film, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"an older file");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
