# makani (Rust)

Offline Dubai 10-digit Makani building entrance code ⇄ WGS 84 coordinate and MGRS Zone 40R converter for Rust.

- **Zero dependencies** (pure Rust standard library)
- **Sub-millimetre projection accuracy** (Krueger Transverse Mercator series to order `n^3` on WGS 84, matching PROJ within 0.005 mm)
- **Full Dubai & Hatta disambiguation** (handles the ~100 km overlap between inland Dubai square `CN` and the Hatta enclave `DN`, returning `ambiguous = true` and both readings in `candidates`)
- **Western & Eastern Arabic digits** (`30032 95320`, `٣٠٠٣٢ ٩٥٣٢٠`, `Makani No. 26036-71492`, `مكاني 26036 71492`)

## Usage

```toml
[dependencies]
makani = "1.0"
```

```rust
use makani::{decode, encode, from_mgrs};

fn main() {
    let code = encode(25.1972, 55.2744).unwrap();
    assert_eq!(code, "26132 87899");

    let place = decode("30032 95320").unwrap();
    println!("{:.7}, {:.7} ({})", place.lat, place.lon, place.mgrs);

    // Hatta collision (~100 km overlap between CN and DN)
    let hit = decode("11054 43089").unwrap();
    assert!(hit.ambiguous);
    assert_eq!(hit.candidates.len(), 2);

    // Explicit MGRS resolves Hatta unambiguously
    let hatta = from_mgrs("40R DN 11054 43089").unwrap();
    println!("Hatta: {:.7}, {:.7}", hatta.lat, hatta.lon);
}
```

## Open Data & Companion Packages

Maintained by **Taza** (`info@taza.ae`). Explore 50 open Dubai datasets, interactive calculators, and companion JavaScript/Python libraries:

- [Taza Open Data Portal](https://taza.ae/open-data/)
- [Taza Dubai Property Map](https://taza.ae/)
- [Canonical Repository & Shared Test Vectors](https://github.com/taza-ae/makani)

## License

MIT — Copyright (c) 2026 Taza (<https://taza.ae/>).
