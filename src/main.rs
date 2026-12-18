use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    picking::hover::Hovered,
    post_process::bloom::Bloom,
    prelude::*,
    ui_widgets::{Activate, Button, observe},
};
use std::f32::consts::{FRAC_PI_2, PI};

const TABLE_TOP: f32 = 1.0;
const RIG_POS: Vec3 = Vec3::new(0.0, TABLE_TOP, 0.0);
const BREW_TIME: f32 = 5.0;
const BOOM_TIME: f32 = 4.5;
const RESET_TIME: f32 = 1.1;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "SCHOKI 3000".into(),
                canvas: Some("#bevy".into()),
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(
            0.1, 0.05, 0.07,
        )))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(1.0, 0.9, 0.85),
            brightness: 260.0,
            ..default()
        })
        .insert_resource(Sim::default())
        .insert_resource(Rng(0x9E37_79B9_7F4A_7C15))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                input,
                drive,
                shake_rig,
                pop_in,
                heat_look,
                hopper_level,
                brew_stream,
                cup_fill,
                needle,
                emit_steam,
                move_debris,
                move_bits,
                move_puffs,
                move_blasts,
                glow_light,
                camera_rig,
                hud,
            )
                .chain(),
        )
        .run();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Brewing,
    Explode,
    Reset,
}

impl Phase {
    fn label(self) -> &'static str {
        match self {
            Phase::Idle => "IDLE",
            Phase::Brewing => "BREWING_SCHOKI",
            Phase::Explode => "EXPLODE",
            Phase::Reset => "RESET",
        }
    }
}

#[derive(Resource)]
struct Sim {
    phase: Phase,
    t: f32,
    real_t: f32,
    pressure: f32,
    zoom: f32,
    osc: f32,
    trauma: f32,
    flash: f32,
    request: bool,
}

impl Default for Sim {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            t: 0.0,
            real_t: 0.0,
            pressure: 0.0,
            zoom: 0.0,
            osc: 0.0,
            trauma: 0.0,
            flash: 0.0,
            request: false,
        }
    }
}

impl Sim {
    fn heat(&self) -> f32 {
        match self.phase {
            Phase::Brewing => self.pressure,
            Phase::Explode => (1.0 - self.t / 1.5).max(0.0),
            _ => 0.0,
        }
    }
}

#[derive(Resource)]
struct Rng(u64);

impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / 16_777_216.0
    }

    fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }

    fn dir(&mut self) -> Vec3 {
        loop {
            let v = Vec3::new(
                self.r(-1.0, 1.0),
                self.r(-1.0, 1.0),
                self.r(-1.0, 1.0),
            );
            let l = v.length_squared();
            if l > 0.01 && l <= 1.0 {
                return v / l.sqrt();
            }
        }
    }
}

#[derive(Component)]
struct Rig;
#[derive(Component)]
struct Part;
#[derive(Component)]
struct Junk;
#[derive(Component)]
struct Stream;
#[derive(Component)]
struct CupFill;
#[derive(Component)]
struct Level;
#[derive(Component)]
struct Needle;
#[derive(Component)]
struct Glow;

#[derive(Component)]
struct Debris {
    vel: Vec3,
    spin: Vec3,
}

#[derive(Component)]
struct Bit {
    vel: Vec3,
    life: f32,
    size: f32,
    landed: bool,
}

#[derive(Component)]
struct Puff {
    vel: Vec3,
    life: f32,
    max: f32,
    size: f32,
}

#[derive(Component)]
struct Blast {
    life: f32,
    max: f32,
    size: f32,
    flat: bool,
}

#[derive(Component)]
struct Hud;
#[derive(Component)]
struct StateText;
#[derive(Component)]
struct PressureText;
#[derive(Component)]
struct BarFill;
#[derive(Component)]
struct Flash;

#[derive(Resource)]
struct Look {
    cube: Handle<Mesh>,
    tube: Handle<Mesh>,
    ball: Handle<Mesh>,
    hopper: Handle<Mesh>,
    nozzle: Handle<Mesh>,
    body: Handle<StandardMaterial>,
    led: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    copper: Handle<StandardMaterial>,
    cream: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    syrup: Handle<StandardMaterial>,
    needle: Handle<StandardMaterial>,
    chips: [Handle<StandardMaterial>; 3],
    puff: Handle<StandardMaterial>,
    fire: Handle<StandardMaterial>,
}

fn flat(mut m: Mesh) -> Mesh {
    m.duplicate_vertices();
    m.compute_flat_normals();
    m
}

fn mat(
    mats: &mut Assets<StandardMaterial>,
    c: Color,
    rough: f32,
    metal: f32,
) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial {
        base_color: c,
        perceptual_roughness: rough,
        metallic: metal,
        ..default()
    })
}

fn make_look(
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
) -> Look {
    let hopper = ConicalFrustum {
        radius_top: 0.62,
        radius_bottom: 0.38,
        height: 0.9,
    };
    let nozzle = ConicalFrustum {
        radius_top: 0.17,
        radius_bottom: 0.06,
        height: 0.3,
    };
    let brown = |r, g, b| Color::srgb(r, g, b);
    Look {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        tube: meshes.add(flat(
            Cylinder::new(0.5, 1.0)
                .mesh()
                .resolution(10)
                .build(),
        )),
        ball: meshes
            .add(flat(Sphere::new(0.5).mesh().ico(1).unwrap())),
        hopper: meshes
            .add(flat(hopper.mesh().resolution(10).build())),
        nozzle: meshes
            .add(flat(nozzle.mesh().resolution(10).build())),
        body: mat(mats, brown(0.78, 0.1, 0.08), 0.35, 0.1),
        led: mats.add(StandardMaterial {
            base_color: Color::BLACK,
            ..default()
        }),
        steel: mat(mats, brown(0.75, 0.76, 0.8), 0.3, 0.9),
        dark: mat(mats, brown(0.1, 0.1, 0.12), 0.6, 0.2),
        copper: mat(mats, brown(0.8, 0.45, 0.25), 0.3, 0.95),
        cream: mat(mats, brown(0.95, 0.92, 0.85), 0.5, 0.0),
        glass: mats.add(StandardMaterial {
            base_color: Color::srgba(0.8, 0.9, 1.0, 0.28),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.1,
            ..default()
        }),
        syrup: mat(mats, brown(0.28, 0.12, 0.05), 0.25, 0.0),
        needle: mat(mats, brown(0.9, 0.1, 0.1), 0.5, 0.0),
        chips: [
            mat(mats, brown(0.25, 0.1, 0.04), 0.3, 0.0),
            mat(mats, brown(0.36, 0.17, 0.07), 0.3, 0.0),
            mat(mats, brown(0.5, 0.26, 0.1), 0.3, 0.0),
        ],
        puff: mats.add(StandardMaterial {
            base_color: Color::srgba(0.95, 0.88, 0.82, 0.35),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        fire: mats.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::rgb(14.0, 5.0, 0.6),
            ..default()
        }),
    }
}

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn at(pos: Vec3, size: Vec3) -> Transform {
    Transform::from_translation(pos).with_scale(size)
}

fn piece(
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    tf: Transform,
) -> impl Bundle {
    (
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        tf,
        Part,
    )
}

fn prop(
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    tf: Transform,
) -> impl Bundle {
    (Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), tf)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let l = make_look(&mut meshes, &mut mats);

    commands.spawn((
        Camera3d::default(),
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        Transform::from_xyz(0.0, 2.4, 5.8)
            .looking_at(v3(0.0, 1.75, 0.0), Vec3::Y),
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: 9000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(3.0, 6.0, 4.0)
            .looking_at(v3(0.0, 1.0, 0.0), Vec3::Y),
    ));

    commands.spawn((
        Glow,
        PointLight {
            color: Color::srgb(1.0, 0.45, 0.15),
            intensity: 0.0,
            range: 14.0,
            ..default()
        },
        Transform::from_xyz(0.0, 1.9, 1.4),
    ));

    let floor =
        mat(&mut mats, Color::srgb(0.22, 0.14, 0.16), 0.8, 0.0);
    let wall =
        mat(&mut mats, Color::srgb(0.96, 0.78, 0.7), 0.9, 0.0);
    let wood =
        mat(&mut mats, Color::srgb(0.55, 0.34, 0.2), 0.7, 0.0);
    let jar =
        mat(&mut mats, Color::srgb(0.4, 0.2, 0.1), 0.4, 0.0);

    commands.spawn(prop(
        &l.cube,
        &floor,
        at(v3(0.0, -0.1, 0.0), v3(16.0, 0.2, 16.0)),
    ));
    commands.spawn(prop(
        &l.cube,
        &wall,
        at(v3(0.0, 3.0, -2.5), v3(16.0, 6.0, 0.2)),
    ));
    commands.spawn(prop(
        &l.cube,
        &wood,
        at(v3(0.0, TABLE_TOP - 0.06, 0.0), v3(3.8, 0.12, 1.9)),
    ));
    for (x, z) in
        [(-1.7, -0.8), (1.7, -0.8), (-1.7, 0.8), (1.7, 0.8)]
    {
        commands.spawn(prop(
            &l.cube,
            &wood,
            at(v3(x, 0.47, z), v3(0.14, 0.94, 0.14)),
        ));
    }
    commands.spawn(prop(
        &l.cube,
        &wood,
        at(v3(0.0, 3.3, -2.3), v3(4.0, 0.08, 0.4)),
    ));
    for i in 0..5 {
        let x = -1.6 + i as f32 * 0.8;
        commands.spawn(prop(
            &l.tube,
            &jar,
            at(v3(x, 3.6, -2.3), v3(0.4, 0.5, 0.4)),
        ));
    }

    spawn_rig(&mut commands, &l, 1.0);
    commands.insert_resource(l);
    spawn_hud(&mut commands);
}

fn spawn_rig(commands: &mut Commands, l: &Look, scale: f32) {
    commands
        .spawn((
            Rig,
            Junk,
            Transform::from_translation(RIG_POS)
                .with_scale(Vec3::splat(scale)),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn(piece(
                &l.cube,
                &l.dark,
                at(v3(0.0, 0.06, 0.0), v3(1.9, 0.12, 1.1)),
            ));
            p.spawn(piece(
                &l.cube,
                &l.body,
                at(v3(0.0, 0.92, 0.0), v3(1.5, 1.6, 0.9)),
            ));
            p.spawn(piece(
                &l.cube,
                &l.dark,
                at(v3(0.0, 1.3, 0.455), v3(1.2, 0.8, 0.02)),
            ));
            p.spawn(piece(
                &l.cube,
                &l.steel,
                at(v3(0.0, 1.84, 0.0), v3(1.62, 0.22, 0.98)),
            ));

            p.spawn(piece(
                &l.hopper,
                &l.glass,
                at(v3(0.0, 2.4, 0.0), Vec3::ONE),
            ));
            p.spawn((
                piece(
                    &l.tube,
                    &l.syrup,
                    at(v3(0.0, 2.3, 0.0), v3(0.8, 0.8, 0.8)),
                ),
                Level,
            ));
            p.spawn(piece(
                &l.tube,
                &l.steel,
                at(v3(0.0, 2.88, 0.0), v3(0.74, 0.08, 0.74)),
            ));
            p.spawn(piece(
                &l.ball,
                &l.steel,
                at(v3(0.0, 2.98, 0.0), v3(0.16, 0.16, 0.16)),
            ));

            p.spawn(piece(
                &l.cube,
                &l.steel,
                at(v3(0.0, 1.5, 0.62), v3(0.56, 0.42, 0.42)),
            ));
            p.spawn(piece(
                &l.nozzle,
                &l.dark,
                at(v3(0.0, 1.14, 0.62), Vec3::ONE),
            ));
            p.spawn(piece(
                &l.cube,
                &l.dark,
                at(v3(0.0, 0.52, 0.62), v3(1.0, 0.06, 0.5)),
            ));
            p.spawn(piece(
                &l.tube,
                &l.cream,
                at(v3(0.0, 0.63, 0.62), v3(0.34, 0.16, 0.34)),
            ));
            p.spawn(piece(
                &l.cube,
                &l.cream,
                at(v3(0.2, 0.64, 0.62), v3(0.1, 0.05, 0.05)),
            ));
            p.spawn((
                piece(
                    &l.tube,
                    &l.syrup,
                    at(
                        v3(0.0, 0.71, 0.62),
                        v3(0.28, 0.01, 0.28),
                    ),
                ),
                CupFill,
            ));

            p.spawn((
                Mesh3d(l.tube.clone()),
                MeshMaterial3d(l.syrup.clone()),
                at(v3(0.0, 0.85, 0.62), v3(0.05, 0.28, 0.05)),
                Visibility::Hidden,
                Stream,
            ));

            p.spawn(piece(
                &l.ball,
                &l.led,
                at(v3(-0.4, 1.58, 0.48), v3(0.14, 0.14, 0.14)),
            ));
            for y in [1.35, 1.15, 0.95] {
                p.spawn(piece(
                    &l.tube,
                    &l.steel,
                    Transform::from_xyz(-0.4, y, 0.48)
                        .with_rotation(Quat::from_rotation_x(
                            FRAC_PI_2,
                        ))
                        .with_scale(v3(0.12, 0.05, 0.12)),
                ));
            }
            p.spawn(piece(
                &l.tube,
                &l.copper,
                at(v3(0.86, 1.0, 0.0), v3(0.1, 1.3, 0.1)),
            ));
            p.spawn(piece(
                &l.ball,
                &l.copper,
                at(v3(0.86, 1.68, 0.0), v3(0.2, 0.2, 0.2)),
            ));

            p.spawn((
                piece(
                    &l.tube,
                    &l.cream,
                    Transform::from_xyz(0.2, 1.3, 0.48)
                        .with_rotation(Quat::from_rotation_x(
                            FRAC_PI_2,
                        ))
                        .with_scale(v3(0.5, 0.04, 0.5)),
                ),
                children![(
                    Mesh3d(l.cube.clone()),
                    MeshMaterial3d(l.needle.clone()),
                    Transform::from_xyz(0.0, 0.03, 0.0),
                    Needle,
                )],
            ));
        });
}

fn spawn_hud(commands: &mut Commands) {
    let white = Color::srgb(1.0, 0.95, 0.9);
    commands.spawn((
        Hud,
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::all(px(18)),
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                },
                Pickable::IGNORE,
                children![
                    (
                        Text::new("SCHOKI 3000"),
                        TextFont {
                            font_size: FontSize::Px(34.0),
                            ..default()
                        },
                        TextColor(white),
                    ),
                    (
                        Text::new("IDLE"),
                        TextFont {
                            font_size: FontSize::Px(20.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.7, 1.0, 0.7)),
                        StateText,
                    ),
                    (
                        Node {
                            width: px(260),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BorderColor::all(white),
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                        children![(
                            Node {
                                width: percent(0),
                                height: percent(100),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.3, 1.0, 0.3)),
                            BarFill,
                        )],
                    ),
                    (
                        Text::new("PRESSURE 0%"),
                        TextFont {
                            font_size: FontSize::Px(16.0),
                            ..default()
                        },
                        TextColor(white),
                        PressureText,
                    ),
                ],
            ),
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(8),
                    ..default()
                },
                Pickable::IGNORE,
                children![
                    (
                        Button,
                        Hovered::default(),
                        Node {
                            padding: UiRect::axes(px(28), px(14)),
                            border: UiRect::all(px(3)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BorderColor::all(white),
                        BackgroundColor(Color::srgb(0.45, 0.2, 0.08)),
                        observe(|_: On<Activate>, mut sim: ResMut<Sim>| {
                            sim.request = true;
                        }),
                        children![(
                            Text::new("BREW SCHOKI"),
                            TextFont {
                                font_size: FontSize::Px(26.0),
                                ..default()
                            },
                            TextColor(white),
                        )],
                    ),
                    (
                        Text::new("SPACE = brew   H = hide ui"),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
                    ),
                ],
            ),
        ],
    ));

    commands.spawn((
        Flash,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 0.95, 0.8, 0.0)),
        GlobalZIndex(10),
        Pickable::IGNORE,
    ));
}

fn hud(
    sim: Res<Sim>,
    mut state: Single<
        (&mut Text, &mut TextColor),
        (With<StateText>, Without<PressureText>),
    >,
    mut ptext: Single<
        &mut Text,
        (With<PressureText>, Without<StateText>),
    >,
    mut fill: Single<
        (&mut Node, &mut BackgroundColor),
        (With<BarFill>, Without<Flash>),
    >,
    mut flash: Single<
        &mut BackgroundColor,
        (With<Flash>, Without<BarFill>),
    >,
) {
    let p = sim.pressure;
    state.0.0 = sim.phase.label().to_string();
    state.1.0 = match sim.phase {
        Phase::Idle | Phase::Reset => {
            Color::srgb(0.7, 1.0, 0.7)
        }
        Phase::Brewing => Color::srgb(1.0, 0.8, 0.3),
        Phase::Explode => Color::srgb(1.0, 0.3, 0.2),
    };
    ptext.0 =
        format!("PRESSURE {}%", (p * 100.0).round() as i32);
    fill.0.width = percent(p * 100.0);
    fill.1.0 = Color::srgb(0.3 + 0.7 * p, 1.0 - 0.8 * p, 0.2);
    flash.0 = Color::srgba(1.0, 0.95, 0.8, sim.flash * 0.9);
}

fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut sim: ResMut<Sim>,
    mut hud: Single<&mut Visibility, With<Hud>>,
) {
    if keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::Enter)
    {
        sim.request = true;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        **hud = match **hud {
            Visibility::Hidden => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
    }
}

fn drive(
    mut commands: Commands,
    mut sim: ResMut<Sim>,
    mut vtime: ResMut<Time<Virtual>>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    look: Res<Look>,
    mut rng: ResMut<Rng>,
    parts: Query<(Entity, &GlobalTransform), With<Part>>,
    streams: Query<Entity, With<Stream>>,
    junk: Query<Entity, With<Junk>>,
) {
    sim.t += time.delta_secs();
    sim.osc += time.delta_secs() * (3.0 + 28.0 * sim.heat());

    match sim.phase {
        Phase::Idle => {
            if sim.request {
                sim.phase = Phase::Brewing;
                sim.t = 0.0;
            }
        }
        Phase::Brewing => {
            sim.pressure =
                (sim.t / BREW_TIME).min(1.0).powf(1.5);
            if sim.t >= BREW_TIME {
                sim.pressure = 1.0;
                sim.phase = Phase::Explode;
                sim.t = 0.0;
                sim.real_t = 0.0;
                sim.trauma = 1.0;
                sim.flash = 1.0;
                for e in &streams {
                    commands.entity(e).despawn();
                }
                boom(&mut commands, &look, &mut rng, &parts);
            }
        }
        Phase::Explode => {
            sim.real_t += real.delta_secs();
            let k = ((sim.real_t - 0.6) / 1.2).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k);
            vtime.set_relative_speed(0.15 + 0.85 * k);
            if sim.t >= BOOM_TIME {
                vtime.set_relative_speed(1.0);
                for e in &junk {
                    commands.entity(e).despawn();
                }
                spawn_rig(&mut commands, &look, 0.01);
                sim.phase = Phase::Reset;
                sim.t = 0.0;
                sim.pressure = 0.0;
            }
        }
        Phase::Reset => {
            if sim.t >= RESET_TIME {
                sim.phase = Phase::Idle;
                sim.t = 0.0;
            }
        }
    }
    sim.request = false;
}

fn boom(
    commands: &mut Commands,
    l: &Look,
    rng: &mut Rng,
    parts: &Query<(Entity, &GlobalTransform), With<Part>>,
) {
    let core = RIG_POS + v3(0.0, 1.0, 0.3);

    for (e, gt) in parts {
        let tf = gt.compute_transform();
        let out = (tf.translation - core).normalize_or_zero();
        let vel = out * rng.r(3.0, 8.0)
            + v3(0.0, rng.r(3.0, 7.0), 0.0);
        let spin = rng.dir() * rng.r(3.0, 12.0);
        commands.entity(e).remove::<ChildOf>().insert((
            tf,
            Debris { vel, spin },
            Junk,
        ));
    }

    for i in 0..280 {
        let d = rng.dir();
        let size = rng.r(0.04, 0.13);
        let pos = core + d * rng.r(0.0, 0.5);
        let vel = d * rng.r(3.0, 12.0)
            + v3(0.0, rng.r(1.0, 5.0), 0.0);
        commands.spawn((
            Junk,
            Mesh3d(l.ball.clone()),
            MeshMaterial3d(l.chips[i % 3].clone()),
            at(pos, Vec3::splat(size)),
            Bit {
                vel,
                life: rng.r(4.0, 7.0),
                size,
                landed: false,
            },
        ));
    }

    for _ in 0..9 {
        let size = rng.r(0.7, 1.4);
        commands.spawn((
            Junk,
            Mesh3d(l.ball.clone()),
            MeshMaterial3d(l.fire.clone()),
            at(core + rng.dir() * 0.4, Vec3::splat(0.1)),
            Blast {
                life: rng.r(0.5, 0.9),
                max: 0.9,
                size,
                flat: false,
            },
        ));
    }

    commands.spawn((
        Junk,
        Mesh3d(l.tube.clone()),
        MeshMaterial3d(l.fire.clone()),
        at(
            RIG_POS + v3(0.0, 0.1, 0.0),
            Vec3::new(0.1, 0.03, 0.1),
        ),
        Blast {
            life: 0.7,
            max: 0.7,
            size: 1.0,
            flat: true,
        },
    ));
}

fn shake_rig(
    sim: Res<Sim>,
    mut rig: Query<&mut Transform, (With<Rig>, Without<Part>)>,
) {
    let p = if sim.phase == Phase::Brewing {
        sim.pressure
    } else {
        0.0
    };
    let amp = p * p * 0.045;
    for mut tf in &mut rig {
        if sim.phase == Phase::Reset {
            continue;
        }
        let ph = sim.osc * 3.0;
        tf.translation = RIG_POS
            + v3(
                ph.sin() * amp,
                0.0,
                (ph * 1.3).cos() * amp * 0.6,
            );
        tf.rotation =
            Quat::from_rotation_z((ph * 0.9).sin() * amp * 0.5);
    }
}

fn pop_in(
    sim: Res<Sim>,
    mut rig: Query<&mut Transform, With<Rig>>,
) {
    if sim.phase != Phase::Reset {
        return;
    }
    let x = (sim.t / RESET_TIME).clamp(0.0, 1.0) - 1.0;
    let (c1, c3) = (1.7, 2.7);
    let s = 1.0 + c3 * x * x * x + c1 * x * x;
    for mut tf in &mut rig {
        tf.scale = Vec3::splat(s.max(0.01));
    }
}

fn heat_look(
    sim: Res<Sim>,
    look: Res<Look>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let h = sim.heat();
    if let Some(mut m) = mats.get_mut(&look.body) {
        let cold = Vec3::new(0.78, 0.1, 0.08);
        let hot = Vec3::new(1.0, 0.35, 0.05);
        let c = cold.lerp(hot, h);
        m.base_color = Color::srgb(c.x, c.y, c.z);
        m.emissive =
            LinearRgba::rgb(h * h * 3.0, h * h * h * 0.6, 0.0);
    }
    if let Some(mut m) = mats.get_mut(&look.led) {
        let green = Vec3::new(0.1, 1.0, 0.2);
        let amber = Vec3::new(1.0, 0.6, 0.0);
        let red = Vec3::new(1.0, 0.05, 0.0);
        let c = if h < 0.5 {
            green.lerp(amber, h * 2.0)
        } else {
            amber.lerp(red, (h - 0.5) * 2.0)
        };
        let on = if sim.osc.sin() > 0.0 { 1.0 } else { 0.15 };
        let k = 6.0 * on;
        m.emissive = LinearRgba::rgb(c.x * k, c.y * k, c.z * k);
    }
}

fn hopper_level(
    sim: Res<Sim>,
    mut q: Query<
        &mut Transform,
        (With<Level>, Without<Debris>),
    >,
) {
    let k = if sim.phase == Phase::Brewing {
        sim.t / BREW_TIME
    } else {
        0.0
    };
    let h = 0.8 - 0.6 * k.min(1.0);
    for mut tf in &mut q {
        tf.scale.y = h;
        tf.translation.y = 1.97 + h * 0.5;
    }
}

fn brew_stream(
    sim: Res<Sim>,
    mut q: Query<
        (&mut Visibility, &mut Transform),
        With<Stream>,
    >,
) {
    for (mut vis, mut tf) in &mut q {
        let on = sim.phase == Phase::Brewing && sim.t > 0.3;
        *vis = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let wob = 1.0 + (sim.osc * 5.0).sin() * 0.25;
        tf.scale.x = 0.05 * wob;
        tf.scale.z = 0.05 * wob;
    }
}

fn cup_fill(
    sim: Res<Sim>,
    mut q: Query<
        &mut Transform,
        (With<CupFill>, Without<Debris>),
    >,
) {
    let k = if sim.phase == Phase::Brewing {
        sim.t / BREW_TIME
    } else {
        0.0
    };
    for mut tf in &mut q {
        tf.scale.y = 0.01 + 0.3 * k.min(1.0);
    }
}

fn needle(
    sim: Res<Sim>,
    mut q: Query<&mut Transform, With<Needle>>,
) {
    let theta = -2.1 + 4.2 * sim.pressure;
    let (dx, dy) = (theta.sin(), theta.cos());
    let len = 0.18;
    for mut tf in &mut q {
        tf.translation =
            v3(dx * len * 0.5, 0.03, -dy * len * 0.5);
        tf.rotation = Quat::from_rotation_y(PI - theta);
        tf.scale = v3(0.03, 0.03, len);
    }
}

fn emit_steam(
    mut commands: Commands,
    sim: Res<Sim>,
    time: Res<Time>,
    look: Res<Look>,
    mut rng: ResMut<Rng>,
) {
    if sim.phase != Phase::Brewing {
        return;
    }
    let p = sim.pressure;
    let dt = time.delta_secs();
    let vents = [
        RIG_POS + v3(-0.7, 1.96, 0.3),
        RIG_POS + v3(0.7, 1.96, -0.3),
        RIG_POS + v3(0.0, 1.0, 0.62),
        RIG_POS + v3(0.0, 0.75, 0.62),
    ];

    let mut n = (8.0 + 70.0 * p) * dt;
    while n > 0.0 {
        if rng.f() < n.min(1.0) {
            let at_pos = vents[(rng.f() * 4.0) as usize % 4];
            let size = rng.r(0.08, 0.22);
            let max = rng.r(1.0, 1.8);
            commands.spawn((
                Junk,
                Mesh3d(look.ball.clone()),
                MeshMaterial3d(look.puff.clone()),
                at(at_pos, Vec3::splat(size)),
                Puff {
                    vel: v3(
                        rng.r(-0.2, 0.2),
                        rng.r(0.6, 1.4),
                        rng.r(-0.2, 0.2),
                    ),
                    life: max,
                    max,
                    size,
                },
            ));
        }
        n -= 1.0;
    }

    if p > 0.5 {
        let mut n = 40.0 * (p - 0.5) * 2.0 * dt;
        while n > 0.0 {
            if rng.f() < n.min(1.0) {
                let size = rng.r(0.03, 0.07);
                let pos = vents[(rng.f() * 2.0) as usize % 2];
                let vel = v3(
                    rng.r(-1.5, 1.5),
                    rng.r(3.0, 5.5),
                    rng.r(-1.5, 1.5),
                );
                commands.spawn((
                    Junk,
                    Mesh3d(look.ball.clone()),
                    MeshMaterial3d(
                        look.chips
                            [(rng.f() * 3.0) as usize % 3]
                            .clone(),
                    ),
                    at(pos, Vec3::splat(size)),
                    Bit {
                        vel,
                        life: rng.r(1.2, 2.2),
                        size,
                        landed: false,
                    },
                ));
            }
            n -= 1.0;
        }
    }
}

fn ground_at(p: Vec3) -> f32 {
    let on_table = p.x.abs() < 1.9 && p.z.abs() < 0.95;
    if on_table && p.y > TABLE_TOP - 0.15 {
        TABLE_TOP
    } else {
        0.0
    }
}

fn move_debris(
    time: Res<Time>,
    mut q: Query<(&mut Transform, &mut Debris)>,
) {
    let dt = time.delta_secs();
    for (mut tf, mut d) in &mut q {
        d.vel.y -= 9.8 * dt;
        tf.translation += d.vel * dt;
        let rot = Quat::from_scaled_axis(d.spin * dt);
        tf.rotation = rot * tf.rotation;

        let floor = ground_at(tf.translation)
            + tf.scale.min_element() * 0.5;
        if tf.translation.y < floor {
            tf.translation.y = floor;
            if d.vel.y < 0.0 {
                d.vel.y *= -0.35;
                d.vel.x *= 0.7;
                d.vel.z *= 0.7;
                d.spin *= 0.6;
            }
        }
        if tf.translation.z < -2.2 {
            tf.translation.z = -2.2;
            d.vel.z *= -0.3;
        }
    }
}

fn move_bits(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut Transform, &mut Bit)>,
) {
    let dt = time.delta_secs();
    for (e, mut tf, mut b) in &mut q {
        b.life -= dt;
        if b.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        if !b.landed {
            b.vel.y -= 9.8 * dt;
            tf.translation += b.vel * dt;
            let g = ground_at(tf.translation);
            if tf.translation.y <= g + b.size * 0.3 {
                tf.translation.y = g + b.size * 0.15;
                tf.scale = v3(
                    b.size * 1.9,
                    b.size * 0.35,
                    b.size * 1.9,
                );
                b.landed = true;
            }
            if tf.translation.z < -2.3 {
                tf.translation.z = -2.3;
                b.vel = Vec3::ZERO;
            }
        } else if b.life < 1.0 {
            tf.scale *= 1.0 - 2.0 * dt;
        }
    }
}

fn move_puffs(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut Transform, &mut Puff)>,
) {
    let dt = time.delta_secs();
    for (e, mut tf, mut p) in &mut q {
        p.life -= dt;
        if p.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1.0 - p.life / p.max;
        tf.translation += p.vel * dt;
        tf.scale =
            Vec3::splat(p.size * (1.0 + 2.0 * k) * (1.0 - k));
    }
}

fn move_blasts(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut Transform, &mut Blast)>,
) {
    let dt = time.delta_secs();
    for (e, mut tf, mut b) in &mut q {
        b.life -= dt;
        if b.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1.0 - b.life / b.max;
        if b.flat {
            let r = 0.2 + k * 7.0;
            tf.scale = v3(r, 0.03, r);
        } else {
            let s =
                b.size * (0.3 + 2.2 * k.sqrt()) * (1.0 - k * k);
            tf.scale = Vec3::splat(s.max(0.01));
        }
    }
}

fn glow_light(
    sim: Res<Sim>,
    mut q: Single<&mut PointLight, With<Glow>>,
) {
    let boom = if sim.phase == Phase::Explode {
        (1.0 - sim.t / 0.8).max(0.0)
    } else {
        0.0
    };
    q.intensity = sim.heat() * sim.heat() * 500_000.0
        + boom * 6_000_000.0;
}

fn camera_rig(
    mut sim: ResMut<Sim>,
    real: Res<Time<Real>>,
    mut cam: Single<&mut Transform, With<Camera3d>>,
) {
    let dt = real.delta_secs();
    let e = real.elapsed_secs();

    let target = match sim.phase {
        Phase::Brewing => sim.pressure,
        Phase::Explode => 0.5,
        _ => 0.0,
    };
    sim.zoom += (target - sim.zoom) * (1.0 - (-2.5 * dt).exp());
    sim.trauma = (sim.trauma - 0.7 * dt).max(0.0);
    sim.flash = (sim.flash - 2.0 * dt).max(0.0);

    let z = sim.zoom;
    let sway = (e * 0.35).sin() * 0.5 * (1.0 - z);
    let pos = v3(sway, 2.4 - 0.25 * z, 5.8 - 1.5 * z);

    let p = if sim.phase == Phase::Brewing {
        sim.pressure
    } else {
        0.0
    };
    let s = sim.trauma * sim.trauma + 0.05 * p * p;
    let n = |f: f32| {
        ((e * f).sin() + (e * f * 2.3 + 1.7).sin() * 0.5) / 1.5
    };
    let off = v3(n(41.0), n(53.0), n(37.0)) * 0.5 * s;

    **cam = Transform::from_translation(pos + off)
        .looking_at(v3(0.0, 1.75, 0.0) + off * 0.3, Vec3::Y);
    cam.rotate_local_z(n(29.0) * 0.08 * s);
}
