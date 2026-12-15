//! Listen's sound fingerprint for Shazam, made on the phone from 16 kHz mono sound, in our own code from the published
//! method (Wang 2003, "An Industrial-Strength Audio Search Algorithm": the strongest points of a spectrogram, kept as
//! time and frequency) and the signature format Shazam reads (a header, then the peaks of four frequency bands).
//! Only this goes to Shazam, never the recording.

use base64::Engine;

/// The window, in samples.
pub const N: usize = 2048;
/// The step between windows.
pub const HOP: usize = 128;
const BINS: usize = N / 2 + 1;

/// One peak: the window it's in, its loudness (log scale, 16 bits) and its frequency (in 1/64 of a bin).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peak {
    /// The window's number.
    pub pass: u32,
    /// Loudness.
    pub magnitude: u16,
    /// Frequency, in 1/64 bins.
    pub bin: u16,
}

/// A fingerprint: the sound's rate and length, and the peaks of each of the four bands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Signature {
    /// Samples a second.
    pub rate: u32,
    /// How many samples.
    pub samples: u32,
    /// 250–520 Hz, 520–1450 Hz, 1450–3500 Hz, 3500–5500 Hz.
    pub bands: [Vec<Peak>; 4],
}

/// An in-place radix-2 FFT (forward, not scaled).
pub fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len().min(im.len());
    if n < 2 || !n.is_power_of_two() {
        return;
    }
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        let half = len / 2;
        let mut start = 0;
        while start < n {
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for k in 0..half {
                let (a, b) = (start + k, start + k + half);
                let (br, bi) = (
                    re.get(b).copied().unwrap_or(0.0),
                    im.get(b).copied().unwrap_or(0.0),
                );
                let vr = br * cr - bi * ci;
                let vi = br * ci + bi * cr;
                let (ar, ai) = (
                    re.get(a).copied().unwrap_or(0.0),
                    im.get(a).copied().unwrap_or(0.0),
                );
                if let (Some(x), Some(y)) = (re.get_mut(a), Some(ar + vr)) {
                    *x = y;
                }
                if let Some(x) = im.get_mut(a) {
                    *x = ai + vi;
                }
                if let Some(x) = re.get_mut(b) {
                    *x = ar - vr;
                }
                if let Some(x) = im.get_mut(b) {
                    *x = ai - vi;
                }
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            start += len;
        }
        len <<= 1;
    }
}

/// The power spectrum of every window (Hann), one row a step.
fn spectrogram(pcm: &[i16]) -> Vec<Vec<f32>> {
    let window: Vec<f64> = (0..N)
        .map(|i| 0.5 * (1.0 - (2.0 * std::f64::consts::PI * (i + 1) as f64 / (N + 1) as f64).cos()))
        .collect();
    let mut rows = Vec::new();
    let mut end = HOP;
    while end <= pcm.len() {
        let mut re = vec![0.0f64; N];
        let mut im = vec![0.0f64; N];
        // the last N samples up to `end` (zeros before the start)
        for (k, (r, w)) in re.iter_mut().zip(window.iter()).enumerate() {
            let at = end as i64 - N as i64 + k as i64;
            let s = if at >= 0 {
                pcm.get(at as usize).copied().unwrap_or(0)
            } else {
                0
            };
            *r = f64::from(s) * w;
        }
        fft(&mut re, &mut im);
        let row: Vec<f32> = (0..BINS)
            .map(|k| {
                let p = (re.get(k).copied().unwrap_or(0.0).powi(2)
                    + im.get(k).copied().unwrap_or(0.0).powi(2))
                    / f64::from(1u32 << 17);
                (p as f32).max(1e-10)
            })
            .collect();
        rows.push(row);
        end += HOP;
    }
    rows
}

fn mag(v: f32) -> f32 {
    (v.ln()).max(1.0 / 64.0) * 1477.3 + 6144.0
}

fn band_of(hz: f32) -> Option<usize> {
    match hz as i32 {
        250..=519 => Some(0),
        520..=1449 => Some(1),
        1450..=3499 => Some(2),
        3500..=5500 => Some(3),
        _ => None,
    }
}

/// Makes the fingerprint of 16 kHz mono sound.
pub fn generate(pcm: &[i16]) -> Signature {
    let spec = spectrogram(pcm);
    let mut sig = Signature {
        rate: 16_000,
        samples: pcm.len() as u32,
        bands: Default::default(),
    };
    let at = |t: usize, b: usize| spec.get(t).and_then(|r| r.get(b)).copied().unwrap_or(0.0);
    // a point is a peak when it's the loudest around it: across nearby frequencies in its own window, and the same
    // frequency a few windows either side (the published method's "local maximum in a region")
    for t in 0..spec.len() {
        for b in 12..BINS.saturating_sub(12) {
            let v = at(t, b);
            if v < 1.0 / 64.0 {
                continue;
            }
            let louder_near = (1..=10).any(|d| at(t, b - d) >= v || at(t, b + d) >= v);
            if louder_near {
                continue;
            }
            let louder_around = (1..=6).any(|d| {
                // the first window of a steady note counts, the ones after it don't
                (t >= d && (at(t - d, b) >= v || at(t - d, b - 1) >= v || at(t - d, b + 1) >= v))
                    || (at(t + d, b) > v || at(t + d, b - 1) > v || at(t + d, b + 1) > v)
            });
            if louder_around {
                continue;
            }
            let (peak, before, after) = (mag(v), mag(at(t, b - 1)), mag(at(t, b + 1)));
            let curve = peak * 2.0 - before - after;
            if curve <= 0.0 {
                continue;
            }
            // where between bins the true peak is (a parabola through three points), in 1/64 of a bin
            let shift = (after - before) * 32.0 / curve;
            let corrected = ((b as i64) * 64 + shift as i64) as u16;
            let hz = f32::from(corrected) * (16_000.0 / 2.0 / 1024.0 / 64.0);
            if let Some(band) = band_of(hz) {
                if let Some(list) = sig.bands.get_mut(band) {
                    list.push(Peak {
                        pass: t as u32,
                        magnitude: peak as u32 as u16,
                        bin: corrected,
                    });
                }
            }
        }
    }
    sig
}

fn u32le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// The signature in Shazam's binary format.
pub fn encode(sig: &Signature) -> Vec<u8> {
    let rate_id: u32 = match sig.rate {
        8000 => 1,
        11025 => 2,
        16000 => 3,
        32000 => 4,
        44100 => 5,
        48000 => 6,
        _ => 3,
    };
    let mut b = Vec::new();
    u32le(&mut b, 0xcafe_2580);
    u32le(&mut b, 0); // the CRC, below
    u32le(&mut b, 0); // the size after the header, below
    u32le(&mut b, 0x9411_9c00);
    for _ in 0..3 {
        u32le(&mut b, 0);
    }
    u32le(&mut b, rate_id << 27);
    u32le(&mut b, 0);
    u32le(&mut b, 0);
    u32le(&mut b, sig.samples + (sig.rate as f32 * 0.24) as u32);
    u32le(&mut b, (15 << 19) + 0x40000);
    u32le(&mut b, 0x4000_0000);
    u32le(&mut b, 0); // the size again, below
    for (band, peaks) in sig.bands.iter().enumerate() {
        if peaks.is_empty() {
            continue;
        }
        let mut pb = Vec::new();
        let mut pass = 0u32;
        for p in peaks {
            if p.pass - pass >= 255 {
                pb.push(0xff);
                u32le(&mut pb, p.pass);
                pass = p.pass;
            }
            pb.push((p.pass - pass) as u8);
            pb.extend_from_slice(&p.magnitude.to_le_bytes());
            pb.extend_from_slice(&p.bin.to_le_bytes());
            pass = p.pass;
        }
        u32le(&mut b, 0x6003_0040 + band as u32);
        u32le(&mut b, pb.len() as u32);
        b.extend_from_slice(&pb);
        b.resize(b.len() + (4 - pb.len() % 4) % 4, 0);
    }
    let size = (b.len() - 48) as u32;
    let put = |b: &mut Vec<u8>, at: usize, v: u32| {
        if let Some(s) = b.get_mut(at..at + 4) {
            s.copy_from_slice(&v.to_le_bytes());
        }
    };
    put(&mut b, 8, size);
    put(&mut b, 52, size);
    let crc = crc32fast::hash(b.get(8..).unwrap_or(&[]));
    put(&mut b, 4, crc);
    b
}

/// The `data:` address Shazam's request carries.
pub fn uri(pcm: &[i16]) -> String {
    format!(
        "data:audio/vnd.shazam.sig;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(encode(&generate(pcm)))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_tone() {
        let n = 2048;
        let mut re: Vec<f64> = (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * 64.0 * i as f64 / n as f64).cos())
            .collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        let peak = (0..n / 2)
            .max_by(|a, b| {
                (re[*a].powi(2) + im[*a].powi(2)).total_cmp(&(re[*b].powi(2) + im[*b].powi(2)))
            })
            .unwrap();
        assert_eq!(peak, 64);
    }

    #[test]
    fn a_tone_lands_in_its_band() {
        // a 1 kHz tone, two seconds: its peaks are in the 520–1450 Hz band, at about 1 kHz
        let pcm: Vec<i16> = (0..32_000)
            .map(|i| {
                ((2.0 * std::f64::consts::PI * 1000.0 * i as f64 / 16_000.0).sin() * 8000.0) as i16
            })
            .collect();
        let sig = generate(&pcm);
        assert!(sig.bands[0].is_empty() && sig.bands[2].is_empty());
        assert!(!sig.bands[1].is_empty());
        let hz = f32::from(sig.bands[1][0].bin) * (16_000.0 / 2.0 / 1024.0 / 64.0);
        assert!((hz - 1000.0).abs() < 10.0, "{hz}");
    }

    #[test]
    fn the_format() {
        let pcm: Vec<i16> = (0..32_000)
            .map(|i| ((i * 7919) % 20000) as i16 - 10000)
            .collect();
        let b = encode(&generate(&pcm));
        assert_eq!(&b[0..4], &0xcafe_2580u32.to_le_bytes());
        assert_eq!(b.len() % 4, 0);
        let size = u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as usize;
        assert_eq!(size, b.len() - 48);
        assert_eq!(
            u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            crc32fast::hash(&b[8..])
        );
        assert!(uri(&pcm).starts_with("data:audio/vnd.shazam.sig;base64,gCX+"));
    }
}
