//! The `--pr-artifact` page's stills as palette PNGs: a third of the size of the browser's truecolor capture, which
//! GitHub must download whole before it shows the page.
//!
//! A still is a drawing of the view: flat fills, strokes and text, whose thousands of colours are mostly the
//! antialiased edges between a few. So the still keeps its most common colours exactly (the backgrounds, the fills,
//! the text, the dot grid) and draws the rest from a palette that median cut makes of them, as the 256 colours a palette
//! PNG holds. The result is the same size, deterministic, and differs from the capture only along edges, by a few
//! levels; a still with no more colours than that is kept exactly.

use std::collections::HashMap;

use anyhow::{Result, ensure};
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, FilterType, Transformations};

/// The colours a palette PNG holds.
const PALETTE_SIZE: usize = 256;
/// How many of the most common colours the palette keeps exactly, before median cut divides the rest.
const EXACT_COLOURS: usize = 64;
/// Bytes a pixel takes in an RGB and an RGBA image.
const RGB: usize = 3;
const RGBA: usize = 4;
/// The alpha of an opaque pixel.
const OPAQUE: u8 = 255;

type Colour = [u8; 3];

/// `png` as a palette PNG, when it is an opaque 8-bit RGB or RGBA image with more than one colour; else `png` itself.
pub fn compact(png: &[u8]) -> Vec<u8> {
    indexed(png).ok().flatten().unwrap_or_else(|| png.to_vec())
}

/// The image's pixels as RGB and its size, when it is opaque 8-bit RGB or RGBA.
fn pixels(png: &[u8]) -> Result<Option<(Vec<Colour>, u32, u32)>> {
    let mut decoder = Decoder::new(png);
    decoder.set_transformations(Transformations::IDENTITY);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer)?;
    buffer.truncate(info.buffer_size());
    if info.bit_depth != BitDepth::Eight {
        return Ok(None);
    }
    let colours = match info.color_type {
        ColorType::Rgb => buffer.chunks_exact(RGB).map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect(),
        ColorType::Rgba if buffer.chunks_exact(RGBA).all(|pixel| pixel[3] == OPAQUE) => {
            buffer.chunks_exact(RGBA).map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
        }
        _ => return Ok(None),
    };
    Ok(Some((colours, info.width, info.height)))
}

/// `png` as a palette PNG of its colours (see the module), or `None` when it isn't an image this compacts.
fn indexed(png: &[u8]) -> Result<Option<Vec<u8>>> {
    let Some((pixels, width, height)) = pixels(png)? else {
        return Ok(None);
    };
    let mut counts: HashMap<Colour, u64> = HashMap::new();
    for colour in &pixels {
        *counts.entry(*colour).or_default() += 1;
    }
    // Most common first, then by colour, so the same image makes the same palette.
    let mut histogram: Vec<(Colour, u64)> = counts.into_iter().collect();
    histogram.sort_unstable_by(|(a, count_a), (b, count_b)| count_b.cmp(count_a).then(a.cmp(b)));
    let palette = palette(&histogram);
    let index: HashMap<Colour, u8> = histogram.iter().map(|(colour, _)| (*colour, nearest(&palette, *colour))).collect();
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, width, height);
    encoder.set_color(ColorType::Indexed);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_palette(palette.iter().flatten().copied().collect::<Vec<u8>>());
    encoder.set_compression(Compression::Best);
    // Indexes aren't intensities: predicting one from its neighbours only scatters them.
    encoder.set_filter(FilterType::NoFilter);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels.iter().map(|colour| index[colour]).collect::<Vec<u8>>())?;
    writer.finish()?;
    ensure!(!out.is_empty(), "The still's palette PNG is empty");
    Ok(Some(out))
}

/// At most [`PALETTE_SIZE`] colours for `histogram` (most common first): every colour when they fit; else the
/// [`EXACT_COLOURS`] most common exactly, and the rest's median cut.
fn palette(histogram: &[(Colour, u64)]) -> Vec<Colour> {
    if histogram.len() <= PALETTE_SIZE {
        return histogram.iter().map(|(colour, _)| *colour).collect();
    }
    let (exact, rest) = histogram.split_at(EXACT_COLOURS);
    let mut palette: Vec<Colour> = exact.iter().map(|(colour, _)| *colour).collect();
    palette.extend(median_cut(rest.to_vec(), PALETTE_SIZE - EXACT_COLOURS));
    palette
}

/// A box of colours and how often each occurs.
struct Box {
    colours: Vec<(Colour, u64)>,
}

impl Box {
    fn population(&self) -> u64 {
        self.colours.iter().map(|(_, count)| count).sum()
    }

    /// The population-weighted mean of each channel.
    fn mean(&self) -> [f64; 3] {
        let population = self.population().max(1) as f64;
        let mut sum = [0.0; 3];
        for (colour, count) in &self.colours {
            for channel in 0..3 {
                sum[channel] += f64::from(colour[channel]) * *count as f64;
            }
        }
        sum.map(|total| total / population)
    }

    /// Each channel's population-weighted sum of squared distances from the mean: how much drawing the box as one
    /// colour would change it.
    fn error(&self) -> [f64; 3] {
        let mean = self.mean();
        let mut error = [0.0; 3];
        for (colour, count) in &self.colours {
            for channel in 0..3 {
                error[channel] += (f64::from(colour[channel]) - mean[channel]).powi(2) * *count as f64;
            }
        }
        error
    }

    fn colour(&self) -> Colour {
        self.mean().map(|value| value.round().clamp(0.0, 255.0) as u8)
    }
}

/// `colours` divided into at most `size` boxes, the one it would change most split each time, at its weighted median
/// along its widest channel; each box's colour is its weighted mean.
fn median_cut(colours: Vec<(Colour, u64)>, size: usize) -> Vec<Colour> {
    let mut boxes = vec![Box { colours }];
    while boxes.len() < size {
        let Some((at, channel)) = boxes
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.colours.len() > 1)
            .map(|(at, candidate)| {
                let error = candidate.error();
                let channel = (0..3).max_by(|a, b| error[*a].total_cmp(&error[*b])).unwrap_or(0);
                (at, channel, error.iter().sum::<f64>())
            })
            .max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0)))
            .map(|(at, channel, _)| (at, channel))
        else {
            break;
        };
        let mut split = boxes.swap_remove(at);
        split.colours.sort_unstable_by_key(|(colour, _)| (colour[channel], *colour));
        let half = split.population() / 2;
        let mut seen = 0;
        let mut cut = 1;
        for (position, (_, count)) in split.colours.iter().enumerate() {
            seen += count;
            if seen >= half {
                cut = (position + 1).clamp(1, split.colours.len() - 1);
                break;
            }
        }
        let upper = split.colours.split_off(cut);
        boxes.push(split);
        boxes.push(Box { colours: upper });
    }
    boxes.iter().map(Box::colour).collect()
}

/// The index of `palette`'s colour nearest `colour`, the first of those equally near.
fn nearest(palette: &[Colour], colour: Colour) -> u8 {
    let distance = |entry: &Colour| -> u32 {
        (0..3)
            .map(|channel| {
                let difference = i32::from(entry[channel]) - i32::from(colour[channel]);
                (difference * difference) as u32
            })
            .sum()
    };
    let (at, _) = palette
        .iter()
        .enumerate()
        .min_by_key(|(at, entry)| (distance(entry), *at))
        .unwrap_or((0, &colour));
    u8::try_from(at).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An RGB PNG of `width` by `height` pixels whose colour `colour` gives by position.
    fn rgb(width: u32, height: u32, colour: impl Fn(u32, u32) -> Colour) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = Encoder::new(&mut out, width, height);
        encoder.set_color(ColorType::Rgb);
        let data: Vec<u8> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| colour(x, y))
            .collect();
        encoder.write_header().unwrap().write_image_data(&data).unwrap();
        out
    }

    /// `png`'s pixels as RGB, expanding a palette.
    fn read(png: &[u8]) -> Vec<Colour> {
        let mut decoder = Decoder::new(png);
        decoder.set_transformations(Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buffer).unwrap();
        buffer.truncate(info.buffer_size());
        buffer.chunks_exact(RGB).map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
    }

    fn colour_type(png: &[u8]) -> ColorType {
        Decoder::new(png).read_info().unwrap().info().color_type
    }

    #[test]
    fn a_still_with_few_colours_is_kept_exactly() {
        let still = rgb(16, 16, |x, y| [(x * 16) as u8, (y * 16) as u8, 200]);
        let compact = compact(&still);
        assert_eq!(colour_type(&compact), ColorType::Indexed);
        assert_eq!(read(&compact), read(&still));
    }

    #[test]
    fn a_still_with_many_colours_keeps_its_common_ones_and_moves_the_rest_little() {
        // A dark canvas with a white card, and a gradient of 4,096 colours along its edge, as antialiasing makes.
        let still = rgb(256, 64, |x, y| match y {
            0..16 => [13, 17, 23],
            16..48 => [255, 255, 255],
            _ => [(x as u8) & 0xf0 | (y as u8 & 0x0f), x as u8, 255 - x as u8],
        });
        let compact = compact(&still);
        assert_eq!(colour_type(&compact), ColorType::Indexed);
        let (before, after) = (read(&still), read(&compact));
        assert_eq!(before.len(), after.len());
        for (was, now) in before.iter().zip(&after) {
            if *was == [13, 17, 23] || *was == [255, 255, 255] {
                assert_eq!(was, now);
            }
            let moved = (0..3).map(|channel| was[channel].abs_diff(now[channel])).max().unwrap();
            assert!(moved <= 16, "{was:?} became {now:?}");
        }
        // The same capture compacts to the same bytes.
        assert_eq!(compact, super::compact(&still));
    }

    #[test]
    fn what_isnt_an_opaque_8_bit_image_is_left_as_it_is() {
        let mut translucent = Vec::new();
        let mut encoder = Encoder::new(&mut translucent, 2, 1);
        encoder.set_color(ColorType::Rgba);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0, 0, 0, 0, 255, 255, 255, 255])
            .unwrap();
        assert_eq!(compact(&translucent), translucent);
        assert_eq!(compact(b"not a png"), b"not a png");
    }
}
