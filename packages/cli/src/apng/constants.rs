//! The numbers an animated PNG ([`super::encode`]) is written with.

/// A frame shorter than this many milliseconds joins the frame before it. Chromium, WebKit and Firefox show a frame
/// of 10 ms or less for 100 ms (old GIF banners asked for 0 ms to flash), so a sliver of playback would stall the
/// animation; 12 ms keeps every delay above 10 ms once [`super::delays`] rounds it to the millisecond.
pub const SHORTEST_FRAME_MS: f64 = 12.0;

/// Every delay is written in milliseconds: a fraction of a second over this denominator.
pub const DELAY_DENOMINATOR: u16 = 1000;

/// An `acTL` play count of zero plays the animation forever.
pub const FOREVER: u32 = 0;

/// Bytes in an RGBA pixel, the layout every frame is decoded to and written in.
pub const RGBA: usize = 4;
