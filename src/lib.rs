//! Offline Dubai Makani <-> WGS 84 coordinate converter (UTM Zone 40R / MGRS).
//!
//! Zero external dependencies. Implements the Krueger Transverse Mercator series
//! to order `n^3` on WGS 84 (error < 1 mm inside zone 40R), including Dubai
//! mainland and Hatta enclave polygon disambiguation (~100 km square overlap).
//!
//! The JavaScript and Python library with the shared test vectors is
//! <https://github.com/taza-ae/makani>.
//!
//! Source: Taza (<https://taza.ae>), makani-rs. MIT licence.

use std::error::Error;
use std::fmt;

const A_AXIS: f64 = 6_378_137.0;
const F: f64 = 1.0 / 298.257_223_563;
const N: f64 = F / (2.0 - F);
const K0: f64 = 0.9996;
const FALSE_EASTING: f64 = 500_000.0;
const LON0: f64 = 57.0 * std::f64::consts::PI / 180.0;

const COL_LETTERS: &[u8] = b"ABCDEFGH";
const ROW_LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUV";
const ROW_OFFSET: usize = 5;

/// Coarse polygon `(lon, lat)` covering mainland Dubai for 100 km square disambiguation.
pub const DUBAI_REGION: &[(f64, f64)] = &[
    (54.76, 25.14),
    (54.84, 24.94),
    (54.88, 24.90),
    (55.20, 24.65),
    (55.335, 24.61),
    (55.53, 24.64),
    (55.75, 24.75),
    (55.64, 25.22),
    (55.26, 25.40),
    (55.20, 25.40),
    (54.89, 25.26),
];

/// Coarse polygon `(lon, lat)` covering the Hatta enclave for 100 km square disambiguation.
pub const HATTA_REGION: &[(f64, f64)] = &[
    (56.05, 24.88),
    (56.07, 24.73),
    (56.115, 24.725),
    (56.215, 24.78),
    (56.22, 24.86),
];

/// Errors returned by Makani encoding, decoding, and parsing functions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MakaniError {
    /// Input does not represent a valid 10-digit Makani number.
    InvalidFormat,
    /// Coordinates lie outside the valid WGS 84 / UTM grid zone 40R bounds.
    OutOfZone,
    /// No 100 km square reading of this 10-digit code falls inside Dubai or Hatta.
    OutsideDubai,
    /// Input is not a valid 1 m MGRS reference in grid zone 40R.
    InvalidMgrs,
}

impl fmt::Display for MakaniError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MakaniError::InvalidFormat => {
                write!(f, "a Makani number has exactly 10 digits, e.g. \"26036 71492\"")
            }
            MakaniError::OutOfZone => {
                write!(f, "point is outside grid zone 40R (54-60 E, 24-32 N)")
            }
            MakaniError::OutsideDubai => {
                write!(f, "no reading of this Makani number falls inside Dubai")
            }
            MakaniError::InvalidMgrs => {
                write!(
                    f,
                    "expected a 1 m MGRS reference in zone 40R, e.g. \"40R CN 26036 71492\""
                )
            }
        }
    }
}

impl Error for MakaniError {}

/// One 100 km grid square interpretation of a 10-digit Makani number.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub lat: f64,
    pub lon: f64,
    pub square: String,
    pub mgrs: String,
    pub easting: u64,
    pub northing: u64,
    pub region: Option<&'static str>,
}

/// Decoded Dubai Makani result, including all valid readings when Hatta collides with inland CN.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedMakani {
    pub lat: f64,
    pub lon: f64,
    pub square: String,
    pub mgrs: String,
    pub easting: u64,
    pub northing: u64,
    pub region: &'static str,
    pub ambiguous: bool,
    pub candidates: Vec<Candidate>,
}

/// Result returned by [`from_mgrs`].
#[derive(Debug, Clone, PartialEq)]
pub struct MgrsLocation {
    pub lat: f64,
    pub lon: f64,
    pub makani: String,
}

fn constants() -> (f64, f64, [f64; 3], [f64; 3], [f64; 3]) {
    let e = (F * (2.0 - F)).sqrt();
    let n2 = N * N;
    let n3 = n2 * N;
    let a = (A_AXIS / (1.0 + N)) * (1.0 + n2 / 4.0 + (n2 * n2) / 64.0);
    let alpha = [
        N / 2.0 - (2.0 * n2) / 3.0 + (5.0 * n3) / 16.0,
        (13.0 * n2) / 48.0 - (3.0 * n3) / 5.0,
        (61.0 * n3) / 240.0,
    ];
    let beta = [
        N / 2.0 - (2.0 * n2) / 3.0 + (37.0 * n3) / 96.0,
        n2 / 48.0 + n3 / 15.0,
        (17.0 * n3) / 480.0,
    ];
    let delta = [
        2.0 * N - (2.0 * n2) / 3.0 - 2.0 * n3,
        (7.0 * n2) / 3.0 - (8.0 * n3) / 5.0,
        (56.0 * n3) / 15.0,
    ];
    (e, a, alpha, beta, delta)
}

fn round7(x: f64) -> f64 {
    (x * 1e7).round() / 1e7
}

/// Convert WGS 84 degrees `(lat, lon)` to UTM Zone 40N `(easting, northing)` in metres.
pub fn to_utm(lat: f64, lon: f64) -> Result<(f64, f64), MakaniError> {
    if !(-80.0..=84.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err(MakaniError::OutOfZone);
    }
    let (e, a, alpha, _, _) = constants();
    let phi = lat.to_radians();
    let lam = lon.to_radians() - LON0;
    let s = phi.sin();
    let t = (s.atanh() - e * (e * s).atanh()).sinh();
    let xi_p = t.atan2(lam.cos());
    let eta_p = (lam.sin() / (1.0 + t * t).sqrt()).atanh();
    let mut xi = xi_p;
    let mut eta = eta_p;
    for (i, &ak) in alpha.iter().enumerate() {
        let j = (i + 1) as f64;
        xi += ak * (2.0 * j * xi_p).sin() * (2.0 * j * eta_p).cosh();
        eta += ak * (2.0 * j * xi_p).cos() * (2.0 * j * eta_p).sinh();
    }
    Ok((FALSE_EASTING + K0 * a * eta, K0 * a * xi))
}

/// Convert UTM Zone 40N `(easting, northing)` in metres to WGS 84 `(lat, lon)` degrees.
pub fn from_utm(easting: f64, northing: f64) -> (f64, f64) {
    let (_, a, _, beta, delta) = constants();
    let xi = northing / (K0 * a);
    let eta = (easting - FALSE_EASTING) / (K0 * a);
    let mut xi_p = xi;
    let mut eta_p = eta;
    for (i, &bk) in beta.iter().enumerate() {
        let j = (i + 1) as f64;
        xi_p -= bk * (2.0 * j * xi).sin() * (2.0 * j * eta).cosh();
        eta_p -= bk * (2.0 * j * xi).cos() * (2.0 * j * eta).sinh();
    }
    let chi = (xi_p.sin() / eta_p.cosh()).asin();
    let mut phi = chi;
    for (i, &dk) in delta.iter().enumerate() {
        phi += dk * (2.0 * (i + 1) as f64 * chi).sin();
    }
    let lam = eta_p.sinh().atan2(xi_p.cos());
    (phi.to_degrees(), (lam + LON0).to_degrees())
}

fn square(easting: u64, northing: u64) -> String {
    let col = (easting / 100_000) as usize;
    let row = (northing / 100_000) as usize;
    let c = COL_LETTERS[col - 1] as char;
    let r = ROW_LETTERS[(row + ROW_OFFSET) % 20] as char;
    format!("{c}{r}")
}

fn inside(poly: &[(f64, f64)], lon: f64, lat: f64) -> bool {
    let mut hit = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > lat) != (yj > lat) && lon < (xj - xi) * (lat - yi) / (yj - yi) + xi {
            hit = !hit;
        }
        j = i;
    }
    hit
}

/// Returns `true` if `(lat, lon)` lies inside the coarse Dubai mainland or Hatta decode polygon.
pub fn in_dubai(lat: f64, lon: f64) -> bool {
    inside(DUBAI_REGION, lon, lat) || inside(HATTA_REGION, lon, lat)
}

fn region(lat: f64, lon: f64) -> Option<&'static str> {
    if inside(DUBAI_REGION, lon, lat) {
        Some("dubai")
    } else if inside(HATTA_REGION, lon, lat) {
        Some("hatta")
    } else {
        None
    }
}

/// Replace Eastern Arabic (`٠-٩`) and Persian (`۰-۹`) digits with ASCII `0-9`.
pub fn western_digits(input: &str) -> String {
    input
        .chars()
        .map(|ch| match ch {
            '٠'..='٩' => char::from_u32('0' as u32 + (ch as u32 - '٠' as u32)).unwrap(),
            '۰'..='۹' => char::from_u32('0' as u32 + (ch as u32 - '۰' as u32)).unwrap(),
            _ => ch,
        })
        .collect()
}

/// `s` without `prefix` when `s` starts with it, ignoring ASCII case. Never cuts inside a character.
fn strip_ascii_prefix<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    match s.get(..prefix.len()) {
        Some(head) if head.eq_ignore_ascii_case(prefix) => Some(&s[prefix.len()..]),
        _ => None,
    }
}

fn strip_makani_prefix(s: &str) -> &str {
    let rest = if let Some(after) = strip_ascii_prefix(s, "makani") {
        after
    } else if let Some(after) = s.strip_prefix("مكاني") {
        after
    } else {
        return s;
    };

    let rest = rest.trim_start();
    let rest = if let Some(after) = strip_ascii_prefix(rest, "number") {
        after
    } else if let Some(after) = strip_ascii_prefix(rest, "no.") {
        after
    } else if let Some(after) = strip_ascii_prefix(rest, "no") {
        after
    } else if let Some(after) = rest.strip_prefix("رقم") {
        after
    } else {
        rest
    };

    let rest = rest.trim_start();
    let rest = rest.strip_prefix(':').unwrap_or(rest);
    rest.trim_start()
}

fn is_separator(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '\u{00A0}' | '\u{200F}' | '\u{200E}' | '-' | '_' | '.' | ',' | '/'
        )
}

/// Parse any accepted Makani spelling into `(easting_5digits, northing_5digits)`.
pub fn parse_makani(input: &str) -> Result<(u32, u32), MakaniError> {
    let normalized = western_digits(input);
    let trimmed = strip_makani_prefix(normalized.trim());
    let cleaned: String = trimmed.chars().filter(|&c| !is_separator(c)).collect();
    if cleaned.len() != 10 || !cleaned.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MakaniError::InvalidFormat);
    }
    let ed = cleaned[..5]
        .parse::<u32>()
        .map_err(|_| MakaniError::InvalidFormat)?;
    let nd = cleaned[5..]
        .parse::<u32>()
        .map_err(|_| MakaniError::InvalidFormat)?;
    Ok((ed, nd))
}

/// Normalise any accepted Makani spelling into the official `"EEEEE NNNNN"` form.
pub fn format_makani(input: &str) -> Result<String, MakaniError> {
    let (ed, nd) = parse_makani(input)?;
    Ok(format!("{ed:05} {nd:05}"))
}

fn round_metres(lat: f64, lon: f64) -> Result<(u64, u64), MakaniError> {
    if !(54.0..60.0).contains(&lon) || !(24.0..32.0).contains(&lat) {
        return Err(MakaniError::OutOfZone);
    }
    let (e, n) = to_utm(lat, lon)?;
    Ok(((e + 0.5).floor() as u64, (n + 0.5).floor() as u64))
}

/// Encode WGS 84 coordinates inside UTM Zone 40R into a 10-digit Makani string (`"EEEEE NNNNN"`).
pub fn encode(lat: f64, lon: f64) -> Result<String, MakaniError> {
    let (e, n) = round_metres(lat, lon)?;
    Ok(format!("{:05} {:05}", e % 100_000, n % 100_000))
}

/// Encode WGS 84 coordinates into a full 1 m MGRS Zone 40R string (e.g. `"40R CN 26132 87899"`).
pub fn to_mgrs_coords(lat: f64, lon: f64) -> Result<String, MakaniError> {
    let (e, n) = round_metres(lat, lon)?;
    let sq = square(e, n);
    Ok(format!("40R {sq} {:05} {:05}", e % 100_000, n % 100_000))
}

/// Convert a 10-digit Makani number into a full MGRS Zone 40R string.
pub fn to_mgrs(input: &str, square_override: Option<&str>) -> Result<String, MakaniError> {
    let (ed, nd) = parse_makani(input)?;
    let sq = match square_override {
        Some(s) => s.to_uppercase(),
        None => decode(input)?.square,
    };
    Ok(format!("40R {sq} {ed:05} {nd:05}"))
}

fn build_candidate(ed: u32, nd: u32, col: u64, row: u64) -> Candidate {
    let e = col * 100_000 + ed as u64;
    let n = row * 100_000 + nd as u64;
    let (lat, lon) = from_utm(e as f64, n as f64);
    let sq = square(e, n);
    Candidate {
        lat: round7(lat),
        lon: round7(lon),
        mgrs: format!("40R {sq} {ed:05} {nd:05}"),
        square: sq,
        easting: e,
        northing: n,
        region: region(lat, lon),
    }
}

/// Return all six 100 km square readings around Dubai (columns B/C/D, rows N/P), ranked best first.
pub fn decode_all(input: &str) -> Result<Vec<Candidate>, MakaniError> {
    let (ed, nd) = parse_makani(input)?;
    let mut out = Vec::with_capacity(6);
    for row in [27u64, 28u64] {
        for col in [2u64, 3u64, 4u64] {
            out.push(build_candidate(ed, nd, col, row));
        }
    }
    out.sort_by_key(|c| {
        let rank = match c.region {
            Some("dubai") => 0u8,
            Some("hatta") => 1u8,
            _ => 2u8,
        };
        let row_pen = if c.northing / 100_000 != 27 { 1u8 } else { 0u8 };
        let col_pen = if c.easting / 100_000 != 3 { 1u8 } else { 0u8 };
        (rank, row_pen, col_pen)
    });
    Ok(out)
}

/// Decode a 10-digit Dubai Makani number into WGS 84 coordinates and MGRS grid reference.
///
/// When Hatta (`DN`) collides with the inland desert of mainland Dubai (`CN`) 100 km west,
/// `ambiguous` is `true` and both readings are returned in `candidates` (mainland first).
pub fn decode(input: &str) -> Result<DecodedMakani, MakaniError> {
    let hits: Vec<Candidate> = decode_all(input)?
        .into_iter()
        .filter(|c| c.region.is_some())
        .collect();
    if hits.is_empty() {
        return Err(MakaniError::OutsideDubai);
    }
    let best = hits[0].clone();
    let ambiguous = hits.len() > 1;
    Ok(DecodedMakani {
        lat: best.lat,
        lon: best.lon,
        square: best.square,
        mgrs: best.mgrs,
        easting: best.easting,
        northing: best.northing,
        region: best.region.unwrap(),
        ambiguous,
        candidates: hits,
    })
}

/// Returns `true` if `input` is a valid 10-digit Makani code with at least one reading in Dubai.
pub fn is_valid_makani(input: &str) -> bool {
    match decode_all(input) {
        Ok(list) => list.iter().any(|c| c.region.is_some()),
        Err(_) => false,
    }
}

/// Parse a 1 m MGRS Zone 40R reference (e.g. `"40R CN 26036 71492"`) into coordinates and Makani.
pub fn from_mgrs(input: &str) -> Result<MgrsLocation, MakaniError> {
    let s: String = western_digits(input)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    let bytes = s.as_bytes();
    // ASCII only: the slices below cut by byte position.
    if !s.is_ascii() || bytes.len() != 15 || !s.starts_with("40R") {
        return Err(MakaniError::InvalidMgrs);
    }
    let col_idx = COL_LETTERS
        .iter()
        .position(|&b| b == bytes[3])
        .ok_or(MakaniError::InvalidMgrs)?;
    let row_idx = ROW_LETTERS
        .iter()
        .position(|&b| b == bytes[4])
        .ok_or(MakaniError::InvalidMgrs)?;
    let ed_str = &s[5..10];
    let nd_str = &s[10..15];
    if !ed_str.bytes().all(|b| b.is_ascii_digit()) || !nd_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MakaniError::InvalidMgrs);
    }
    let ed = ed_str.parse::<u32>().map_err(|_| MakaniError::InvalidMgrs)?;
    let nd = nd_str.parse::<u32>().map_err(|_| MakaniError::InvalidMgrs)?;
    let col = (col_idx + 1) as u64;

    for row in 26u64..36u64 {
        if ((row as usize) + ROW_OFFSET) % 20 == row_idx {
            let c = build_candidate(ed, nd, col, row);
            if c.lat >= 24.0 && c.lat < 32.0 {
                return Ok(MgrsLocation {
                    lat: c.lat,
                    lon: c.lon,
                    makani: format!("{ed:05} {nd:05}"),
                });
            }
        }
    }
    Err(MakaniError::InvalidMgrs)
}

/// Official Makani.ae lookup URL for a 10-digit Makani number.
pub fn makani_url(input: &str) -> Result<String, MakaniError> {
    let formatted = format_makani(input)?;
    Ok(format!(
        "https://www.makani.ae/q?l=E&m={}",
        formatted.replace(' ', "%20")
    ))
}

/// Taza Dubai map deep-link for a 10-digit Makani number.
pub fn taza_url(input: &str, zoom: u8) -> Result<String, MakaniError> {
    let d = decode(input)?;
    Ok(taza_url_coords(d.lat, d.lon, zoom))
}

/// Taza Dubai map deep-link for WGS 84 coordinates.
pub fn taza_url_coords(lat: f64, lon: f64, zoom: u8) -> String {
    format!("https://taza.ae/map/#@{lat:.5},{lon:.5},{zoom}z")
}
