<h3 align="center">
  Latest update: <a href="https://github.com/aleksandrovskoye/godot-rust-crowd-manager/releases/tag/v0.2.1">v0.2.1 — Compatibility and Documentation</a> · Dec 18, 2026
</h3>

<p align="center">
  <img src=".github/assets/0.2/logogit.jpg" width="100%" alt="Rust Crowd Manager">
</p>

<p align="center">
  <strong>A high-performance, Rust-powered foundation for unit management and custom gameplay systems in Godot 4.</strong>
  <br>
  Control individual agents and entire crowds directly from GDScript.
</p>

<p align="center">
  <strong>
    <a href="https://github.com/aleksandrovskoye/godot-rust-crowd-manager/releases">Download</a> ·
    <a href="https://store.godotengine.org/asset/aleksandrovskoye/rust-crowd-manager/">Asset Store</a> ·
    <a href="https://godotengine.org/asset-library/asset/5651">Asset Library</a> ·
    <a href="#documentation">Documentation</a>
  </strong>
</p>

<p align="center">
  <img src=".github/assets/0.2/infoblock.jpg" width="49%" alt="Godot 4.4+ · 120 API Methods · 8 Signals · MIT Open Source">
</p>

## See it in action

| Playground Scene | Unit Management Scene |
| :---: | :---: |
| <img src=".github/assets/0.2/worktest1.gif" width="100%" alt="Playground Demo"> | <img src=".github/assets/0.2/worktest2.gif" width="100%" alt="Unit Management Demo"> |

## Core Features

- **Unit management:** stable IDs, runtime spawning and removal, population limits, individual and batch control.
- **Movement:** shared or individual targets, local separation, dynamic obstacles, pause/resume and impulses.
- **Gameplay logic:** spatial queries, tags, masks and signals for custom combat, targeting or AI systems.
- **Visual customization:** per-agent colors, scale, facing, procedural animation and custom shader data.
- **Native performance:** parallel simulation, bulk rendering updates and a built-in CPU profiler.

## Quick Start

No Rust programming is required.

### 1. Installation

1. Download the [latest packaged release](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/releases/latest).
2. Copy `addons/aleksandrovskoye_crowd` into your Godot project's `addons/` folder.
3. Reload the project.

### 2. First scene

1. Create a 3D scene with a floor, camera and light.
2. Add a `RustCrowdManager` node.
3. Run the scene.

The default settings are ready to use. No additional configuration is required. If no MultiMesh is assigned, the manager creates a fallback capsule mesh automatically.

### Optional: GDScript Integration

Each agent can be controlled independently through its unique ID.

The following example spawns an agent at a specific position, sets its individual movement speed and assigns a custom destination.

Attach the script to the parent node of `RustCrowdManager`.

```gdscript
@onready var crowd = $RustCrowdManager

func _ready() -> void:
    var id: int = crowd.spawn_agent(Vector3(5, 0, 0))
    if id != 0:
        crowd.set_agent_speed(id, 8.0)
        crowd.set_agent_target(id, Vector3(20, 0, 20))
```

**Learn more:** [Gameplay Examples](docs/EXAMPLES.md) · [API Reference](docs/API_REFERENCE.md)

### Editor integration

Configure simulation settings directly in the Inspector. Press **F1** and search for `RustCrowdManager` to access the built-in API documentation.

<p align="center">
  <img src=".github/assets/0.2/inspector.png" width="49%" alt="Inspector settings">
  <img src=".github/assets/0.2/documentation.png" width="49%" alt="Built-in API documentation">
</p>

### Demo Scenes

Open a demo scene in Godot and press **F6** to run it directly, or set it as the project's main scene and press **F5**.

Press **F2** to toggle the HUD.

| Scene | Explore |
| --- | --- |
| [Playground](addons/aleksandrovskoye_crowd/demo/playground/playground.tscn) | Crowd movement, separation, obstacles and combat |
| [Unit Management](addons/aleksandrovskoye_crowd/demo/unit_management/unit_management.tscn) | Runtime spawning, group speeds, custom targets and signals |

## Performance

<p align="center"><strong>35,000 simultaneous 3D agents tested on Ryzen 5 5600 and RTX 4070 Ti (v0.2.0).</strong></p>

<div align="center">

| Idle | Moving | Core simulation |
| :---: | :---: | :---: |
| **143 FPS** | **193 FPS** | **5.29 ms** |

</div>

2560×1440 · Forward+ · 703 base triangles per agent · VSync and Depth Prepass disabled.

Core simulation time was measured separately in a camera-free benchmark at 60 Hz. Results are historical and may vary depending on hardware and scene configuration.

See the [Performance Guide](docs/PERFORMANCE.md) for detailed benchmarks.

## Documentation

| Getting started | Building gameplay |
| --- | --- |
| [Installation and setup](docs/GETTING_STARTED.md) | [API reference](docs/API_REFERENCE.md) |
| [Performance and profiling](docs/PERFORMANCE.md) | [Gameplay recipes](docs/EXAMPLES.md) |
| [Limitations](docs/LIMITATIONS.md) | [Changelog](CHANGELOG.md) |

RCM simulates agents on the XZ plane and provides a flexible API for custom gameplay systems. Global pathfinding, per-agent physics bodies, health and combat rules are not built in.

**Target platforms:** Windows x86_64, Linux x86_64 and universal macOS. Check the release assets for availability. Loading was verified on Windows with Godot 4.4. Linux and macOS runtime validation is separate.

## Development & Support

[Contributing](CONTRIBUTING.md) · [Issues](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/issues) · [Discussions](https://github.com/aleksandrovskoye/godot-rust-crowd-manager/discussions) · [Support development](https://app.lava.top/aleksandrovskoye?tabId=donate)

**Next planned milestone: 0.3.0 — Advanced Crowd Behavior**

See the [development roadmap](docs/LIMITATIONS.md#10-planned-development).

## License & Credits

Free and open-source under the [MIT License](LICENSE).

Demo zombie model by [Kenney](https://kenney.nl/) ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).

Special thanks to @DarkMessiah for the built-in API documentation.
