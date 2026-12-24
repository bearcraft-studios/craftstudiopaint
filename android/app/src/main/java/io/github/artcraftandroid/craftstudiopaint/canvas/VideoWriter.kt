package io.github.artcraftandroid.craftstudiopaint.canvas

import android.media.Image
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.media.MediaMuxer
import io.github.artcraftandroid.craftstudiopaint.core.TimelapseFilm
import io.github.artcraftandroid.craftstudiopaint.core.logProblem
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer

/** A timelapse as an MP4 (H.264) made with the device's own encoder, a frame at a time. */
object VideoWriter {
    private const val TIMEOUT_US = 10_000L
    /** How long an encoder may go without taking a frame or giving one back before it is given up on. */
    private const val PATIENCE_NS = 10_000_000_000L

    /**
     * Writes all of [film] to [out], off the main thread. Throws when no encoder here takes its size, or the
     * one that does fails; a film stopped meanwhile ends early ([TimelapseFilm.stopped] says so).
     */
    fun write(film: TimelapseFilm, out: File) {
        val width = film.width().toInt()
        val height = film.height().toInt()
        val takers = MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { info ->
            info.isEncoder && info.supportedTypes.any { it.equals(MediaFormat.MIMETYPE_VIDEO_AVC, ignoreCase = true) } &&
                runCatching {
                    val can = info.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC)
                    can.videoCapabilities?.isSizeSupported(width, height) == true &&
                        MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible in can.colorFormats
                }.getOrDefault(false)
        }
        // (a device's own encoder may take a size on and then refuse it, its software one not: tried in the
        // system's order with the first frame, which goes to whichever starts)
        val first = film.nextYuv() ?: return
        for (info in takers) {
            val writer = try {
                Writer(info.name, film, out)
            } catch (e: Exception) {
                logProblem("the video encoder ${info.name}", "$e")
                continue
            }
            writer.use {
                it.frame(first)
                while (true) it.frame(film.nextYuv() ?: break)
                if (!film.stopped()) it.finish()
            }
            return
        }
        throw IOException("no video encoder here takes $width x $height")
    }

    private class Writer(codecName: String, film: TimelapseFilm, out: File) : AutoCloseable {
        private val width = film.width().toInt()
        private val height = film.height().toInt()
        private val fps = film.fps().toLong()
        private val codec: MediaCodec = MediaCodec.createByCodecName(codecName)
        private val muxer: MediaMuxer
        private val info = MediaCodec.BufferInfo()
        private var track = -1
        private var written = 0L
        private var stopped = false
        private var since = System.nanoTime()

        init {
            val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
                setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible)
                setInteger(MediaFormat.KEY_BIT_RATE, film.bitRate().toInt())
                setInteger(MediaFormat.KEY_FRAME_RATE, fps.toInt())
                setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
                setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
                setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
                setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
            }
            try {
                codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                codec.start()
                muxer = MediaMuxer(out.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
            } catch (e: Exception) {
                codec.release()
                throw e
            }
        }

        private fun time(n: Long): Long = n * 1_000_000L / fps

        private fun waited() {
            if (System.nanoTime() - since > PATIENCE_NS) throw IOException("the video encoder stopped")
        }

        /** The next picture: its lightness rows, then the two colour planes' at half the size. */
        fun frame(yuv: ByteArray) {
            val index = input()
            val size = codec.getInputBuffer(index)?.capacity() ?: throw IOException("no input buffer")
            val image = codec.getInputImage(index) ?: throw IOException("the encoder gives no picture to fill")
            val (across, down) = width / 2 to height / 2
            fill(image.planes[0], yuv, 0, width, height)
            fill(image.planes[1], yuv, width * height, across, down)
            fill(image.planes[2], yuv, width * height + across * down, across, down)
            // (the whole buffer: an encoder that pads its rows reads all of it)
            codec.queueInputBuffer(index, 0, size, time(written), 0)
            written++
            drain(false)
        }

        private fun fill(plane: Image.Plane, from: ByteArray, at: Int, across: Int, down: Int) {
            val to: ByteBuffer = plane.buffer
            for (y in 0 until down) {
                val row = at + y * across
                if (plane.pixelStride == 1) {
                    to.position(y * plane.rowStride)
                    to.put(from, row, across)
                } else {
                    for (x in 0 until across) to.put(y * plane.rowStride + x * plane.pixelStride, from[row + x])
                }
            }
        }

        private fun input(): Int {
            since = System.nanoTime()
            while (true) {
                val index = codec.dequeueInputBuffer(TIMEOUT_US)
                if (index >= 0) return index
                drain(false)
                waited()
            }
        }

        /** Takes what the encoder has ready into the file; [end]: all that is still to come. */
        private fun drain(end: Boolean) {
            since = System.nanoTime()
            while (true) {
                val index = codec.dequeueOutputBuffer(info, if (end) TIMEOUT_US else 0)
                if (index == MediaCodec.INFO_TRY_AGAIN_LATER) {
                    if (!end) return
                    waited()
                } else if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    track = muxer.addTrack(codec.outputFormat)
                    muxer.start()
                } else if (index >= 0) {
                    since = System.nanoTime()
                    val bytes = codec.getOutputBuffer(index)
                    val config = info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
                    if (bytes != null && info.size > 0 && track >= 0 && !config) muxer.writeSampleData(track, bytes, info)
                    codec.releaseOutputBuffer(index, false)
                    if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return
                }
            }
        }

        /** The file ended: one whose end can't be written (the storage full) throws. */
        fun finish() {
            codec.queueInputBuffer(input(), 0, 0, time(written), MediaCodec.BUFFER_FLAG_END_OF_STREAM)
            drain(true)
            if (track < 0) throw IOException("the video encoder gave nothing back")
            stopped = true
            muxer.stop()
        }

        override fun close() {
            runCatching { codec.stop() }
            codec.release()
            runCatching { if (track >= 0 && !stopped) muxer.stop() }
            runCatching { muxer.release() }
        }
    }
}
