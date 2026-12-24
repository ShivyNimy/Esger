//! The arithmetic everything else runs on: matrix multiplication and a few vector loops.
//!
//! The processor's widest instructions are chosen at run time, so one program is fast on new PCs
//! and still runs on old ones.

use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Plain,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(target_arch = "x86_64")]
    Avx512,
}

/// The best this processor has. ESGER2_CPU=avx2 or =plain holds it back, to see how older ones do.
pub fn level() -> Level {
    static LEVEL: OnceLock<Level> = OnceLock::new();
    *LEVEL.get_or_init(|| {
        let most = std::env::var("ESGER2_CPU").unwrap_or_default();
        #[cfg(target_arch = "x86_64")]
        if most != "plain" {
            if most != "avx2" && is_x86_feature_detected!("avx512f") {
                return Level::Avx512;
            }
            if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
                return Level::Avx2;
            }
        }
        Level::Plain
    })
}

/// A matrix somewhere in memory: `at(i, j) = p + i * row + j * col`.
#[derive(Clone, Copy)]
pub struct View {
    pub p: *const f32,
    pub row: usize,
    pub col: usize,
}

pub fn view(data: &[f32], row: usize) -> View {
    View { p: data.as_ptr(), row, col: 1 }
}

impl View {
    pub fn t(self) -> View {
        View { p: self.p, row: self.col, col: self.row }
    }
}

/// `c += a * b`, with a: n x k (any layout), b: k x m and c: n x m (rows contiguous).
///
/// # Safety
/// The three views must be readable (c writable) over those sizes, and c must not overlap a or b.
pub unsafe fn matmul(n: usize, k: usize, m: usize, a: View, b: View, c: *mut f32, c_row: usize) {
    debug_assert!(b.col == 1 || m <= 1);
    if n == 0 || k == 0 || m == 0 {
        return;
    }
    match level() {
        #[cfg(target_arch = "x86_64")]
        Level::Avx512 => x86::matmul512(n, k, m, a, b, c, c_row),
        #[cfg(target_arch = "x86_64")]
        Level::Avx2 => x86::matmul256(n, k, m, a, b, c, c_row),
        Level::Plain => matmul_plain(n, k, m, a, b, c, c_row),
    }
}

unsafe fn matmul_plain(n: usize, k: usize, m: usize, a: View, b: View, c: *mut f32, c_row: usize) {
    for i in 0..n {
        let out = std::slice::from_raw_parts_mut(c.add(i * c_row), m);
        for p in 0..k {
            let x = *a.p.add(i * a.row + p * a.col);
            let line = std::slice::from_raw_parts(b.p.add(p * b.row), m);
            for (o, y) in out.iter_mut().zip(line) {
                *o += x * y;
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::View;
    use std::arch::x86_64::*;

    // Both versions hold a block of c in registers while running down k. The last vector of a
    // block is masked, so widths that aren't a multiple of the vector need no separate loop.

    #[target_feature(enable = "avx512f")]
    #[inline]
    unsafe fn block512<const R: usize, const V: usize>(
        k: usize, a: *const f32, ar: usize, ac: usize, b: *const f32, br: usize, c: *mut f32, cr: usize, last: __mmask16,
    ) {
        let mut acc = [[_mm512_setzero_ps(); V]; R];
        for p in 0..k {
            let mut line = [_mm512_setzero_ps(); V];
            for (v, l) in line.iter_mut().enumerate() {
                let at = b.add(p * br + v * 16);
                *l = if v + 1 == V { _mm512_maskz_loadu_ps(last, at) } else { _mm512_loadu_ps(at) };
            }
            for (r, row) in acc.iter_mut().enumerate() {
                let x = _mm512_set1_ps(*a.add(r * ar + p * ac));
                for v in 0..V {
                    row[v] = _mm512_fmadd_ps(x, line[v], row[v]);
                }
            }
        }
        for (r, row) in acc.iter().enumerate() {
            for (v, sum) in row.iter().enumerate() {
                let at = c.add(r * cr + v * 16);
                let mask = if v + 1 == V { last } else { !0 };
                _mm512_mask_storeu_ps(at, mask, _mm512_add_ps(_mm512_maskz_loadu_ps(mask, at), *sum));
            }
        }
    }

    #[target_feature(enable = "avx512f")]
    pub unsafe fn matmul512(n: usize, k: usize, m: usize, a: View, b: View, c: *mut f32, cr: usize) {
        let mut j = 0;
        while j < m {
            let wide = (m - j).min(48);
            let vectors = wide.div_ceil(16);
            let tail = wide - (vectors - 1) * 16;
            let last = ((1u32 << tail) - 1) as __mmask16;
            let (bp, mut i) = (b.p.add(j), 0);
            while i < n {
                let (ap, cp) = (a.p.add(i * a.row), c.add(i * cr + j));
                macro_rules! go {
                    ($r:literal) => {{
                        match vectors {
                            1 => block512::<$r, 1>(k, ap, a.row, a.col, bp, b.row, cp, cr, last),
                            2 => block512::<$r, 2>(k, ap, a.row, a.col, bp, b.row, cp, cr, last),
                            _ => block512::<$r, 3>(k, ap, a.row, a.col, bp, b.row, cp, cr, last),
                        }
                        i += $r;
                    }};
                }
                match n - i {
                    8.. => go!(8),
                    4..=7 => go!(4),
                    2..=3 => go!(2),
                    _ => go!(1),
                }
            }
            j += wide;
        }
    }

    #[target_feature(enable = "avx2,fma")]
    #[inline]
    unsafe fn block256<const R: usize, const V: usize>(
        k: usize, a: *const f32, ar: usize, ac: usize, b: *const f32, br: usize, c: *mut f32, cr: usize, last: __m256i,
    ) {
        let mut acc = [[_mm256_setzero_ps(); V]; R];
        for p in 0..k {
            let mut line = [_mm256_setzero_ps(); V];
            for (v, l) in line.iter_mut().enumerate() {
                let at = b.add(p * br + v * 8);
                *l = if v + 1 == V { _mm256_maskload_ps(at, last) } else { _mm256_loadu_ps(at) };
            }
            for (r, row) in acc.iter_mut().enumerate() {
                let x = _mm256_set1_ps(*a.add(r * ar + p * ac));
                for v in 0..V {
                    row[v] = _mm256_fmadd_ps(x, line[v], row[v]);
                }
            }
        }
        for (r, row) in acc.iter().enumerate() {
            for (v, sum) in row.iter().enumerate() {
                let at = c.add(r * cr + v * 8);
                if v + 1 == V {
                    _mm256_maskstore_ps(at, last, _mm256_add_ps(_mm256_maskload_ps(at, last), *sum));
                } else {
                    _mm256_storeu_ps(at, _mm256_add_ps(_mm256_loadu_ps(at), *sum));
                }
            }
        }
    }

    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn matmul256(n: usize, k: usize, m: usize, a: View, b: View, c: *mut f32, cr: usize) {
        const MASKS: [i32; 16] = [-1, -1, -1, -1, -1, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut j = 0;
        while j < m {
            let wide = (m - j).min(16);
            let vectors = wide.div_ceil(8);
            let tail = wide - (vectors - 1) * 8;
            let last = _mm256_loadu_si256(MASKS.as_ptr().add(8 - tail) as *const __m256i);
            let (bp, mut i) = (b.p.add(j), 0);
            while i < n {
                let (ap, cp) = (a.p.add(i * a.row), c.add(i * cr + j));
                macro_rules! go {
                    ($r:literal) => {{
                        match vectors {
                            1 => block256::<$r, 1>(k, ap, a.row, a.col, bp, b.row, cp, cr, last),
                            _ => block256::<$r, 2>(k, ap, a.row, a.col, bp, b.row, cp, cr, last),
                        }
                        i += $r;
                    }};
                }
                match n - i {
                    6.. => go!(6),
                    4..=5 => go!(4),
                    2..=3 => go!(2),
                    _ => go!(1),
                }
            }
            j += wide;
        }
    }
}

/// Compiles a plain loop once per instruction set, and calls the best one.
macro_rules! widened {
    ($(#[$doc:meta])* pub fn $name:ident($($arg:ident: $type:ty),*) $(-> $out:ty)? $body:block) => {
        $(#[$doc])*
        #[inline]
        pub fn $name($($arg: $type),*) $(-> $out)? {
            #[inline(always)]
            fn plain($($arg: $type),*) $(-> $out)? $body
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2,fma")]
                unsafe fn avx2($($arg: $type),*) $(-> $out)? { plain($($arg),*) }
                #[target_feature(enable = "avx512f,avx2,fma")]
                unsafe fn avx512($($arg: $type),*) $(-> $out)? { plain($($arg),*) }
                // SAFETY: level() checked that the processor has these instructions.
                match level() {
                    Level::Avx512 => return unsafe { avx512($($arg),*) },
                    Level::Avx2 => return unsafe { avx2($($arg),*) },
                    Level::Plain => {}
                }
            }
            plain($($arg),*)
        }
    };
}

/// e^x for x <= 0, good to about one part in a million. No branches, so whole vectors go through at once.
#[inline(always)]
fn exp_negative(x: f32) -> f32 {
    let t = x.max(-86.0) * std::f32::consts::LOG2_E;
    // SAFETY: t is between -125 and 0.
    let whole = unsafe { t.to_int_unchecked::<i32>() } - 1;
    let f = t - whole as f32; // 0 < f <= 1
    let p = 1.0
        + f * (0.693_153_1 + f * (0.240_153_62 + f * (0.055_826_318 + f * (0.008_989_34 + f * 0.001_877_576_7))));
    p * f32::from_bits(((whole + 127) << 23) as u32)
}

widened! {
    /// Turns scores into chances that add up to 1.
    pub fn softmax(x: &mut [f32]) {
        let mut top = f32::NEG_INFINITY;
        for v in x.iter() { top = if *v > top { *v } else { top }; }
        for v in x.iter_mut() { *v = exp_negative(*v - top); }
        let mut lanes = [0f32; 16];
        let mut chunks = x.chunks_exact(16);
        for c in &mut chunks { for (l, v) in lanes.iter_mut().zip(c) { *l += v; } }
        let mut sum: f32 = lanes.iter().sum();
        for v in chunks.remainder() { sum += v; }
        let scale = 1.0 / sum;
        for v in x.iter_mut() { *v *= scale; }
    }
}

widened! {
    /// The two halves of a pair of words' numbers, each multiplied and added up.
    pub fn halves(a: &[i8], b: &[i8]) -> [i32; 2] {
        let sum = |a: &[i8], b: &[i8]| a.iter().zip(b).map(|(a, b)| (*a as i16 * *b as i16) as i32).sum::<i32>();
        let half = a.len() / 2;
        [sum(&a[..half], &b[..half]), sum(&a[half..], &b[half..])]
    }
}

widened! {
    pub fn dot(a: &[f32], b: &[f32]) -> f32 {
        let mut lanes = [0f32; 16];
        let (mut x, mut y) = (a.chunks_exact(16), b.chunks_exact(16));
        for (p, q) in (&mut x).zip(&mut y) { for i in 0..16 { lanes[i] += p[i] * q[i]; } }
        let mut sum: f32 = lanes.iter().sum();
        for (p, q) in x.remainder().iter().zip(y.remainder()) { sum += p * q; }
        sum
    }
}

widened! {
    /// y += s * x
    pub fn axpy(s: f32, x: &[f32], y: &mut [f32]) {
        for (b, a) in y.iter_mut().zip(x) { *b += s * a; }
    }
}

widened! {
    /// The activation, x * clamp(x / 6 + 1/2, 0, 1): shaped like GELU, but only a few instructions.
    pub fn hard_swish(x: &[f32], y: &mut [f32]) {
        for (b, a) in y.iter_mut().zip(x) { *b = a * (a * (1.0 / 6.0) + 0.5).clamp(0.0, 1.0); }
    }
}

widened! {
    /// dx += dy * hard_swish'(x)
    pub fn hard_swish_back(x: &[f32], dy: &[f32], dx: &mut [f32]) {
        for ((d, a), g) in dx.iter_mut().zip(x).zip(dy) {
            let slope = if *a <= -3.0 { 0.0 } else if *a >= 3.0 { 1.0 } else { a * (1.0 / 3.0) + 0.5 };
            *d += g * slope;
        }
    }
}

widened! {
    /// One row of RMSNorm: y = gain * x / rms(x)
    pub fn norm_row(x: &[f32], gain: &[f32], y: &mut [f32]) {
        let s = 1.0 / (dot(x, x) / x.len() as f32 + 1e-5).sqrt();
        for ((b, a), g) in y.iter_mut().zip(x).zip(gain) { *b = a * g * s; }
    }
}

/// How the optimiser moves the weights this step.
#[derive(Clone, Copy)]
pub struct Adam {
    pub rate: f32,
    pub decay: f32,
    pub fix1: f32,
    pub fix2: f32,
    pub average: f32,
}

widened! {
    /// AdamW over a run of weights, also keeping their running average.
    pub fn adam(o: Adam, w: &mut [f32], g: &[f32], m: &mut [f32], v: &mut [f32], ema: &mut [f32]) {
        let n = w.len();
        let (g, m, v, ema) = (&g[..n], &mut m[..n], &mut v[..n], &mut ema[..n]);
        for i in 0..n {
            m[i] = 0.9 * m[i] + 0.1 * g[i];
            v[i] = 0.99 * v[i] + 0.01 * g[i] * g[i];
            w[i] -= o.rate * (m[i] * o.fix1 / ((v[i] * o.fix2).sqrt() + 1e-8) + o.decay * w[i]);
            ema[i] += (1.0 - o.average) * (w[i] - ema[i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matmul_matches_the_plain_loop_for_every_shape() {
        let mut seed = 1u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as f32 / 65536.0 - 0.5
        };
        for (n, k, m) in [(1, 1, 1), (3, 5, 7), (8, 16, 48), (13, 9, 33), (7, 40, 65), (9, 128, 100)] {
            let a: Vec<f32> = (0..n * k).map(|_| next()).collect();
            let b: Vec<f32> = (0..k * m).map(|_| next()).collect();
            let mut flipped = vec![0.0; n * k];
            for i in 0..n {
                for j in 0..k {
                    flipped[j * n + i] = a[i * k + j];
                }
            }
            let (mut want, mut got, mut got_t) = (vec![1.0; n * m], vec![1.0; n * m], vec![1.0; n * m]);
            unsafe {
                matmul_plain(n, k, m, view(&a, k), view(&b, m), want.as_mut_ptr(), m);
                matmul(n, k, m, view(&a, k), view(&b, m), got.as_mut_ptr(), m);
                matmul(n, k, m, view(&flipped, n).t(), view(&b, m), got_t.as_mut_ptr(), m);
            }
            for i in 0..n * m {
                assert!((want[i] - got[i]).abs() < 1e-4 && (want[i] - got_t[i]).abs() < 1e-4, "{n} {k} {m} at {i}");
            }
        }
    }

    #[test]
    fn exp_is_close_enough() {
        for i in 0..2000 {
            let x = -(i as f32) * 0.02;
            assert!((exp_negative(x) - x.exp()).abs() <= 1e-5 * x.exp().max(1e-3), "{x}");
        }
        assert!(exp_negative(-1e9) < 1e-30);
    }
}
