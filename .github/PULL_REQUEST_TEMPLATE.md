## Summary
<!-- What does this change and why? -->

## Related issues (optional)
<!-- Link any related issue. -->

## Testing and impact (if applicable)
<!-- Briefly mention relevant testing, public API changes, compatibility impact or performance measurements. No detailed report or build logs are required. -->

## Recommended self-checks

For your own review before submitting a pull request:

- Keep changes focused and update documentation where needed.
- For Rust changes, run `cargo fmt --check`, `cargo check --release --locked` and `cargo build --release --locked` locally when possible.
- Test relevant changes in Godot when applicable.
- Make sure any contributed third-party code or assets have appropriate licenses.

Please do not include locally compiled `.dll`, `.so` or `.dylib` files, build caches (`target/`, `.godot/`) or unrelated generated files. GitHub Actions builds the release binaries.

See [CONTRIBUTING.md](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/blob/main/CONTRIBUTING.md) for additional recommendations.
