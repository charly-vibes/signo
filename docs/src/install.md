# Install

## From crates.io

```bash
cargo install signo
```

Published as [`signo`](https://crates.io/crates/signo) v0.1.0.

## From source

```bash
git clone https://github.com/charly-vibes/signo
cd signo
cargo build --release
# binary at target/release/signo
```

## In the fleet

Once registered in the ecosystem registry:

```bash
ddl install signo
```

The fleet installs tools **pinned** (§4 standardization: never `latest`);
the pin lives in [`versions.ddl.toml`](https://github.com/charly-vibes/dulce-de-leche/blob/main/versions.ddl.toml).

## Requirements

- No runtime configuration. The compiled-in tzdb (`chrono-tz`, version
  stamped on every output) is the source of zone rules; an independent
  zoneinfo oracle guards conformance (see [Verification](verification.md)).
- macOS, Linux, Windows. `signo` must answer its questions identically
  across the three without per-machine setup — that is its kill criterion.
