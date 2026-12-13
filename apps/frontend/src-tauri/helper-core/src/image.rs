//! Image helpers for the chat OCR pipeline (BGRA8, top-down rows).

/// A BGRA8 image.
#[derive(Clone, Debug, Default)]
pub struct Bgra {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Bgra {
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> Self {
        Self { width, height, data }
    }

    #[inline]
    fn px(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }

    /// Crop a sub-rectangle (clamped to the image).
    /// Paint a rectangle black (clipped to the image). Returns the number of pixels painted.
    pub fn blank(&mut self, x: i64, y: i64, w: i64, h: i64) -> usize {
        let x0 = x.clamp(0, self.width as i64) as usize;
        let y0 = y.clamp(0, self.height as i64) as usize;
        let x1 = (x + w).clamp(0, self.width as i64) as usize;
        let y1 = (y + h).clamp(0, self.height as i64) as usize;
        if x1 <= x0 || y1 <= y0 {
            return 0;
        }
        for row in y0..y1 {
            let s = (row * self.width + x0) * 4;
            for px in self.data[s..s + (x1 - x0) * 4].chunks_exact_mut(4) {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
            }
        }
        (x1 - x0) * (y1 - y0)
    }

    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Bgra {
        let x = x.min(self.width);
        let y = y.min(self.height);
        let w = w.min(self.width - x);
        let h = h.min(self.height - y);
        let mut data = Vec::with_capacity(w * h * 4);
        for row in y..y + h {
            let s = (row * self.width + x) * 4;
            data.extend_from_slice(&self.data[s..s + w * 4]);
        }
        Bgra::new(w, h, data)
    }

    /// Nearest-neighbour downscale so the longest side is at most `max_side`.
    pub fn downscale(&self, max_side: usize) -> Bgra {
        let longest = self.width.max(self.height);
        if longest <= max_side || longest == 0 {
            return self.clone();
        }
        let f = max_side as f64 / longest as f64;
        let w = ((self.width as f64 * f) as usize).max(1);
        let h = ((self.height as f64 * f) as usize).max(1);
        let mut data = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let sy = (y as f64 / f) as usize;
            for x in 0..w {
                let sx = (x as f64 / f) as usize;
                data.extend_from_slice(&self.px(sx.min(self.width - 1), sy.min(self.height - 1)));
            }
        }
        Bgra::new(w, h, data)
    }

    /// Convert to RGBA (for PNG encoding).
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = self.data.clone();
        for p in out.chunks_exact_mut(4) {
            p.swap(0, 2);
            p[3] = 255;
        }
        out
    }

    /// Mean brightness, used to detect black (failed) captures.
    pub fn mean_luma(&self) -> f64 {
        if self.data.is_empty() {
            return 0.0;
        }
        let mut sum = 0u64;
        let mut n = 0u64;
        for p in self.data.chunks_exact(4).step_by(7) {
            sum += p[0].max(p[1]).max(p[2]) as u64;
            n += 1;
        }
        sum as f64 / n.max(1) as f64
    }
}

/// Small grayscale thumbnail used to decide whether the chat area changed.
pub fn fingerprint(img: &Bgra) -> Vec<u8> {
    const W: usize = 48;
    const H: usize = 32;
    let mut out = vec![0u8; W * H];
    if img.width == 0 || img.height == 0 {
        return out;
    }
    for y in 0..H {
        for x in 0..W {
            let sx = x * img.width / W;
            let sy = y * img.height / H;
            let p = img.px(sx, sy);
            out[y * W + x] = p[0].max(p[1]).max(p[2]);
        }
    }
    out
}

/// Mean absolute difference between two fingerprints (0..255).
pub fn fingerprint_diff(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 255.0;
    }
    a.iter().zip(b).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as u64).sum::<u64>() as f64
        / a.len() as f64
}

/// Prepare a chat crop for Windows OCR: take the brightest channel (so red enemy
/// names become as bright as white text), stretch contrast, invert to dark-on-light
/// and upscale. Returns a BGRA image (gray replicated).
pub fn preprocess_for_ocr(img: &Bgra, scale: f64) -> Bgra {
    let scale = scale.clamp(1.0, 4.0);
    let w = ((img.width as f64) * scale).round().max(1.0) as usize;
    let h = ((img.height as f64) * scale).round().max(1.0) as usize;
    // grayscale with contrast stretch
    let lo = 70.0;
    let hi = 230.0;
    let gray: Vec<u8> = img
        .data
        .chunks_exact(4)
        .map(|p| {
            let v = p[0].max(p[1]).max(p[2]) as f64;
            let s = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            255 - (s * 255.0) as u8
        })
        .collect();
    let mut data = vec![0u8; w * h * 4];
    let (sw, sh) = (img.width, img.height);
    for y in 0..h {
        let fy = ((y as f64 + 0.5) / scale - 0.5).clamp(0.0, (sh - 1) as f64);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let ty = fy - y0 as f64;
        for x in 0..w {
            let fx = ((x as f64 + 0.5) / scale - 0.5).clamp(0.0, (sw - 1) as f64);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let tx = fx - x0 as f64;
            let g = |xx: usize, yy: usize| gray[yy * sw + xx] as f64;
            let v = g(x0, y0) * (1.0 - tx) * (1.0 - ty)
                + g(x1, y0) * tx * (1.0 - ty)
                + g(x0, y1) * (1.0 - tx) * ty
                + g(x1, y1) * tx * ty;
            let v = v.round().clamp(0.0, 255.0) as u8;
            let i = (y * w + x) * 4;
            data[i] = v;
            data[i + 1] = v;
            data[i + 2] = v;
            data[i + 3] = 255;
        }
    }
    Bgra::new(w, h, data)
}

#[cfg(test)]
mod tests {

    #[test]
    fn blank_is_clipped() {
        let mut img = Bgra::new(4, 3, vec![255; 4 * 3 * 4]);
        // a window that starts left of / above the image and overlaps a 2x2 corner
        assert_eq!(img.blank(-5, -5, 7, 7), 4);
        assert_eq!(&img.data[0..4], &[0, 0, 0, 255]);
        assert_eq!(&img.data[8..12], &[255, 255, 255, 255]);
        assert_eq!(img.blank(10, 10, 5, 5), 0);
    }

    use super::*;

    #[test]
    fn preprocess_dims_and_inversion() {
        // 2x1: black pixel, bright red pixel
        let img = Bgra::new(2, 1, vec![0, 0, 0, 255, 0, 0, 250, 255]);
        let out = preprocess_for_ocr(&img, 2.0);
        assert_eq!((out.width, out.height), (4, 2));
        assert_eq!(out.data[0], 255); // background -> white
        assert_eq!(out.data[3 * 4], 0); // red text -> black
    }

    #[test]
    fn fingerprint_detects_change() {
        let a = Bgra::new(4, 4, vec![10; 64]);
        let b = Bgra::new(4, 4, vec![200; 64]);
        assert!(fingerprint_diff(&fingerprint(&a), &fingerprint(&a)) < 0.01);
        assert!(fingerprint_diff(&fingerprint(&a), &fingerprint(&b)) > 100.0);
    }
}
