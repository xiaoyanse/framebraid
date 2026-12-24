//! 改动前实现的对照副本：对拍要求逐位一致，基准要求同进程交错测量。

use super::{render, Axis, Error, Mapping, Result, Tap};
use image::{Rgb, RgbImage};

fn legacy_render(image: &RgbImage, tensor: &mut Vec<f32>) -> Result<Mapping> {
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
    let xs = legacy_triangle(width as usize, w);
    let ys = legacy_triangle(height as usize, h);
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

fn legacy_triangle(src: usize, dst: usize) -> Axis {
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
        taps.push(Tap {
            start,
            range: base..weights.len(),
        });
    }
    Axis { taps, weights }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn input(w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, y| {
        Rgb([(x * 37 + y * 17) as u8, (x ^ y) as u8, (x * y + 43) as u8])
    })
}

fn random_image(w: u32, h: u32, rng: &mut Rng) -> RgbImage {
    RgbImage::from_fn(w, h, |_, _| {
        let v = rng.next();
        Rgb([v as u8, (v >> 8) as u8, (v >> 16) as u8])
    })
}

fn assert_same(rgb: &RgbImage) {
    let mut a = Vec::new();
    let mut b = Vec::new();
    let ma = render(rgb, &mut a).unwrap();
    let mb = legacy_render(rgb, &mut b).unwrap();
    assert_eq!(
        (ma.width, ma.height, ma.left, ma.top),
        (mb.width, mb.height, mb.left, mb.top),
        "{}x{}",
        rgb.width(),
        rgb.height()
    );
    assert_eq!(ma.scale.to_bits(), mb.scale.to_bits());
    assert_eq!(a.len(), b.len());
    assert!(
        a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()),
        "{}x{} tensor mismatch",
        rgb.width(),
        rgb.height()
    );
}

#[test]
fn render_matches_legacy_bit_for_bit() {
    for (w, h) in [
        (1920u32, 1080u32),
        (1080, 1920),
        (3840, 2160),
        (2160, 3840),
        (1280, 720),
        (853, 481),
        (1000, 500),
        (500, 1000),
        (641, 639),
        (640, 640),
        (639, 480),
        (320, 240),
        (240, 320),
        (7, 12),
        (13, 7),
        (3, 5),
        (1, 1),
        (1, 8192),
        (8192, 1),
    ] {
        assert_same(&input(w, h));
    }
    let mut rng = Rng(0x853c_49e6_748f_ea9b);
    for _ in 0..40 {
        let w = 1 + (rng.next() % 1500) as u32;
        let h = 1 + (rng.next() % 1500) as u32;
        assert_same(&random_image(w, h, &mut rng));
    }
}

#[test]
#[ignore = "Release paired benchmark"]
fn triangle_skip_zero_paired_benchmark() {
    use std::time::Instant;
    const GROUPS: usize = 8;
    const ITERS: usize = 64;
    for (w, h) in [(1920u32, 1080u32), (1280u32, 720u32)] {
        let rgb = input(w, h);
        let mut a = Vec::new();
        let mut b = Vec::new();
        render(&rgb, &mut a).unwrap();
        legacy_render(&rgb, &mut b).unwrap();
        for _ in 0..3 {
            render(&rgb, &mut a).unwrap();
            legacy_render(&rgb, &mut b).unwrap();
        }
        let mut legacy = Vec::with_capacity(GROUPS * ITERS);
        let mut current = Vec::with_capacity(GROUPS * ITERS);
        for g in 0..GROUPS {
            for i in 0..ITERS {
                let legacy_first = (g + i) % 2 == 0;
                let start = Instant::now();
                if legacy_first {
                    legacy_render(&rgb, &mut b).unwrap();
                } else {
                    render(&rgb, &mut a).unwrap();
                }
                let elapsed = start.elapsed();
                std::hint::black_box((&a, &b));
                if legacy_first {
                    legacy.push(elapsed.as_micros());
                } else {
                    current.push(elapsed.as_micros());
                }
                let start = Instant::now();
                if legacy_first {
                    render(&rgb, &mut a).unwrap();
                } else {
                    legacy_render(&rgb, &mut b).unwrap();
                }
                let elapsed = start.elapsed();
                std::hint::black_box((&a, &b));
                if legacy_first {
                    current.push(elapsed.as_micros());
                } else {
                    legacy.push(elapsed.as_micros());
                }
            }
        }
        legacy.sort_unstable();
        current.sort_unstable();
        let (old, new) = (legacy[legacy.len() / 2], current[current.len() / 2]);
        let drop = (old as i128 - new as i128) as f64 / old as f64 * 100.0;
        eprintln!(
            "{w}x{h} legacy p50={old}us current p50={new}us drop={drop:+.1}% ({} samples each)",
            legacy.len()
        );
    }
}
