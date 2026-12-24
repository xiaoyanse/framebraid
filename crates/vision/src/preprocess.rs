use crate::{Error, Result};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, RgbImage};
use std::io::Cursor;

pub struct Mapping {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub left: u32,
    pub top: u32,
}

pub fn prepare(bytes: &[u8], tensor: &mut Vec<f32>) -> Result<Mapping> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(Error("vision.imageTooLarge".into()));
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Error("vision.imageFormatUnknown".into()))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| Error("vision.imageDecodeFailed".into()))?;
    if decoder.total_bytes() > 128 * 1024 * 1024 {
        return Err(Error("vision.imageMemoryTooLarge".into()));
    }
    let orientation = decoder
        .orientation()
        .map_err(|_| Error("vision.orientationInvalid".into()))?;
    let mut decoded = DynamicImage::from_decoder(decoder)
        .map_err(|_| Error("vision.imageDecodeFailed".into()))?;
    // Browsers honor JPEG EXIF orientation. Infer in that same displayed coordinate system.
    decoded.apply_orientation(orientation);
    let image = decoded.into_rgb8();
    render(&image, tensor)
}

fn render(image: &RgbImage, tensor: &mut Vec<f32>) -> Result<Mapping> {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(Error("vision.imageSizeInvalid".into()));
    }
    let scale = (640.0 / width as f32).min(640.0 / height as f32);
    let resized_width = ((width as f32 * scale).round() as u32).clamp(1, 640);
    let resized_height = ((height as f32 * scale).round() as u32).clamp(1, 640);
    let left = (640 - resized_width) / 2;
    let top = (640 - resized_height) / 2;
    const AREA: usize = 640 * 640;
    const PAD: f32 = 114.0 / 255.0;
    tensor.resize(3 * AREA, PAD);
    let (x0, y0) = (left as usize, top as usize);
    let (w, h) = (resized_width as usize, resized_height as usize);
    // Overwrite every border, including the asymmetric last row/column.
    for plane in tensor.chunks_exact_mut(AREA) {
        plane[..y0 * 640].fill(PAD);
        plane[(y0 + h) * 640..].fill(PAD);
        if w < 640 {
            for row in plane[y0 * 640..(y0 + h) * 640].chunks_exact_mut(640) {
                row[..x0].fill(PAD);
                row[x0 + w..].fill(PAD);
            }
        }
    }
    let stride = width as usize * 3;
    let mut row = vec![0.0f32; stride];
    let xs = triangle(width as usize, w);
    let ys = triangle(height as usize, h);
    for (y, vertical) in ys.taps.iter().enumerate() {
        row.fill(0.0);
        for (i, &weight) in ys.weights[vertical.range.clone()].iter().enumerate() {
            let start = (vertical.start + i) * stride;
            for (sum, &byte) in row.iter_mut().zip(&image.as_raw()[start..start + stride]) {
                *sum += byte as f32 * weight;
            }
        }
        for (x, horizontal) in xs.taps.iter().enumerate() {
            let mut rgb = [0.0f32; 3];
            let pixels = row[horizontal.start * 3..].chunks_exact(3);
            for (pixel, &weight) in pixels.zip(&xs.weights[horizontal.range.clone()]) {
                for c in 0..3 {
                    rgb[c] += pixel[c] * weight;
                }
            }
            let offset = (y0 + y) * 640 + x0 + x;
            for c in 0..3 {
                tensor[c * AREA + offset] = (rgb[c].round() as u8) as f32 / 255.0;
            }
        }
    }
    Ok(Mapping {
        width,
        height,
        scale,
        left,
        top,
    })
}

#[cfg(test)]
mod parity_tests;

// Preserve image 0.25.10 Triangle's pixel centers, f32 normalization,
// vertical-first accumulation and final u8 rounding. Only one RGB row is live.
struct Tap {
    start: usize,
    range: std::ops::Range<usize>,
}

struct Axis {
    taps: Vec<Tap>,
    weights: Vec<f32>,
}

fn triangle(src: usize, dst: usize) -> Axis {
    let ratio = src as f32 / dst as f32;
    let support = ratio.max(1.0);
    let mut weights = Vec::with_capacity(2 * src.max(dst) + dst);
    let mut taps = Vec::with_capacity(dst);
    for out in 0..dst {
        let center = (out as f32 + 0.5) * ratio;
        let start = ((center - support).floor() as usize).min(src - 1);
        let end = ((center + support).ceil() as usize).clamp(start + 1, src);
        let base = weights.len();
        for pos in start..end {
            let distance = ((pos as f32 - (center - 0.5)) / support).abs();
            weights.push((1.0 - distance).max(0.0));
        }
        let total = weights[base..].iter().sum::<f32>();
        for weight in &mut weights[base..] {
            *weight /= total;
        }
        // image 0.25.10 skips exactly-zero taps; dropping them keeps every sum bitwise
        // identical because all weights and pixels are non-negative and finite.
        let head = weights[base..].iter().take_while(|&&w| w == 0.0).count();
        let tail = weights[base + head..]
            .iter()
            .rev()
            .take_while(|&&w| w == 0.0)
            .count();
        taps.push(Tap {
            start: start + head,
            range: base + head..weights.len() - tail,
        });
    }
    Axis { taps, weights }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{
        codecs::jpeg::JpegEncoder,
        imageops::{resize, FilterType},
        ImageEncoder, ImageFormat, Rgb, RgbImage,
    };
    #[test]
    fn jpeg_orientation_six_matches_browser_display_coordinates() {
        let rgb = RgbImage::from_fn(3, 2, |x, y| Rgb([(x * 70) as u8, (y * 120) as u8, 40]));
        let mut jpeg = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg, 100);
        // Little-endian TIFF: orientation tag (0x0112), SHORT count=1, value=6 (90 CW).
        encoder
            .set_exif_metadata(vec![
                0x49, 0x49, 0x2a, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0,
                0, 0,
            ])
            .unwrap();
        encoder.encode_image(&DynamicImage::ImageRgb8(rgb)).unwrap();
        let raw = ImageReader::new(Cursor::new(&jpeg))
            .with_guessed_format()
            .unwrap()
            .decode()
            .unwrap();
        let mut png = Cursor::new(Vec::new());
        raw.rotate90().write_to(&mut png, ImageFormat::Png).unwrap();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let oriented = prepare(&jpeg, &mut a).unwrap();
        prepare(png.get_ref(), &mut b).unwrap();
        assert_eq!((oriented.width, oriented.height), (2, 3));
        assert_eq!(a, b);
        assert_eq!(
            crate::sdk::encoded::decode(&jpeg).unwrap(),
            raw.rotate90().to_rgb8()
        );
    }

    fn input(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, y| {
            Rgb([(x * 37 + y * 17) as u8, (x ^ y) as u8, (x * y + 43) as u8])
        })
    }

    fn reference(image: &RgbImage) -> Vec<f32> {
        let (w, h) = image.dimensions();
        let scale = (640.0 / w as f32).min(640.0 / h as f32);
        let rw = ((w as f32 * scale).round() as u32).clamp(1, 640);
        let rh = ((h as f32 * scale).round() as u32).clamp(1, 640);
        let resized = resize(image, rw, rh, FilterType::Triangle);
        let mut data = vec![114.0 / 255.0; 3 * 640 * 640];
        for (x, y, pixel) in resized.enumerate_pixels() {
            for c in 0..3 {
                data[c * 640 * 640 + ((y + (640 - rh) / 2) * 640 + x + (640 - rw) / 2) as usize] =
                    pixel[c] as f32 / 255.0;
            }
        }
        data
    }

    #[test]
    fn alternating_shapes_match_triangle_bit_for_bit() {
        let mut scratch = Vec::new();
        for (w, h) in [
            (1920, 1080),
            (1080, 1920),
            (639, 641),
            (640, 640),
            (1, 1),
            (7, 12),
            (13, 7),
            (1, 8192),
            (8192, 1),
            (853, 481),
            (1920, 1080),
        ] {
            let rgb = input(w, h);
            let old = (!scratch.is_empty()).then_some(scratch.as_ptr());
            let m = render(&rgb, &mut scratch).unwrap();
            if let Some(old) = old {
                assert_eq!(old, scratch.as_ptr());
            }
            assert_eq!((m.width, m.height), (w, h));
            let scale = (640.0 / w as f32).min(640.0 / h as f32);
            assert_eq!(m.scale.to_bits(), scale.to_bits());
            assert_eq!(
                (m.left, m.top),
                (
                    (640 - ((w as f32 * scale).round() as u32).clamp(1, 640)) / 2,
                    (640 - ((h as f32 * scale).round() as u32).clamp(1, 640)) / 2
                )
            );
            let expected = reference(&rgb);
            assert_eq!(scratch.len(), expected.len());
            assert!(
                scratch
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{w}x{h}"
            );
        }
    }

    #[test]
    #[ignore = "Release paired benchmark"]
    fn paired_triangle_benchmark() {
        use std::time::Instant;
        let rgb = input(1920, 1080);
        let mut scratch = Vec::new();
        let mut samples = [Vec::new(), Vec::new()];
        for i in 0..36 {
            for k in [i % 2, 1 - i % 2] {
                let start = Instant::now();
                if k == 0 {
                    std::hint::black_box(reference(&rgb));
                } else {
                    render(&rgb, &mut scratch).unwrap();
                    std::hint::black_box(&scratch);
                }
                if i >= 6 {
                    samples[k].push(start.elapsed().as_micros());
                }
            }
        }
        for mut group in samples {
            group.sort_unstable();
            eprintln!("render us p50={} p95={}", group[14], group[28]);
        }
    }

    #[test]
    #[ignore = "Requires AM_RT_ORT_LIBRARY and FRAMEBRAID_POSE_MODEL"]
    fn alternating_jpegs_match_owned_ort_input() {
        compare_owned(crate::InferenceBackend::Cpu);
    }

    #[test]
    #[ignore = "Requires CUDA runtime, AM_RT_ORT_GPU_LIBRARY and FRAMEBRAID_POSE_MODEL"]
    fn alternating_jpegs_match_owned_cuda_input() {
        compare_owned(crate::InferenceBackend::Cuda);
    }

    fn compare_owned(backend: crate::InferenceBackend) {
        use crate::{decode, PoseModel};
        use ort::value::Tensor;
        let path = std::env::var_os("FRAMEBRAID_POSE_MODEL").unwrap();
        let mut model = PoseModel::load(std::path::Path::new(&path), backend).unwrap();
        assert_eq!(model.execution.backend, backend, "{:?}", model.execution);
        let images = [(1920, 1080), (1080, 1920)].map(|(w, h)| {
            let mut data = Vec::new();
            JpegEncoder::new(&mut data)
                .encode_image(&input(w, h))
                .unwrap();
            data
        });
        for i in 0..6 {
            let data = &images[i % 2];
            let actual = model.infer(data, 0.0).unwrap();
            let rgb = image::load_from_memory(data).unwrap().into_rgb8();
            let expected = reference(&rgb);
            assert!(expected
                .iter()
                .zip(&model.input)
                .all(|(a, b)| a.to_bits() == b.to_bits()));
            let tensor =
                Tensor::from_array(([1usize, 3, 640, 640], expected.into_boxed_slice())).unwrap();
            let output = model.session.run(ort::inputs![tensor]).unwrap();
            let (_, values) = output[0].try_extract_tensor::<f32>().unwrap();
            let mapping = Mapping {
                width: rgb.width(),
                height: rgb.height(),
                scale: 640.0 / 1920.0,
                left: if i % 2 == 0 { 0 } else { 140 },
                top: if i % 2 == 0 { 140 } else { 0 },
            };
            let expected = decode::decode(values, &mapping, 0.0).unwrap();
            assert!(!expected.is_empty());
            assert_eq!(
                serde_json::to_vec(&actual.detections).unwrap(),
                serde_json::to_vec(&expected).unwrap()
            );
            drop(output);
            assert!(model.infer(b"bad image", 0.0).is_err());
        }
    }
}
