# Performance Guide

[Getting started](GETTING_STARTED.md) · [API reference](API_REFERENCE.md) · [Examples](EXAMPLES.md)

## About these measurements

The numerical benchmarks in this guide are historical measurements from v0.2.0, v0.1.5 and earlier development stages. They are retained for reference and do not represent newly measured v0.2.1 results. In v0.2.1, the minimum Godot version is 4.4, the default Inspector values have been adjusted, and the experimental crowd shadow is disabled by default. For direct comparisons, keep the engine version, simulation settings, shadow configuration, scene and hardware consistent.

## Benchmark environment

The final v0.2.0 development benchmarks were run on a Windows desktop with an AMD Ryzen 5 5600 (6 cores, 12 logical threads), NVIDIA RTX 4070 Ti 12 GB and 16 GB RAM. Automatic threading selected 10 Rust workers. Physics ran at 60 Hz. Results are measurements from this machine, not guaranteed performance on other hardware.

## Final v0.2.0 simulation benchmark

35,000 agents, seed 12345, initial positions distributed over a disk of radius 100, movement speed 6, common target at the origin, deterministic initial animation phases. Each scenario used a 3-second warmup and 20 profiler samples at 0.6-second intervals. Shadows and profiling were enabled. The test scene had no camera; its FPS is not representative of a rendered game.

| Metric (ms) | Core | Visual API | Gameplay + 100 moving obstacles |
|---|---:|---:|---:|
| Spatial grid | 0.5432 | 0.5350 | 0.5840 |
| Separation | 3.8783 | 3.8717 | 4.1428 |
| Movement and animation | 0.3393 | 0.3422 | 1.3172 |
| RenderingServer | 0.3034 | 0.4697 | 0.5077 |
| Crowd shadow | 0.2190 | 0.2165 | 0.2213 |
| Total Rust | 5.2876 | 5.4398 | 6.7782 |
| Maximum sampled peak | 8.5415 | 9.2858 | 10.6897 |
| Spawn 35,000 | 9.415 | 11.748 | 11.701 |
| Transform buffer (MB) | 1.68 | 2.80 | 2.80 |

Visual API enables colors, custom data, varied scales, facing and animation speeds, metadata and explicit movement overrides. Speed and target remain equivalent to the baseline. This is not a simultaneous benchmark of every public method.

The visual scenario adds 2.88% to average Rust time. Updating 100 moving obstacles costs another 0.0644 ms on average (maximum 0.221 ms), measured separately through GDScript. All 72,000 measured obstacle updates succeeded. Combined average time is 6.8426 ms, or 41.06% of a 16.67 ms physics tick budget. Other engine and game costs are not included.

## Rendered demo (historical benchmarks)

35,000 zombie models, 2560×1440, Forward+, VSync and Depth Prepass disabled in the benchmark project. Each model has 703 base mesh triangles (24.605 million across 35,000 instances, not a measured GPU triangle count).

| Version | Idle FPS | Moving FPS | Idle Rust (ms) | Moving Rust (ms) |
|---|---:|---:|---:|---:|
| v0.1.5 | 147 | 180 | 7.410 | 4.516 |
| v0.2.0 | 143 | 193 | 7.533 | 4.035 |

These are individual demo snapshots, not controlled A/B averages. Crowd density, camera, rendering settings and hardware affect results. Dense stationary crowds can cost more CPU time than dispersed moving crowds because separation examines more neighbors.

## Thread scaling

Historical v0.1.5 measurements on a different Windows desktop: Intel Core i5-13400 (6 P-cores, 4 E-cores, 16 logical threads), RTX 4060 Ti, 2560×1440. Idle crowd of 35,000 agents.

| Worker setting | FPS | Separation (ms) | Total Rust (ms) |
|---|---:|---:|---:|
| 1 | 4 | 33.114 | 35.860 |
| 2 | 5 | 22.504 | 24.394 |
| 4 | 38 | 13.280 | 14.855 |
| 6 | 87 | 9.284 | 10.742 |
| 8 | 95 | 8.539 | 9.913 |
| 12 | 100 | 8.091 | 9.593 |
| 16 | 100 | 7.249 | 8.890 |
| Auto (14) | 101 | 6.471 | 7.962 |

Auto improved separation time by 5.12× and total Rust time by 4.50× compared with one worker in this run. Low-worker FPS may also reflect physics catch-up; that explanation was not independently verified. These historical measurements do not isolate CPU differences between machines.

Use `simulation_threads = 0` for automatic selection (available logical parallelism minus two, at least one). Small crowds below 1,024 agents use sequential simulation. A setting of one explicitly selects sequential execution. Measure actual workers with `get_active_simulation_threads()` after spawning and running physics. More workers are not always faster.

## Batch API

Historical Stage 4 benchmark, 35,000 agents, 20 iterations alternating individual and batch calls:

| Operation | Individual (ms) | Batch (ms) | Speedup |
|---|---:|---:|---:|
| Set speed | 4.564 | 0.552 | 8.26× |
| Set target | 4.813 | 0.549 | 8.77× |
| Set positions | 5.273 | 0.910 | 5.79× |
| Get velocities | 5.182 | 0.911 | 5.69× |
| Reset speed | 4.500 | 0.512 | 8.79× |
| Clear target | 4.392 | 0.518 | 8.48× |
| Total | 28.724 | 3.952 | 7.27× |

Prefer packed arrays and batch methods for large groups. These are development-stage measurements, not a fresh v0.2.0 comparison.

## Spatial queries

Final v0.2.0 benchmark: 35,000 paused agents, seed 12345, 5 warmup calls and 100 timed calls per query, no physics steps between timed calls. Four equally sized metadata groups. Basic radius center (20, 0, 20), radius 15, mask 1; 773 radius matches, 186 filtered matches. Box corners (-25, 0, -25) and (25, 0, 25), 2,774 matches. Cone radius 30, full angle PI/3, forward direction. Segment from (-50, 0, 0) to (50, 0, 0), radius 2; raycast radius 0.4. K-nearest radius 100.

| Query | Mean (ms) | P95 (ms) | Max (ms) |
|---|---:|---:|---:|
| Nearest agent | 0.0463 | 0.0510 | 0.0650 |
| Radius count | 0.0342 | 0.0350 | 0.0420 |
| Radius IDs | 0.0626 | 0.0650 | 0.1030 |
| Legacy radius positions | 0.1532 | 0.2190 | 0.2410 |
| Outside radius IDs | 0.3280 | 0.3800 | 0.4570 |
| Box IDs | 0.2226 | 0.2700 | 0.3140 |
| All agent IDs | 0.2682 | 0.2840 | 0.3370 |
| All positions | 0.3545 | 0.3640 | 0.4240 |
| All velocities | 0.3517 | 0.3570 | 0.5060 |
| Tag query | 0.0869 | 0.0920 | 0.1540 |
| Mask query | 0.0867 | 0.0920 | 0.0970 |
| Filtered radius IDs | 0.0439 | 0.0520 | 0.0910 |
| Filtered radius count | 0.0402 | 0.0410 | 0.0510 |
| Filtered nearest | 0.0382 | 0.0390 | 0.0470 |
| Filtered box | 0.0758 | 0.0890 | 0.1180 |
| Cone | 0.0839 | 0.0870 | 0.0930 |
| Filtered cone | 0.0483 | 0.0530 | 0.0630 |
| Segment | 0.1036 | 0.1090 | 0.1140 |
| Filtered segment | 0.0525 | 0.0670 | 0.1540 |
| K nearest 5 | 0.1639 | 0.1750 | 0.2350 |
| Filtered K nearest 5 | 0.0663 | 0.0720 | 0.0840 |
| K nearest 100 | 0.1714 | 0.2090 | 0.3130 |
| Raycast | 0.1340 | 0.1380 | 0.1470 |
| Filtered raycast | 0.0502 | 0.0510 | 0.0720 |

Native radius filtering averaged 0.0426 ms versus 0.1958 ms for a radius query followed by a GDScript mask-filtering loop: 4.60× faster in this workload. Public spatial queries currently scan the population; they do not reuse the separation grid as a general query index. Final radius calculations use double precision for robust squared-distance comparisons. Historical query timings vary; the isolated cost of this precision change has not been measured.

### 100 turrets

100 query centers generated with seed 12345 within XZ bounds ±80, radius 30, same paused population.

| Workload | Mean (ms) | P95 (ms) | Max (ms) |
|---|---:|---:|---:|
| 100 radius queries | 9.0938 | 9.4690 | 9.9840 |
| 100 filtered radius queries | 4.8713 | 5.0930 | 5.8460 |
| 100 filtered nearest queries | 3.9176 | 4.0400 | 4.5080 |

Distribute target searches across physics ticks. For example, ten turrets per tick instead of 100 would cost approximately 0.39 ms per tick for filtered nearest searches under similar conditions, with each turret refreshed six times per second at 60 Hz. This is an estimate, not a separately measured workload.

## Dynamic obstacles

Historical Stage 15 benchmark, 35,000 agents, colors and custom data disabled. Same initial seed and sampling schedule as the final benchmark.

| Obstacles | Movement (ms) | Total Rust (ms) |
|---|---:|---:|
| 0 | 0.3379 | 5.2412 |
| 10 static runtime | 0.4317 | 5.4057 |
| 50 static runtime | 0.7688 | 5.8431 |
| 100 static runtime | 1.3036 | 6.4919 |
| 200 static runtime | 2.2120 | 7.6847 |
| 100 moving runtime | 1.2875 | 6.4590 |
| 100 stationary auto-scanned scene | 1.2706 | 6.5265 |

Runtime obstacle updates are inexpensive, but collision checks scale with both agent and obstacle counts. Prefer stable runtime obstacle IDs for moving geometry. Disable automatic scene scanning when it is unnecessary. The moving-runtime and stationary-scene cases are not a controlled comparison of scanning overhead.

## Final v0.2.0 combined stress test

35,000 simultaneous agents, 100 cycles replacing 5,000 agents per cycle, 100 runtime obstacles, colors and custom data enabled, 10 workers. One quarter of agents paused; the others participated in simulation. The test configured individual movement, visual properties, metadata, arrival radii and pause state, and applied impulses to subsets of new agents.

- 535,000 successful creations and 535,000 removals including final cleanup.
- 3,535,000 agent-state checks and 10,000 successful obstacle updates.
- 23/23 aggregate checks passed; capacity growth to 50,000 preserved IDs.
- Final active count and obstacle count zero; all seven profiler values reset to zero.

| Operation per cycle | Mean (ms) | Max (ms) |
|---|---:|---:|
| Spawn 5,000 | 1.5436 | 2.4430 |
| Remove 5,000 | 1.9239 | 2.2840 |
| Configure 5,000 | 2.3031 | 2.5030 |
| Update 100 obstacles | 0.0626 | 0.0920 |

Sum of the four means: 5.8332 ms. This excludes validation loops, physics ticks, impulse calls and other test work; it is not the duration of a complete stress cycle. No memory measurements were recorded for this final run, so it does not establish absence of memory leaks.

Final regression, stress and benchmark checks passed 55/55, 23/23 and 6/6 respectively (84/84 aggregate checks). These are not exhaustive tests of all possible API inputs or platforms.

## Optimization checklist

- Reserve expected capacity before spawning (`initial_capacity` or `reserve_capacity()`). Capacity is retained after removal; avoid excessive reservation because bulk buffers scale with capacity rather than only visible count.
- Use batch setters and getters instead of thousands of individual calls. Group visual updates and avoid repeated full-buffer uploads in the same tick.
- Enable managed colors and custom data only when needed. Transform-only buffers use 12 floats per instance; each optional channel adds four floats. With both enabled, the stride is 20 floats. External custom-data configurations may use a slower per-instance fallback.
- Pause agents that do not need movement. They remain visible and participate as neighbors; pausing is not removal or full simulation culling.
- Use filtered nearest/count queries when full result arrays are unnecessary. Spread expensive searches over multiple ticks.
- Keep obstacle counts reasonable and avoid unnecessary automatic scene scans.
- Disable profiling when not collecting measurements. Use the profiler to identify the actual bottleneck rather than relying on FPS alone.
- Use standard Godot shadows as needed. The experimental shared crowd shadow texture is opt-in (`enable_crowd_shadow = false` by default); enable it only if your project uses a compatible floor shader. Benchmark this separately from standard shadow casting.
- Reduce mesh complexity, material cost and shadow load if GPU-bound. Consider Depth Prepass only after testing your own project: disabling it improved the development demo, but may hurt other scenes. The addon should not change global rendering settings automatically.
- Benchmark on target hardware with representative crowd density, camera, resolution and gameplay logic. The manager is a planar XZ simulation, not a full navigation or per-agent physics-body system.

## Reading the profiler

`get_profile_stats()` returns seven values in milliseconds: spatial grid, separation/pursuit velocity, movement/obstacle correction/animation, RenderingServer CPU submission, crowd shadow, total Rust physics time, and peak Rust physics time. Statistics update every 30 physics ticks while profiling is active. The peak is a window statistic, not necessarily the worst tick across the entire benchmark. Total includes additional work not attributed to the individual categories. RenderingServer time is CPU-side submission, not GPU rendering time. Empty crowds and disabled profiling reset the statistics. The crowd shadow profiler category measures the experimental density texture work, not the GPU cost of standard Godot shadow rendering.

See [API reference](API_REFERENCE.md) for method contracts and [limitations](LIMITATIONS.md) for architectural constraints.
