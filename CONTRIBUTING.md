# Contributing to Rust Crowd Manager

Contributions, bug reports, documentation improvements and performance investigations are welcome.

## Getting started

1. Search existing issues before opening a new one.
2. Discuss substantial API or architectural changes in an issue before implementing them.
3. Fork the repository and create a branch from `main`.
4. Install Godot 4.4 or later and a stable Rust toolchain with Cargo.
5. For Rust changes, we recommend running these local checks from the repository root:

```sh
cd addons/aleksandrovskoye_crowd/rust
cargo fmt --check
cargo check --release --locked
cargo build --release --locked
```

Copy the compiled library into the add-on's `bin/` directory for local testing, using the filename specified by the `.gdextension` configuration. Unix Cargo outputs may need their `lib` prefix removed. Test the relevant changes in Godot, for example in the included Playground or Unit Management demo.

These commands are recommended self-checks for contributors. You do not need to submit build logs. Do not include locally compiled binaries in your pull request.

## Development guidelines

The following recommendations help keep the project easy to maintain and review.

- Keep changes focused and preserve existing public API behavior unless a breaking change has been discussed.
- Keep simulation and rendering performance in mind. Avoid unnecessary per-agent allocations and engine calls.
- Keep locally compiled native libraries (`.dll`, `.so`, `.dylib`) out of pull requests. They are for local testing; release binaries are built by GitHub Actions. Please also exclude `target/`, `.godot/` and unrelated generated files.
- Update documentation for public API or Inspector changes.
- For performance changes, it is helpful to include hardware, Godot version, renderer, resolution, agent count, mesh, shadow and Depth Prepass settings, worker count and measurement method. Compare before and after under equivalent conditions.
- Test relevant spawning, movement, obstacles and combat queries when applicable. Mention which platforms you tested if relevant to the change.
- Only submit assets and code you have permission to contribute; include applicable third-party licenses.

## Pull requests

Briefly describe the problem and solution, and mention relevant testing or known limitations when applicable. A detailed test checklist and build logs are not required. Please keep pull requests focused on the source, documentation and other files needed for the change. Contributions to the plugin code are expected to be compatible with its MIT license. Review and acceptance are at the maintainer's discretion. This is a hobby project; response times and release schedules are not guaranteed.
