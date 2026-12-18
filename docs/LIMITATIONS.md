# Rust Crowd Manager — Limitations and Design Boundaries

Rust Crowd Manager is a data-oriented crowd simulation extension for Godot. It prioritizes large populations, low CPU overhead and programmable agent behavior over the full feature set of independent physics bodies or navigation agents. The following boundaries are intentional unless stated otherwise.

## 1. Flat-world simulation

- Movement, separation, impulses, obstacle collisions and spatial queries operate on the XZ plane. Agent input positions are flattened to Y = 0.
- Visual height and procedural bobbing do not represent physical elevation. There is no terrain sampling, gravity, jumping, falling, stair climbing or multi-level navigation.
- Keep the manager at the world origin with an identity transform. Instance transforms use simulation coordinates directly, while scene targets and scanned obstacles use global coordinates. Moving, rotating or scaling the manager is not a supported coordinate-space conversion.
- Large finite radius queries use wider intermediate arithmetic to avoid squared-distance overflow. This does not make the entire simulation large-world safe; movement, rendering and grid calculations still have finite precision and practical coordinate limits.

**Recommendation:** use a flat play area and moderate coordinates. Separate floors or independently managed regions require application-level coordination; managers do not automatically interact.

## 2. Steering is not pathfinding

Agents steer toward a shared or individual target, with local separation and obstacle handling. There is no A*, flow field, NavigationMesh integration, automatic waypoint generation or global route planning. Agents may become trapped behind walls, in concave layouts or in narrow passages. Arrival means proximity to a target, not proof that a navigable route exists.

Use external path planning and assign intermediate targets through `set_agent_target` or `set_agents_target`. Arrival signals can help advance waypoint sequences. Avoid assuming that a destination is reachable simply because it has been assigned.

## 3. Separation and collisions

- Agents are lightweight simulation records, not individual `CharacterBody3D`, `RigidBody3D` or `Area3D` nodes. There are no per-agent Godot physics contacts, collision layers or body signals.
- Separation is approximate and does not guarantee a non-overlapping crowd. Exactly coincident or extremely close agents may not separate through the neighbor force alone. Spawn agents with spatial variation rather than stacking them at one point. Shared-target clearance and separation settings can produce visible rings or gaps in dense crowds; compact, evenly spaced formations are not guaranteed.
- Obstacle handling is discrete, not continuous collision detection (CCD). Large impulses, fast motion, thin obstacles or long physics steps can allow tunneling. Sequential corrections against overlapping obstacles can also leave residual penetration.
- Cylinders contribute local repulsion and positional correction; boxes use positional correction. Neither provides global avoidance routing.
- Paused agents remain visible and participate as neighbors, but skip their own movement and collision correction. Moving an obstacle onto a paused agent does not automatically displace it until simulation resumes.
- Visual scale does not change separation distance, collision clearance or query hit radius. Tags and masks are query metadata, not physics collision filters.

Use reasonable speeds, obstacle thicknesses and physics tick rates. Avoid tightly overlapping obstacles and validate critical collision behavior in your own scene.

## 4. Supported obstacle geometry

The manager supports circular cylinders and yaw-rotated rectangular boxes in XZ. Height, pitch, roll, arbitrary meshes, concave collision shapes and physics-body collision geometry are not evaluated.

Scene scanning recognizes `MeshInstance3D` nodes in the `crowd_obstacle` group with `CylinderMesh` or `BoxMesh` resources. It uses global position, global yaw and local scale. Cylinder radius is derived from the larger mesh radius and local X scale; nonuniform cylinder scaling does not create an ellipse. Parent scaling and complex transform hierarchies are not fully represented.

`scan_scene_obstacles()` replaces the legacy obstacle collection, including manually added legacy obstacles. With `dynamic_obstacles` enabled, this happens every physics tick. ID-based runtime obstacles survive scans. `clear_obstacles()` clears both collections, but a later scan can recreate scene obstacles. Runtime obstacle counts and IDs exclude legacy and scanned obstacles.

Prefer ID-based `create_*_obstacle` and `update_*_obstacle` calls for frequently moving geometry. Runtime boxes use full X/Z sizes and yaw in radians. Obstacle processing currently checks agents against the obstacle collections directly; cost grows with both population and obstacle count. There is no obstacle broad-phase spatial index.

## 5. Spatial queries and combat

The separation grid is not a general-purpose query index. Public radius, box, cone, segment, nearest and raycast queries scan the population; result construction and nearest-candidate selection can add further cost. Filtering reduces work or result size but does not eliminate the population scan.

- Queries use current simulated XZ positions, not rendered mesh bounds or Godot physics shapes.
- Agent raycasts are geometric tests against agents, not scene raycasts. Walls and obstacles do not occlude them. Use a separate Godot physics query if line of sight is required.
- Query masks match any shared bit. A zero query mask matches nothing; unfiltered queries still include agents with mask zero.
- Result order is generally internal storage order unless the method explicitly specifies ordering. Do not rely on array order across population changes.
- The legacy kill methods remove agents immediately. The core does not implement health, damage accumulation, armor, attack cooldowns, inventory or faction combat rules. Build these systems externally using stable agent IDs and query results.

Distribute frequent queries across ticks, prefer native filtered queries and use batch operations. See [Performance](PERFORMANCE.md) and [Examples](EXAMPLES.md).

## 6. IDs, capacity and lifecycle

Agent and runtime obstacle IDs are independent, manager-local identifiers. They are not MultiMesh slot indices, persistent save-game identifiers or globally unique identifiers. IDs are not reused during the lifetime of the manager, but a newly created manager has its own ID sequence.

Dense storage uses swap removal, so removing one agent can move another agent to a different instance slot. Track agents by ID and validate stale references with `has_agent()`.

`max_agents = 0` removes the user-defined population cap, not hardware or integer limits. The internal count ceiling is the signed 32-bit maximum; practical memory and performance limits are far lower. There is no guaranteed maximum supported population on arbitrary hardware.

`reserve_capacity()` reserves MultiMesh instance capacity, not all Rust-side allocations. Growth can allocate and upload buffers and cause temporary latency. Removing agents does not automatically shrink capacity. Clearing agents preserves allocated MultiMesh capacity and runtime obstacles. `spawn_crowd()` replaces the population rather than adding to it.

Set a realistic limit, preallocate before gameplay, and use `set_agent_limit()` rather than directly modifying `max_agents` at runtime. Direct exported property changes do not necessarily apply the same validation or event handling as API setters.

## 7. MultiMesh, materials and animation

A manager renders its population through one MultiMesh resource and its shared mesh/material setup. Individual color, uniform scale, facing, animation speed/phase and custom shader data are supported; arbitrary per-agent mesh or material assignment is not.

- Enable managed colors and custom data before initialization. Materials must consume instance colors or custom data for those values to affect appearance.
- Procedural animation is transform-based wobble and bobbing, not skeletal animation, animation blending or a built-in VAT animation system. Animation speed zero freezes phase, not necessarily every aspect of the rendered pose.
- Facing overrides are horizontal and are applied during simulation; paused agents do not update their simulated facing until resumed.
- With managed custom data enabled, the manager owns instance custom data and preserves it through its lifecycle operations. Externally written slot data with managed mode disabled is not guaranteed to follow agent IDs through swap removal or automatic capacity growth. Explicit `reserve_capacity()` preserves external data for existing active slots, but does not turn it into agent-owned state.
- Do not independently resize, reorder or overwrite the manager's MultiMesh during simulation. Use separate resources for independent managers.
- MultiMesh visibility is coarse-grained; there is no built-in per-agent frustum culling, distance LOD or streaming system. Large allocated buffers can increase upload costs even when fewer agents are visible.

The experimental crowd shadow is disabled by default. It is an approximate density texture over a finite square region, not a replacement for physically accurate per-agent shadows. The demo scenes use standard Godot shadows. When opting into the experimental feature, configure the receiving shader and shadow area for the scene; visible artifacts and uneven shadow intensity may occur.

## 8. Threading, signals and profiling

Call the public API from the Godot main thread. Internal Rayon parallelism does not establish thread safety for external calls. Automatic simulation workers use available logical CPUs minus two (minimum one), and use one worker below 1024 agents. This is a heuristic, not a guarantee of optimal performance. Not every operation uses the configured simulation pool.

Signals are deferred and batched. Their payload describes a queued operation or transition; current state may have changed before the callback runs. Revalidate IDs before acting on them. Do not assume one signal per agent or synchronous notification. Arrival state is updated on physics ticks, including for paused agents, with hysteresis; removing an arrived agent does not synthesize an exit event.

Profiler values are CPU measurements of selected Rust physics stages, averaged over a sampling window. RenderingServer timing is CPU submission time, not GPU rendering time. API calls, signal handlers, other scripts and GPU work can add costs outside the reported total. A sampled peak is not necessarily the worst frame of an entire session.

## 9. Compatibility and validation scope

The minimum supported Godot version is **4.4**. Godot 4.2 and 4.3 are not supported. The v0.2.1 extension targets the Godot 4.4 API and includes built-in class documentation accessible through F1. Extension loading was verified on Windows with Godot 4.4; previous development testing used Godot 4.7.2. Use a matching native GDExtension binary for the target operating system and architecture. Linux and macOS runtime compatibility and all subsequent Godot versions must be verified separately. A declared minimum Godot version is not evidence that every intervening version has been runtime-tested.

The v0.2.0 Windows test suite passed 84 checks across regression, combined stress and performance tests. These historical results cover the tested scenarios, not every possible API sequence, platform or scene, and are not new test results for v0.2.1. No formal proof of memory-leak freedom, deterministic replay or network synchronization is provided. Benchmark FPS and timings depend on hardware, density, rendering configuration and application workload.

The extension does not change global rendering settings for the host project. Any project-level optimization (including Depth Prepass or VSync changes) is the developer's decision and should be tested for visual and performance trade-offs.

## 10. Planned development

The following roadmap is provisional, not a release commitment. These planned capabilities are not included in v0.2.1.

| Planned version | Direction |
|---|---|
| v0.3.0 | Advanced Crowd Behavior: additional steering, individual separation settings, zones, debugging tools, and improved Inspector organization and presets. |
| v0.4.0 | Terrain & Vertical Movement: terrain height sampling, slopes, vertical motion and grounded state. |
| v0.5.0 | Large World & Navigation: pathfinding, flow fields, navigation integration, spatial indexing and streaming research. |

Optional combat and advanced animation extensions may be developed separately. The existing free core provides the primitives needed to implement custom gameplay systems without those extensions.

## Further reading

- [Getting Started](GETTING_STARTED.md)
- [API Reference](API_REFERENCE.md)
- [Gameplay Examples](EXAMPLES.md)
- [Performance and Benchmarks](PERFORMANCE.md)
- [Project README](../README.md)
