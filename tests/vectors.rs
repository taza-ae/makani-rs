use makani::{
    decode, decode_all, encode, format_makani, from_mgrs, in_dubai, is_valid_makani, makani_url,
    taza_url, to_mgrs, to_mgrs_coords, MakaniError,
};

#[test]
fn burj_khalifa_reference_vector() {
    assert_eq!(encode(25.1972, 55.2744).unwrap(), "26132 87899");
    let d = decode("26132 87899").unwrap();
    assert!((d.lat - 25.1972035).abs() < 2e-7);
    assert!((d.lon - 55.2743971).abs() < 2e-7);
    assert_eq!(d.square, "CN");
    assert_eq!(d.mgrs, "40R CN 26132 87899");
    assert_eq!(d.region, "dubai");
    assert!(!d.ambiguous);
    assert_eq!(d.candidates.len(), 1);
}

#[test]
fn dubai_municipality_manual_samples() {
    assert_eq!(
        encode(25.2646373680001, 55.3121682890001).unwrap(),
        "30032 95320"
    );
    assert_eq!(
        encode(25.2647474540001, 55.3115426040001).unwrap(),
        "29969 95333"
    );
    let d = decode("30032 95320").unwrap();
    assert!((d.lat - 25.2646384).abs() < 2e-7);
    assert!((d.lon - 55.3121655).abs() < 2e-7);
    assert_eq!(d.mgrs, "40R CN 30032 95320");
    assert_eq!(d.easting, 330_032);
    assert_eq!(d.northing, 2_795_320);
}

#[test]
fn western_bn_square_jebel_ali() {
    assert_eq!(encode(25.025059, 55.002522).unwrap(), "98450 69209");
    let d = decode("98450 69209").unwrap();
    assert_eq!(d.square, "BN");
    assert_eq!(d.mgrs, "40R BN 98450 69209");
    assert_eq!(d.region, "dubai");
    assert!(!d.ambiguous);
}

#[test]
fn hatta_100km_collision_handling() {
    // 11054 43089 and 10000 45000 match both inland Dubai (CN) and Hatta (DN), 100 km apart.
    for code in ["11054 43089", "10000 45000"] {
        let d = decode(code).unwrap();
        assert!(d.ambiguous, "expected ambiguity for {code}");
        assert_eq!(d.region, "dubai");
        assert_eq!(d.square, "CN");
        assert_eq!(d.candidates.len(), 2);
        assert_eq!(d.candidates[0].region, Some("dubai"));
        assert_eq!(d.candidates[0].square, "CN");
        assert_eq!(d.candidates[1].region, Some("hatta"));
        assert_eq!(d.candidates[1].square, "DN");
    }

    let h = decode("11054 43089").unwrap();
    assert!((h.candidates[0].lat - 24.7909156).abs() < 2e-7);
    assert!((h.candidates[0].lon - 55.1309410).abs() < 2e-7);
    assert!((h.candidates[1].lat - 24.8000013).abs() < 2e-7);
    assert!((h.candidates[1].lon - 56.1200003).abs() < 2e-7);

    // Explicit MGRS resolves Hatta unambiguously.
    let hatta_exact = from_mgrs("40R DN 11054 43089").unwrap();
    assert!((hatta_exact.lat - 24.8000013).abs() < 2e-7);
    assert!((hatta_exact.lon - 56.1200003).abs() < 2e-7);
    assert_eq!(hatta_exact.makani, "11054 43089");
}

#[test]
fn arabic_digits_and_prefixes() {
    assert_eq!(format_makani("2603671492").unwrap(), "26036 71492");
    assert_eq!(format_makani("26036-71492").unwrap(), "26036 71492");
    assert_eq!(format_makani("٢٦٠٣٦ ٧١٤٩٢").unwrap(), "26036 71492");
    assert_eq!(format_makani("Makani No. 26036 71492").unwrap(), "26036 71492");
    assert_eq!(format_makani("مكاني 26036 71492").unwrap(), "26036 71492");

    let d = decode("Makani No. ٢٦٠٣٦ ٧١٤٩٢").unwrap();
    assert!((d.lat - 25.0490892).abs() < 2e-7);
    assert!((d.lon - 55.2755254).abs() < 2e-7);
}

#[test]
fn invalid_and_outside_dubai_cases() {
    for bad in ["26036 7149", "26036 714921", "abcde fghij", "abc 26036 71492", ""] {
        assert_eq!(format_makani(bad), Err(MakaniError::InvalidFormat));
        assert!(!is_valid_makani(bad));
    }

    for outside in ["50000 20000", "70000 10000", "60000 99000"] {
        assert!(!is_valid_makani(outside));
        assert_eq!(decode(outside), Err(MakaniError::OutsideDubai));
        assert_eq!(decode_all(outside).unwrap().len(), 6);
    }

    assert!(!in_dubai(24.4539, 54.3773)); // Abu Dhabi
    assert!(in_dubai(25.1972, 55.2744)); // Downtown Dubai
    assert!(in_dubai(24.8000, 56.1200)); // Hatta
}

#[test]
fn mgrs_and_urls() {
    assert_eq!(to_mgrs_coords(25.1972, 55.2744).unwrap(), "40R CN 26132 87899");
    assert_eq!(to_mgrs("26036 71492", None).unwrap(), "40R CN 26036 71492");
    assert_eq!(from_mgrs("40RCN3003295320").unwrap().makani, "30032 95320");
    assert_eq!(
        makani_url("26036 71492").unwrap(),
        "https://www.makani.ae/q?l=E&m=26036%2071492"
    );
    assert_eq!(
        taza_url("26036 71492", 16).unwrap(),
        "https://taza.ae/map/#@25.04909,55.27553,16z"
    );
}
