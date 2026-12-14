//! macOS's own H.264 decoder (VideoToolbox), for the graphics pipeline (h264.rs). The few C
//! functions it takes are declared here instead of bringing in a binding crate for each framework.

use ironrdp_egfx::decode::{DecodedFrame, DecoderError, DecoderResult, H264Decoder, Yuv420Frame};
use std::ffi::{c_int, c_void};
use std::ptr::{null, null_mut};

type Ref = *const c_void;
type Status = i32;

/// `VTDecompressionOutputCallbackRecord`.
#[repr(C)]
struct Output {
    call: extern "C" fn(*mut c_void, *mut c_void, Status, u32, Ref, Time, Time),
    context: *mut c_void,
}
/// `CMTime`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    static kCFBooleanTrue: Ref;
    fn CFRelease(r: Ref);
    fn CFNumberCreate(allocator: Ref, kind: isize, value: *const c_void) -> Ref;
    fn CFDictionaryCreate(allocator: Ref, keys: *const Ref, values: *const Ref, n: isize, kc: *const c_void, vc: *const c_void) -> Ref;
}
#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    static kCMFormatDescriptionExtension_FullRangeVideo: Ref;
    fn CMFormatDescriptionGetExtension(format: Ref, key: Ref) -> Ref;
    fn CMVideoFormatDescriptionCreateFromH264ParameterSets(allocator: Ref, n: usize, sets: *const *const u8, sizes: *const usize, header: c_int, out: *mut Ref) -> Status;
    fn CMBlockBufferCreateWithMemoryBlock(allocator: Ref, block: *mut c_void, len: usize, block_allocator: Ref, source: *const c_void, offset: usize, data_len: usize, flags: u32, out: *mut Ref) -> Status;
    fn CMBlockBufferReplaceDataBytes(from: *const c_void, to: Ref, offset: usize, len: usize) -> Status;
    fn CMSampleBufferCreateReady(allocator: Ref, data: Ref, format: Ref, samples: isize, timings: isize, timing: *const c_void, sizes: isize, size: *const usize, out: *mut Ref) -> Status;
}
#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: Ref;
    fn CVPixelBufferLockBaseAddress(buffer: Ref, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: Ref, flags: u64) -> i32;
    fn CVPixelBufferGetWidth(buffer: Ref) -> usize;
    fn CVPixelBufferGetHeight(buffer: Ref) -> usize;
    fn CVPixelBufferGetPlaneCount(buffer: Ref) -> usize;
    fn CVPixelBufferGetBaseAddressOfPlane(buffer: Ref, plane: usize) -> *const u8;
    fn CVPixelBufferGetBytesPerRowOfPlane(buffer: Ref, plane: usize) -> usize;
    fn CVPixelBufferGetHeightOfPlane(buffer: Ref, plane: usize) -> usize;
}
#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    fn VTDecompressionSessionCreate(allocator: Ref, format: Ref, specification: Ref, attributes: Ref, output: *const Output, out: *mut Ref) -> Status;
    fn VTDecompressionSessionDecodeFrame(session: Ref, sample: Ref, flags: u32, frame: *mut c_void, info: *mut u32) -> Status;
    fn VTDecompressionSessionInvalidate(session: Ref);
}

/// A Core Foundation object this side owns.
struct Owned(Ref);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: made by a Create function (`made`), released once.
        unsafe { CFRelease(self.0) }
    }
}

/// What a Create function gave, or its error.
fn made(what: &str, status: Status, r: Ref) -> DecoderResult<Owned> {
    if status != 0 || r.is_null() {
        return Err(DecoderError::msg(format!("VideoToolbox: {what} failed ({status})")));
    }
    Ok(Owned(r))
}

/// The decoder for one set of stream parameters.
struct Session {
    session: Owned,
    format: Owned,
}
impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: a live session, before its release.
        unsafe { VTDecompressionSessionInvalidate(self.session.0) }
    }
}

/// Decodes one H.264 stream, a picture per call.
#[derive(Default)]
pub struct Decoder {
    sps: Vec<u8>,
    pps: Vec<Vec<u8>>,
    session: Option<Session>,
    annex_b: Vec<u8>,
}
// SAFETY: VideoToolbox's and Core Foundation's objects may be used from any thread, and `&mut self`
// keeps it to one at a time.
unsafe impl Send for Decoder {}

impl Session {
    fn new(sps: &[u8], pps: &[Vec<u8>]) -> DecoderResult<Self> {
        let sets: Vec<*const u8> = std::iter::once(sps.as_ptr()).chain(pps.iter().map(|p| p.as_ptr())).collect();
        let sizes: Vec<usize> = std::iter::once(sps.len()).chain(pps.iter().map(Vec::len)).collect();
        let mut out = null();
        // SAFETY: both arrays hold `sets.len()` entries that live through the call; the rest of
        // this function passes live objects and out-pointers to locals.
        unsafe {
            let status = CMVideoFormatDescriptionCreateFromH264ParameterSets(null(), sets.len(), sets.as_ptr(), sizes.as_ptr(), 4, &mut out);
            let format = made("the stream's parameters", status, out)?;
            // The samples are wanted as they were encoded: asked for the other range than the
            // stream says it has, VideoToolbox would convert them.
            let full = CMFormatDescriptionGetExtension(format.0, kCMFormatDescriptionExtension_FullRangeVideo) == kCFBooleanTrue;
            let kind = i32::from_be_bytes(if full { *b"420f" } else { *b"420v" });
            const SINT32: isize = 3;
            let number = made("CFNumber", 0, CFNumberCreate(null(), SINT32, (&raw const kind).cast()))?;
            let attributes = CFDictionaryCreate(
                null(),
                &kCVPixelBufferPixelFormatTypeKey,
                &number.0,
                1,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            );
            let attributes = made("CFDictionary", 0, attributes)?;
            let output = Output { call: decoded, context: null_mut() };
            let mut out = null();
            let status = VTDecompressionSessionCreate(null(), format.0, null(), attributes.0, &output, &mut out);
            Ok(Self { session: made("starting the decoder", status, out)?, format })
        }
    }

    /// Decodes `sample` (NAL units, each behind its length in 4 bytes).
    fn decode(&self, sample: &[u8]) -> DecoderResult<Yuv420Frame> {
        const ASSURE_MEMORY_NOW: u32 = 1;
        let len = sample.len();
        let mut picture: Option<DecoderResult<Yuv420Frame>> = None;
        // SAFETY: the block buffer allocates `len` bytes itself and takes a copy of `sample`.
        // Without the asynchronous flag the callback runs before DecodeFrame returns, so
        // `picture` outlives its use there.
        unsafe {
            let mut out = null();
            let status = CMBlockBufferCreateWithMemoryBlock(null(), null_mut(), len, null(), null(), 0, len, ASSURE_MEMORY_NOW, &mut out);
            let block = made("a buffer", status, out)?;
            let status = CMBlockBufferReplaceDataBytes(sample.as_ptr().cast(), block.0, 0, len);
            if status != 0 {
                return Err(DecoderError::msg(format!("VideoToolbox: filling a buffer failed ({status})")));
            }
            let mut out = null();
            let status = CMSampleBufferCreateReady(null(), block.0, self.format.0, 1, 0, null(), 1, &len, &mut out);
            let buffer = made("a sample", status, out)?;
            let status = VTDecompressionSessionDecodeFrame(self.session.0, buffer.0, 0, (&raw mut picture).cast(), null_mut());
            if status != 0 {
                return Err(DecoderError::msg(format!("VideoToolbox: decoding failed ({status})")));
            }
        }
        picture.unwrap_or_else(|| Err(DecoderError::msg("VideoToolbox gave no picture")))
    }
}

/// VideoToolbox hands over a picture: `frame` is `Session::decode`'s `picture`.
extern "C" fn decoded(_: *mut c_void, frame: *mut c_void, status: Status, _: u32, image: Ref, _: Time, _: Time) {
    let result = if status != 0 || image.is_null() {
        Err(DecoderError::msg(format!("VideoToolbox: decoding failed ({status})")))
    } else {
        // SAFETY: a pixel buffer that lives through this call.
        unsafe { planes(image) }
    };
    // SAFETY: the pointer DecodeFrame was given, to a local of the caller that is still there.
    unsafe { *frame.cast::<Option<DecoderResult<Yuv420Frame>>>() = Some(result) }
}

/// Copies a picture's planes out: luma, then both chroma ones, which the buffer interleaves.
///
/// # Safety
/// `image` must be a live CVPixelBuffer.
unsafe fn planes(image: Ref) -> DecoderResult<Yuv420Frame> {
    const READ_ONLY: u64 = 1;
    // SAFETY: by the caller; the planes are read only while the buffer is locked, within the
    // rows and the stride it reports.
    unsafe {
        if CVPixelBufferGetPlaneCount(image) != 2 || CVPixelBufferLockBaseAddress(image, READ_ONLY) != 0 {
            return Err(DecoderError::msg("VideoToolbox gave a picture of another kind"));
        }
        let plane = |n| {
            let (at, stride) = (CVPixelBufferGetBaseAddressOfPlane(image, n), CVPixelBufferGetBytesPerRowOfPlane(image, n));
            let rows = CVPixelBufferGetHeightOfPlane(image, n);
            (if at.is_null() { &[][..] } else { std::slice::from_raw_parts(at, stride * rows) }, stride)
        };
        let ((luma, stride), (chroma, chroma_stride)) = (plane(0), plane(1));
        let (u, v): (Vec<u8>, Vec<u8>) = chroma.as_chunks::<2>().0.iter().map(|&[u, v]| (u, v)).unzip();
        let mut out = Yuv420Frame::default();
        let result = match (u16::try_from(CVPixelBufferGetWidth(image)), u16::try_from(CVPixelBufferGetHeight(image))) {
            (Ok(w), Ok(h)) if chroma_stride % 2 == 0 => out.refill(w, h, luma, stride, &u, &v, chroma_stride / 2),
            _ => Err(DecoderError::msg("VideoToolbox gave a picture of an odd size")),
        };
        CVPixelBufferUnlockBaseAddress(image, READ_ONLY);
        result.map(|()| out)
    }
}

/// The NAL units of an Annex B stream, without their start codes.
fn nal_units(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut starts: Vec<usize> = data.windows(3).enumerate().filter(|(_, w)| *w == [0, 0, 1]).map(|(i, _)| i + 3).collect();
    starts.push(data.len() + 3);
    let ends: Vec<usize> = starts[1..].iter().map(|s| s - 3).collect();
    starts.into_iter().zip(ends).filter_map(move |(from, to)| {
        // A zero before the next start code belongs to it.
        let unit = data.get(from..to)?;
        let len = unit.iter().rposition(|b| *b != 0)? + 1;
        Some(&unit[..len])
    })
}

impl H264Decoder for Decoder {
    fn decode(&mut self, data: &[u8]) -> DecoderResult<DecodedFrame> {
        Ok(self.decode_yuv420(data)?.to_rgba())
    }

    fn decode_yuv420(&mut self, data: &[u8]) -> DecoderResult<Yuv420Frame> {
        let data = if ironrdp_egfx::pdu::is_avc_format(data) {
            ironrdp_egfx::pdu::avc_to_annex_b_into(data, &mut self.annex_b);
            &self.annex_b
        } else {
            data
        };
        let (mut sps, mut pps, mut sample) = (None, vec![], vec![]);
        for unit in nal_units(data) {
            match unit[0] & 0x1F {
                7 => sps = Some(unit),
                8 => pps.push(unit.to_vec()),
                9 => {} // an access unit delimiter: nothing in it
                _ => {
                    sample.extend_from_slice(&(unit.len() as u32).to_be_bytes());
                    sample.extend_from_slice(unit);
                }
            }
        }
        // VideoToolbox takes the parameter sets apart from the pictures, when a session starts.
        if let Some(new) = sps
            && new != self.sps
        {
            self.sps = new.to_vec();
            self.session = None;
        }
        if !pps.is_empty() && pps != self.pps {
            self.pps = pps;
            self.session = None;
        }
        if sample.is_empty() || self.sps.is_empty() || self.pps.is_empty() {
            return Err(DecoderError::msg("the H.264 data holds no picture yet"));
        }
        let session = match &mut self.session {
            Some(s) => s,
            none => none.insert(Session::new(&self.sps, &self.pps)?),
        };
        session.decode(&sample)
    }

    fn supports_yuv420(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}
