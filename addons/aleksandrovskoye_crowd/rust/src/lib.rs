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
    pos: Vector3,
    vel: Vector3,
    phase: f32,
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

#[derive(GodotClass)]
#[class(base=MultiMeshInstance3D)]
struct RustCrowdManager {
    base: Base<MultiMeshInstance3D>,

    #[export]
    count: i32,
    #[export]
    spawn_radius: f32,
    #[export]
    move_speed: f32,
    #[export]
    separation_radius: f32,
    #[export]
    separation_force: f32,
    #[export]
    target_position: Vector3,
    #[export]
    target_node: Option<Gd<Node3D>>,
    #[export]
    target_radius: f32,
    #[export]
    dynamic_obstacles: bool,
    #[export]
    enable_crowd_shadow: bool,
    #[export]
    shadow_area_size: f32,

    #[export]
    enable_profiling: bool,
    profile_sum: [f64; 6],
    profile_avg: [f64; 6],
    profile_ticks: u32,
    profile_peak: f64,
    profile_last_peak: f64,

    #[export]
    simulation_threads: i32,
    worker_pool: Option<ThreadPool>,
    configured_workers: usize,

    agents: Vec<Agent>,
    next_velocities: Vec<Vector3>,
    transforms_buffer: Vec<Transform3D>,
    render_buffer: PackedFloat32Array,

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
    time_passed: f32,
}

#[godot_api]
impl IMultiMeshInstance3D for RustCrowdManager {
    fn init(base: Base<MultiMeshInstance3D>) -> Self {
        Self {
            base,
            count: 5000,
            spawn_radius: 40.0,
            move_speed: 6.0,
            separation_radius: 1.1,
            separation_force: 12.0,
            target_position: Vector3::ZERO,
            target_node: None,
            target_radius: 0.8,
            dynamic_obstacles: false,
            enable_crowd_shadow: true,
            shadow_area_size: 160.0,
            enable_profiling: false,
            profile_sum: [0.0; 6],
            profile_avg: [0.0; 6],
            profile_ticks: 0,
            profile_peak: 0.0,
            profile_last_peak: 0.0,
            simulation_threads: 0,
            worker_pool: None,
            configured_workers: 0,
            agents: Vec::new(),
            next_velocities: Vec::new(),
            transforms_buffer: Vec::new(),
            render_buffer: PackedFloat32Array::new(),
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
            return;
        };
        let agent_count = self.agents.len();
        if agent_count == 0 {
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

        let calculate_velocity = |(i, next_vel): (usize, &mut Vector3)| {
            let pos = agents_ref[i].pos;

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
            for &(ox, oz, orad) in cylinders_ref {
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
        let time_now = self.time_passed;
        let next_vels_ref = &self.next_velocities;
        let agent_radius = 0.4f32;
        let lerp_factor = (dt * 5.0).min(1.0);

        let update_agent =
            |(i, (agent, out_transform)): (usize, (&mut Agent, &mut Transform3D))| {
                agent.vel = agent.vel.lerp(next_vels_ref[i], lerp_factor);
                agent.pos += agent.vel * dt;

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

                for &(ox, oz, orad) in cylinders_ref {
                    let min_dist = orad + agent_radius;
                    let diff = Vector3::new(agent.pos.x - ox, 0.0, agent.pos.z - oz);
                    let d_sq = diff.length_squared();
                    if d_sq < min_dist * min_dist && d_sq > 0.00001 {
                        let d = d_sq.sqrt();
                        let normal = diff / d;
                        agent.pos.x = ox + normal.x * min_dist;
                        agent.pos.z = oz + normal.z * min_dist;
                    }
                }

                for b in boxes_ref {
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

                let move_len = Vector2::new(agent.vel.x, agent.vel.z).length();
                let facing = Vector3::new(target.x - agent.pos.x, 0.0, target.z - agent.pos.z);
                let mut basis = Basis::IDENTITY;
                if facing.length_squared() > 0.0001 {
                    let forward = facing.normalized();
                    let right = Vector3::UP.cross(forward);
                    basis = Basis::from_cols(right, Vector3::UP, forward);
                }

                let motion = (move_len / speed.max(0.1)).clamp(0.0, 1.0);
                let wave = (time_now * 14.0 + agent.phase).sin();
                let wobble = wave * 0.08 * motion;
                basis = basis * Basis::from_axis_angle(Vector3::BACK, wobble);
                let bobbing = wave.abs() * 0.10 * motion;

                let render_pos = Vector3::new(agent.pos.x, 0.5 + bobbing, agent.pos.z);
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

        let render_start = total_start.map(|_| Instant::now());
        let mm_rid = multimesh.get_rid();
        let mut rs = RenderingServer::singleton();
        if multimesh.is_using_colors() || multimesh.is_using_custom_data() {
            for (i, transform) in self.transforms_buffer.iter().enumerate() {
                rs.multimesh_instance_set_transform(mm_rid, i as i32, *transform);
            }
        } else {
            let len = agent_count * 12;
            if self.render_buffer.len() != len {
                self.render_buffer.resize(len);
            }
            for (row, t) in self
                .render_buffer
                .as_mut_slice()
                .chunks_exact_mut(12)
                .zip(self.transforms_buffer.iter())
            {
                let [x, y, z] = t.basis.rows;
                row.copy_from_slice(&[
                    x.x, x.y, x.z, t.origin.x, y.x, y.y, y.z, t.origin.y, z.x, z.y, z.z, t.origin.z,
                ]);
            }
            rs.multimesh_set_buffer(mm_rid, &self.render_buffer);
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
            self.profile_ticks = 0;
            self.profile_sum = [0.0; 6];
            self.profile_peak = 0.0;
            self.profile_avg = [0.0; 6];
            self.profile_last_peak = 0.0;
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

    #[func]
    fn get_shadow_center(&self) -> Vector3 {
        Vector3::ZERO
    }

    #[func]
    fn get_crowd_shadow_texture(&self) -> Option<Gd<ImageTexture>> {
        self.shadow_texture.clone()
    }

    #[func]
    fn spawn_crowd(&mut self) {
        let mut rng = rand::rng();
        let count = self.count.max(1) as usize;
        self.agents.clear();
        self.agents.reserve(count);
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
            self.agents.push(Agent {
                pos,
                vel: Vector3::ZERO,
                phase: rng.random_range(0.0..10.0),
            });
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

        mm.set_instance_count(0);
        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_instance_count(count as i32);
        let mut rs = RenderingServer::singleton();
        let rid = mm.get_rid();
        for (i, agent) in self.agents.iter().enumerate() {
            let transform =
                Transform3D::new(Basis::IDENTITY, Vector3::new(agent.pos.x, 0.5, agent.pos.z));
            self.transforms_buffer[i] = transform;
            rs.multimesh_instance_set_transform(rid, i as i32, transform);
        }
        if self.enable_crowd_shadow {
            self.update_shadow_texture();
        }
    }

    #[func]
    fn configure_simulation_threads(&mut self, threads: i32) {
        self.simulation_threads = threads.max(0);
    }

    #[func]
    fn get_active_simulation_threads(&self) -> i32 {
        self.worker_pool
            .as_ref()
            .map(|p| p.current_num_threads() as i32)
            .unwrap_or(1)
    }

    #[func]
    fn get_profile_stats(&self) -> PackedFloat32Array {
        let mut result = PackedFloat32Array::new();
        for value in self.profile_avg {
            result.push(value as f32);
        }
        result.push(self.profile_last_peak as f32);
        result
    }

    #[func]
    fn get_active_count(&self) -> i32 {
        self.agents.len() as i32
    }

    #[func]
    fn add_cylinder_obstacle(&mut self, x: f32, z: f32, radius: f32) {
        self.cylinders.push((x, z, radius));
    }

    #[func]
    fn add_box_obstacle(
        &mut self,
        center_x: f32,
        center_z: f32,
        size_x: f32,
        size_z: f32,
        yaw: f32,
    ) {
        self.boxes.push(RotatedBox {
            cx: center_x,
            cz: center_z,
            half_x: size_x * 0.5,
            half_z: size_z * 0.5,
            cos_y: yaw.cos(),
            sin_y: -yaw.sin(),
        });
    }

    #[func]
    fn clear_obstacles(&mut self) {
        self.cylinders.clear();
        self.boxes.clear();
    }

    #[func]
    fn scan_scene_obstacles(&mut self) {
        self.clear_obstacles();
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

    #[func]
    fn get_agents_in_radius(&self, center: Vector3, radius: f32) -> PackedVector3Array {
        let r_sq = radius * radius;
        let matching: Vec<Vector3> = self
            .agents
            .par_iter()
            .filter_map(|a| {
                let dx = a.pos.x - center.x;
                let dz = a.pos.z - center.z;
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

    #[func]
    fn kill_nearest_agent(&mut self, hit_pos: Vector3, radius: f32) -> Vector3 {
        let mut best_idx = None;
        let mut best_dist_sq = radius * radius;

        for (i, agent) in self.agents.iter().enumerate() {
            let dx = agent.pos.x - hit_pos.x;
            let dz = agent.pos.z - hit_pos.z;
            let d_sq = dx * dx + dz * dz;
            if d_sq <= best_dist_sq {
                best_dist_sq = d_sq;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            let dead_pos = self.agents[idx].pos;
            self.agents.swap_remove(idx);
            self.sync_multimesh_count();
            return dead_pos;
        }
        Vector3::INF
    }

    #[func]
    fn kill_agents_in_radius(&mut self, center: Vector3, radius: f32) -> PackedVector3Array {
        let r_sq = radius * radius;
        let mut killed_positions = PackedVector3Array::new();
        let mut i = 0;

        while i < self.agents.len() {
            let dx = self.agents[i].pos.x - center.x;
            let dz = self.agents[i].pos.z - center.z;
            if (dx * dx + dz * dz) <= r_sq {
                killed_positions.push(self.agents[i].pos);
                self.agents.swap_remove(i);
            } else {
                i += 1;
            }
        }

        if !killed_positions.is_empty() {
            self.sync_multimesh_count();
        }
        killed_positions
    }

    fn sync_multimesh_count(&mut self) {
        let new_len = self.agents.len();
        self.next_velocities.resize(new_len, Vector3::ZERO);
        self.transforms_buffer
            .resize(new_len, Transform3D::IDENTITY);
        self.agent_cells.resize(new_len, 0);
        self.agent_cx.resize(new_len, 0);
        self.agent_cz.resize(new_len, 0);
        self.sorted_neighbors.resize(new_len, Neighbor::default());
        if let Some(mut mm) = self.base().get_multimesh() {
            mm.set_instance_count(new_len as i32);
        }
        if new_len == 0 {
            self.update_shadow_texture();
        }
    }
}
