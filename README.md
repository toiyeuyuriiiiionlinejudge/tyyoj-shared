# `tyyoj-shared` — Core Domain, Scoring & Wire Protocol Library

Shared zero-DB Rust crate consumed by both [`tyyoj-backend`](../tyyoj-backend) and [`tyyoj-judge`](../tyyoj-judge) within **Toi Yêu Yuri Online Judge (`TYYOJ`)**.

---

## 📦 Crate Modules

| Module (`src/`) | Purpose |
|---|---|
| `src/verdict.rs` | Canonical 14 judge verdicts (`AC`, `WA`, `TLE`, `MLE`, `OLE`, `RTE`, `IR`, `CE`, `IE`, `QU`, `G`, `AB`, `SC`, `PE`) |
| `src/scoring.rs` | Deterministic 6 contest scoring formats (`TYYOJ`/`DMOJ`, `ICPC`, `IOI`, `Legacy IOI`, `AtCoder`, `ECOO`) |
| `src/rating.rs` | Performance & Elo/MMR rating recalculation algorithms |
| `src/bridge.rs` | Big-endian `!I` length-prefixed zlib-compressed JSON wire codec for TCP Bridge (`:9999`) |
| `src/problem_manifest.rs` | Natural problem/testcase path sorting & sandbox runtime manifest models |
| `src/safety.rs` | Shared SSRF & scheme validators (`validate_safe_http_url_syntax`, `validate_http_base_url`) blocking private/metadata/obfuscated IPs |

---

## 🔧 Environment & Build Checks

`tyyoj-shared` is pure library Rust with zero external daemon dependencies:

```bash
cargo test --all-targets
cargo clippy --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --quiet
```

---

## 📚 Additional Docs

- [Wire Protocol & Domain Specification](docs/PROTOCOL.md)
- [System Architecture Overview](docs/architecture.md)
- [Development Setup](docs/dev-setup.md)
