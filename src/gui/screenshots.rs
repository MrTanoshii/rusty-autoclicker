//! Draws the app's screens into image files, without a window.
//!
//! `.claude/rules/visual-changes.md` → "Capture steps" says when and how to run it. To add a
//! screen, add it to [`SCREENS`].
//!
//! # Design decisions
//!
//! - A test that is ignored unless asked for, and not a sample in the docs: the checks compile it,
//!   so it can't fall behind the code.
//! - It runs the app's real startup and `ui`, but never `logic`, which starts reading the mouse and
//!   keyboard, and never clicks START or HOLD. So it needs no permission from the system, and even the running and
//!   holding states are safe to draw.

use std::{env, mem::ManuallyDrop, path::Path, pin::pin, task, thread, time::Duration};

use device_query::Keycode;
use eframe::{
    App, CreationContext,
    egui::{self, ViewportId, epaint::ClippedShape},
    egui_wgpu::{
        RenderState, RendererOptions, ScreenDescriptor, WgpuConfiguration, WgpuSetup,
        WgpuSetupCreateNew,
    },
    wgpu,
};
use rdev::Key;

use crate::{
    RustyAutoClickerApp,
    defines::{COORDS_BAR_SIZE, WINDOW_HEIGHT, WINDOW_WIDTH},
    engine::{Access, Activity},
    types::{AppMode, ClickButton, ClickPosition, ClickType, Hotkey, InteractionMode},
};

const WINDOW: (f32, f32) = (WINDOW_WIDTH, WINDOW_HEIGHT);
const COORDS_BAR: (f32, f32) = COORDS_BAR_SIZE;
/// Pixels per point, as on a high-resolution display
const SCALE: f32 = 2.0;
/// Passes to draw, so that windows have settled and faded in
const PASSES: u32 = 20;

/// A file name, the window size, and what to change in a freshly started app.
type Screen = (&'static str, (f32, f32), fn(&mut RustyAutoClickerApp));

const SCREENS: [Screen; 22] = [
    ("main", WINDOW, |_| {}),
    ("access-refused", WINDOW, |app| {
        app.status.access = Access::Refused;
    }),
    ("humanlike", WINDOW, |app| {
        app.app_mode = AppMode::Humanlike;
        app.click_position = ClickPosition::Coord;
    }),
    ("keyboard", WINDOW, |app| {
        app.click_btn = ClickButton::Key(Key::Space);
    }),
    ("waiting-for-click-key", WINDOW, |app| {
        app.click_btn = ClickButton::Key(Key::Space);
        app.mode = InteractionMode::SettingClickKey;
    }),
    ("no-info", WINDOW, |app| app.settings.show_info = false),
    ("keys-pressed", WINDOW, |app| {
        app.status.mouse.button_pressed = vec![false, true, false, true];
        app.status.keys = vec![Keycode::LShift, Keycode::A];
    }),
    ("hotkeys", WINDOW, |app| app.hotkey_window_open = true),
    ("waiting-for-key", WINDOW, |app| {
        app.hotkey_window_open = true;
        app.wait_for_key(InteractionMode::SettingHotkey(Hotkey::Autoclick));
    }),
    ("key-taken", WINDOW, |app| {
        app.hotkey_window_open = true;
        app.wait_for_key(InteractionMode::SettingHotkey(Hotkey::Autoclick));
        app.refused_key = Some(Keycode::F7);
    }),
    ("click-key-taken", WINDOW, |app| {
        app.click_btn = ClickButton::Key(Key::Space);
        app.wait_for_key(InteractionMode::SettingClickKey);
        app.refused_key = Some(Keycode::F7);
    }),
    ("options", WINDOW, |app| app.options_window_open = true),
    ("options-two-gpus", WINDOW, |app| {
        app.options_window_open = true;
        app.has_gpu_choice = true;
    }),
    ("options-reset", WINDOW, |app| {
        app.options_window_open = true;
        app.confirming_reset = true;
    }),
    ("setting-coords", COORDS_BAR, |app| {
        app.set_click_coord((-1280, 1040));
        app.mode = InteractionMode::SettingCoord;
    }),
    ("running", WINDOW, |app| {
        app.click_forever = false;
        app.click_amount_str = "50".to_owned();
        app.status.activity = Activity::Running;
        app.status.clicks = 12;
    }),
    ("last-run", WINDOW, |app| {
        app.click_forever = false;
        app.click_amount_str = "5000".to_owned();
        app.status.clicks = 5000;
    }),
    ("large-numbers", WINDOW, |app| {
        for field in [&mut app.min_str, &mut app.sec_str, &mut app.hold_str] {
            *field = "1500".to_owned();
        }
        app.ms_str = "99999".to_owned();
        app.click_forever = false;
        app.click_amount_str = "9999999".to_owned();
        app.status.activity = Activity::Running;
        app.status.clicks = 1_234_567;
    }),
    ("timed-hold", WINDOW, |app| {
        app.click_type = ClickType::Hold;
        app.status.activity = Activity::Running;
        app.status.hold_ends_at = Some(app.status.starts_at + app.parsed_hold());
    }),
    ("start-delay", WINDOW, |app| {
        app.settings.start_delay_str = "5".to_owned();
        app.status.activity = Activity::Running;
        app.status.starts_at += app.parsed_start_delay();
    }),
    ("waiting-for-mouse", WINDOW, |app| {
        app.status.activity = Activity::Running;
        app.status.waits_for_leave = true;
    }),
    ("holding", WINDOW, |app| {
        app.status.activity = Activity::Holding;
    }),
];

#[test]
#[ignore = "writes images, see the header"]
fn take_screenshots() {
    let folder = env::var("SCREENSHOT_DIR").expect("set SCREENSHOT_DIR to an existing folder");
    for (name, size, prepare) in SCREENS {
        let path = Path::new(&folder).join(format!("{name}.png"));
        draw(size, prepare).save(&path).unwrap();
        println!("{}", path.display());
    }
}

/// Start the app, prepare it, and draw its window.
fn draw(size: (f32, f32), prepare: fn(&mut RustyAutoClickerApp)) -> image::RgbaImage {
    let gpu = gpu();
    let ctx = egui::Context::default();
    ctx.set_visuals(egui::Visuals::dark());
    // Never dropped: that calls `release_pressed`, which tests must not do
    let mut app = ManuallyDrop::new(RustyAutoClickerApp::new(&CreationContext::_new_kittest(
        ctx.clone(),
    )));
    app.status.mouse.coords = (640, 400);
    prepare(&mut app);

    let mut frame = eframe::Frame::_new_kittest();
    let mut shapes = Vec::new();
    for pass in 0..PASSES {
        let mut input = egui::RawInput {
            time: Some(f64::from(pass) * 0.1),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
            ..Default::default()
        };
        let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = Some(SCALE);

        let mut output = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
        let mut renderer = gpu.renderer.write();
        for (id, images) in output.textures_delta.set.drain() {
            for image in images {
                renderer.update_texture(&gpu.device, &gpu.queue, id, &image);
            }
        }
        output.textures_delta.clear();
        shapes = output.shapes;
    }
    render(&gpu, &ctx, shapes, size)
}

/// Access to the graphics card, or to a software replacement, with no window.
fn gpu() -> RenderState {
    let setup = WgpuSetup::CreateNew(WgpuSetupCreateNew::without_display_handle());
    let instance = wait_for(setup.new_instance());
    let config = WgpuConfiguration {
        wgpu_setup: setup,
        ..Default::default()
    };
    let state = RenderState::create(&config, &instance, None, RendererOptions::PREDICTABLE);
    wait_for(state).expect("no usable graphics")
}

fn render(
    gpu: &RenderState,
    ctx: &egui::Context,
    shapes: Vec<ClippedShape>,
    size: (f32, f32),
) -> image::RgbaImage {
    let (width, height) = ((size.0 * SCALE) as u32, (size.1 * SCALE) as u32);
    let screen = ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point: SCALE,
    };
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());

    let jobs = ctx.tessellate(shapes, SCALE);
    let mut renderer = gpu.renderer.write();
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let uploads = renderer.update_buffers(&gpu.device, &gpu.queue, &mut encoder, &jobs, &screen);

    // What `clear_color` gives the real window
    let [r, g, b, a] = ctx
        .global_style()
        .visuals
        .panel_fill
        .to_normalized_gamma_f32();
    let background = wgpu::Color {
        r: r.into(),
        g: g.into(),
        b: b.into(),
        a: a.into(),
    };
    let mut pass = encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(background),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            ..Default::default()
        })
        .forget_lifetime();
    renderer.render(&mut pass, &jobs, &screen);
    drop(pass);

    // Rows are padded in the buffer, and the padding is left out of the image
    let row = width * 4;
    let padded_row = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded_row * height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: None,
            },
        },
        extent,
    );
    gpu.queue
        .submit(uploads.into_iter().chain([encoder.finish()]));

    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |result| result.unwrap());
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(10)),
        })
        .unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let pixels = data
        .chunks_exact(padded_row as usize)
        .flat_map(|padded| padded[..row as usize].iter().copied())
        .collect();
    image::RgbaImage::from_raw(width, height, pixels).unwrap()
}

/// Run a future to its end on this thread.
fn wait_for<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = task::Context::from_waker(task::Waker::noop());
    loop {
        if let task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        thread::yield_now();
    }
}
