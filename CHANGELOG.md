# Changelog

## 1.0.1

- Fixed two panics on text with multi-byte letters: a prefix such as `MAKANİ` (dotted capital I) in `parse_makani`,
  and a 15-byte reference with a two-byte letter inside the digits in `from_mgrs`. Both now return an error.
- Tests now run the shared test vectors of the [makani](https://github.com/taza-ae/makani) library
  (`tests/data/vectors.json`): 303 points worked out by PROJ, plus parsing, MGRS and link cases. `serde_json` is a
  development dependency only.
- `Cargo.toml` no longer points to a docs.rs page that does not exist: the crate is not on crates.io yet.
- README, licence notice, citation file.

## 1.0.0

- First release: `decode`, `decode_all`, `encode`, `to_mgrs`, `from_mgrs`, parsing and link helpers.
