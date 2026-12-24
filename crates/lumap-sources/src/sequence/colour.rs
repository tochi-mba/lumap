//! Bringing a picture's own colours to sRGB, which is what lumap draws in.
//!
//! An iPhone saves its photos in Display P3, and Adobe RGB or `ProPhoto` files come out of photo
//! editors: the same three numbers mean a stronger colour there, so read as sRGB they look dull.
//! The file carries an ICC profile that says so. [`Correction::from_icc`] reads the common kind
//! (three colorants and a tone curve for each channel, "matrix" profiles) and
//! [`Correction::apply`] turns the pixels into sRGB. A colour sRGB cannot show is clipped to the
//! nearest it can.
//!
//! What is left exactly as it was: a picture with no profile, one whose profile is sRGB to
//! within [`NOTICED`] levels, one whose profile works another way (lookup tables, greyscale,
//! CMYK), and one whose profile is broken. A profile never stops a picture from opening.

/// A profile that moves no colour by more than this many of the 255 levels is taken for sRGB,
/// and its picture is left as it is, byte for byte.
pub(crate) const NOTICED: u8 = 2;

/// XYZ (seen under D50, as ICC profiles store it) to linear sRGB.
const D50_TO_SRGB: [[f64; 3]; 3] = [
    [3.133_856_1, -1.616_866_7, -0.490_614_6],
    [-0.978_768_4, 1.916_141_5, 0.033_454_0],
    [0.071_945_3, -0.228_991_4, 1.405_242_7],
];
/// How far (as a share) a profile's white may be from D50 before the profile is taken for broken.
const WHITE_SLACK: f64 = 0.1;
/// Steps of the table from linear light to sRGB levels: under a quarter of a level apart even
/// in the darkest colours, where the sRGB curve is steepest.
const ENCODE_STEPS: usize = 16_384;
/// The most points of a tone curve that are read; real ones have 4096 at most.
const MOST_CURVE_POINTS: usize = 65_536;

/// Turns a picture's pixels into sRGB.
#[derive(Debug, Clone)]
pub(crate) struct Correction {
    /// Each channel's 256 levels as linear light.
    linear: [Vec<f32>; 3],
    /// The picture's linear RGB to linear sRGB; each row adds up to one, so white stays white.
    matrix: [[f32; 3]; 3],
}

impl Correction {
    /// Reads an ICC profile; `None` when the picture is to be left as it is (see the module).
    pub(crate) fn from_icc(icc: &[u8]) -> Option<Self> {
        if icc.get(16..20)? != b"RGB " || icc.get(20..24)? != b"XYZ " {
            return None;
        }
        let (r, g, b) = (
            xyz(tag(icc, *b"rXYZ")?)?,
            xyz(tag(icc, *b"gXYZ")?)?,
            xyz(tag(icc, *b"bXYZ")?)?,
        );
        let mut matrix = [[0f32; 3]; 3];
        for (row, to) in matrix.iter_mut().zip(D50_TO_SRGB) {
            let of = |c: [f64; 3]| to[0] * c[0] + to[1] * c[1] + to[2] * c[2];
            let parts = [of(r), of(g), of(b)];
            let white: f64 = parts.iter().sum();
            if !white.is_finite() || (white - 1.0).abs() > WHITE_SLACK {
                return None;
            }
            *row = parts.map(|p| (p / white) as f32);
        }
        let linear = [
            curve(tag(icc, *b"rTRC")?)?,
            curve(tag(icc, *b"gTRC")?)?,
            curve(tag(icc, *b"bTRC")?)?,
        ];
        let found = Self { linear, matrix };
        found.is_noticed().then_some(found)
    }

    /// True when it moves some colour by more than [`NOTICED`] levels.
    fn is_noticed(&self) -> bool {
        const LEVELS: [u8; 7] = [0, 16, 48, 96, 144, 200, 255];
        let encode = encode_table();
        LEVELS.iter().any(|&r| {
            LEVELS.iter().any(|&g| {
                LEVELS.iter().any(|&b| {
                    self.pixel([r, g, b], &encode)
                        .iter()
                        .zip([r, g, b])
                        .any(|(to, from)| to.abs_diff(from) > NOTICED)
                })
            })
        })
    }

    fn pixel(&self, rgb: [u8; 3], encode: &[u8]) -> [u8; 3] {
        let l = [
            self.linear[0][usize::from(rgb[0])],
            self.linear[1][usize::from(rgb[1])],
            self.linear[2][usize::from(rgb[2])],
        ];
        self.matrix.map(|m| {
            let v = (m[0] * l[0] + m[1] * l[1] + m[2] * l[2]).clamp(0.0, 1.0);
            encode[(v * (ENCODE_STEPS - 1) as f32 + 0.5) as usize]
        })
    }

    /// Turns RGBA pixels into sRGB in place; transparency is left alone.
    pub(crate) fn apply(&self, rgba: &mut [u8]) {
        let encode = encode_table();
        // Neighbours are often the same colour (a sky, a wall): work each run out once.
        let mut last = ([0u8; 3], self.pixel([0; 3], &encode));
        for px in rgba.chunks_exact_mut(4) {
            let from = [px[0], px[1], px[2]];
            if from != last.0 {
                last = (from, self.pixel(from, &encode));
            }
            px[..3].copy_from_slice(&last.1);
        }
    }
}

/// Linear light in [`ENCODE_STEPS`] steps to an sRGB level.
fn encode_table() -> Vec<u8> {
    (0..ENCODE_STEPS)
        .map(|i| {
            let l = i as f64 / (ENCODE_STEPS - 1) as f64;
            let v = if l <= 0.003_130_8 {
                12.92 * l
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.055
            };
            (v * 255.0).round().clamp(0.0, 255.0) as u8
        })
        .collect()
}

fn be_u32(data: &[u8], at: usize) -> Option<usize> {
    let b = data.get(at..at.checked_add(4)?)?;
    usize::try_from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])).ok()
}

fn be_u16(data: &[u8], at: usize) -> Option<u16> {
    let b = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

/// A signed 15.16 fixed-point number.
fn fixed(data: &[u8], at: usize) -> Option<f64> {
    let b = data.get(at..at.checked_add(4)?)?;
    Some(f64::from(i32::from_be_bytes([b[0], b[1], b[2], b[3]])) / 65_536.0)
}

/// The data of the tag `name`, or `None` when the profile has none or it lies outside the file.
fn tag(icc: &[u8], name: [u8; 4]) -> Option<&[u8]> {
    let count = be_u32(icc, 128)?.min(256);
    for i in 0..count {
        let at = 132 + i * 12;
        if icc.get(at..at + 4)? == name {
            let from = be_u32(icc, at + 4)?;
            let size = be_u32(icc, at + 8)?;
            return icc.get(from..from.checked_add(size)?);
        }
    }
    None
}

/// The first colour of an `XYZ ` tag.
fn xyz(data: &[u8]) -> Option<[f64; 3]> {
    (data.get(..4)? == b"XYZ ").then_some(())?;
    Some([fixed(data, 8)?, fixed(data, 12)?, fixed(data, 16)?])
}

/// A tone curve (`curv` or `para`) as the linear light of each of the 256 levels.
fn curve(data: &[u8]) -> Option<Vec<f32>> {
    let shape: Box<dyn Fn(f64) -> f64> = match data.get(..4)? {
        b"curv" => match be_u32(data, 8)? {
            0 => Box::new(|x| x),
            1 => {
                let gamma = f64::from(be_u16(data, 12)?) / 256.0;
                Box::new(move |x| x.powf(gamma))
            }
            n if n <= MOST_CURVE_POINTS => {
                let points: Vec<f64> = data
                    .get(12..12 + n * 2)?
                    .chunks_exact(2)
                    .map(|b| f64::from(u16::from_be_bytes([b[0], b[1]])) / 65_535.0)
                    .collect();
                Box::new(move |x| between(&points, x))
            }
            _ => return None,
        },
        b"para" => parametric(data)?,
        _ => return None,
    };
    let levels: Vec<f32> = (0..=255u8)
        .map(|v| shape(f64::from(v) / 255.0) as f32)
        .collect();
    // A curve that is flat, falls or is not a number is a broken one.
    let sound = levels.iter().all(|v| v.is_finite())
        && levels.windows(2).all(|w| w[1] >= w[0] - 1e-4)
        && levels[255] - levels[0] > 0.5;
    sound.then(|| levels.iter().map(|v| v.clamp(0.0, 1.0)).collect())
}

/// The value of evenly spaced `points` at `x` (0 to 1), in a straight line between two of them.
fn between(points: &[f64], x: f64) -> f64 {
    let at = x * (points.len() - 1) as f64;
    let low = (at.floor() as usize).min(points.len() - 1);
    let high = (low + 1).min(points.len() - 1);
    points[low] + (points[high] - points[low]) * (at - low as f64)
}

/// The five shapes of a `para` curve (ICC.1:2022, 10.18).
fn parametric(data: &[u8]) -> Option<Box<dyn Fn(f64) -> f64>> {
    let p = |i: usize| fixed(data, 12 + i * 4);
    let g = p(0)?;
    Some(match be_u16(data, 8)? {
        0 => Box::new(move |x| x.powf(g)),
        1 => {
            let (a, b) = (p(1)?, p(2)?);
            Box::new(move |x| (a * x + b).max(0.0).powf(g))
        }
        2 => {
            let (a, b, c) = (p(1)?, p(2)?, p(3)?);
            Box::new(move |x| (a * x + b).max(0.0).powf(g) + c)
        }
        3 => {
            let (a, b, c, d) = (p(1)?, p(2)?, p(3)?, p(4)?);
            Box::new(move |x| {
                if x >= d {
                    (a * x + b).max(0.0).powf(g)
                } else {
                    c * x
                }
            })
        }
        4 => {
            let (a, b, c, d) = (p(1)?, p(2)?, p(3)?, p(4)?);
            let (e, f) = (p(5)?, p(6)?);
            Box::new(move |x| {
                if x >= d {
                    (a * x + b).max(0.0).powf(g) + e
                } else {
                    c * x + f
                }
            })
        }
        _ => return None,
    })
}
