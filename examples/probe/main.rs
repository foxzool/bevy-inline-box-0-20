//! Experiment harness for the Bevy 0.20.1 InlineBox / InlineImage questions.
//!
//! The official example stays in `examples/inline_image.rs` and is not modified.
//! This binary prints `OBS` lines and can exit after N frames (`--frames` or
//! `INLINE_FRAMES`). Screenshots, when the renderer is running, go under `logs/`.
//!
//! Synthetic images created through `Assets<Image>` are labeled `synthetic` in
//! the log. They are not the v0.20.1 branding files.

use std::io::Write;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::image::TRANSPARENT_IMAGE_HANDLE;
use bevy::picking::hover::HoverMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::text::{ComputedTextBlock, InlineBox, InlineBoxKind, TextElement, TextLayoutInfo};
use bevy::window::{PresentMode, PrimaryWindow, WindowResolution};

macro_rules! obs {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

#[derive(Resource, Clone)]
struct Cfg {
    item: u32,
    frames: u32,
    shot_frame: u32,
    render: bool,
    pipeline: bool,
    window_scale: f32,
    ui_scale: f32,
    case_name: String,
    shot: String,
    with_sprite: bool,
}

#[derive(Resource)]
struct FrameTick(u32);

#[derive(Resource, Default)]
struct ShotState {
    saved: bool,
    requested_at: Option<f32>,
}

#[derive(Resource)]
struct Delayed {
    enabled: bool,
    frame: u32,
    handle: Handle<Image>,
    done: bool,
}

#[derive(Component)]
struct Mark(&'static str);

#[derive(Clone)]
struct SamplePt {
    name: String,
    x: i32,
    y: i32,
}

#[derive(Resource, Default)]
struct Samples(Vec<SamplePt>);

fn main() -> AppExit {
    let cfg = parse_args();
    obs!(
        "OBS probe_start item={} case={} frames={} shot_frame={} render={} pipeline={} window_scale={} ui_scale={} sprite={} shot={}",
        cfg.item,
        cfg.case_name,
        cfg.frames,
        cfg.shot_frame,
        cfg.render,
        cfg.pipeline,
        cfg.window_scale,
        cfg.ui_scale,
        cfg.with_sprite,
        cfg.shot
    );
    if cfg.item == 1 || cfg.item == 3 {
        print_direct_resolve();
        print_png_file_sizes();
    }

    let window = make_window(&cfg);
    let mut app = App::new();
    add_plugins(&mut app, &cfg, window);
    app.insert_resource(UiScale(cfg.ui_scale))
        .insert_resource(ClearColor(Color::srgb(0.05, 0.05, 0.08)))
        .insert_resource(FrameTick(0))
        .insert_resource(ShotState::default())
        .insert_resource(Samples::default())
        .insert_resource(Delayed {
            enabled: false,
            frame: 6,
            handle: Handle::default(),
            done: false,
        })
        .insert_resource(cfg.clone())
        .add_systems(Startup, setup)
        .add_systems(First, advance_frame)
        .add_systems(Update, (insert_delayed, mutate_item9, request_shot, log_hover, apply_cursor).chain())
        .add_systems(Last, (dump_last, exit_after).chain());

    if cfg.item == 9 {
        add_schedule_probes(&mut app);
    }

    app.run()
}

fn parse_args() -> Cfg {
    let mut item = 1u32;
    let mut frames: Option<u32> = None;
    let mut render = true;
    let mut pipeline = true;
    let mut window_scale = 1.0f32;
    let mut ui_scale = 1.0f32;
    let mut case_name = "default".to_string();
    let mut shot = String::new();
    let mut with_sprite = true;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let mut next = || {
            i += 1;
            args.get(i).cloned().unwrap_or_else(|| {
                panic!("missing value after {a}");
            })
        };
        match a {
            "--item" => item = next().parse().expect("item"),
            "--frames" => frames = Some(next().parse().expect("frames")),
            "--no-render" => render = false,
            "--no-pipeline" => pipeline = false,
            "--window-scale" => window_scale = next().parse().expect("window-scale"),
            "--ui-scale" => ui_scale = next().parse().expect("ui-scale"),
            "--case" => case_name = next(),
            "--shot" => shot = next(),
            "--no-sprite" => with_sprite = false,
            "--with-sprite" => with_sprite = true,
            other => panic!("unknown argument {other}"),
        }
        i += 1;
    }
    if frames.is_none() {
        if let Ok(v) = std::env::var("INLINE_FRAMES") {
            frames = Some(v.parse().expect("INLINE_FRAMES"));
        }
    }
    let frames = frames.unwrap_or(16);
    if shot.is_empty() {
        shot = format!("logs/item{item:02}-{case_name}.png");
    }
    let shot_frame = frames.saturating_sub(3).max(4);
    Cfg {
        item,
        frames,
        shot_frame,
        render,
        pipeline,
        window_scale,
        ui_scale,
        case_name,
        shot,
        with_sprite,
    }
}

fn make_window(cfg: &Cfg) -> Window {
    let (logical_w, logical_h) = match cfg.item {
        2 | 3 | 4 => (1100.0, 900.0),
        _ => (1000.0, 700.0),
    };
    let mut resolution = WindowResolution::new(1, 1);
    resolution.set_scale_factor_override(Some(cfg.window_scale));
    resolution.set(logical_w, logical_h);
    obs!(
        "OBS window_request logical={}x{} scale_override={} physical={}x{}",
        logical_w,
        logical_h,
        cfg.window_scale,
        resolution.physical_width(),
        resolution.physical_height()
    );
    Window {
        resolution,
        title: format!(
            "bevy-inline-box item {} {}",
            cfg.item, cfg.case_name
        ),
        present_mode: PresentMode::AutoNoVsync,
        ..default()
    }
}

fn add_plugins(app: &mut App, cfg: &Cfg, window: Window) {
    if cfg.render {
        let mut group = DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            })
            .build();
        if !cfg.pipeline {
            group = group.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
            obs!("OBS plugin_note=disabled PipelinedRenderingPlugin");
        }
        app.add_plugins(group);
        obs!("OBS plugins=DefaultPlugins");
    } else {
        app.add_plugins((
            bevy::log::LogPlugin::default(),
            bevy::app::TaskPoolPlugin::default(),
            bevy::time::TimePlugin,
            bevy::transform::TransformPlugin,
            bevy::input::InputPlugin,
            bevy::window::WindowPlugin {
                primary_window: Some(window),
                ..default()
            },
            bevy::a11y::AccessibilityPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::winit::WinitPlugin::default(),
            bevy::image::ImagePlugin::default(),
            bevy::camera::CameraPlugin,
            bevy::sprite::SpritePlugin,
            bevy::text::TextPlugin,
            bevy::ui::UiPlugin,
            bevy::picking::DefaultPickingPlugins,
        ));
        obs!("OBS plugins=no-render (Window+Winit+Ui+Text+Sprite+Image, no RenderPlugin)");
    }
}

fn print_png_file_sizes() {
    for path in [
        "assets/branding/bevy_logo_dark.png",
        "assets/branding/bevy_bird_dark.png",
    ] {
        match image::open(path) {
            Ok(img) => obs!(
                "OBS png_file path={path} width={} height={} label=v0.20.1 branding file",
                img.width(),
                img.height()
            ),
            Err(err) => obs!("OBS png_file path={path} error={err} (run from the crate root)"),
        }
    }
}

fn print_direct_resolve() {
    obs!("OBS direct_resolve note=InlineImage::resolve_inline_box_size only; not update_inline_image_boxes");
    let cases = [
        ("logo_h30", Some(None), Some(Some(30.0)), Vec2::new(520.0, 130.0)),
        ("bird_w30", Some(Some(30.0)), Some(None), Vec2::new(256.0, 256.0)),
        ("both_40_40_on_8x4", Some(Some(40.0)), Some(Some(40.0)), Vec2::new(8.0, 4.0)),
        ("both_40_10_on_520x130", Some(Some(40.0)), Some(Some(10.0)), Vec2::new(520.0, 130.0)),
        ("w30_on_0x10", Some(Some(30.0)), Some(None), Vec2::new(0.0, 10.0)),
        ("h30_on_10x0", Some(None), Some(Some(30.0)), Vec2::new(10.0, 0.0)),
        ("h30_on_0x10", Some(None), Some(Some(30.0)), Vec2::new(0.0, 10.0)),
        ("w30_on_10x0", Some(Some(30.0)), Some(None), Vec2::new(10.0, 0.0)),
        ("unset_on_0x0", Some(None), Some(None), Vec2::ZERO),
        ("both_40_15_on_0x0", Some(Some(40.0)), Some(Some(15.0)), Vec2::ZERO),
        ("w40_on_8x4", Some(Some(40.0)), Some(None), Vec2::new(8.0, 4.0)),
        ("transparent_1x1_unset", Some(None), Some(None), Vec2::ONE),
        ("transparent_1x1_wh_50_20", Some(Some(50.0)), Some(Some(20.0)), Vec2::ONE),
    ];
    for (name, width, height, image_size) in cases {
        let image = InlineImage {
            width: width.unwrap_or(None),
            height: height.unwrap_or(None),
            ..default()
        };
        let resolved = image.resolve_inline_box_size(image_size);
        let keep = resolved.is_finite() && resolved.cmpgt(Vec2::ZERO).all();
        obs!(
            "OBS direct_resolve name={name} image_size={image_size:?} width={:?} height={:?} resolved={resolved:?} finite={} cmpgt_zero_all={} system_would_keep_inflow={keep}",
            image.width,
            image.height,
            resolved.is_finite(),
            resolved.cmpgt(Vec2::ZERO).all(),
        );
    }
}

fn advance_frame(mut frame: ResMut<FrameTick>, cfg: Res<Cfg>) {
    frame.0 += 1;
    if frame.0 <= cfg.frames || frame.0 % 120 == 0 {
        obs!("OBS frame={}", frame.0);
    }
}

fn exit_after(
    frame: Res<FrameTick>,
    cfg: Res<Cfg>,
    shot: Res<ShotState>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if frame.0 < cfg.frames {
        return;
    }
    let waited = shot.requested_at.map(|t| time.elapsed_secs() - t);
    let shot_ok = !cfg.render || shot.saved;
    // Lavapipe map_async can finish seconds after the request. Frames themselves are cheap,
    // so a frame-count grace exits before the readback is sent.
    let give_up = waited.is_some_and(|secs| secs > 25.0);
    let never_requested = cfg.render && shot.requested_at.is_none() && frame.0 > cfg.shot_frame.saturating_add(30);
    if shot_ok || give_up || never_requested {
        obs!(
            "OBS exit frame={} shot_saved={} waited={waited:?} render={}",
            frame.0, shot.saved, cfg.render
        );
        exit.write(AppExit::Success);
    }
}

fn request_shot(
    mut commands: Commands,
    frame: Res<FrameTick>,
    cfg: Res<Cfg>,
    time: Res<Time>,
    mut shot: ResMut<ShotState>,
    mut once: Local<bool>,
) {
    if !cfg.render || *once || frame.0 != cfg.shot_frame {
        return;
    }
    *once = true;
    shot.requested_at = Some(time.elapsed_secs());
    obs!("OBS request_screenshot frame={} path={}", frame.0, cfg.shot);
    commands
        .spawn(Screenshot::primary_window())
        .observe(on_screenshot);
}

fn on_screenshot(
    ev: On<ScreenshotCaptured>,
    cfg: Res<Cfg>,
    mut state: ResMut<ShotState>,
    layouts: Query<(&Mark, &TextLayoutInfo)>,
    nodes: Query<(&Mark, &ComputedNode, &UiGlobalTransform)>,
) {
    let image = ev.image.clone();
    obs!(
        "OBS screenshot_event format={:?} texture={}x{} data_len={}",
        image.texture_descriptor.format,
        image.width(),
        image.height(),
        image.data.as_ref().map(|d| d.len()).unwrap_or(0)
    );
    let points = sample_points_from_layout(&layouts, &nodes);
    match image.try_into_dynamic() {
        Ok(dynamic) => {
            let rgba = dynamic.to_rgba8();
            let mut magenta = 0u32;
            let mut white = 0u32;
            let mut clear = 0u32;
            let mut red = 0u32;
            let mut blue = 0u32;
            let mut green = 0u32;
            let mut yellow = 0u32;
            for px in rgba.pixels() {
                let [r, g, b, _] = px.0;
                if r > 180 && b > 180 && g < 80 {
                    magenta += 1;
                }
                if r > 220 && g > 220 && b > 220 {
                    white += 1;
                }
                if r < 30 && g < 30 && b < 45 {
                    clear += 1;
                }
                if r > 160 && g < 80 && b < 80 {
                    red += 1;
                }
                if b > 160 && r < 80 && g < 80 {
                    blue += 1;
                }
                if g > 160 && r < 80 && b < 80 {
                    green += 1;
                }
                if r > 160 && g > 160 && b < 80 {
                    yellow += 1;
                }
            }
            obs!(
                "OBS screenshot_counts width={} height={} magenta={} white={} clear={} red={} blue={} green={} yellow={}",
                rgba.width(),
                rgba.height(),
                magenta,
                white,
                clear,
                red,
                blue,
                green,
                yellow
            );
            for pt in &points {
                if pt.x >= 0 && pt.y >= 0 && (pt.x as u32) < rgba.width() && (pt.y as u32) < rgba.height() {
                    let p = rgba.get_pixel(pt.x as u32, pt.y as u32).0;
                    obs!(
                        "OBS screenshot_sample name={} x={} y={} rgba={},{},{},{}",
                        pt.name, pt.x, pt.y, p[0], p[1], p[2], p[3]
                    );
                } else {
                    obs!(
                        "OBS screenshot_sample name={} x={} y={} outside={}x{}",
                        pt.name,
                        pt.x,
                        pt.y,
                        rgba.width(),
                        rgba.height()
                    );
                }
            }
            if let Some(parent) = Path::new(&cfg.shot).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match dynamic.save(&cfg.shot) {
                Ok(()) => obs!("OBS screenshot_saved path={}", cfg.shot),
                Err(err) => obs!("OBS screenshot_save_error path={} err={err}", cfg.shot),
            }
            if let Ok(out) = std::process::Command::new("sha256sum").arg(&cfg.shot).output() {
                obs!("OBS screenshot_sha {}", String::from_utf8_lossy(&out.stdout).trim());
            }
        }
        Err(err) => obs!("OBS screenshot_decode_error {err}"),
    }
    state.saved = true;
}

fn insert_delayed(
    frame: Res<FrameTick>,
    mut images: ResMut<Assets<Image>>,
    mut delayed: ResMut<Delayed>,
) {
    if !delayed.enabled || delayed.done || frame.0 != delayed.frame {
        return;
    }
    let image = image_solid(100, 50, [255, 0, 255, 255], "synthetic delayed 100x50 magenta");
    match images.insert(&delayed.handle, image) {
        Ok(_) => obs!(
            "OBS inserted_delayed_synthetic frame={} handle={:?} size=100x50",
            frame.0, delayed.handle
        ),
        Err(err) => obs!("OBS inserted_delayed_error frame={} err={err:?}", frame.0),
    }
    delayed.done = true;
}

fn mutate_item9(frame: Res<FrameTick>, cfg: Res<Cfg>, mut images_q: Query<(&Mark, &mut InlineImage)>) {
    if cfg.item != 9 || frame.0 != 5 {
        return;
    }
    for (mark, mut image) in &mut images_q {
        image.width = Some(80.0);
        image.height = Some(24.0);
        obs!(
            "OBS mutate_item9 frame=5 mark={} set width=80 height=24 (Update, before PostUpdate layout)",
            mark.0
        );
    }
}

fn apply_cursor(
    frame: Res<FrameTick>,
    cfg: Res<Cfg>,
    samples: Res<Samples>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if cfg.item != 11 || frame.0 < 5 {
        return;
    }
    let key = if cfg.case_name == "glyph" { "glyph0" } else { "center" };
    let Some(pt) = samples.0.iter().find(|pt| pt.name.contains(key)) else {
        obs!("OBS cursor frame={} no sample containing {key}", frame.0);
        return;
    };
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let scale = window.scale_factor();
    let logical = Vec2::new(pt.x as f32, pt.y as f32) / scale.max(0.0001);
    window.set_cursor_position(Some(logical));
    obs!(
        "OBS set_cursor frame={} sample={} physical=({}, {}) logical={logical:?} scale={scale}",
        frame.0, pt.name, pt.x, pt.y
    );
}

fn log_hover(frame: Res<FrameTick>, cfg: Res<Cfg>, hover: Option<Res<HoverMap>>) {
    if cfg.item != 11 {
        return;
    }
    match hover {
        Some(map) => obs!("OBS hover frame={} {map:?}", frame.0),
        None => obs!("OBS hover frame={} HoverMap_absent", frame.0),
    }
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut delayed: ResMut<Delayed>,
    cfg: Res<Cfg>,
) {
    commands.spawn((Camera2d, Mark("camera")));
    if cfg.with_sprite && matches!(cfg.item, 6 | 7 | 10) {
        commands.spawn((
            Sprite::from_color(Color::WHITE, Vec2::splat(8.0)),
            Transform::from_xyz(0.0, -40.0, 0.0),
            Mark("sprite-for-text2d-scale"),
        ));
        obs!("OBS spawned_sprite reason=text2d layout reads cameras that have a visible Sprite");
    }
    match cfg.item {
        1 => setup_item1(&mut commands, &asset_server),
        2 => setup_item2(&mut commands, &asset_server, &mut images, &mut delayed, &cfg),
        3 => setup_item3(&mut commands, &mut images, &cfg),
        4 => setup_item4(&mut commands, &mut images),
        5 => setup_item5(&mut commands),
        6 => setup_item6(&mut commands),
        7 => setup_item7(&mut commands, &mut images),
        8 => setup_item8(&mut commands, &mut images),
        9 => setup_item9(&mut commands, &mut images),
        10 => setup_item10(&mut commands),
        11 => setup_item11(&mut commands),
        other => obs!("OBS unknown_item {other}"),
    }
}

fn setup_item1(commands: &mut Commands, asset_server: &AssetServer) {
    obs!("OBS scene=item1 official example tree plus Mark labels; example file itself is unchanged");
    commands.spawn((
        Text::new("[Text]"),
        TextFont::from_font_size(px(40.)),
        Node {
            margin: px(25).all(),
            justify_self: JustifySelf::Center,
            align_self: AlignSelf::Center,
            ..default()
        },
        BackgroundColor(bevy::color::palettes::css::MAROON.into()),
        Outline {
            width: px(2),
            ..default()
        },
        Mark("root"),
        children![
            (
                TextSpan::new("[span before image]"),
                TextFont::from_font_size(px(40.)),
                Mark("span-before"),
            ),
            (
                InlineImage {
                    color: bevy::color::palettes::css::RED.into(),
                    image: asset_server.load("branding/bevy_logo_dark.png"),
                    height: Some(30.),
                    ..default()
                },
                Mark("logo"),
            ),
            (
                TextSpan::new("[span between images]"),
                TextFont::from_font_size(px(40.)),
                Mark("span-between"),
            ),
            (
                InlineImage {
                    color: bevy::color::palettes::css::YELLOW.into(),
                    image: asset_server.load("branding/bevy_bird_dark.png"),
                    width: Some(30.),
                    ..default()
                },
                Mark("bird"),
            ),
            (
                TextSpan::new("[span after image]"),
                TextFont::from_font_size(px(40.)),
                Mark("span-after"),
            ),
        ],
    ));
}

fn setup_item2(
    commands: &mut Commands,
    asset_server: &AssetServer,
    images: &mut Assets<Image>,
    delayed: &mut Delayed,
    cfg: &Cfg,
) {
    if cfg.case_name == "mutated" {
        obs!("OBS scene=item2 case=mutated TRANSPARENT_IMAGE_HANDLE pixels replaced with opaque magenta; labeled so it is not the untouched default");
        if let Some(mut image) = images.get_mut(&TRANSPARENT_IMAGE_HANDLE) {
            obs!(
                "OBS transparent_asset_before size={}x{} data={:?}",
                image.width(),
                image.height(),
                image.data.as_ref().map(|d| d.as_slice())
            );
            if let Some(data) = image.data.as_mut() {
                if data.len() >= 4 {
                    data[0] = 255;
                    data[1] = 0;
                    data[2] = 255;
                    data[3] = 255;
                }
            }
            obs!(
                "OBS transparent_asset_after size={}x{} data={:?}",
                image.width(),
                image.height(),
                image.data.as_ref().map(|d| d.as_slice())
            );
        } else {
            obs!("OBS transparent_asset_missing");
        }
        spawn_ui_line(
            commands,
            40.0,
            "mutated-transparent",
            "BEFORE",
            (
                InlineImage {
                    color: Color::WHITE,
                    image: TRANSPARENT_IMAGE_HANDLE,
                    width: Some(80.0),
                    height: Some(40.0),
                    ..default()
                },
                Mark("mutated-transparent"),
            ),
            "AFTER",
        );
        return;
    }

    obs!("OBS scene=item2 separate rows: real asset load, synthetic delayed insert, failed path, untouched TRANSPARENT_IMAGE_HANDLE default, TRANSPARENT_IMAGE_HANDLE with width/height");
    spawn_ui_line(
        commands,
        20.0,
        "real-logo",
        "BEFORE",
        (
            InlineImage {
                image: asset_server.load("branding/bevy_logo_dark.png"),
                height: Some(30.0),
                color: Color::WHITE,
                ..default()
            },
            Mark("real-logo"),
        ),
        "AFTER",
    );

    let handle: Handle<Image> = images.reserve_handle();
    delayed.enabled = true;
    delayed.frame = 6;
    delayed.handle = handle.clone();
    delayed.done = false;
    obs!("OBS reserved_uninserted_handle {handle:?} insert_on_frame=6 synthetic");
    spawn_ui_line(
        commands,
        90.0,
        "delayed",
        "BEFORE",
        (
            InlineImage {
                image: handle,
                height: Some(20.0),
                color: Color::WHITE,
                ..default()
            },
            Mark("delayed"),
        ),
        "AFTER",
    );

    spawn_ui_line(
        commands,
        160.0,
        "failed",
        "BEFORE",
        (
            InlineImage {
                image: asset_server.load("missing/not-a-real-file.png"),
                height: Some(30.0),
                color: Color::WHITE,
                ..default()
            },
            Mark("failed"),
        ),
        "AFTER",
    );

    spawn_ui_line(
        commands,
        230.0,
        "transparent-default",
        "BEFORE",
        (
            InlineImage::default(),
            Mark("transparent-default"),
        ),
        "AFTER",
    );

    spawn_ui_line(
        commands,
        300.0,
        "transparent-sized",
        "BEFORE",
        (
            InlineImage {
                image: TRANSPARENT_IMAGE_HANDLE,
                width: Some(50.0),
                height: Some(20.0),
                color: Color::srgb(1.0, 0.0, 0.0),
                ..default()
            },
            Mark("transparent-sized"),
        ),
        "AFTER",
    );
}

fn setup_item3(commands: &mut Commands, images: &mut Assets<Image>, cfg: &Cfg) {
    obs!("OBS scene=item3 synthetic images, including zero-size assets. case={}", cfg.case_name);
    if cfg.case_name != "zero" {
        let pattern = images.add(image_solid(8, 4, [0, 200, 255, 255], "synthetic 8x4"));
        spawn_ui_line(
            commands,
            20.0,
            "both-40-40",
            "BEFORE",
            (
                InlineImage {
                    image: pattern.clone(),
                    width: Some(40.0),
                    height: Some(40.0),
                    color: Color::WHITE,
                    ..default()
                },
                Mark("both-40-40"),
            ),
            "AFTER",
        );
        spawn_ui_line(
            commands,
            100.0,
            "width-only-40",
            "BEFORE",
            (
                InlineImage {
                    image: pattern,
                    width: Some(40.0),
                    height: None,
                    color: Color::WHITE,
                    ..default()
                },
                Mark("width-only-40"),
            ),
            "AFTER",
        );
    }
    if cfg.case_name == "both" {
        obs!("OBS item3 case=both skips zero-size assets so a renderer can run");
        return;
    }
    let specs = [
        ("w30-on-0x10", 0u32, 10u32, Some(30.0), None, 180.0),
        ("h30-on-10x0", 10, 0, None, Some(30.0), 250.0),
        ("h30-on-0x10", 0, 10, None, Some(30.0), 320.0),
        ("w30-on-10x0", 10, 0, Some(30.0), None, 390.0),
        ("unset-on-0x0", 0, 0, None, None, 460.0),
        ("both-40-15-on-0x0", 0, 0, Some(40.0), Some(15.0), 530.0),
    ];
    for (name, w, h, width, height, top) in specs {
        let handle = images.add(image_solid(w, h, [255, 128, 0, 255], name));
        spawn_ui_line(
            commands,
            top,
            name,
            "BEFORE",
            (
                InlineImage {
                    image: handle,
                    width,
                    height,
                    color: Color::WHITE,
                    ..default()
                },
                Mark(name),
            ),
            "AFTER",
        );
    }
}

fn setup_item4(commands: &mut Commands, images: &mut Assets<Image>) {
    obs!("OBS scene=item4 synthetic 32x16 pattern (green NW, red left, blue right, white SE). width=64 height=32");
    let handle = images.add(image_pattern());
    let rows = [
        ("white", Color::WHITE, false, false, 30.0),
        ("yellow", Color::srgb(1.0, 1.0, 0.0), false, false, 90.0),
        ("flip-x", Color::WHITE, true, false, 150.0),
        ("flip-y", Color::WHITE, false, true, 210.0),
        ("flip-xy", Color::WHITE, true, true, 270.0),
    ];
    for (name, color, flip_x, flip_y, top) in rows {
        spawn_ui_line(
            commands,
            top,
            name,
            name,
            (
                InlineImage {
                    image: handle.clone(),
                    color,
                    width: Some(64.0),
                    height: Some(32.0),
                    flip_x,
                    flip_y,
                },
                Mark(name),
            ),
            "END",
        );
    }
}

fn setup_item5(commands: &mut Commands) {
    obs!("OBS scene=item5 bare InlineBox::default versus explicit InFlow size");
    commands.spawn((
        Text::new(""),
        TextFont::from_font_size(px(32.)),
        Node {
            position_type: PositionType::Absolute,
            top: px(40.0),
            left: px(16.0),
            ..default()
        },
        Mark("default-root"),
        children![
            (TextSpan::new("AAA"), TextFont::from_font_size(px(32.)), Mark("aaa")),
            (InlineBox::default(), Mark("default-box")),
            (TextSpan::new("BBB"), TextFont::from_font_size(px(32.)), Mark("bbb")),
        ],
    ));
    commands.spawn((
        Text::new(""),
        TextFont::from_font_size(px(32.)),
        Node {
            position_type: PositionType::Absolute,
            top: px(120.0),
            left: px(16.0),
            ..default()
        },
        Mark("inflow-root"),
        children![
            (TextSpan::new("CCC"), TextFont::from_font_size(px(32.)), Mark("ccc")),
            (
                InlineBox {
                    kind: InlineBoxKind::InFlow,
                    size: Vec2::new(80.0, 30.0),
                },
                Mark("inflow-box"),
            ),
            (TextSpan::new("DDD"), TextFont::from_font_size(px(32.)), Mark("ddd")),
        ],
    ));
}

fn setup_item6(commands: &mut Commands) {
    obs!("OBS scene=item6 Text2d + InlineBox InFlow 50x24. No InlineImage.");
    let root = commands
        .spawn((
            Text2d::new("AA"),
            TextFont::from_font_size(px(32.)),
            Transform::from_xyz(-80.0, 40.0, 0.0),
            Mark("text2d-root"),
        ))
        .id();
    commands.spawn((
        InlineBox {
            kind: InlineBoxKind::InFlow,
            size: Vec2::new(50.0, 24.0),
        },
        ChildOf(root),
        Mark("text2d-box"),
    ));
    commands.spawn((
        TextSpan::new("BB"),
        TextFont::from_font_size(px(32.)),
        ChildOf(root),
        Mark("text2d-tail"),
    ));
}

fn setup_item7(commands: &mut Commands, images: &mut Assets<Image>) {
    obs!("OBS scene=item7 Text2d + InlineImage synthetic opaque magenta 48x48. No UI InlineImage in this scene.");
    let handle = images.add(image_solid(48, 48, [255, 0, 255, 255], "synthetic magenta 48x48"));
    let root = commands
        .spawn((
            Text2d::new("AA"),
            TextFont::from_font_size(px(32.)),
            Transform::from_xyz(-120.0, 40.0, 0.0),
            Mark("text2d-root"),
        ))
        .id();
    commands.spawn((
        InlineImage {
            image: handle,
            color: Color::WHITE,
            width: Some(48.0),
            height: Some(48.0),
            ..default()
        },
        ChildOf(root),
        Mark("text2d-image"),
    ));
    commands.spawn((
        TextSpan::new("BB"),
        TextFont::from_font_size(px(32.)),
        ChildOf(root),
        Mark("text2d-tail"),
    ));
}

fn setup_item8(commands: &mut Commands, images: &mut Assets<Image>) {
    obs!("OBS scene=item8 UI text, explicit InFlow 40x20 box, and synthetic 20x10 image with height=20");
    let handle = images.add(image_solid(20, 10, [0, 255, 255, 255], "synthetic 20x10 cyan"));
    commands.spawn((
        Text::new("G"),
        TextFont::from_font_size(px(32.)),
        Node {
            position_type: PositionType::Absolute,
            top: px(40.0),
            left: px(20.0),
            ..default()
        },
        Mark("ui-root"),
        children![
            (TextSpan::new("LEFT"), TextFont::from_font_size(px(32.)), Mark("left")),
            (
                InlineBox {
                    kind: InlineBoxKind::InFlow,
                    size: Vec2::new(40.0, 20.0),
                },
                Mark("fixed-box"),
            ),
            (
                InlineImage {
                    image: handle,
                    height: Some(20.0),
                    color: Color::WHITE,
                    ..default()
                },
                Mark("image-h20"),
            ),
            (TextSpan::new("RIGHT"), TextFont::from_font_size(px(32.)), Mark("right")),
        ],
    ));
}

fn setup_item9(commands: &mut Commands, images: &mut Assets<Image>) {
    obs!("OBS scene=item9 synthetic 10x10 already in Assets. Update frame 5 sets width=80 height=24.");
    let handle = images.add(image_solid(10, 10, [255, 128, 0, 255], "synthetic 10x10"));
    spawn_ui_line(
        commands,
        40.0,
        "sched",
        "LEFT",
        (
            InlineImage {
                image: handle,
                color: Color::WHITE,
                ..default()
            },
            Mark("sched-image"),
        ),
        "RIGHT",
    );
}

fn setup_item10(commands: &mut Commands) {
    obs!("OBS scene=item10 TextSpan child of InlineBox, UI tree and Text2d tree. Hidden string is SHOULD_NOT_LAYOUT.");
    let ui = commands
        .spawn((
            Text::new("ROOT"),
            TextFont::from_font_size(px(28.)),
            Node {
                position_type: PositionType::Absolute,
                top: px(30.0),
                left: px(16.0),
                ..default()
            },
            Mark("ui-root"),
        ))
        .id();
    commands.spawn((
        TextSpan::new("VISIBLE"),
        TextFont::from_font_size(px(28.)),
        ChildOf(ui),
        Mark("ui-visible"),
    ));
    let ui_box = commands
        .spawn((
            InlineBox {
                kind: InlineBoxKind::InFlow,
                size: Vec2::new(30.0, 30.0),
            },
            ChildOf(ui),
            Mark("ui-box"),
        ))
        .id();
    commands.spawn((
        TextSpan::new("SHOULD_NOT_LAYOUT"),
        TextFont::from_font_size(px(28.)),
        ChildOf(ui_box),
        Mark("ui-hidden"),
    ));
    commands.spawn((
        TextSpan::new("TAIL"),
        TextFont::from_font_size(px(28.)),
        ChildOf(ui),
        Mark("ui-tail"),
    ));

    let text2d = commands
        .spawn((
            Text2d::new("ROOT"),
            TextFont::from_font_size(px(28.)),
            Transform::from_xyz(-40.0, -80.0, 0.0),
            Mark("text2d-root"),
        ))
        .id();
    commands.spawn((
        TextSpan::new("VISIBLE"),
        TextFont::from_font_size(px(28.)),
        ChildOf(text2d),
        Mark("text2d-visible"),
    ));
    let text2d_box = commands
        .spawn((
            InlineBox {
                kind: InlineBoxKind::InFlow,
                size: Vec2::new(30.0, 30.0),
            },
            ChildOf(text2d),
            Mark("text2d-box"),
        ))
        .id();
    commands.spawn((
        TextSpan::new("SHOULD_NOT_LAYOUT"),
        TextFont::from_font_size(px(28.)),
        ChildOf(text2d_box),
        Mark("text2d-hidden"),
    ));
    commands.spawn((
        TextSpan::new("TAIL"),
        TextFont::from_font_size(px(28.)),
        ChildOf(text2d),
        Mark("text2d-tail"),
    ));
}

fn setup_item11(commands: &mut Commands) {
    obs!("OBS scene=item11 UI text with InFlow 80x36 box between LEFT and RIGHT. Cursor is moved onto the box center, or onto glyph0 when --case glyph.");
    commands.spawn((
        Text::new(""),
        TextFont::from_font_size(px(32.)),
        Node {
            position_type: PositionType::Absolute,
            top: px(80.0),
            left: px(40.0),
            ..default()
        },
        Mark("pick-root"),
        children![
            (TextSpan::new("LEFT"), TextFont::from_font_size(px(32.)), Mark("left")),
            (
                InlineBox {
                    kind: InlineBoxKind::InFlow,
                    size: Vec2::new(80.0, 36.0),
                },
                Mark("pick-box"),
            ),
            (TextSpan::new("RIGHT"), TextFont::from_font_size(px(32.)), Mark("right")),
        ],
    ));
}

fn spawn_ui_line(
    commands: &mut Commands,
    top: f32,
    root_mark: &'static str,
    before: &'static str,
    image: impl Bundle,
    after: &'static str,
) {
    commands.spawn((
        Text::new(""),
        TextFont::from_font_size(px(28.)),
        Node {
            position_type: PositionType::Absolute,
            top: px(top),
            left: px(12.0),
            ..default()
        },
        Mark(root_mark),
        children![
            (
                TextSpan::new(before),
                TextFont::from_font_size(px(28.)),
            ),
            image,
            (
                TextSpan::new(after),
                TextFont::from_font_size(px(28.)),
            ),
        ],
    ));
}

fn image_solid(width: u32, height: u32, rgba: [u8; 4], label: &str) -> Image {
    let pixels = (width as usize).saturating_mul(height as usize);
    let mut data = Vec::with_capacity(pixels.saturating_mul(4));
    for _ in 0..pixels {
        data.extend_from_slice(&rgba);
    }
    obs!("OBS synthetic_image label={label} size={width}x{height} rgba={rgba:?}");
    // A 0-sized texture is not a valid wgpu image. Keep those assets in the main world
    // so update_inline_image_boxes can still read their size without a GPU upload.
    let usage = if width == 0 || height == 0 {
        RenderAssetUsages::MAIN_WORLD
    } else {
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD
    };
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        usage,
    )
}

fn image_pattern() -> Image {
    let width = 32u32;
    let height = 16u32;
    let mut data = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            let mut px = if x < width / 2 {
                [220, 20, 20, 255]
            } else {
                [20, 20, 220, 255]
            };
            if x < 4 && y < 4 {
                px = [20, 220, 20, 255];
            }
            if x >= width - 4 && y >= height - 4 {
                px = [240, 240, 240, 255];
            }
            data[i..i + 4].copy_from_slice(&px);
        }
    }
    obs!("OBS synthetic_image label=pattern-32x16-greenNW-redL-blueR-whiteSE size=32x16");
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

fn dump_last(
    frame: Res<FrameTick>,
    cfg: Res<Cfg>,
    ui_scale: Res<UiScale>,
    images: Res<Assets<Image>>,
    server: Res<AssetServer>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<&Camera, With<Camera2d>>,
    boxes: Query<(Entity, &Mark, &InlineBox, Option<&InlineImage>)>,
    layouts: Query<(Entity, &Mark, &TextLayoutInfo, Option<&ComputedNode>, Option<&UiGlobalTransform>, Option<&ComputedTextBlock>)>,
    readers_ui: TextUiReader,
    readers_2d: Text2dReader,
    mut samples: ResMut<Samples>,
) {
    // Text readers need &mut. Reborrow by splitting: call a helper that takes them.
    if frame.0 > cfg.frames && frame.0 % 60 != 0 {
        return;
    }
    dump_last_inner(
        frame.0,
        &cfg,
        ui_scale.0,
        &images,
        &server,
        &windows,
        &cameras,
        &boxes,
        &layouts,
        readers_ui,
        readers_2d,
        &mut samples,
    );
}

fn dump_last_inner(
    frame: u32,
    _cfg: &Cfg,
    ui_scale: f32,
    images: &Assets<Image>,
    server: &AssetServer,
    windows: &Query<&Window, With<PrimaryWindow>>,
    cameras: &Query<&Camera, With<Camera2d>>,
    boxes: &Query<(Entity, &Mark, &InlineBox, Option<&InlineImage>)>,
    layouts: &Query<(
        Entity,
        &Mark,
        &TextLayoutInfo,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
        Option<&ComputedTextBlock>,
    )>,
    mut readers_ui: TextUiReader,
    mut readers_2d: Text2dReader,
    samples: &mut Samples,
) {
    if let Ok(window) = windows.single() {
        obs!(
            "OBS window frame={frame} logical={}x{} physical={}x{} scale={} base_scale={} override={:?}",
            window.width(),
            window.height(),
            window.physical_width(),
            window.physical_height(),
            window.scale_factor(),
            window.resolution.base_scale_factor(),
            window.resolution.scale_factor_override()
        );
    }
    obs!("OBS ui_scale frame={frame} {ui_scale}");
    for camera in cameras {
        obs!(
            "OBS camera frame={frame} target_scale={:?} physical_viewport={:?}",
            camera.target_scaling_factor(),
            camera.physical_viewport_rect()
        );
    }
    for (entity, mark, inline_box, inline_image) in boxes {
        obs!(
            "OBS inline_box frame={frame} mark={} entity={entity:?} kind={:?} size={}",
            mark.0, inline_box.kind, inline_box.size
        );
        if let Some(image) = inline_image {
            let asset = images.get(&image.image);
            let asset_size = asset.map(|img| img.size().as_vec2());
            let resolved = asset_size.map(|size| image.resolve_inline_box_size(size));
            obs!(
                "OBS inline_image frame={frame} mark={} color={:?} width={:?} height={:?} flip=({}, {}) handle={:?} asset_in_assets={} asset_size={asset_size:?} direct_resolve={resolved:?} load_state={:?}",
                mark.0,
                image.color,
                image.width,
                image.height,
                image.flip_x,
                image.flip_y,
                image.image,
                asset.is_some(),
                server.get_load_state(&image.image),
            );
        }
    }
    samples.0.clear();
    for (entity, mark, info, node, xf, block) in layouts {
        obs!(
            "OBS layout frame={frame} mark={} entity={entity:?} scale_factor={} layout_size={} glyph_count={} run_count={} inline_box_count={}",
            mark.0,
            info.scale_factor,
            info.size,
            info.glyphs.len(),
            info.run_geometry.len(),
            info.inline_boxes.len()
        );
        for (i, glyph) in info.glyphs.iter().take(4).enumerate() {
            obs!(
                "OBS glyph frame={frame} mark={} i={i} pos={} section={} line={}",
                mark.0, glyph.position, glyph.section_index, glyph.line_index
            );
        }
        for (i, run) in info.run_geometry.iter().take(6).enumerate() {
            obs!(
                "OBS run frame={frame} mark={} i={i} section={} bounds={:?}",
                mark.0, run.section_index, run.bounds
            );
        }
        for (box_entity, kind, rect) in &info.inline_boxes {
            obs!(
                "OBS layout_box frame={frame} mark={} box_entity={box_entity:?} kind={kind:?} rect={rect:?} rect_size={}",
                mark.0,
                rect.size()
            );
        }
        if let Some(node) = node {
            obs!(
                "OBS computed_node frame={frame} mark={} size={} content_size={} inverse_scale={} content_box={:?} border_box={:?}",
                mark.0,
                node.size(),
                node.content_size,
                node.inverse_scale_factor,
                node.content_box(),
                node.border_box()
            );
        }
        if let (Some(node), Some(xf)) = (node, xf) {
            for (box_entity, _, rect) in &info.inline_boxes {
                let center = node.content_box().min + rect.center();
                let global = xf.affine().transform_point2(center);
                let name = format!("{}-box-{box_entity:?}-center", mark.0);
                obs!(
                    "OBS map_point frame={frame} name={name} formula=content_box.min+rect.center local={center} global={global}"
                );
                samples.0.push(SamplePt {
                    name,
                    x: global.x.round() as i32,
                    y: global.y.round() as i32,
                });
                if rect.width() > 4.0 && rect.height() > 4.0 {
                    for (corner, delta) in [
                        ("nw", rect.min + Vec2::splat(2.0)),
                        ("se", rect.max - Vec2::splat(2.0)),
                    ] {
                        let local = node.content_box().min + delta;
                        let global = xf.affine().transform_point2(local);
                        let name = format!("{}-box-{box_entity:?}-{corner}", mark.0);
                        samples.0.push(SamplePt {
                            name: name.clone(),
                            x: global.x.round() as i32,
                            y: global.y.round() as i32,
                        });
                        obs!("OBS map_point frame={frame} name={name} global={global}");
                    }
                }
            }
            if let Some(glyph) = info.glyphs.first() {
                let local = node.content_box().min + glyph.position;
                let global = xf.affine().transform_point2(local);
                let name = format!("{}-glyph0", mark.0);
                obs!(
                    "OBS map_point frame={frame} name={name} formula=content_box.min+glyph.position local={local} global={global}"
                );
                samples.0.push(SamplePt {
                    name,
                    x: global.x.round() as i32,
                    y: global.y.round() as i32,
                });
            }
        }
        if let Some(block) = block {
            for (i, text_entity) in block.entities().iter().enumerate() {
                obs!(
                    "OBS computed_section frame={frame} mark={} i={i} entity={:?} depth={}",
                    mark.0, text_entity.entity, text_entity.depth
                );
            }
        }
        if mark.0.contains("root") || mark.0.contains("text2d") || mark.0.contains("ui-root") || mark.0.contains("pick") || mark.0.contains("default") || mark.0.contains("inflow") || mark.0.contains("sched") || mark.0.contains("real") || mark.0.contains("delayed") || mark.0.contains("failed") || mark.0.contains("transparent") || mark.0.contains("both") || mark.0.contains("width") || mark.0.contains("flip") || mark.0.contains("white") || mark.0.contains("yellow") || mark.0.contains("mutated") || mark.0.starts_with('w') || mark.0.starts_with('h') || mark.0.starts_with('u') {
            // Reader walk is the item 10 signal and is also useful elsewhere. Try UI first.
            let mut printed = false;
            let ui_iter: Vec<_> = readers_ui
                .iter(entity)
                .map(|(e, d, el)| (e, d, fmt_element(&el)))
                .collect();
            if !ui_iter.is_empty() {
                printed = true;
                for (e, d, text) in ui_iter {
                    obs!("OBS reader=ui frame={frame} root={} depth={d} entity={e:?} {text}", mark.0);
                }
            }
            if !printed {
                let d2_iter: Vec<_> = readers_2d
                    .iter(entity)
                    .map(|(e, d, el)| (e, d, fmt_element(&el)))
                    .collect();
                for (e, d, text) in d2_iter {
                    obs!("OBS reader=text2d frame={frame} root={} depth={d} entity={e:?} {text}", mark.0);
                }
            }
        }
    }
}

fn fmt_element(element: &TextElement) -> String {
    match element {
        TextElement::Text { text, .. } => format!("text={text:?}"),
        TextElement::Box(inline_box) => {
            format!("box kind={:?} size={}", inline_box.kind, inline_box.size)
        }
    }
}

fn sample_points_from_layout(
    layouts: &Query<(&Mark, &TextLayoutInfo)>,
    nodes: &Query<(&Mark, &ComputedNode, &UiGlobalTransform)>,
) -> Vec<SamplePt> {
    let mut points = Vec::new();
    for (mark, info) in layouts.iter() {
        if let Some((_, node, xf)) = nodes.iter().find(|(node_mark, _, _)| node_mark.0 == mark.0) {
            push_layout_points(&mut points, mark.0, info, node, xf);
        }
    }
    points
}

fn push_layout_points(points: &mut Vec<SamplePt>, mark: &str, info: &TextLayoutInfo, node: &ComputedNode, xf: &UiGlobalTransform) {
    for (box_entity, _, rect) in &info.inline_boxes {
        let center = xf.affine().transform_point2(node.content_box().min + rect.center());
        points.push(SamplePt {
            name: format!("{mark}-box-{box_entity:?}-center"),
            x: center.x.round() as i32,
            y: center.y.round() as i32,
        });
        if rect.width() > 4.0 && rect.height() > 4.0 {
            let nw = xf.affine().transform_point2(node.content_box().min + rect.min + Vec2::splat(2.0));
            let se = xf.affine().transform_point2(node.content_box().min + rect.max - Vec2::splat(2.0));
            points.push(SamplePt {
                name: format!("{mark}-box-{box_entity:?}-nw"),
                x: nw.x.round() as i32,
                y: nw.y.round() as i32,
            });
            points.push(SamplePt {
                name: format!("{mark}-box-{box_entity:?}-se"),
                x: se.x.round() as i32,
                y: se.y.round() as i32,
            });
        }
    }
}

fn add_schedule_probes(app: &mut App) {
    app.add_systems(Update, sched_update.after(mutate_item9))
        .add_systems(First, sched_first)
        .add_systems(Last, sched_last)
        .add_systems(
            PostUpdate,
            sched_before_content.before(bevy::ui::UiSystems::Content),
        )
        .add_systems(
            PostUpdate,
            sched_after_inline
                .in_set(bevy::ui::UiSystems::Content)
                .after(bevy::ui::widget::update_inline_image_boxes),
        )
        .add_systems(
            PostUpdate,
            sched_before_text
                .in_set(bevy::ui::UiSystems::PostLayout)
                .before(bevy::ui::widget::text_system),
        )
        .add_systems(
            PostUpdate,
            sched_after_text
                .in_set(bevy::ui::UiSystems::PostLayout)
                .after(bevy::ui::widget::text_system),
        )
        .add_systems(PostUpdate, sched_after_text2d.after(bevy::sprite::update_text2d_layout))
        .add_systems(PostUpdate, sched_before_text2d.before(bevy::sprite::update_text2d_layout));
}

fn sched_gate(frame: &FrameTick, cfg: &Cfg) -> bool {
    frame.0 <= cfg.frames
}
fn sched_first(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("First", frame.0, &boxes, &layouts); }
}
fn sched_update(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("Update", frame.0, &boxes, &layouts); }
}
fn sched_before_content(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("PostUpdate_before_Content", frame.0, &boxes, &layouts); }
}
fn sched_after_inline(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("PostUpdate_Content_after_update_inline_image_boxes", frame.0, &boxes, &layouts); }
}
fn sched_before_text(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("PostUpdate_PostLayout_before_text_system", frame.0, &boxes, &layouts); }
}
fn sched_after_text(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("PostUpdate_PostLayout_after_text_system", frame.0, &boxes, &layouts); }
}
fn sched_before_text2d(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("PostUpdate_before_update_text2d_layout", frame.0, &boxes, &layouts); }
}
fn sched_after_text2d(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("PostUpdate_after_update_text2d_layout", frame.0, &boxes, &layouts); }
}
fn sched_last(frame: Res<FrameTick>, cfg: Res<Cfg>, boxes: Query<(&Mark, &InlineBox, Option<&InlineImage>)>, layouts: Query<(&Mark, &TextLayoutInfo)>) {
    if sched_gate(&frame, &cfg) { sched_dump("Last", frame.0, &boxes, &layouts); }
}

fn sched_dump(
    label: &str,
    frame: u32,
    boxes: &Query<(&Mark, &InlineBox, Option<&InlineImage>)>,
    layouts: &Query<(&Mark, &TextLayoutInfo)>,
) {
    for (mark, inline_box, image) in boxes {
        obs!(
            "OBS sched={label} frame={frame} mark={} kind={:?} box_size={} image_wh=({}, {})",
            mark.0,
            inline_box.kind,
            inline_box.size,
            image.map(|img| img.width).unwrap_or(None).unwrap_or(-1.0),
            image.map(|img| img.height).unwrap_or(None).unwrap_or(-1.0),
        );
    }
    for (mark, info) in layouts {
        let rects: Vec<String> = info
            .inline_boxes
            .iter()
            .map(|(_, kind, rect)| format!("{kind:?}:{rect:?}"))
            .collect();
        obs!(
            "OBS sched={label} frame={frame} layout_mark={} scale={} layout_size={} n_boxes={} rects={rects:?}",
            mark.0, info.scale_factor, info.size, info.inline_boxes.len()
        );
    }
}
