# steg-sdk

Steg's public interface (doc-16): the API description, the shapes that cross the API, and the
protocol's logic - encoding, decoding, the handshake and each stream's state.

- `build.rs` runs git and reads the clock to stamp the build identity (`src/build_info.rs`).
  It runs at build time; beside the `local-socket` provider it is all the I/O here.
- May depend on: nothing (`boundaries.toml`'s `[steg-sdk]` has an empty allow list).
- May not depend on: anything, steg's or external.
- Tests: `just test` runs this crate's tests when a change touches it; `just check-packages` builds
  and tests every package alone, including this one.
- Full spec: `docs/spec/doc-16`.
