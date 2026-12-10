# Contributing to Rust Crowd Manager

Contributions, bug reports, documentation improvements and performance investigations are welcome.

## Getting started

1. Search existing issues before opening a new one.
2. Discuss substantial API or architectural changes in an issue before implementing them.
3. Fork the repository and create a branch from `main`.
4. Install Godot 4.2 or later and a stable Rust toolchain with Cargo.
5. From the repository root, run:

```sh
cd addons/aleksandrovskoye_crowd/rust
cargo fmt --check
cargo build --release
```

Copy the compiled library into the add-on's `bin/` directory, using the filename specified by the `.gdextension` configuration. Unix Cargo outputs may need their `lib` prefix removed. Open the demo scene in Godot and test your changes.

## Development guidelines

- Keep changes focused and preserve existing public API behavior unless a breaking change has been discussed.
- Keep simulation and rendering performance in mind. Avoid unnecessary per-agent allocations and engine calls.
- Do not commit `target/`, `.godot/` or unrelated generated files.
- Update documentation for public API or Inspector changes.
- For performance changes, report hardware, Godot version, renderer, resolution, agent count, mesh, shadow and Depth Prepass settings, worker count and measurement method. Compare before and after under equivalent conditions.
- Test relevant spawning, movement, obstacles and combat queries. Report which platforms were actually tested.
- Only submit assets and code you have permission to contribute; include applicable third-party licenses.

## Pull requests

Describe the problem, solution, tests and known limitations. Contributions to the plugin code are expected to be compatible with its MIT license. Review and acceptance are at the maintainer's discretion. This is a hobby project; response times and release schedules are not guaranteed.
