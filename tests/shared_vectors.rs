//! The test cases of the JavaScript and Python library (https://github.com/taza-ae/makani),
//! copied to tests/data/vectors.json. Expected values come from PROJ, not from this crate.

use makani::{
    decode, encode, format_makani, from_mgrs, is_valid_makani, makani_url, taza_url_coords,
    to_mgrs_coords, MakaniError,
};
use serde_json::Value;

fn vectors() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/vectors.json");
    let text = std::fs::read_to_string(path).expect("tests/data/vectors.json is readable");
    serde_json::from_str(&text).expect("tests/data/vectors.json is JSON")
}

fn rows<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key].as_array().unwrap_or_else(|| panic!("no section {key}"))
}

#[test]
fn shared_encode_vectors() {
    let v = vectors();
    let list = rows(&v, "encode");
    assert!(list.len() >= 300);
    for c in list {
        let lat = c["lat"].as_f64().unwrap();
        let lon = c["lon"].as_f64().unwrap();
        assert_eq!(encode(lat, lon).unwrap(), c["makani"].as_str().unwrap(), "{c}");
        assert_eq!(to_mgrs_coords(lat, lon).unwrap(), c["mgrs"].as_str().unwrap(), "{c}");
    }
}

#[test]
fn shared_decode_vectors() {
    let v = vectors();
    let tol = v["tolerance_deg"].as_f64().unwrap();
    let list = rows(&v, "decode");
    assert!(list.len() >= 300);
    for c in list {
        let lat = c["lat"].as_f64().unwrap();
        let lon = c["lon"].as_f64().unwrap();
        let d = decode(c["makani"].as_str().unwrap()).unwrap();
        let pos = d
            .candidates
            .iter()
            .position(|x| (x.lat - lat).abs() <= tol && (x.lon - lon).abs() <= tol)
            .unwrap_or_else(|| panic!("no reading matches {c}"));
        let hit = &d.candidates[pos];
        assert_eq!(hit.square, c["square"].as_str().unwrap(), "{c}");
        if c["hatta"].as_bool().unwrap() {
            assert_eq!(hit.region, Some("hatta"), "{c}");
        } else {
            assert_eq!(pos, 0, "{c}");
        }
    }
}

#[test]
fn shared_ambiguous_and_outside_vectors() {
    let v = vectors();
    for c in rows(&v, "decode_ambiguous") {
        let d = decode(c["makani"].as_str().unwrap()).unwrap();
        assert!(d.ambiguous, "{c}");
        let got: Vec<&str> = d.candidates.iter().map(|x| x.square.as_str()).collect();
        let want: Vec<&str> = rows(c, "squares").iter().map(|s| s.as_str().unwrap()).collect();
        assert_eq!(got, want, "{c}");
    }
    for c in rows(&v, "decode_outside") {
        let mk = c.as_str().unwrap();
        assert!(!is_valid_makani(mk), "{mk}");
        assert_eq!(decode(mk), Err(MakaniError::OutsideDubai), "{mk}");
    }
}

#[test]
fn shared_parse_and_link_vectors() {
    let v = vectors();
    for c in rows(&v, "parse") {
        let input = c["in"].as_str().unwrap();
        match c["out"].as_str() {
            Some(out) => assert_eq!(format_makani(input).unwrap(), out, "{c}"),
            None => {
                assert_eq!(format_makani(input), Err(MakaniError::InvalidFormat), "{c}");
                assert!(!is_valid_makani(input), "{c}");
            }
        }
    }
    for c in rows(&v, "mgrs") {
        let got = from_mgrs(c["in"].as_str().unwrap()).unwrap();
        assert_eq!(got.makani, c["makani"].as_str().unwrap(), "{c}");
    }
    for c in rows(&v, "urls") {
        let got = makani_url(c["makani"].as_str().unwrap()).unwrap();
        assert_eq!(got, c["makani_url"].as_str().unwrap(), "{c}");
    }
    for c in rows(&v, "taza_url") {
        let got = taza_url_coords(c["lat"].as_f64().unwrap(), c["lon"].as_f64().unwrap(), 16);
        assert_eq!(got, c["out"].as_str().unwrap(), "{c}");
    }
}

#[test]
fn outside_zone_is_an_error() {
    for (lat, lon) in [(25.2, 53.9), (23.9, 55.3), (51.5, -0.1)] {
        assert_eq!(encode(lat, lon), Err(MakaniError::OutOfZone));
    }
}

#[test]
fn non_ascii_input_is_rejected_without_a_panic() {
    // A dotted capital I is two bytes: cutting "makani" off by byte count used to panic here.
    assert_eq!(format_makani("MAKAN\u{130} 26036 71492"), Err(MakaniError::InvalidFormat));
    assert_eq!(format_makani("Makani N\u{f6}. 26036 71492"), Err(MakaniError::InvalidFormat));
    // 15 bytes with a two-byte letter across the split between easting and northing.
    assert_eq!(from_mgrs("40RCN1234\u{e9}1234"), Err(MakaniError::InvalidMgrs));
    assert!(!is_valid_makani("\u{130}\u{130}\u{130}\u{130}\u{130}"));
    // Unicode spaces between the halves are separators.
    assert_eq!(format_makani("26036\u{a0}71492").unwrap(), "26036 71492");
    assert_eq!(format_makani("26036\u{2009}71492").unwrap(), "26036 71492");
}
