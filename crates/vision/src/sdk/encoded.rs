use crate::{Error, Result};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use std::io::Cursor;

fn reader(bytes: &[u8]) -> Result<impl ImageDecoder + '_> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Error("vision.imageFormatUnknown".into()))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader
        .into_decoder()
        .map_err(|_| Error("vision.imageDecodeFailed".into()))
}
pub fn dimensions(bytes: &[u8]) -> Result<(u32, u32)> {
    let d = reader(bytes)?;
    check_dimensions(&d)
}
fn check_dimensions(d: &impl ImageDecoder) -> Result<(u32, u32)> {
    let (w, h) = d.dimensions();
    if w == 0 || h == 0 || d.total_bytes() > 64 * 1024 * 1024 {
        return Err(Error("vision.imageTooLarge".into()));
    }
    Ok((w, h))
}
pub fn decode(bytes: &[u8]) -> Result<image::RgbImage> {
    let mut d = reader(bytes)?;
    check_dimensions(&d)?;
    let orientation = d
        .orientation()
        .map_err(|_| Error("vision.orientationInvalid".into()))?;
    let mut image =
        DynamicImage::from_decoder(d).map_err(|_| Error("vision.imageDecodeFailed".into()))?;
    image.apply_orientation(orientation);
    Ok(image.into_rgb8())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn previous(bytes: &[u8]) -> image::RgbImage {
        dimensions(bytes).unwrap();
        let mut d = reader(bytes).unwrap();
        let orientation = d.orientation().unwrap();
        let mut image = DynamicImage::from_decoder(d).unwrap();
        image.apply_orientation(orientation);
        image.to_rgb8()
    }

    #[test]
    fn owned_rgb_preserves_color_conversion_and_limits() {
        for image in [
            DynamicImage::new_luma8(7, 9),
            DynamicImage::new_rgba8(11, 5),
            DynamicImage::new_rgb16(8, 3),
        ] {
            let mut bytes = Cursor::new(Vec::new());
            image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            assert_eq!(decode(bytes.get_ref()).unwrap(), previous(bytes.get_ref()));
        }
        assert!(decode(b"invalid").is_err());
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(8193, 1)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        assert!(decode(bytes.get_ref()).is_err());
    }

    #[test]
    #[ignore = "Release paired benchmark for the DLL encoded input path"]
    fn paired_encoded_benchmark() {
        let rgb = image::RgbImage::from_fn(1920, 1080, |x, y| {
            image::Rgb([(x * 37 + y * 17) as u8, (x ^ y) as u8, (x * y + 43) as u8])
        });
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 85)
            .encode_image(&rgb)
            .unwrap();
        assert_eq!(previous(&bytes), decode(&bytes).unwrap());
        let mut samples = [Vec::new(), Vec::new()];
        for i in 0..36 {
            for k in [i % 2, 1 - i % 2] {
                let start = std::time::Instant::now();
                let decoded = if k == 0 {
                    previous(&bytes)
                } else {
                    decode(&bytes).unwrap()
                };
                std::hint::black_box(&decoded);
                if i >= 6 {
                    samples[k].push(start.elapsed().as_micros());
                }
            }
        }
        for mut group in samples {
            group.sort_unstable();
            eprintln!("encoded us p50={} p95={}", group[14], group[28]);
        }
    }
}
