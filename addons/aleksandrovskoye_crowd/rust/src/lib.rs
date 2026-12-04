use godot::prelude::*;
use godot::classes::{MultiMeshInstance3D, IMultiMeshInstance3D, MultiMesh, CapsuleMesh, Node3D, MeshInstance3D, CylinderMesh, BoxMesh};
use godot::classes::multi_mesh::TransformFormat;
use rand::RngExt;
use rayon::prelude::*;
use std::collections::HashMap;

struct MyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for MyExtension {}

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
#[class(base = MultiMeshInstance3D)]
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

    agents: Vec<Agent>,
    next_velocities: Vec<Vector3>,
    transforms_buffer: Vec<Transform3D>,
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
            agents: Vec::new(),
            next_velocities: Vec::new(),
            transforms_buffer: Vec::new(),
            cylinders: Vec::new(),
            boxes: Vec::new(),
            time_passed: 0.0,
        }
    }

    fn ready(&mut self) {
        self.scan_scene_obstacles();
        self.spawn_crowd();
    }

    fn physics_process(&mut self, delta: f64) {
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

        let Some(mut multimesh) = self.base().get_multimesh() else { return };
        let agent_count = self.agents.len();
        if agent_count == 0 { return; }

        let cell_size = self.separation_radius.max(0.1);
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::with_capacity(agent_count / 4);

        for (i, agent) in self.agents.iter().enumerate() {
            let cx = (agent.pos.x / cell_size).floor() as i32;
            let cz = (agent.pos.z / cell_size).floor() as i32;
            grid.entry((cx, cz)).or_default().push(i);
        }

        let target = self.target_position;
        let t_rad = if has_target_node { self.target_radius } else { 0.0 };
        let speed = self.move_speed;
        let sep_rad = self.separation_radius;
        let sep_rad_sq = sep_rad * sep_rad;
        let sep_force = self.separation_force;
        let agents_ref = &self.agents;
        let cylinders_ref = &self.cylinders;
        let boxes_ref = &self.boxes;

        self.next_velocities
            .par_iter_mut()
            .enumerate()
            .for_each(|(i, next_vel)| {
                let pos = agents_ref[i].pos;

                let mut to_target = Vector3::new(target.x - pos.x, 0.0, target.z - pos.z);
                let dist_to_target = to_target.length();
                let desired_vel = if dist_to_target > (t_rad + 0.3).max(0.5) {
                    to_target /= dist_to_target;
                    to_target * speed
                } else {
                    Vector3::ZERO
                };

                let cx = (pos.x / cell_size).floor() as i32;
                let cz = (pos.z / cell_size).floor() as i32;
                let mut separation = Vector3::ZERO;

                for dx in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(neighbors) = grid.get(&(cx + dx, cz + dz)) {
                            for &j in neighbors {
                                if i == j { continue; }
                                let diff = Vector3::new(
                                    pos.x - agents_ref[j].pos.x,
                                    0.0,
                                    pos.z - agents_ref[j].pos.z,
                                );
                                let d_sq = diff.length_squared();
                                if d_sq > 0.0001 && d_sq < sep_rad_sq {
                                    let d = d_sq.sqrt();
                                    separation += (diff / d) * ((sep_rad - d) / sep_rad);
                                }
                            }
                        }
                    }
                }

                let mut obstacle_push = Vector3::ZERO;
                for &(ox, oz, orad) in cylinders_ref {
                    let min_dist = orad + 0.45;
                    let diff = Vector3::new(pos.x - ox, 0.0, pos.z - oz);
                    let d_sq = diff.length_squared();
                    if d_sq < min_dist * min_dist && d_sq > 0.0001 {
                        let d = d_sq.sqrt();
                        let normal = diff / d;
                        let tangent = Vector3::new(-normal.z, 0.0, normal.x);
                        obstacle_push += normal * ((min_dist - d) * 25.0) + tangent * (speed * 0.5);
                    }
                }

                let raw_vel = desired_vel + separation * sep_force + obstacle_push;
                *next_vel = raw_vel.limit_length(Some(speed * 1.5));
            });

        let time_now = self.time_passed;
        let next_vels_ref = &self.next_velocities;
        let agent_radius = 0.4f32;

        self.agents
            .par_iter_mut()
            .zip(self.transforms_buffer.par_iter_mut())
            .enumerate()
            .for_each(|(i, (agent, out_transform))| {
                agent.vel = agent.vel.lerp(next_vels_ref[i], (dt * 10.0).min(1.0));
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
                let mut basis = Basis::IDENTITY;

                if move_len > 0.1 {
                    let forward = Vector3::new(agent.vel.x, 0.0, agent.vel.z) / move_len;
                    let right = Vector3::UP.cross(forward).normalized();
                    let up = forward.cross(right).normalized();
                    basis = Basis::from_cols(right, up, forward);

                    let wobble = (time_now * 14.0 + agent.phase).sin() * 0.12;
                    basis = basis.rotated(forward, wobble);
                }

                let bobbing = if move_len > 0.1 {
                    (time_now * 14.0 + agent.phase).sin().abs() * 0.25
                } else {
                    0.0
                };

                let render_pos = Vector3::new(agent.pos.x, 0.5 + bobbing, agent.pos.z);
                *out_transform = Transform3D::new(basis, render_pos);
            });

        for (i, transform) in self.transforms_buffer.iter().enumerate() {
            multimesh.set_instance_transform(i as i32, *transform);
        }
    }
}

#[godot_api]
impl RustCrowdManager {
    #[func]
    fn spawn_crowd(&mut self) {
        let mut rng = rand::rng();
        let count = self.count.max(1) as usize;
        self.agents.clear();
        self.agents.reserve(count);
        self.next_velocities = vec![Vector3::ZERO; count];
        self.transforms_buffer = vec![Transform3D::IDENTITY; count];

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

        mm.set_transform_format(TransformFormat::TRANSFORM_3D);
        mm.set_instance_count(count as i32);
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
    fn add_box_obstacle(&mut self, center_x: f32, center_z: f32, size_x: f32, size_z: f32, yaw: f32) {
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
                let Some(mesh) = mesh_inst.get_mesh() else { continue };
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
        let matching: Vec<Vector3> = self.agents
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
        self.transforms_buffer.resize(new_len, Transform3D::IDENTITY);
        if let Some(mut mm) = self.base().get_multimesh() {
            mm.set_instance_count(new_len as i32);
        }
    }
}
