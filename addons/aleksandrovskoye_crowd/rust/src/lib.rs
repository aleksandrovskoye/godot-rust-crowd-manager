use godot::classes::image::Format;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    BoxMesh, CapsuleMesh, CylinderMesh, IMultiMeshInstance3D, Image, ImageTexture, MeshInstance3D,
    MultiMesh, MultiMeshInstance3D, Node3D, RenderingServer,
};
use godot::prelude::*;
use rand::RngExt;
use rayon::prelude::*;
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::collections::HashMap;
use std::time::Instant;

struct MyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for MyExtension {}

const GRID_DIM: usize = 256;
const GRID_CELLS: usize = GRID_DIM * GRID_DIM;
const SHADOW_RES: usize = 128;
const SHADOW_PIXELS: usize = SHADOW_RES * SHADOW_RES;

#[derive(Clone, Copy, Default)]
struct Neighbor {
    x: f32,
    z: f32,
    cx: i32,
    cz: i32,
}

struct Agent {
    id: i64,
    pos: Vector3,
    vel: Vector3,
    phase: f32,
    speed_override: Option<f32>,
    target_override: Option<Vector3>,
    paused: bool,
    impulse: Vector3,
    visual_scale: f32,
    color: Color,
    tag: i64,
    mask: i64,
    custom_data: Color,
    facing_override: Option<Vector3>,
    animation_speed: f32,
    arrival_radius_override: Option<f32>,
    reached_target: bool,
    arrival_transition: i8,
}

#[derive(Clone, Copy)]
struct RotatedBox {
    cx: f32,
    cz: f32,
    half_x: f32,
    half_z: f32,
    cos_y: f32,
    sin_y: f32,
}

/// A high-performance, multithreaded 3D crowd simulation and management extension for Godot 4, written in Rust
/// using gdext, Rayon and [MultiMeshInstance3D].
///
/// Designed to efficiently simulate, render and manage large populations of agents without the overhead of individual
/// scene nodes or physics bodies. Provides an extensive Gameplay API for building custom behaviors, interactions and gameplay systems.
#[derive(GodotClass)]
#[class(base=MultiMeshInstance3D)]
struct RustCrowdManager {
    base: Base<MultiMeshInstance3D>,

    /// Population requested by [method spawn_crowd], not live count.
    #[export]
    count: i32,
    /// Minimum initial allocation; 0 uses active population. Existing larger capacity is retained.
    #[export]
    initial_capacity: i32,
    /// Logical population limit; 0 means no user-defined limit (internal i32 maximum still applies). Use
    /// [method set_agent_limit] at runtime for validation.
    #[export]
    max_agents: i32,
    /// Random spawn disk radius.
    #[export]
    spawn_radius: f32,
    /// Shared movement speed.
    #[export]
    move_speed: f32,
    /// Neighbor separation distance.
    #[export]
    separation_radius: f32,
    /// Separation strength.
    #[export]
    separation_force: f32,
    /// Shared target, overwritten by a valid [member target_node] each physics tick.
    #[export]
    target_position: Vector3,
    /// Optional shared target node.
    #[export]
    target_node: Option<Gd<Node3D>>,
    /// Shared target-node collision clearance radius; not used for individual target overrides.
    #[export]
    target_radius: f32,
    /// Rescan scene obstacles every physics tick; unmanaged manual additions are replaced.
    #[export]
    dynamic_obstacles: bool,
    /// Update crowd density shadow texture during simulation.
    #[export]
    enable_crowd_shadow: bool,
    /// Width of square shadow region centered at origin; effective minimum 10.
    #[export]
    shadow_area_size: f32,

    /// Collect CPU profiler statistics.
    #[export]
    enable_profiling: bool,
    profile_sum: [f64; 6],
    profile_avg: [f64; 6],
    profile_ticks: u32,
    profile_peak: f64,
    profile_last_peak: f64,

    /// Enable [MultiMesh] colors during [method spawn_crowd].
    #[export]
    enable_agent_colors: bool,
    /// Enable manager-owned [MultiMesh] custom data during [method spawn_crowd].
    #[export]
    enable_agent_custom_data: bool,
    /// Automatic: available logical CPUs minus two, minimum one; below 1024 agents automatic mode uses one
    /// worker. Positive requests are capped by available CPUs.
    #[export]
    simulation_threads: i32,
    worker_pool: Option<ThreadPool>,
    configured_workers: usize,

    agents: Vec<Agent>,
    agent_indices: HashMap<i64, usize>,
    next_agent_id: i64,
    next_velocities: Vec<Vector3>,
    transforms_buffer: Vec<Transform3D>,
    render_buffer: PackedFloat32Array,
    dirty_slots: Vec<usize>,

    cell_counts: Vec<u32>,
    cell_offsets: Vec<u32>,
    agent_cells: Vec<u32>,
    agent_cx: Vec<i32>,
    agent_cz: Vec<i32>,
    sorted_neighbors: Vec<Neighbor>,

    shadow_raw: Vec<u16>,
    shadow_blur: Vec<u16>,
    shadow_bytes: PackedByteArray,
    shadow_image: Option<Gd<Image>>,
    shadow_texture: Option<Gd<ImageTexture>>,

    cylinders: Vec<(f32, f32, f32)>,
    boxes: Vec<RotatedBox>,
    runtime_cylinders: Vec<(f32, f32, f32)>,
    runtime_boxes: Vec<RotatedBox>,
    runtime_cylinder_ids: Vec<i64>,
    runtime_box_ids: Vec<i64>,
    obstacle_indices: HashMap<i64, (bool, usize)>,
    next_obstacle_id: i64,
    time_passed: f32,
}

#[godot_api]
impl IMultiMeshInstance3D for RustCrowdManager {
    fn init(base: Base<MultiMeshInstance3D>) -> Self {
        Self {
            base,
            count: 500,
            initial_capacity: 0,
            max_agents: 0,
            spawn_radius: 40.0,
            move_speed: 6.0,
            separation_radius: 2.5,
            separation_force: 80.0,
            target_position: Vector3::ZERO,
            target_node: None,
            target_radius: 3.0,
            dynamic_obstacles: false,
            enable_crowd_shadow: false,
            shadow_area_size: 160.0,
            enable_profiling: false,
            profile_sum: [0.0; 6],
            profile_avg: [0.0; 6],
            profile_ticks: 0,
            profile_peak: 0.0,
            profile_last_peak: 0.0,
            enable_agent_colors: false,
            enable_agent_custom_data: false,
            simulation_threads: 0,
            worker_pool: None,
            configured_workers: 0,
            agents: Vec::new(),
            agent_indices: HashMap::new(),
            next_agent_id: 1,
            next_velocities: Vec::new(),
            transforms_buffer: Vec::new(),
            render_buffer: PackedFloat32Array::new(),
            dirty_slots: Vec::new(),
            cell_counts: vec![0; GRID_CELLS],
            cell_offsets: vec![0; GRID_CELLS + 1],
            agent_cells: Vec::new(),
            agent_cx: Vec::new(),
            agent_cz: Vec::new(),
            sorted_neighbors: Vec::new(),
            shadow_raw: vec![0; SHADOW_PIXELS],
            shadow_blur: vec![0; SHADOW_PIXELS],
            shadow_bytes: PackedByteArray::new(),
            shadow_image: None,
            shadow_texture: None,
            cylinders: Vec::new(),
            boxes: Vec::new(),
            runtime_cylinders: Vec::new(),
            runtime_boxes: Vec::new(),
            runtime_cylinder_ids: Vec::new(),
            runtime_box_ids: Vec::new(),
            obstacle_indices: HashMap::new(),
            next_obstacle_id: 1,
            time_passed: 0.0,
        }
    }

    fn ready(&mut self) {
        self.init_shadow_texture();
        self.scan_scene_obstacles();
        self.spawn_crowd();
    }

    fn physics_process(&mut self, delta: f64) {
        let total_start = self.enable_profiling.then(Instant::now);
        let dt = delta as f32;
        self.time_passed += dt;

        if self.dynamic_obstacles {
            self.scan_scene_obstacles();
        }

        let mut has_target_node = false;
        if let Some(ref target_obj) = self.target_node {
            if target_obj.is_instance_valid() {
                self.target_position = target_obj.get_global_position();
                has_target_node = true;
            }
        }

        let Some(multimesh) = self.base().get_multimesh() else {
            self.reset_profiler();
            return;
        };
        let agent_count = self.agents.len();
        if agent_count == 0 {
            self.reset_profiler();
            return;
        }

        let available = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let requested = match self.simulation_threads {
            n if n <= 0 => available.saturating_sub(2).max(1),
            n => (n as usize).min(available).max(1),
        };
        let workers = if self.simulation_threads <= 0 && agent_count < 1024 {
            1
        } else {
            requested
        };
        if self.configured_workers != workers {
            self.worker_pool = if workers > 1 {
                ThreadPoolBuilder::new().num_threads(workers).build().ok()
            } else {
                None
            };
            self.configured_workers = workers;
        }
        let pool = self.worker_pool.as_ref();
        let grid_start = total_start.map(|_| Instant::now());
        let cell_size = self.separation_radius.max(0.1);
        let inv_cell_size = 1.0 / cell_size;

        self.cell_counts.fill(0);
        for (i, agent) in self.agents.iter().enumerate() {
            let cx = (agent.pos.x * inv_cell_size).floor() as i32;
            let cz = (agent.pos.z * inv_cell_size).floor() as i32;
            let hash = Self::cell_hash(cx, cz);
            self.agent_cells[i] = hash as u32;
            self.agent_cx[i] = cx;
            self.agent_cz[i] = cz;
            self.cell_counts[hash] += 1;
        }

        let mut sum = 0u32;
        for c in 0..GRID_CELLS {
            self.cell_offsets[c] = sum;
            sum += self.cell_counts[c];
        }
        self.cell_offsets[GRID_CELLS] = sum;

        self.cell_counts.fill(0);
        for i in 0..agent_count {
            let hash = self.agent_cells[i] as usize;
            let dst = (self.cell_offsets[hash] + self.cell_counts[hash]) as usize;
            self.sorted_neighbors[dst] = Neighbor {
                x: self.agents[i].pos.x,
                z: self.agents[i].pos.z,
                cx: self.agent_cx[i],
                cz: self.agent_cz[i],
            };
            self.cell_counts[hash] += 1;
        }

        let movement_start = total_start.map(|_| Instant::now());
        let target = self.target_position;
        let t_rad = if has_target_node {
            self.target_radius
        } else {
            0.0
        };
        let speed = self.move_speed;
        let sep_rad = self.separation_radius;
        let sep_rad_sq = sep_rad * sep_rad;
        let sep_force = self.separation_force;

        let agents_ref = &self.agents;
        let cx_ref = &self.agent_cx;
        let cz_ref = &self.agent_cz;
        let offsets_ref = &self.cell_offsets;
        let sorted_ref = &self.sorted_neighbors;
        let cylinders_ref = &self.cylinders;
        let boxes_ref = &self.boxes;
        let runtime_cylinders = &self.runtime_cylinders;
        let runtime_boxes = &self.runtime_boxes;

        let calculate_velocity = |(i, next_vel): (usize, &mut Vector3)| {
            let agent = &agents_ref[i];
            if agent.paused {
                *next_vel = Vector3::ZERO;
                return;
            }
            let pos = agent.pos;
            let speed = agent.speed_override.unwrap_or(speed);
            let target = agent.target_override.unwrap_or(target);
            let t_rad = if agent.target_override.is_some() {
                0.0
            } else {
                t_rad
            };

            let mut to_target = Vector3::new(target.x - pos.x, 0.0, target.z - pos.z);
            let dist_to_target = to_target.length();
            let desired_vel = if dist_to_target > (t_rad + 0.3).max(0.5) {
                to_target /= dist_to_target;
                to_target * speed
            } else {
                Vector3::ZERO
            };

            let cx = cx_ref[i];
            let cz = cz_ref[i];
            let mut sep_x = 0.0f32;
            let mut sep_z = 0.0f32;

            for dx in -1..=1 {
                for dz in -1..=1 {
                    let nx = cx + dx;
                    let nz = cz + dz;
                    let hash = Self::cell_hash(nx, nz);
                    let start = offsets_ref[hash] as usize;
                    let end = offsets_ref[hash + 1] as usize;

                    for other in &sorted_ref[start..end] {
                        if other.cx != nx || other.cz != nz {
                            continue;
                        }
                        let x = pos.x - other.x;
                        let z = pos.z - other.z;
                        let d_sq = x * x + z * z;
                        if d_sq > 0.0001 && d_sq < sep_rad_sq {
                            let d = d_sq.sqrt();
                            let weight = (sep_rad - d) / sep_rad;
                            let inv_d = 1.0 / d;
                            sep_x += (x * inv_d) * weight;
                            sep_z += (z * inv_d) * weight;
                        }
                    }
                }
            }
            let separation = Vector3::new(sep_x, 0.0, sep_z);

            let mut obstacle_push = Vector3::ZERO;
            for &(ox, oz, orad) in cylinders_ref.iter().chain(runtime_cylinders.iter()) {
                let min_dist = orad + 0.45;
                let diff = Vector3::new(pos.x - ox, 0.0, pos.z - oz);
                let d_sq = diff.length_squared();
                if d_sq < min_dist * min_dist && d_sq > 0.0001 {
                    let d = d_sq.sqrt();
                    let normal = diff / d;
                    obstacle_push += normal * ((min_dist - d) * 25.0);
                }
            }

            let separation_vel = (separation * sep_force).limit_length(Some(speed * 1.5));
            let raw_vel = desired_vel + separation_vel + obstacle_push;
            *next_vel = raw_vel.limit_length(Some(speed * 1.5));
        };
        if let Some(pool) = pool {
            let velocities = &mut self.next_velocities;
            pool.install(|| {
                velocities
                    .par_iter_mut()
                    .enumerate()
                    .for_each(calculate_velocity)
            });
        } else {
            self.next_velocities
                .iter_mut()
                .enumerate()
                .for_each(calculate_velocity);
        }

        let transform_start = total_start.map(|_| Instant::now());
        let next_vels_ref = &self.next_velocities;
        let agent_radius = 0.4f32;
        let lerp_factor = (dt * 5.0).min(1.0);

        let update_agent =
            |(i, (agent, out_transform)): (usize, (&mut Agent, &mut Transform3D))| {
                if agent.paused {
                    Self::update_arrival(agent, target, t_rad);
                    return;
                }
                let speed = agent.speed_override.unwrap_or(speed);
                let target = agent.target_override.unwrap_or(target);
                let t_rad = if agent.target_override.is_some() {
                    0.0
                } else {
                    t_rad
                };
                agent.vel = agent.vel.lerp(next_vels_ref[i], lerp_factor);
                agent.pos += agent.vel * dt;
                if agent.impulse != Vector3::ZERO {
                    // Exact integration of exponential decay (6 per second).
                    let decay = (-6.0 * dt).exp();
                    agent.pos += agent.impulse * ((1.0 - decay) / 6.0);
                    agent.impulse *= decay;
                    if agent.impulse.length_squared() < 0.0001 {
                        agent.impulse = Vector3::ZERO;
                    }
                }

                if t_rad > 0.0 {
                    let min_dist = t_rad + agent_radius;
                    let diff = Vector3::new(agent.pos.x - target.x, 0.0, agent.pos.z - target.z);
                    let d_sq = diff.length_squared();
                    if d_sq < min_dist * min_dist && d_sq > 0.00001 {
                        let d = d_sq.sqrt();
                        let normal = diff / d;
                        agent.pos.x = target.x + normal.x * min_dist;
                        agent.pos.z = target.z + normal.z * min_dist;
                    }
                }

                for &(ox, oz, orad) in cylinders_ref.iter().chain(runtime_cylinders.iter()) {
                    let min_dist = orad + agent_radius;
                    let diff = Vector3::new(agent.pos.x - ox, 0.0, agent.pos.z - oz);
                    let d_sq = diff.length_squared();
                    if d_sq < min_dist * min_dist && d_sq > 0.00001 {
                        let d = d_sq.sqrt();
                        let normal = diff / d;
                        agent.pos.x = ox + normal.x * min_dist;
                        agent.pos.z = oz + normal.z * min_dist;
                    } else if d_sq <= 0.00001 && min_dist > 0.0 {
                        // Deterministic escape when an obstacle is placed on an agent.
                        agent.pos.x = ox + min_dist;
                        agent.pos.z = oz;
                    }
                }

                for b in boxes_ref.iter().chain(runtime_boxes.iter()) {
                    let dx = agent.pos.x - b.cx;
                    let dz = agent.pos.z - b.cz;
                    let local_x = dx * b.cos_y + dz * b.sin_y;
                    let local_z = -dx * b.sin_y + dz * b.cos_y;

                    let limit_x = b.half_x + agent_radius;
                    let limit_z = b.half_z + agent_radius;

                    if local_x.abs() < limit_x && local_z.abs() < limit_z {
                        let pen_x = limit_x - local_x.abs();
                        let pen_z = limit_z - local_z.abs();

                        let (new_lx, new_lz) = if pen_x < pen_z {
                            (local_x.signum() * limit_x, local_z)
                        } else {
                            (local_x, local_z.signum() * limit_z)
                        };

                        agent.pos.x = b.cx + new_lx * b.cos_y - new_lz * b.sin_y;
                        agent.pos.z = b.cz + new_lx * b.sin_y + new_lz * b.cos_y;
                    }
                }

                Self::update_arrival(agent, target, t_rad);

                let move_len = Vector2::new(agent.vel.x, agent.vel.z).length();
                let facing = agent.facing_override.unwrap_or(Vector3::new(
                    target.x - agent.pos.x,
                    0.0,
                    target.z - agent.pos.z,
                ));
                let mut basis = Basis::IDENTITY;
                if facing.length_squared() > 0.0001 {
                    let forward = facing.normalized();
                    let right = Vector3::UP.cross(forward);
                    basis = Basis::from_cols(right, Vector3::UP, forward);
                }

                let motion = (move_len / speed.max(0.1)).clamp(0.0, 1.0);
                agent.phase += dt * 14.0 * agent.animation_speed;
                if agent.phase >= std::f32::consts::TAU {
                    agent.phase = agent.phase.rem_euclid(std::f32::consts::TAU);
                }
                let wave = agent.phase.sin();
                let wobble = wave * 0.08 * motion;
                basis = basis * Basis::from_axis_angle(Vector3::BACK, wobble);
                let bobbing = wave.abs() * 0.10 * motion;

                if agent.visual_scale != 1.0 {
                    for row in &mut basis.rows {
                        *row *= agent.visual_scale;
                    }
                }
                let render_pos = Vector3::new(
                    agent.pos.x,
                    (0.5 + bobbing) * agent.visual_scale,
                    agent.pos.z,
                );
                *out_transform = Transform3D::new(basis, render_pos);
            };
        if let Some(pool) = pool {
            let agents = &mut self.agents;
            let transforms = &mut self.transforms_buffer;
            pool.install(|| {
                agents
                    .par_iter_mut()
                    .zip(transforms.par_iter_mut())
                    .enumerate()
                    .for_each(update_agent)
            });
        } else {
            self.agents
                .iter_mut()
                .zip(self.transforms_buffer.iter_mut())
                .enumerate()
                .for_each(update_agent);
        }

        // Collect transitions on the main thread after parallel movement.
        let mut reached = PackedInt64Array::new();
        let mut left = PackedInt64Array::new();
        for agent in &self.agents {
            match agent.arrival_transition {
                1 => reached.push(agent.id),
                -1 => left.push(agent.id),
                _ => {}
            }
        }
        if !reached.is_empty() {
            self.queue_event("agents_reached_target", &[reached.to_variant()]);
        }
        if !left.is_empty() {
            self.queue_event("agents_left_target", &[left.to_variant()]);
        }

        let render_start = total_start.map(|_| Instant::now());
        let mm_rid = multimesh.get_rid();
        let mut rs = RenderingServer::singleton();
        if multimesh.is_using_custom_data() && !self.enable_agent_custom_data {
            for (i, transform) in self.transforms_buffer.iter().enumerate() {
                rs.multimesh_instance_set_transform(mm_rid, i as i32, *transform);
            }
        } else {
            self.upload_visual_buffer(&multimesh, &mut rs);
        }

        let shadow_start = total_start.map(|_| Instant::now());
        if self.enable_crowd_shadow {
            self.update_shadow_texture();
        }
        if let (
            Some(total),
            Some(grid),
            Some(movement),
            Some(transform),
            Some(render),
            Some(shadow),
        ) = (
            total_start,
            grid_start,
            movement_start,
            transform_start,
            render_start,
            shadow_start,
        ) {
            let end = Instant::now();
            let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.0;
            let sample = [
                ms(grid, movement),
                ms(movement, transform),
                ms(transform, render),
                ms(render, shadow),
                ms(shadow, end),
                ms(total, end),
            ];
            for (sum, value) in self.profile_sum.iter_mut().zip(sample) {
                *sum += value;
            }
            self.profile_peak = self.profile_peak.max(sample[5]);
            self.profile_ticks += 1;
            if self.profile_ticks >= 30 {
                for i in 0..6 {
                    self.profile_avg[i] = self.profile_sum[i] / self.profile_ticks as f64;
                }
                self.profile_last_peak = self.profile_peak;
                self.profile_sum = [0.0; 6];
                self.profile_ticks = 0;
                self.profile_peak = 0.0;
            }
        } else {
            self.reset_profiler();
        }
    }
}

#[godot_api]
impl RustCrowdManager {
    #[inline(always)]
    fn cell_hash(cx: i32, cz: i32) -> usize {
        let ux = (cx as u32).wrapping_mul(73856093);
        let uz = (cz as u32).wrapping_mul(19349663);
        ((ux ^ uz) as usize) & (GRID_CELLS - 1)
    }

    fn reset_profiler(&mut self) {
        self.profile_ticks = 0;
        self.profile_sum = [0.0; 6];
        self.profile_peak = 0.0;
        self.profile_avg = [0.0; 6];
        self.profile_last_peak = 0.0;
    }

    fn init_shadow_texture(&mut self) {
        self.shadow_bytes.resize(SHADOW_PIXELS);
        self.shadow_bytes.as_mut_slice().fill(0);
        let size = SHADOW_RES as i32;
        if let Some(img) =
            Image::create_from_data(size, size, false, Format::L8, &self.shadow_bytes)
        {
            let tex = ImageTexture::create_from_image(&img);
            self.shadow_image = Some(img);
            self.shadow_texture = tex;
        }
    }

    fn update_shadow_texture(&mut self) {
        let area = self.shadow_area_size.max(10.0);
        let half = area * 0.5;
        let inv_area = (SHADOW_RES as f32) / area;

        self.shadow_raw.fill(0);
        for agent in &self.agents {
            let gx = ((agent.pos.x + half) * inv_area).floor() as i32;
            let gz = ((agent.pos.z + half) * inv_area).floor() as i32;
            if gx >= 0 && gx < (SHADOW_RES as i32) && gz >= 0 && gz < (SHADOW_RES as i32) {
                let idx = (gz as usize) * SHADOW_RES + (gx as usize);
                self.shadow_raw[idx] = self.shadow_raw[idx].saturating_add(90);
            }
        }

        for z in 0..SHADOW_RES {
            for x in 0..SHADOW_RES {
                let mut acc = 0u32;
                for dz in -1..=1i32 {
                    let nz = (z as i32 + dz).clamp(0, SHADOW_RES as i32 - 1) as usize;
                    for dx in -1..=1i32 {
                        let nx = (x as i32 + dx).clamp(0, SHADOW_RES as i32 - 1) as usize;
                        acc += self.shadow_raw[nz * SHADOW_RES + nx] as u32;
                    }
                }
                self.shadow_blur[z * SHADOW_RES + x] = (acc / 9).min(255) as u16;
            }
        }

        let dst = self.shadow_bytes.as_mut_slice();
        for i in 0..SHADOW_PIXELS {
            dst[i] = self.shadow_blur[i] as u8;
        }

        let size = SHADOW_RES as i32;
        if let (Some(img), Some(tex)) = (self.shadow_image.as_mut(), self.shadow_texture.as_mut()) {
            img.set_data(size, size, false, Format::L8, &self.shadow_bytes);
            tex.update(&*img);
        }
    }

    /// Return [constant Vector3.ZERO], the fixed center of the shadow map.
    #[func]
    fn get_shadow_center(&self) -> Vector3 {
        Vector3::ZERO
    }

    /// Return the generated 128 x 128 L8 [ImageTexture], or null if unavailable.
    #[func]
    fn get_crowd_shadow_texture(&self) -> Option<Gd<ImageTexture>> {
        self.shadow_texture.clone()
    }

    /// Successful new IDs, once per spawn operation.
    #[signal]
    fn agents_spawned(ids: PackedInt64Array);
    /// Removed IDs, including legacy kills and respawn replacement.
    #[signal]
    fn agents_removed(ids: PackedInt64Array);
    /// Nonempty [method clear_agents] operation; not emitted by [method spawn_crowd].
    #[signal]
    fn agents_cleared();
    /// Population changed; no event if old and new counts match.
    #[signal]
    fn agent_count_changed(count: i32);
    /// [MultiMesh] capacity changed.
    #[signal]
    fn capacity_changed(capacity: i32);
    /// Transition from below a positive limit to full, or validated limit change from not full to full.
    #[signal]
    fn agent_limit_reached();
    /// Batch of entry transitions on a physics tick.
    #[signal]
    fn agents_reached_target(ids: PackedInt64Array);
    /// Batch of exit transitions on a physics tick.
    #[signal]
    fn agents_left_target(ids: PackedInt64Array);

    // Deferred delivery avoids reentrant Rust borrows in signal callbacks.
    fn queue_event(&mut self, name: &str, args: &[Variant]) {
        let mut values = Vec::with_capacity(args.len() + 1);
        values.push(StringName::from(name).to_variant());
        values.extend_from_slice(args);
        self.base_mut().call_deferred("emit_signal", &values);
    }

    fn finish_events(
        &mut self,
        old_count: usize,
        old_capacity: i32,
        removed: PackedInt64Array,
        spawned: PackedInt64Array,
        cleared: bool,
    ) {
        if !removed.is_empty() {
            self.queue_event("agents_removed", &[removed.to_variant()]);
        }
        if cleared {
            self.queue_event("agents_cleared", &[]);
        }
        if !spawned.is_empty() {
            self.queue_event("agents_spawned", &[spawned.to_variant()]);
        }
        let capacity = self.get_capacity();
        if capacity != old_capacity {
            self.queue_event("capacity_changed", &[capacity.to_variant()]);
        }
        let count = self.agents.len();
        if count != old_count {
            self.queue_event("agent_count_changed", &[(count as i32).to_variant()]);
        }
        if self.max_agents > 0 && old_count < self.agent_limit() && count >= self.agent_limit() {
            self.queue_event("agent_limit_reached", &[]);
        }
    }

    /// Replace all agents with a random disk population using [member count], [member spawn_radius] and the
    /// configured limit [member max_agents]. Creates a fallback capsule [MultiMesh] if absent; resets profiling. Existing
    /// obstacles remain.
    #[func]
    fn spawn_crowd(&mut self) {
        let old_count = self.agents.len();
        let old_capacity = self.get_capacity();
        let removed = self.get_all_agent_ids();
        let mut rng = rand::rng();
        let count = (self.count.max(0) as usize).min(self.agent_limit());
        self.agents.clear();
        self.agent_indices.clear();
        self.dirty_slots.clear();
        self.agents.reserve(count);
        self.agent_indices.reserve(count);
        self.next_velocities = vec![Vector3::ZERO; count];
        self.transforms_buffer = vec![Transform3D::IDENTITY; count];
        self.agent_cells = vec![0; count];
        self.agent_cx = vec![0; count];
        self.agent_cz = vec![0; count];
        self.sorted_neighbors = vec![Neighbor::default(); count];

        for _ in 0..count {
            let angle = rng.random_range(0.0..std::f32::consts::TAU);
            let r = self.spawn_radius * rng.random_range(0.0f32..1.0f32).sqrt();
            let pos = Vector3::new(angle.cos() * r, 0.0, angle.sin() * r);
            if self.insert_agent(pos, rng.random_range(0.0..10.0)) == 0 {
                break;
            }
        }

        let mut mm = match self.base().get_multimesh() {
            Some(existing) => existing,
            None => {
                let mut new_mm = MultiMesh::new_gd();
                let mut capsule = CapsuleMesh::new_gd();
                capsule.set_radius(0.35);
                capsule.set_height(1.8);
                new_mm.set_mesh(&capsule);
                self.base_mut().set_multimesh(&new_mm);
                new_mm
            }
        };

        if mm.get_transform_format() != TransformFormat::TRANSFORM_3D {
            mm.set_instance_count(0);
            mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        }
        if self.enable_agent_colors && !mm.is_using_colors() {
            let old_capacity = mm.get_instance_count();
            mm.set_instance_count(0);
            mm.set_use_colors(true);
            mm.set_instance_count(old_capacity);
        }
        if self.enable_agent_custom_data && !mm.is_using_custom_data() {
            let old_capacity = mm.get_instance_count();
            mm.set_instance_count(0);
            mm.set_use_custom_data(true);
            mm.set_instance_count(old_capacity);
        }
        let capacity = self
            .agents
            .len()
            .max((self.initial_capacity.max(0) as usize).min(self.agent_limit()));
        if mm.get_instance_count() < capacity as i32 {
            mm.set_instance_count(capacity as i32);
        }
        mm.set_visible_instance_count(self.agents.len() as i32);
        self.resize_agent_buffers();
        let mut rs = RenderingServer::singleton();
        let rid = mm.get_rid();
        for (i, agent) in self.agents.iter().enumerate() {
            let transform =
                Transform3D::new(Basis::IDENTITY, Vector3::new(agent.pos.x, 0.5, agent.pos.z));
            self.transforms_buffer[i] = transform;
            rs.multimesh_instance_set_transform(rid, i as i32, transform);
            if mm.is_using_colors() {
                mm.set_instance_color(i as i32, agent.color);
            }
            if self.enable_agent_custom_data && mm.is_using_custom_data() {
                mm.set_instance_custom_data(i as i32, agent.custom_data);
            }
        }
        if self.enable_crowd_shadow {
            self.update_shadow_texture();
        }
        self.reset_profiler();
        let spawned = self.get_all_agent_ids();
        self.finish_events(old_count, old_capacity, removed, spawned, false);
    }

    /// Set requested worker count; negative values become 0 (automatic). Applied during a
    /// subsequent nonempty physics tick.
    #[func]
    fn configure_simulation_threads(&mut self, threads: i32) {
        self.simulation_threads = threads.max(0);
    }

    /// Return actual worker pool size, or 1 when no pool exists. Read after simulation starts.
    #[func]
    fn get_active_simulation_threads(&self) -> i32 {
        self.worker_pool
            .as_ref()
            .map(|p| p.current_num_threads() as i32)
            .unwrap_or(1)
    }

    /// Return seven floats: grid, separation/steering, movement/animation/arrival, [RenderingServer]
    /// submission, shadow, total Rust, peak total for the last completed sample window.
    #[func]
    fn get_profile_stats(&self) -> PackedFloat32Array {
        let mut result = PackedFloat32Array::new();
        for value in self.profile_avg {
            result.push(value as f32);
        }
        result.push(self.profile_last_peak as f32);
        result
    }

    /// Return the number of existing agents, including paused agents.
    #[func]
    fn get_active_count(&self) -> i32 {
        self.agents.len() as i32
    }

    /// Add an unmanaged cylinder; invalid geometry is ignored.
    #[func]
    fn add_cylinder_obstacle(&mut self, x: f32, z: f32, radius: f32) {
        if Self::valid_cylinder(x, z, radius) {
            self.cylinders.push((x, z, radius));
        }
    }

    /// Add an unmanaged rotated box; invalid geometry is ignored.
    #[func]
    fn add_box_obstacle(
        &mut self,
        center_x: f32,
        center_z: f32,
        size_x: f32,
        size_z: f32,
        yaw: f32,
    ) {
        if let Some(b) = Self::make_runtime_box(center_x, center_z, size_x, size_z, yaw) {
            self.boxes.push(b);
        }
    }

    /// Clear all managed and unmanaged obstacles, without resetting ID sequence. Automatic scanning
    /// may restore scene obstacles on the next tick.
    #[func]
    fn clear_obstacles(&mut self) {
        self.cylinders.clear();
        self.boxes.clear();
        self.runtime_cylinders.clear();
        self.runtime_boxes.clear();
        self.runtime_cylinder_ids.clear();
        self.runtime_box_ids.clear();
        self.obstacle_indices.clear();
    }

    /// Replace unmanaged obstacles with [MeshInstance3D] nodes in group `crowd_obstacle` using
    /// [CylinderMesh] or [BoxMesh]. Uses global position/yaw and local scale; cylinder uses
    /// [code]max(`top_radius`, `bottom_radius`)[/code] times `scale.x`. Managed obstacles survive. Requires scene
    /// tree.
    #[func]
    fn scan_scene_obstacles(&mut self) {
        self.cylinders.clear();
        self.boxes.clear();
        let tree = self.base().get_tree();
        let nodes = tree.get_nodes_in_group("crowd_obstacle");

        for node in nodes.iter_shared() {
            if let Ok(mesh_inst) = node.try_cast::<MeshInstance3D>() {
                let Some(mesh) = mesh_inst.get_mesh() else {
                    continue;
                };
                let pos = mesh_inst.get_global_position();
                let scale = mesh_inst.get_scale();
                let yaw = mesh_inst.get_global_rotation().y;

                if let Ok(cyl) = mesh.clone().try_cast::<CylinderMesh>() {
                    let r = cyl.get_top_radius().max(cyl.get_bottom_radius()) * scale.x;
                    self.add_cylinder_obstacle(pos.x, pos.z, r);
                } else if let Ok(box_m) = mesh.try_cast::<BoxMesh>() {
                    let size = box_m.get_size();
                    self.add_box_obstacle(pos.x, pos.z, size.x * scale.x, size.z * scale.z, yaw);
                }
            }
        }
    }

    /// Return positions within inclusive [param radius], not IDs.
    #[func]
    fn get_agents_in_radius(&self, center: Vector3, radius: f32) -> PackedVector3Array {
        if !Self::query_valid_point(center) || !Self::query_valid_radius(radius) {
            return PackedVector3Array::new();
        }
        let r_sq = (radius as f64).powi(2);
        let matching: Vec<Vector3> = self
            .agents
            .par_iter()
            .filter_map(|a| {
                let dx = a.pos.x as f64 - center.x as f64;
                let dz = a.pos.z as f64 - center.z as f64;
                if (dx * dx + dz * dz) <= r_sq {
                    Some(a.pos)
                } else {
                    None
                }
            })
            .collect();

        let mut arr = PackedVector3Array::new();
        for p in matching {
            arr.push(p);
        }
        arr
    }

    /// Remove nearest agent within [param radius] and return its previous position, or [constant Vector3.INF]. Equal
    /// distances favor the last matching dense slot.
    #[func]
    fn kill_nearest_agent(&mut self, hit_pos: Vector3, radius: f32) -> Vector3 {
        if !Self::query_valid_point(hit_pos) || !Self::query_valid_radius(radius) {
            return Vector3::INF;
        }
        let mut best_idx = None;
        let mut best_dist_sq = (radius as f64).powi(2);

        for (i, agent) in self.agents.iter().enumerate() {
            let dx = agent.pos.x as f64 - hit_pos.x as f64;
            let dz = agent.pos.z as f64 - hit_pos.z as f64;
            let d_sq = dx * dx + dz * dz;
            if d_sq <= best_dist_sq {
                best_dist_sq = d_sq;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            let dead_pos = self.agents[idx].pos;
            let old_count = self.agents.len();
            let old_capacity = self.get_capacity();
            let mut removed = PackedInt64Array::new();
            removed.push(self.agents[idx].id);
            self.remove_agent_at(idx);
            self.sync_multimesh_count();
            self.finish_events(
                old_count,
                old_capacity,
                removed,
                PackedInt64Array::new(),
                false,
            );
            return dead_pos;
        }
        Vector3::INF
    }

    /// Remove all agents within inclusive [param radius] and return their previous positions.
    #[func]
    fn kill_agents_in_radius(&mut self, center: Vector3, radius: f32) -> PackedVector3Array {
        if !Self::query_valid_point(center) || !Self::query_valid_radius(radius) {
            return PackedVector3Array::new();
        }
        let r_sq = (radius as f64).powi(2);
        let old_count = self.agents.len();
        let old_capacity = self.get_capacity();
        let mut removed = PackedInt64Array::new();
        let mut killed_positions = PackedVector3Array::new();
        let mut i = 0;

        while i < self.agents.len() {
            let dx = self.agents[i].pos.x as f64 - center.x as f64;
            let dz = self.agents[i].pos.z as f64 - center.z as f64;
            if (dx * dx + dz * dz) <= r_sq {
                killed_positions.push(self.agents[i].pos);
                removed.push(self.agents[i].id);
                self.remove_agent_at(i);
            } else {
                i += 1;
            }
        }

        if !killed_positions.is_empty() {
            self.sync_multimesh_count();
        }
        self.finish_events(
            old_count,
            old_capacity,
            removed,
            PackedInt64Array::new(),
            false,
        );
        killed_positions
    }

    fn insert_agent(&mut self, position: Vector3, phase: f32) -> i64 {
        if self.agents.len() >= self.agent_limit() || self.next_agent_id == i64::MAX {
            return 0;
        }
        if !position.x.is_finite() || !position.z.is_finite() {
            return 0;
        }
        let id = self.next_agent_id;
        self.next_agent_id += 1;
        self.agent_indices.insert(id, self.agents.len());
        self.agents.push(Agent {
            id,
            pos: Vector3::new(position.x, 0.0, position.z),
            vel: Vector3::ZERO,
            phase: phase.rem_euclid(std::f32::consts::TAU),
            speed_override: None,
            target_override: None,
            paused: false,
            impulse: Vector3::ZERO,
            visual_scale: 1.0,
            color: Color::WHITE,
            tag: 0,
            mask: 1,
            custom_data: Color::from_rgba(0.0, 0.0, 0.0, 0.0),
            facing_override: None,
            animation_speed: 1.0,
            arrival_radius_override: None,
            reached_target: false,
            arrival_transition: 0,
        });
        id
    }

    fn remove_agent_at(&mut self, index: usize) {
        let removed = self.agents.swap_remove(index);
        self.agent_indices.remove(&removed.id);
        self.transforms_buffer.swap_remove(index);
        self.dirty_slots.push(index);
        if let Some(moved) = self.agents.get(index) {
            self.agent_indices.insert(moved.id, index);
        }
    }

    /// Create one agent at XZ [param position]; return its ID or 0 on failure.
    #[func]
    fn spawn_agent(&mut self, position: Vector3) -> i64 {
        let old_count = self.agents.len();
        let old_capacity = self.get_capacity();
        let id = self.insert_agent(position, rand::rng().random_range(0.0..10.0));
        if id != 0 {
            self.sync_multimesh_count();
            let mut spawned = PackedInt64Array::new();
            spawned.push(id);
            self.finish_events(
                old_count,
                old_capacity,
                PackedInt64Array::new(),
                spawned,
                false,
            );
        }
        id
    }

    /// Create agents in input order; return one ID per position, including 0 for each failed spawn.
    #[func]
    fn spawn_agents(&mut self, positions: PackedVector3Array) -> PackedInt64Array {
        let old_count = self.agents.len();
        let old_capacity = self.get_capacity();
        let mut ids = PackedInt64Array::new();
        let mut rng = rand::rng();
        for position in positions.as_slice() {
            ids.push(self.insert_agent(*position, rng.random_range(0.0..10.0)));
        }
        if ids.as_slice().iter().any(|&id| id != 0) {
            self.sync_multimesh_count();
            let mut spawned = PackedInt64Array::new();
            for &id in ids.as_slice() {
                if id != 0 {
                    spawned.push(id);
                }
            }
            self.finish_events(
                old_count,
                old_capacity,
                PackedInt64Array::new(),
                spawned,
                false,
            );
        }
        ids
    }

    /// Return whether the [param id] currently exists.
    #[func]
    fn has_agent(&self, id: i64) -> bool {
        self.agent_indices.contains_key(&id)
    }

    /// Return simulation position or [constant Vector3.INF].
    #[func]
    fn get_agent_position(&self, id: i64) -> Vector3 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].pos)
            .unwrap_or(Vector3::INF)
    }

    /// Set finite nonnegative individual [param speed].
    #[func]
    fn set_agent_speed(&mut self, id: i64, speed: f32) -> bool {
        if !speed.is_finite() || speed < 0.0 {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].speed_override = Some(speed);
        true
    }

    /// Return effective speed, or -1.0 for an invalid [param id].
    #[func]
    fn get_agent_speed(&self, id: i64) -> f32 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].speed_override.unwrap_or(self.move_speed))
            .unwrap_or(-1.0)
    }

    /// Restore inheritance of [member move_speed].
    #[func]
    fn reset_agent_speed(&mut self, id: i64) -> bool {
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].speed_override = None;
        true
    }

    /// Set a finite individual XZ target, overriding the shared target.
    #[func]
    fn set_agent_target(&mut self, id: i64, position: Vector3) -> bool {
        if !position.x.is_finite() || !position.z.is_finite() {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].target_override = Some(Vector3::new(position.x, 0.0, position.z));
        true
    }

    /// Return effective target (shared position or override), or [constant Vector3.INF]. Shared node position
    /// is refreshed during physics.
    #[func]
    fn get_agent_target(&self, id: i64) -> Vector3 {
        self.agent_indices
            .get(&id)
            .map(|&i| {
                self.agents[i]
                    .target_override
                    .unwrap_or(self.target_position)
            })
            .unwrap_or(Vector3::INF)
    }

    /// Restore shared target inheritance.
    #[func]
    fn clear_agent_target(&mut self, id: i64) -> bool {
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].target_override = None;
        true
    }

    /// Teleport to finite XZ coordinates, update the visual origin immediately and clear velocity
    /// and impulse.
    #[func]
    fn set_agent_position(&mut self, id: i64, position: Vector3) -> bool {
        if !position.x.is_finite() || !position.z.is_finite() {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        let agent = &mut self.agents[i];
        agent.pos = Vector3::new(position.x, 0.0, position.z);
        agent.vel = Vector3::ZERO;
        agent.impulse = Vector3::ZERO;
        self.next_velocities[i] = Vector3::ZERO;
        self.transforms_buffer[i].origin =
            Vector3::new(position.x, 0.5 * agent.visual_scale, position.z);
        if let Some(mm) = self.base().get_multimesh() {
            RenderingServer::singleton().multimesh_instance_set_transform(
                mm.get_rid(),
                i as i32,
                self.transforms_buffer[i],
            );
        }
        true
    }

    /// Return ordinary steering velocity (excluding impulse), or [constant Vector3.INF].
    #[func]
    fn get_agent_velocity(&self, id: i64) -> Vector3 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].vel)
            .unwrap_or(Vector3::INF)
    }

    /// Remove the specified agent; return `false` if absent.
    #[func]
    fn remove_agent(&mut self, id: i64) -> bool {
        let Some(&index) = self.agent_indices.get(&id) else {
            return false;
        };
        let old_count = self.agents.len();
        let old_capacity = self.get_capacity();
        self.remove_agent_at(index);
        self.sync_multimesh_count();
        let mut removed = PackedInt64Array::new();
        removed.push(id);
        self.finish_events(
            old_count,
            old_capacity,
            removed,
            PackedInt64Array::new(),
            false,
        );
        true
    }

    /// Remove existing [param ids] and return the number removed; repeated IDs are removed only once.
    #[func]
    fn remove_agents(&mut self, ids: PackedInt64Array) -> i32 {
        let old_count = self.agents.len();
        let old_capacity = self.get_capacity();
        let mut removed_ids = PackedInt64Array::new();
        let mut removed = 0;
        for id in ids.as_slice() {
            if let Some(&index) = self.agent_indices.get(id) {
                self.remove_agent_at(index);
                removed += 1;
                removed_ids.push(*id);
            }
        }
        if removed > 0 {
            self.sync_multimesh_count();
        }
        self.finish_events(
            old_count,
            old_capacity,
            removed_ids,
            PackedInt64Array::new(),
            false,
        );
        removed
    }

    /// Remove all agents without clearing obstacles or shrinking capacity.
    #[func]
    fn clear_agents(&mut self) {
        let old_count = self.agents.len();
        let old_capacity = self.get_capacity();
        let removed = self.get_all_agent_ids();
        self.agents.clear();
        self.agent_indices.clear();
        self.dirty_slots.clear();
        self.transforms_buffer.clear();
        self.sync_multimesh_count();
        self.finish_events(
            old_count,
            old_capacity,
            removed,
            PackedInt64Array::new(),
            old_count != 0,
        );
    }

    /// Return IDs within the inclusive [param radius].
    #[func]
    fn get_agent_ids_in_radius(&self, center: Vector3, radius: f32) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if !Self::query_valid_point(center) || !Self::query_valid_radius(radius) {
            return ids;
        }
        let r_sq = (radius as f64).powi(2);
        for agent in &self.agents {
            let dx = agent.pos.x as f64 - center.x as f64;
            let dz = agent.pos.z as f64 - center.z as f64;
            if dx * dx + dz * dz <= r_sq {
                ids.push(agent.id);
            }
        }
        ids
    }

    fn resize_agent_buffers(&mut self) {
        let new_len = self.agents.len();
        self.next_velocities.resize(new_len, Vector3::ZERO);
        self.transforms_buffer
            .resize(new_len, Transform3D::IDENTITY);
        self.agent_cells.resize(new_len, 0);
        self.agent_cx.resize(new_len, 0);
        self.agent_cz.resize(new_len, 0);
        self.sorted_neighbors.resize(new_len, Neighbor::default());
    }

    fn sync_multimesh_count(&mut self) {
        let old_len = self.transforms_buffer.len();
        self.resize_agent_buffers();
        for i in old_len..self.agents.len() {
            let p = self.agents[i].pos;
            self.transforms_buffer[i] =
                Transform3D::new(Basis::IDENTITY, Vector3::new(p.x, 0.5, p.z));
            self.dirty_slots.push(i);
        }
        if let Some(mut mm) = self.base().get_multimesh() {
            let active = self.agents.len();
            let capacity = mm.get_instance_count() as usize;
            let grew = active > capacity;
            if grew {
                let next = active
                    .max(capacity.saturating_add((capacity / 2).max(64)))
                    .min(self.agent_limit());
                mm.set_instance_count(next as i32);
            }
            let mut rs = RenderingServer::singleton();
            let rid = mm.get_rid();
            if grew {
                for (i, transform) in self.transforms_buffer.iter().enumerate() {
                    rs.multimesh_instance_set_transform(rid, i as i32, *transform);
                    if mm.is_using_colors() {
                        mm.set_instance_color(i as i32, self.agents[i].color);
                    }
                    if self.enable_agent_custom_data && mm.is_using_custom_data() {
                        mm.set_instance_custom_data(i as i32, self.agents[i].custom_data);
                    }
                }
            } else {
                for &i in &self.dirty_slots {
                    if let Some(transform) = self.transforms_buffer.get(i) {
                        rs.multimesh_instance_set_transform(rid, i as i32, *transform);
                        if mm.is_using_colors() {
                            mm.set_instance_color(i as i32, self.agents[i].color);
                        }
                        if self.enable_agent_custom_data && mm.is_using_custom_data() {
                            mm.set_instance_custom_data(i as i32, self.agents[i].custom_data);
                        }
                    }
                }
            }
            mm.set_visible_instance_count(active as i32);
        }
        self.dirty_slots.clear();
        if self.agents.is_empty() {
            self.reset_profiler();
            self.update_shadow_texture();
        }
    }

    fn agent_limit(&self) -> usize {
        if self.max_agents > 0 {
            self.max_agents as usize
        } else {
            i32::MAX as usize
        }
    }

    /// Apply the same [param speed] to the supplied [param ids].
    #[func]
    fn set_agents_speed(&mut self, ids: PackedInt64Array, speed: f32) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_speed(id, speed) {
                updated += 1;
            }
        }
        updated
    }

    /// Restore shared speed for the supplied [param ids].
    #[func]
    fn reset_agents_speed(&mut self, ids: PackedInt64Array) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.reset_agent_speed(id) {
                updated += 1;
            }
        }
        updated
    }

    /// Apply the same individual target to the supplied [param ids].
    #[func]
    fn set_agents_target(&mut self, ids: PackedInt64Array, position: Vector3) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_target(id, position) {
                updated += 1;
            }
        }
        updated
    }

    /// Restore shared target inheritance for the supplied [param ids].
    #[func]
    fn clear_agents_target(&mut self, ids: PackedInt64Array) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.clear_agent_target(id) {
                updated += 1;
            }
        }
        updated
    }

    /// Teleport corresponding [param ids] to positions. Unequal array lengths return 0 without changes.
    #[func]
    fn set_agents_positions(
        &mut self,
        ids: PackedInt64Array,
        positions: PackedVector3Array,
    ) -> i32 {
        if ids.len() != positions.len() {
            return 0;
        }
        let mut updated = 0;
        for (&id, &position) in ids.as_slice().iter().zip(positions.as_slice()) {
            if self.set_agent_position(id, position) {
                updated += 1;
            }
        }
        updated
    }

    /// Return positions corresponding to input [param ids].
    #[func]
    fn get_agents_positions(&self, ids: PackedInt64Array) -> PackedVector3Array {
        let mut result = PackedVector3Array::new();
        for &id in ids.as_slice() {
            result.push(self.get_agent_position(id));
        }
        result
    }

    /// Return ordinary velocities corresponding to input [param ids].
    #[func]
    fn get_agents_velocities(&self, ids: PackedInt64Array) -> PackedVector3Array {
        let mut result = PackedVector3Array::new();
        for &id in ids.as_slice() {
            result.push(self.get_agent_velocity(id));
        }
        result
    }

    /// Return effective speeds corresponding to input [param ids].
    #[func]
    fn get_agents_speeds(&self, ids: PackedInt64Array) -> PackedFloat32Array {
        let mut result = PackedFloat32Array::new();
        for &id in ids.as_slice() {
            result.push(self.get_agent_speed(id));
        }
        result
    }

    /// Return effective targets corresponding to input [param ids].
    #[func]
    fn get_agents_targets(&self, ids: PackedInt64Array) -> PackedVector3Array {
        let mut result = PackedVector3Array::new();
        for &id in ids.as_slice() {
            result.push(self.get_agent_target(id));
        }
        result
    }

    /// Return all IDs in current dense storage order.
    #[func]
    fn get_all_agent_ids(&self) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        for agent in &self.agents {
            ids.push(agent.id);
        }
        ids
    }

    /// Return nearest ID within [param radius], or 0; equal distances favor lower ID.
    #[func]
    fn get_nearest_agent(&self, center: Vector3, radius: f32) -> i64 {
        if !center.x.is_finite() || !center.z.is_finite() || !radius.is_finite() || radius < 0.0 {
            return 0;
        }
        let mut best_id = 0;
        let mut best_sq = (radius as f64).powi(2);
        for agent in &self.agents {
            let dx = agent.pos.x as f64 - center.x as f64;
            let dz = agent.pos.z as f64 - center.z as f64;
            let d_sq = dx * dx + dz * dz;
            if d_sq <= best_sq && (best_id == 0 || d_sq < best_sq || agent.id < best_id) {
                best_sq = d_sq;
                best_id = agent.id;
            }
        }
        best_id
    }

    /// Count agents within [param radius] without allocating a result array.
    #[func]
    fn count_agents_in_radius(&self, center: Vector3, radius: f32) -> i32 {
        if !center.x.is_finite() || !center.z.is_finite() || !radius.is_finite() || radius < 0.0 {
            return 0;
        }
        let r_sq = (radius as f64).powi(2);
        self.agents
            .iter()
            .filter(|agent| {
                let dx = agent.pos.x as f64 - center.x as f64;
                let dz = agent.pos.z as f64 - center.z as f64;
                dx * dx + dz * dz <= r_sq
            })
            .count() as i32
    }

    /// Return IDs inside an axis-aligned XZ rectangle; corners may be supplied in either order.
    #[func]
    fn get_agent_ids_in_box(&self, corner_a: Vector3, corner_b: Vector3) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if !corner_a.x.is_finite()
            || !corner_a.z.is_finite()
            || !corner_b.x.is_finite()
            || !corner_b.z.is_finite()
        {
            return ids;
        }
        let min_x = corner_a.x.min(corner_b.x);
        let max_x = corner_a.x.max(corner_b.x);
        let min_z = corner_a.z.min(corner_b.z);
        let max_z = corner_a.z.max(corner_b.z);
        for agent in &self.agents {
            if agent.pos.x >= min_x
                && agent.pos.x <= max_x
                && agent.pos.z >= min_z
                && agent.pos.z <= max_z
            {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Return all positions in current dense order, matching [method get_all_agent_ids] if population is
    /// unchanged.
    #[func]
    fn get_all_agent_positions(&self) -> PackedVector3Array {
        let mut positions = PackedVector3Array::new();
        for agent in &self.agents {
            positions.push(agent.pos);
        }
        positions
    }

    /// Return all ordinary velocities in the same dense order.
    #[func]
    fn get_all_agent_velocities(&self) -> PackedVector3Array {
        let mut velocities = PackedVector3Array::new();
        for agent in &self.agents {
            velocities.push(agent.vel);
        }
        velocities
    }

    /// Set pause state; pausing clears velocity and impulse immediately.
    #[func]
    fn set_agent_paused(&mut self, id: i64, paused: bool) -> bool {
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].paused = paused;
        if paused {
            self.agents[i].vel = Vector3::ZERO;
            self.agents[i].impulse = Vector3::ZERO;
            self.next_velocities[i] = Vector3::ZERO;
        }
        true
    }

    /// Return pause state; `false` for missing [param id].
    #[func]
    fn is_agent_paused(&self, id: i64) -> bool {
        self.agent_indices
            .get(&id)
            .is_some_and(|&i| self.agents[i].paused)
    }

    /// Set pause state for supplied [param ids].
    #[func]
    fn set_agents_paused(&mut self, ids: PackedInt64Array, paused: bool) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_paused(id, paused) {
                updated += 1;
            }
        }
        updated
    }

    /// Return all paused agent IDs.
    #[func]
    fn get_paused_agent_ids(&self) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        for agent in &self.agents {
            if agent.paused {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Add finite XZ impulse; reject paused or missing agents.
    #[func]
    fn apply_agent_impulse(&mut self, id: i64, impulse: Vector3) -> bool {
        if !impulse.x.is_finite() || !impulse.z.is_finite() {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        let agent = &mut self.agents[i];
        if agent.paused {
            return false;
        }
        // Use f64 for the sum and norm to avoid overflow on finite f32 inputs.
        let x = agent.impulse.x as f64 + impulse.x as f64;
        let z = agent.impulse.z as f64 + impulse.z as f64;
        let scale = 100.0 / x.hypot(z).max(100.0);
        agent.impulse = Vector3::new((x * scale) as f32, 0.0, (z * scale) as f32);
        true
    }

    /// Add the same impulse to supplied eligible agents.
    #[func]
    fn apply_agents_impulse(&mut self, ids: PackedInt64Array, impulse: Vector3) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.apply_agent_impulse(id, impulse) {
                updated += 1;
            }
        }
        updated
    }

    /// Return remaining impulse or [constant Vector3.INF].
    #[func]
    fn get_agent_impulse(&self, id: i64) -> Vector3 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].impulse)
            .unwrap_or(Vector3::INF)
    }

    /// Clear accumulated impulse.
    #[func]
    fn clear_agent_impulse(&mut self, id: i64) -> bool {
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].impulse = Vector3::ZERO;
        true
    }

    /// Clear impulses for supplied [param ids].
    #[func]
    fn clear_agents_impulse(&mut self, ids: PackedInt64Array) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.clear_agent_impulse(id) {
                updated += 1;
            }
        }
        updated
    }

    fn upload_visual_buffer(&mut self, multimesh: &Gd<MultiMesh>, rs: &mut Gd<RenderingServer>) {
        let mm_rid = multimesh.get_rid();
        let colors = multimesh.is_using_colors();
        let custom = self.enable_agent_custom_data && multimesh.is_using_custom_data();
        let stride = 12 + if colors { 4 } else { 0 } + if custom { 4 } else { 0 };
        let len = multimesh.get_instance_count() as usize * stride;
        if self.render_buffer.len() != len {
            self.render_buffer.resize(len);
        }
        for (i, (row, t)) in self
            .render_buffer
            .as_mut_slice()
            .chunks_exact_mut(stride)
            .zip(self.transforms_buffer.iter())
            .enumerate()
        {
            let [x, y, z] = t.basis.rows;
            row[..12].copy_from_slice(&[
                x.x, x.y, x.z, t.origin.x, y.x, y.y, y.z, t.origin.y, z.x, z.y, z.z, t.origin.z,
            ]);
            if colors {
                let c = self.agents[i].color;
                row[12..16].copy_from_slice(&[c.r, c.g, c.b, c.a]);
            }
            if custom {
                let c = self.agents[i].custom_data;
                let offset = if colors { 16 } else { 12 };
                row[offset..offset + 4].copy_from_slice(&[c.r, c.g, c.b, c.a]);
            }
        }
        rs.multimesh_set_buffer(mm_rid, &self.render_buffer);
    }

    /// Set instance color; requires a color-enabled [MultiMesh].
    #[func]
    fn set_agent_color(&mut self, id: i64, color: Color) -> bool {
        if ![color.r, color.g, color.b, color.a]
            .iter()
            .all(|v| v.is_finite())
        {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        let Some(mut mm) = self.base().get_multimesh() else {
            return false;
        };
        if !mm.is_using_colors() {
            return false;
        }
        self.agents[i].color = color;
        mm.set_instance_color(i as i32, color);
        true
    }

    /// Return stored color; default white, missing [param id] transparent black.
    #[func]
    fn get_agent_color(&self, id: i64) -> Color {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].color)
            .unwrap_or(Color::from_rgba(0.0, 0.0, 0.0, 0.0))
    }

    /// Set the same color for supplied [param ids].
    #[func]
    fn set_agents_color(&mut self, ids: PackedInt64Array, color: Color) -> i32 {
        if ![color.r, color.g, color.b, color.a]
            .iter()
            .all(|v| v.is_finite())
        {
            return 0;
        }
        let Some(mut mm) = self.base().get_multimesh() else {
            return 0;
        };
        if !mm.is_using_colors() {
            return 0;
        }
        let bulk = (!mm.is_using_custom_data() || self.enable_agent_custom_data)
            && ids.len() >= (mm.get_instance_count() as usize / 4).max(64);
        let mut updated = 0;
        for &id in ids.as_slice() {
            let Some(&i) = self.agent_indices.get(&id) else {
                continue;
            };
            self.agents[i].color = color;
            if !bulk {
                mm.set_instance_color(i as i32, color);
            }
            updated += 1;
        }
        if bulk && updated > 0 {
            self.upload_visual_buffer(&mm, &mut RenderingServer::singleton());
        }
        updated
    }

    /// Restore white.
    #[func]
    fn reset_agent_color(&mut self, id: i64) -> bool {
        self.set_agent_color(id, Color::WHITE)
    }

    /// Restore white for supplied [param ids].
    #[func]
    fn reset_agents_color(&mut self, ids: PackedInt64Array) -> i32 {
        self.set_agents_color(ids, Color::WHITE)
    }

    /// Set uniform visual scale in `[0.01, 100]`.
    #[func]
    fn set_agent_scale(&mut self, id: i64, scale: f32) -> bool {
        if !scale.is_finite() || !(0.01..=100.0).contains(&scale) {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        let ratio = scale / self.agents[i].visual_scale;
        self.agents[i].visual_scale = scale;
        let t = &mut self.transforms_buffer[i];
        for row in &mut t.basis.rows {
            *row *= ratio;
        }
        t.origin.y *= ratio;
        let transform = *t;
        if let Some(mm) = self.base().get_multimesh() {
            RenderingServer::singleton().multimesh_instance_set_transform(
                mm.get_rid(),
                i as i32,
                transform,
            );
        }
        true
    }

    /// Return scale (default 1.0), or -1.0 for missing [param id].
    #[func]
    fn get_agent_scale(&self, id: i64) -> f32 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].visual_scale)
            .unwrap_or(-1.0)
    }

    /// Set uniform visual [param scale] for supplied [param ids].
    #[func]
    fn set_agents_scale(&mut self, ids: PackedInt64Array, scale: f32) -> i32 {
        if !scale.is_finite() || !(0.01..=100.0).contains(&scale) {
            return 0;
        }
        let mm = self.base().get_multimesh();
        let bulk = mm.as_ref().is_some_and(|m| {
            (!m.is_using_custom_data() || self.enable_agent_custom_data)
                && ids.len() >= (m.get_instance_count() as usize / 4).max(64)
        });
        let mut rs = RenderingServer::singleton();
        let mut updated = 0;
        for &id in ids.as_slice() {
            let Some(&i) = self.agent_indices.get(&id) else {
                continue;
            };
            let ratio = scale / self.agents[i].visual_scale;
            self.agents[i].visual_scale = scale;
            let t = &mut self.transforms_buffer[i];
            for row in &mut t.basis.rows {
                *row *= ratio;
            }
            t.origin.y *= ratio;
            if !bulk {
                if let Some(m) = mm.as_ref() {
                    rs.multimesh_instance_set_transform(m.get_rid(), i as i32, *t);
                }
            }
            updated += 1;
        }
        if bulk && updated > 0 {
            if let Some(m) = mm.as_ref() {
                self.upload_visual_buffer(m, &mut rs);
            }
        }
        updated
    }

    /// Restore scale 1.0.
    #[func]
    fn reset_agent_scale(&mut self, id: i64) -> bool {
        self.set_agent_scale(id, 1.0)
    }

    /// Restore scale 1.0 for supplied [param ids].
    #[func]
    fn reset_agents_scale(&mut self, ids: PackedInt64Array) -> i32 {
        self.set_agents_scale(ids, 1.0)
    }

    /// Return allocated [MultiMesh] instance count, or 0 without a [MultiMesh].
    #[func]
    fn get_capacity(&self) -> i32 {
        self.base()
            .get_multimesh()
            .map(|mm| mm.get_instance_count())
            .unwrap_or(0)
    }

    /// Assign a tag.
    #[func]
    fn set_agent_tag(&mut self, id: i64, tag: i64) -> bool {
        let Some(&index) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[index].tag = tag;
        true
    }

    /// Return tag or 0 for missing [param id].
    #[func]
    fn get_agent_tag(&self, id: i64) -> i64 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].tag)
            .unwrap_or(0)
    }

    /// Assign the same [param tag] to supplied [param ids].
    #[func]
    fn set_agents_tag(&mut self, ids: PackedInt64Array, tag: i64) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_tag(id, tag) {
                updated += 1;
            }
        }
        updated
    }

    /// Return IDs with exactly the specified [param tag].
    #[func]
    fn get_agent_ids_by_tag(&self, tag: i64) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        for agent in &self.agents {
            if agent.tag == tag {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Assign a mask.
    #[func]
    fn set_agent_mask(&mut self, id: i64, mask: i64) -> bool {
        let Some(&index) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[index].mask = mask;
        true
    }

    /// Return mask or 0 for missing [param id].
    #[func]
    fn get_agent_mask(&self, id: i64) -> i64 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].mask)
            .unwrap_or(0)
    }

    /// Assign the same [param mask] to supplied [param ids].
    #[func]
    fn set_agents_mask(&mut self, ids: PackedInt64Array, mask: i64) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_mask(id, mask) {
                updated += 1;
            }
        }
        updated
    }

    /// Return IDs with any overlapping [param mask] bit.
    #[func]
    fn get_agent_ids_by_mask(&self, mask: i64) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        for agent in &self.agents {
            if (agent.mask & mask) != 0 {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Radius ID query with mask filtering.
    #[func]
    fn get_agent_ids_in_radius_filtered(
        &self,
        center: Vector3,
        radius: f32,
        mask: i64,
    ) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if !Self::query_valid_point(center) || !Self::query_valid_radius(radius) {
            return ids;
        }
        let r_sq = (radius as f64).powi(2);
        for agent in &self.agents {
            if (agent.mask & mask) == 0 {
                continue;
            }
            let dx = agent.pos.x as f64 - center.x as f64;
            let dz = agent.pos.z as f64 - center.z as f64;
            if dx * dx + dz * dz <= r_sq {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Axis-aligned rectangle query with mask filtering.
    #[func]
    fn get_agent_ids_in_box_filtered(
        &self,
        corner_a: Vector3,
        corner_b: Vector3,
        mask: i64,
    ) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if !corner_a.x.is_finite()
            || !corner_a.z.is_finite()
            || !corner_b.x.is_finite()
            || !corner_b.z.is_finite()
        {
            return ids;
        }
        let min_x = corner_a.x.min(corner_b.x);
        let max_x = corner_a.x.max(corner_b.x);
        let min_z = corner_a.z.min(corner_b.z);
        let max_z = corner_a.z.max(corner_b.z);
        for agent in &self.agents {
            if (agent.mask & mask) == 0 {
                continue;
            }
            if agent.pos.x >= min_x
                && agent.pos.x <= max_x
                && agent.pos.z >= min_z
                && agent.pos.z <= max_z
            {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Nearest ID with mask filtering; equal distances favor lower ID.
    #[func]
    fn get_nearest_agent_filtered(&self, center: Vector3, radius: f32, mask: i64) -> i64 {
        if !center.x.is_finite() || !center.z.is_finite() || !radius.is_finite() || radius < 0.0 {
            return 0;
        }
        let mut best_id = 0;
        let mut best_sq = (radius as f64).powi(2);
        for agent in &self.agents {
            if (agent.mask & mask) == 0 {
                continue;
            }
            let dx = agent.pos.x as f64 - center.x as f64;
            let dz = agent.pos.z as f64 - center.z as f64;
            let d_sq = dx * dx + dz * dz;
            if d_sq <= best_sq && (best_id == 0 || d_sq < best_sq || agent.id < best_id) {
                best_sq = d_sq;
                best_id = agent.id;
            }
        }
        best_id
    }

    /// Radius count with mask filtering.
    #[func]
    fn count_agents_in_radius_filtered(&self, center: Vector3, radius: f32, mask: i64) -> i32 {
        if !center.x.is_finite() || !center.z.is_finite() || !radius.is_finite() || radius < 0.0 {
            return 0;
        }
        let r_sq = (radius as f64).powi(2);
        self.agents
            .iter()
            .filter(|agent| {
                if (agent.mask & mask) == 0 {
                    return false;
                }
                let dx = agent.pos.x as f64 - center.x as f64;
                let dz = agent.pos.z as f64 - center.z as f64;
                dx * dx + dz * dz <= r_sq
            })
            .count() as i32
    }

    /// Return IDs inside a cone with full aperture angle in radians `[0, TAU]`, finite nonzero XZ
    /// direction and inclusive radius; includes agents at origin.
    #[func]
    fn get_agent_ids_in_cone(
        &self,
        origin: Vector3,
        direction: Vector3,
        radius: f32,
        angle: f32,
    ) -> PackedInt64Array {
        self.query_cone(origin, direction, radius, angle, None)
    }

    /// Cone query with mask filtering.
    #[func]
    fn get_agent_ids_in_cone_filtered(
        &self,
        origin: Vector3,
        direction: Vector3,
        radius: f32,
        angle: f32,
        mask: i64,
    ) -> PackedInt64Array {
        self.query_cone(origin, direction, radius, angle, Some(mask))
    }

    /// Return IDs within radius of the finite segment, including endpoints. Identical endpoints act
    /// as a radius query.
    #[func]
    fn get_agent_ids_along_segment(&self, a: Vector3, b: Vector3, radius: f32) -> PackedInt64Array {
        self.query_segment(a, b, radius, None)
    }

    /// Segment query with mask filtering.
    #[func]
    fn get_agent_ids_along_segment_filtered(
        &self,
        a: Vector3,
        b: Vector3,
        radius: f32,
        mask: i64,
    ) -> PackedInt64Array {
        self.query_segment(a, b, radius, Some(mask))
    }

    /// Return up to [param k] nearest IDs within radius, sorted by distance then ID. Nonpositive [param k] returns
    /// empty.
    #[func]
    fn get_k_nearest_agents(&self, center: Vector3, k: i32, radius: f32) -> PackedInt64Array {
        self.query_k_nearest(center, k, radius, None)
    }

    /// K-nearest query with mask filtering and identical sorting.
    #[func]
    fn get_k_nearest_agents_filtered(
        &self,
        center: Vector3,
        k: i32,
        radius: f32,
        mask: i64,
    ) -> PackedInt64Array {
        self.query_k_nearest(center, k, radius, Some(mask))
    }

    /// Return ID of first intersection along finite segment with circles of supplied [param radius] around
    /// agent centers, or 0. Starting inside a circle is a hit at distance zero; ties favor lower
    /// ID.
    #[func]
    fn raycast_agents(&self, from: Vector3, to: Vector3, radius: f32) -> i64 {
        self.query_raycast(from, to, radius, None)
    }

    /// Agent raycast with mask filtering.
    #[func]
    fn raycast_agents_filtered(&self, from: Vector3, to: Vector3, radius: f32, mask: i64) -> i64 {
        self.query_raycast(from, to, radius, Some(mask))
    }

    fn query_valid_point(p: Vector3) -> bool {
        p.x.is_finite() && p.z.is_finite()
    }

    fn query_valid_radius(radius: f32) -> bool {
        radius.is_finite() && radius >= 0.0
    }

    fn query_matches(agent: &Agent, mask: Option<i64>) -> bool {
        mask.map_or(true, |m| agent.mask & m != 0)
    }

    // Angle is the full aperture in [param radians], in `[0, TAU]`.
    fn query_cone(
        &self,
        origin: Vector3,
        direction: Vector3,
        radius: f32,
        angle: f32,
        mask: Option<i64>,
    ) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if !Self::query_valid_point(origin)
            || !Self::query_valid_point(direction)
            || !Self::query_valid_radius(radius)
            || !angle.is_finite()
            || !(0.0..=std::f32::consts::TAU).contains(&angle)
            || mask == Some(0)
        {
            return ids;
        }
        let (ux, uz) = (direction.x as f64, direction.z as f64);
        let length = ux.hypot(uz);
        if length == 0.0 {
            return ids;
        }
        let (ux, uz) = (ux / length, uz / length);
        let threshold = ((angle as f64) * 0.5).cos();
        let r2 = (radius as f64).powi(2);
        for agent in &self.agents {
            if !Self::query_matches(agent, mask) {
                continue;
            }
            let x = agent.pos.x as f64 - origin.x as f64;
            let z = agent.pos.z as f64 - origin.z as f64;
            let d2 = x * x + z * z;
            if d2 <= r2
                && (d2 == 0.0
                    || angle == std::f32::consts::TAU
                    || (x * ux + z * uz) / d2.sqrt() >= threshold - 1e-12)
            {
                ids.push(agent.id);
            }
        }
        ids
    }

    fn query_segment(
        &self,
        a: Vector3,
        b: Vector3,
        radius: f32,
        mask: Option<i64>,
    ) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if !Self::query_valid_point(a)
            || !Self::query_valid_point(b)
            || !Self::query_valid_radius(radius)
            || mask == Some(0)
        {
            return ids;
        }
        let (dx, dz) = (b.x as f64 - a.x as f64, b.z as f64 - a.z as f64);
        let len2 = dx * dx + dz * dz;
        let r2 = (radius as f64).powi(2);
        for agent in &self.agents {
            if !Self::query_matches(agent, mask) {
                continue;
            }
            let (x, z) = (
                agent.pos.x as f64 - a.x as f64,
                agent.pos.z as f64 - a.z as f64,
            );
            let t = if len2 == 0.0 {
                0.0
            } else {
                ((x * dx + z * dz) / len2).clamp(0.0, 1.0)
            };
            let (ex, ez) = (x - t * dx, z - t * dz);
            if ex * ex + ez * ez <= r2 {
                ids.push(agent.id);
            }
        }
        ids
    }

    fn query_k_nearest(
        &self,
        center: Vector3,
        k: i32,
        radius: f32,
        mask: Option<i64>,
    ) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if k <= 0
            || !Self::query_valid_point(center)
            || !Self::query_valid_radius(radius)
            || mask == Some(0)
        {
            return ids;
        }
        let r2 = (radius as f64).powi(2);
        let mut candidates: Vec<(f64, i64)> = Vec::new();
        for agent in &self.agents {
            if !Self::query_matches(agent, mask) {
                continue;
            }
            let (x, z) = (
                agent.pos.x as f64 - center.x as f64,
                agent.pos.z as f64 - center.z as f64,
            );
            let d2 = x * x + z * z;
            if d2 <= r2 {
                candidates.push((d2, agent.id));
            }
        }
        let cmp = |a: &(f64, i64), b: &(f64, i64)| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1));
        let n = (k as usize).min(candidates.len());
        if n < candidates.len() {
            candidates.select_nth_unstable_by(n, cmp);
            candidates.truncate(n);
        }
        candidates.sort_unstable_by(cmp);
        for (_, id) in candidates {
            ids.push(id);
        }
        ids
    }

    // First intersection with an XZ circle of the supplied radius around each agent.
    fn query_raycast(&self, from: Vector3, to: Vector3, radius: f32, mask: Option<i64>) -> i64 {
        if !Self::query_valid_point(from)
            || !Self::query_valid_point(to)
            || !Self::query_valid_radius(radius)
            || mask == Some(0)
        {
            return 0;
        }
        let (dx, dz) = (to.x as f64 - from.x as f64, to.z as f64 - from.z as f64);
        let length = dx.hypot(dz);
        let (ux, uz) = if length == 0.0 {
            (0.0, 0.0)
        } else {
            (dx / length, dz / length)
        };
        let r2 = (radius as f64).powi(2);
        let mut best = length;
        let mut best_id = 0;
        for agent in &self.agents {
            if !Self::query_matches(agent, mask) {
                continue;
            }
            let (x, z) = (
                agent.pos.x as f64 - from.x as f64,
                agent.pos.z as f64 - from.z as f64,
            );
            let d2 = x * x + z * z;
            let hit = if d2 <= r2 {
                0.0
            } else {
                if length == 0.0 {
                    continue;
                }
                let projection = x * ux + z * uz;
                if projection < 0.0 {
                    continue;
                }
                let cross = x * uz - z * ux;
                let discriminant = r2 - cross * cross;
                if discriminant < 0.0 {
                    continue;
                }
                (projection - discriminant.sqrt()).max(0.0)
            };
            if hit <= best && (best_id == 0 || hit < best || agent.id < best_id) {
                best = hit;
                best_id = agent.id;
            }
        }
        best_id
    }

    /// Return configured [member max_agents]; 0 means no user-defined limit.
    #[func]
    fn get_agent_limit(&self) -> i32 {
        self.max_agents
    }

    /// Change the logical limit; reject negative values or positive limits below current
    /// population. Does not shrink capacity or remove agents.
    #[func]
    fn set_agent_limit(&mut self, limit: i32) -> bool {
        if limit < 0 || (limit > 0 && (limit as usize) < self.agents.len()) {
            return false;
        }
        let was_full = self.max_agents > 0 && self.agents.len() >= self.agent_limit();
        self.max_agents = limit;
        if !was_full && limit > 0 && self.agents.len() >= self.agent_limit() {
            self.queue_event("agent_limit_reached", &[]);
        }
        true
    }

    /// Grow [MultiMesh] capacity without spawning; reject negative values, requests above the logical
    /// limit or missing [MultiMesh]. Requests at or below existing capacity succeed without
    /// shrinking. Preserves active transforms, colors and custom data; does not reserve Rust agent
    /// storage.
    #[func]
    fn reserve_capacity(&mut self, capacity: i32) -> bool {
        if capacity < 0 || capacity as usize > self.agent_limit() {
            return false;
        }
        let Some(mut mm) = self.base().get_multimesh() else {
            return false;
        };
        let old_capacity = mm.get_instance_count();
        if capacity <= old_capacity {
            return true;
        }
        // Preserve externally assigned custom data for existing active slots.
        let custom = if mm.is_using_custom_data() && !self.enable_agent_custom_data {
            (0..self.agents.len())
                .map(|i| mm.get_instance_custom_data(i as i32))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        mm.set_instance_count(capacity);
        let mut rs = RenderingServer::singleton();
        let rid = mm.get_rid();
        for (i, transform) in self.transforms_buffer.iter().enumerate() {
            rs.multimesh_instance_set_transform(rid, i as i32, *transform);
            if mm.is_using_colors() {
                mm.set_instance_color(i as i32, self.agents[i].color);
            }
            if self.enable_agent_custom_data && mm.is_using_custom_data() {
                mm.set_instance_custom_data(i as i32, self.agents[i].custom_data);
            } else if let Some(value) = custom.get(i) {
                mm.set_instance_custom_data(i as i32, *value);
            }
        }
        mm.set_visible_instance_count(self.agents.len() as i32);
        let actual = mm.get_instance_count();
        if actual != old_capacity {
            self.queue_event("capacity_changed", &[actual.to_variant()]);
        }
        actual >= capacity
    }

    /// Return IDs strictly outside radius.
    #[func]
    fn get_agent_ids_outside_radius(&self, center: Vector3, radius: f32) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        if !center.x.is_finite() || !center.z.is_finite() || !radius.is_finite() || radius < 0.0 {
            return ids;
        }
        let r_sq = (radius as f64).powi(2);
        for agent in &self.agents {
            let dx = agent.pos.x as f64 - center.x as f64;
            let dz = agent.pos.z as f64 - center.z as f64;
            if dx * dx + dz * dz > r_sq {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Remove agents strictly outside radius and return removed count.
    #[func]
    fn remove_agents_outside_radius(&mut self, center: Vector3, radius: f32) -> i32 {
        let ids = self.get_agent_ids_outside_radius(center, radius);
        self.remove_agents(ids)
    }

    /// Set managed per-instance RGBA data.
    #[func]
    fn set_agent_custom_data(&mut self, id: i64, data: Color) -> bool {
        if !self.enable_agent_custom_data
            || ![data.r, data.g, data.b, data.a]
                .iter()
                .all(|v| v.is_finite())
        {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        let Some(mut mm) = self.base().get_multimesh() else {
            return false;
        };
        if !mm.is_using_custom_data() {
            return false;
        }
        self.agents[i].custom_data = data;
        mm.set_instance_custom_data(i as i32, data);
        true
    }

    /// Return stored data; default and invalid-ID value [code]Color(0, 0, 0, 0)[/code].
    #[func]
    fn get_agent_custom_data(&self, id: i64) -> Color {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].custom_data)
            .unwrap_or(Color::from_rgba(0.0, 0.0, 0.0, 0.0))
    }

    /// Set identical managed data for supplied IDs.
    #[func]
    fn set_agents_custom_data(&mut self, ids: PackedInt64Array, data: Color) -> i32 {
        if !self.enable_agent_custom_data
            || ![data.r, data.g, data.b, data.a]
                .iter()
                .all(|v| v.is_finite())
        {
            return 0;
        }
        let Some(mut mm) = self.base().get_multimesh() else {
            return 0;
        };
        if !mm.is_using_custom_data() {
            return 0;
        }
        let bulk = ids.len() >= (mm.get_instance_count() as usize / 4).max(64);
        let mut updated = 0;
        for id in ids.as_slice() {
            if let Some(&i) = self.agent_indices.get(id) {
                self.agents[i].custom_data = data;
                if !bulk {
                    mm.set_instance_custom_data(i as i32, data);
                }
                updated += 1;
            }
        }
        if bulk && updated > 0 {
            self.upload_visual_buffer(&mm, &mut RenderingServer::singleton());
        }
        updated
    }

    /// Restore zero RGBA data.
    #[func]
    fn reset_agent_custom_data(&mut self, id: i64) -> bool {
        self.set_agent_custom_data(id, Color::from_rgba(0.0, 0.0, 0.0, 0.0))
    }

    /// Restore zero RGBA data for supplied IDs.
    #[func]
    fn reset_agents_custom_data(&mut self, ids: PackedInt64Array) -> i32 {
        self.set_agents_custom_data(ids, Color::from_rgba(0.0, 0.0, 0.0, 0.0))
    }

    /// Override facing with a finite nonzero XZ direction, normalized internally; applied on a
    /// subsequent unpaused physics tick.
    #[func]
    fn set_agent_facing(&mut self, id: i64, direction: Vector3) -> bool {
        if !direction.x.is_finite() || !direction.z.is_finite() {
            return false;
        }
        let length = (direction.x as f64).hypot(direction.z as f64);
        if length == 0.0 {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].facing_override = Some(Vector3::new(
            (direction.x as f64 / length) as f32,
            0.0,
            (direction.z as f64 / length) as f32,
        ));
        true
    }

    /// Return normalized actual transform +Z axis, or [constant Vector3.INF]. May reflect the previous physics
    /// tick.
    #[func]
    fn get_agent_forward(&self, id: i64) -> Vector3 {
        self.agent_indices
            .get(&id)
            .map(|&i| {
                let rows = self.transforms_buffer[i].basis.rows;
                Vector3::new(rows[0].z, rows[1].z, rows[2].z).normalized()
            })
            .unwrap_or(Vector3::INF)
    }

    /// Restore automatic target-facing behavior on a subsequent unpaused tick.
    #[func]
    fn clear_agent_facing(&mut self, id: i64) -> bool {
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].facing_override = None;
        true
    }

    /// Apply the same facing override to supplied IDs.
    #[func]
    fn set_agents_facing(&mut self, ids: PackedInt64Array, direction: Vector3) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_facing(id, direction) {
                updated += 1;
            }
        }
        updated
    }

    /// Clear facing overrides for supplied IDs.
    #[func]
    fn clear_agents_facing(&mut self, ids: PackedInt64Array) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.clear_agent_facing(id) {
                updated += 1;
            }
        }
        updated
    }

    /// Set procedural phase speed multiplier in `[0, 100]`; 0 freezes phase, not necessarily the
    /// complete pose.
    #[func]
    fn set_agent_animation_speed(&mut self, id: i64, speed: f32) -> bool {
        if !speed.is_finite() || !(0.0..=100.0).contains(&speed) {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].animation_speed = speed;
        true
    }

    /// Return multiplier (default 1.0), or -1.0 for missing ID.
    #[func]
    fn get_agent_animation_speed(&self, id: i64) -> f32 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].animation_speed)
            .unwrap_or(-1.0)
    }

    /// Set animation multiplier for supplied IDs.
    #[func]
    fn set_agents_animation_speed(&mut self, ids: PackedInt64Array, speed: f32) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_animation_speed(id, speed) {
                updated += 1;
            }
        }
        updated
    }

    /// Set finite phase in radians, wrapped modulo [constant TAU]; visual pose updates on an unpaused tick.
    #[func]
    fn set_agent_animation_phase(&mut self, id: i64, phase: f32) -> bool {
        if !phase.is_finite() {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].phase = phase.rem_euclid(std::f32::consts::TAU);
        true
    }

    /// Return current phase in radians, or -1.0 for missing ID.
    #[func]
    fn get_agent_animation_phase(&self, id: i64) -> f32 {
        self.agent_indices
            .get(&id)
            .map(|&i| self.agents[i].phase)
            .unwrap_or(-1.0)
    }

    // Arrival is geometric only; it does not change steering or movement.
    // Default includes the existing target-node collision clearance.
    fn default_arrival_radius(target_radius: f32) -> f32 {
        (target_radius.max(0.0) + 0.5).max(0.5)
    }

    fn update_arrival(agent: &mut Agent, target: Vector3, target_radius: f32) {
        let target = agent.target_override.unwrap_or(target);
        let radius = agent.arrival_radius_override.unwrap_or_else(|| {
            Self::default_arrival_radius(if agent.target_override.is_some() {
                0.0
            } else {
                target_radius
            })
        });
        let threshold = radius as f64 * if agent.reached_target { 1.25 } else { 1.0 };
        let dx = agent.pos.x as f64 - target.x as f64;
        let dz = agent.pos.z as f64 - target.z as f64;
        let reached = dx * dx + dz * dz <= threshold * threshold;
        agent.arrival_transition = match (agent.reached_target, reached) {
            (false, true) => 1,
            (true, false) => -1,
            _ => 0,
        };
        agent.reached_target = reached;
    }

    /// Return last evaluated arrival state; `false` for missing [param id].
    #[func]
    fn has_agent_reached_target(&self, id: i64) -> bool {
        self.agent_indices
            .get(&id)
            .is_some_and(|&i| self.agents[i].reached_target)
    }

    /// Return IDs currently marked reached.
    #[func]
    fn get_agents_at_target(&self) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        for agent in &self.agents {
            if agent.reached_target {
                ids.push(agent.id);
            }
        }
        ids
    }

    /// Set finite nonnegative entry radius override.
    #[func]
    fn set_agent_arrival_radius(&mut self, id: i64, radius: f32) -> bool {
        if !radius.is_finite() || radius < 0.0 {
            return false;
        }
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].arrival_radius_override = Some(radius);
        true
    }

    /// Return effective entry radius or -1.0 for missing [param id].
    #[func]
    fn get_agent_arrival_radius(&self, id: i64) -> f32 {
        let Some(&i) = self.agent_indices.get(&id) else {
            return -1.0;
        };
        let agent = &self.agents[i];
        agent.arrival_radius_override.unwrap_or_else(|| {
            let radius = if agent.target_override.is_none()
                && self
                    .target_node
                    .as_ref()
                    .is_some_and(|node| node.is_instance_valid())
            {
                self.target_radius
            } else {
                0.0
            };
            Self::default_arrival_radius(radius)
        })
    }

    /// Restore default entry radius calculation.
    #[func]
    fn reset_agent_arrival_radius(&mut self, id: i64) -> bool {
        let Some(&i) = self.agent_indices.get(&id) else {
            return false;
        };
        self.agents[i].arrival_radius_override = None;
        true
    }

    /// Set entry radius for supplied [param ids].
    #[func]
    fn set_agents_arrival_radius(&mut self, ids: PackedInt64Array, radius: f32) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.set_agent_arrival_radius(id, radius) {
                updated += 1;
            }
        }
        updated
    }

    /// Restore default radius for supplied [param ids].
    #[func]
    fn reset_agents_arrival_radius(&mut self, ids: PackedInt64Array) -> i32 {
        let mut updated = 0;
        for &id in ids.as_slice() {
            if self.reset_agent_arrival_radius(id) {
                updated += 1;
            }
        }
        updated
    }

    // Managed runtime obstacle IDs are independent of agent IDs.
    fn valid_cylinder(x: f32, z: f32, radius: f32) -> bool {
        x.is_finite()
            && z.is_finite()
            && radius.is_finite()
            && radius > 0.0
            && (radius + 0.45).powi(2).is_finite()
            && (x.abs() + radius + 0.45).is_finite()
            && (z.abs() + radius + 0.45).is_finite()
    }

    fn make_runtime_box(x: f32, z: f32, size_x: f32, size_z: f32, yaw: f32) -> Option<RotatedBox> {
        if !x.is_finite()
            || !z.is_finite()
            || !size_x.is_finite()
            || !size_z.is_finite()
            || !yaw.is_finite()
            || size_x <= 0.0
            || size_z <= 0.0
            || !(x.abs() + size_x * 0.5 + size_z * 0.5 + 0.8).is_finite()
            || !(z.abs() + size_x * 0.5 + size_z * 0.5 + 0.8).is_finite()
        {
            return None;
        }
        Some(RotatedBox {
            cx: x,
            cz: z,
            half_x: size_x * 0.5,
            half_z: size_z * 0.5,
            cos_y: yaw.cos(),
            sin_y: -yaw.sin(),
        })
    }

    /// Create managed cylinder; return positive ID or 0 on failure.
    #[func]
    fn create_cylinder_obstacle(&mut self, x: f32, z: f32, radius: f32) -> i64 {
        if !Self::valid_cylinder(x, z, radius)
            || self.next_obstacle_id == i64::MAX
            || self.obstacle_indices.len() >= i32::MAX as usize
        {
            return 0;
        }
        let id = self.next_obstacle_id;
        self.next_obstacle_id += 1;
        self.obstacle_indices
            .insert(id, (false, self.runtime_cylinders.len()));
        self.runtime_cylinders.push((x, z, radius));
        self.runtime_cylinder_ids.push(id);
        id
    }

    /// Create managed rotated box; return positive ID or 0 on failure.
    #[func]
    fn create_box_obstacle(&mut self, x: f32, z: f32, size_x: f32, size_z: f32, yaw: f32) -> i64 {
        let Some(b) = Self::make_runtime_box(x, z, size_x, size_z, yaw) else {
            return 0;
        };
        if self.next_obstacle_id == i64::MAX || self.obstacle_indices.len() >= i32::MAX as usize {
            return 0;
        }
        let id = self.next_obstacle_id;
        self.next_obstacle_id += 1;
        self.obstacle_indices
            .insert(id, (true, self.runtime_boxes.len()));
        self.runtime_boxes.push(b);
        self.runtime_box_ids.push(id);
        id
    }

    /// Remove managed obstacle by [param id]; `false` if missing.
    #[func]
    fn remove_obstacle(&mut self, id: i64) -> bool {
        let Some((is_box, index)) = self.obstacle_indices.remove(&id) else {
            return false;
        };
        if is_box {
            self.runtime_boxes.swap_remove(index);
            self.runtime_box_ids.swap_remove(index);
            if let Some(&moved) = self.runtime_box_ids.get(index) {
                self.obstacle_indices.insert(moved, (true, index));
            }
        } else {
            self.runtime_cylinders.swap_remove(index);
            self.runtime_cylinder_ids.swap_remove(index);
            if let Some(&moved) = self.runtime_cylinder_ids.get(index) {
                self.obstacle_indices.insert(moved, (false, index));
            }
        }
        true
    }

    /// Return whether managed obstacle exists.
    #[func]
    fn has_obstacle(&self, id: i64) -> bool {
        self.obstacle_indices.contains_key(&id)
    }

    /// Replace geometry of existing managed cylinder; `false` for wrong type, missing [param id] or invalid
    /// geometry, preserving previous geometry.
    #[func]
    fn update_cylinder_obstacle(&mut self, id: i64, x: f32, z: f32, radius: f32) -> bool {
        if !Self::valid_cylinder(x, z, radius) {
            return false;
        }
        let Some(&(false, index)) = self.obstacle_indices.get(&id) else {
            return false;
        };
        self.runtime_cylinders[index] = (x, z, radius);
        true
    }

    /// Replace geometry of existing managed box; same failure behavior as cylinder update.
    #[func]
    fn update_box_obstacle(
        &mut self,
        id: i64,
        x: f32,
        z: f32,
        size_x: f32,
        size_z: f32,
        yaw: f32,
    ) -> bool {
        let Some(b) = Self::make_runtime_box(x, z, size_x, size_z, yaw) else {
            return false;
        };
        let Some(&(true, index)) = self.obstacle_indices.get(&id) else {
            return false;
        };
        self.runtime_boxes[index] = b;
        true
    }

    /// Return managed obstacle count only.
    #[func]
    fn get_obstacle_count(&self) -> i32 {
        self.obstacle_indices.len() as i32
    }

    /// Return managed IDs, cylinders then boxes in dense order; order may change after removal.
    #[func]
    fn get_all_obstacle_ids(&self) -> PackedInt64Array {
        let mut ids = PackedInt64Array::new();
        for &id in self
            .runtime_cylinder_ids
            .iter()
            .chain(self.runtime_box_ids.iter())
        {
            ids.push(id);
        }
        ids
    }
}
