//! The SDL window: the panel as a 466 x 466 window, the mouse as the finger. Needs the SDL2
//! development files (`sudo apt install libsdl2-dev` in WSL, where WSLg shows the window).
//!
//! Keys: `F` cycles the speed of time (1x, 60x, 3600x), `Esc` quits.
use murlocgotchi_hw_drivers::cst9217::Point;
use murlocgotchi_hw_drivers::gesture::GestureDetector;
use murlocgotchi_sim::Sim;
use murlocgotchi_ui::fb::{H, W};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;
use sdl2::pixels::PixelFormatEnum;
use std::time::Duration;

const FRAME_MS: u64 = 33;

pub fn run(mut sim: Sim) {
    let sdl = sdl2::init().expect("SDL could not start");
    let video = sdl.video().expect("no video");
    let window = video.window("MurlocGotchi simulator", W as u32, H as u32).position_centered().build().expect("no window");
    let mut canvas = window.into_canvas().build().expect("no canvas");
    let creator = canvas.texture_creator();
    let mut texture = creator.create_texture_streaming(PixelFormatEnum::RGB24, W as u32, H as u32).expect("no texture");
    let mut pump = sdl.event_pump().expect("no events");

    let mut detector = GestureDetector::new();
    let mut touching = false;
    let mut speed = 1u64;

    'main: loop {
        for event in pump.poll_iter() {
            let point = |x: i32, y: i32| Some(Point { x: x.clamp(0, W as i32 - 1) as u16, y: y.clamp(0, H as i32 - 1) as u16 });
            match event {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => break 'main,
                Event::KeyDown { keycode: Some(Keycode::F), .. } => {
                    speed = match speed {
                        1 => 60,
                        60 => 3600,
                        _ => 1,
                    };
                    println!("time runs {speed}x");
                }
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => {
                    touching = true;
                    detector.update(point(x, y));
                }
                Event::MouseMotion { x, y, .. } if touching => {
                    detector.update(point(x, y));
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } if touching => {
                    touching = false;
                    if let Some(g) = detector.update(None) {
                        sim.gesture(g);
                    }
                }
                _ => {}
            }
        }
        sim.wait_ms(FRAME_MS * speed);
        let rgb = sim.render().to_rgb();
        texture.update(None, &rgb, W * 3).expect("texture update");
        canvas.copy(&texture, None, None).expect("copy");
        canvas.present();
        std::thread::sleep(Duration::from_millis(FRAME_MS));
    }
}
