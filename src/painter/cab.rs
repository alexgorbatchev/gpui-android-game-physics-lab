//! A truck's controls over the scene: the steering wheel, the pedals, the gears and the view.

use std::f32::consts::PI;

use bevy::math::Vec2;
use gpui::{
    App, BorderStyle, Bounds, FontWeight, Hsla, Pixels, Point, TextAlign, TextRun, Window, fill,
    font, point, px, quad, rgb, rgba, size,
};

use super::{Batch, Painter};
use crate::games::parking::{Cab, GEARS, Gear, HUB, RIM, Spot};

const DARK: u32 = 0x0b_10_18_a8;
const EDGE: u32 = 0xff_ff_ff_70;
const MARK: u32 = 0xff_c8_3c;
const GO: u32 = 0x4f_d1_7f_c0;
const STOP: u32 = 0xff_5c_4c_c8;
/// How wide the rim is, and how far from the top its gauge goes to either side.
const THICK: f32 = 15.0;
const SWEEP: f32 = 1.15;

impl Painter<'_> {
    pub fn cab(&self, cab: &Cab, window: &mut Window, cx: &mut App) {
        self.wheel(cab, window);
        let places = &cab.places;
        self.pedal(places.throttle, cab.throttle, GO, "GO", window, cx);
        self.pedal(places.brake, cab.brake, STOP, "BRAKE", window, cx);
        for ((gear, name), spot) in GEARS.into_iter().zip(places.gears) {
            let on = gear == cab.gear;
            let wanted = cab.wanted == Some(gear);
            let (back, text) = match () {
                () if on && gear == Gear::Back => (rgb(0xf2_f4_f6), rgb(0xc4_2a_1e)),
                () if on => (rgb(0xf2_f4_f6), rgb(0x10_16_1e)),
                () if wanted => (rgb(MARK), rgb(0x10_16_1e)),
                () => (rgba(DARK), rgb(0xe6_ea_ee)),
            };
            self.plate(spot, 9.0, back, window);
            self.label(name, 17.0, spot.middle(), text, window, cx);
        }
        self.plate(places.view, 9.0, rgba(DARK), window);
        let middle = places.view.middle();
        let faint = rgba(0xff_ff_ff_a0);
        self.label("VIEW", 9.0, middle - Vec2::Y * 10.0, faint, window, cx);
        let white = rgb(0xff_ff_ff);
        self.label(cab.view, 13.0, middle + Vec2::Y * 6.0, white, window, cx);
        // Without an edge, for it is no button.
        let speed = places.speed;
        let spot = Bounds::new(self.on(speed.at), size(px(speed.size.x), px(speed.size.y)));
        window.paint_quad(fill(spot, rgba(DARK)).corner_radii(px(9.0)));
        let middle = places.speed.middle();
        let text = format!("{:.1}", cab.speed.abs());
        self.label("KM/H", 9.0, middle + Vec2::Y * 11.0, faint, window, cx);
        self.label(&text, 16.0, middle - Vec2::Y * 5.0, white, window, cx);
    }

    fn on(&self, at: Vec2) -> Point<Pixels> {
        self.bounds.origin + point(px(at.x), px(at.y))
    }

    fn plate(&self, spot: Spot, corner: f32, color: gpui::Rgba, window: &mut Window) {
        window.paint_quad(quad(
            Bounds::new(self.on(spot.at), size(px(spot.size.x), px(spot.size.y))),
            px(corner),
            color,
            px(1.0),
            rgba(EDGE),
            BorderStyle::Solid,
        ));
    }

    fn label(
        &self,
        text: &str,
        high: f32,
        middle: Vec2,
        color: gpui::Rgba,
        window: &mut Window,
        cx: &mut App,
    ) {
        use std::cell::RefCell;
        type Key = (String, u32, [u32; 4], gpui::SharedString);
        thread_local! {
            static LINES: RefCell<Vec<(Key, gpui::ShapedLine)>> = const { RefCell::new(Vec::new()) };
        }
        let family = window.text_style().font_family;
        let color_bits = [
            color.r.to_bits(),
            color.g.to_bits(),
            color.b.to_bits(),
            color.a.to_bits(),
        ];
        let high_bits = high.to_bits();
        let tall = high * 1.3;
        LINES.with(|cache| {
            let mut cache = cache.borrow_mut();
            let pos = cache.iter().position(|((t, h, c, f), _)| {
                t == text && *h == high_bits && *c == color_bits && *f == family
            });
            let idx = match pos {
                Some(idx) => idx,
                None => {
                    if cache.len() >= 32 {
                        cache.remove(0);
                    }
                    let mut face = font("IBM Plex Sans");
                    face.family = family.clone();
                    face.weight = FontWeight::SEMIBOLD;
                    let run = TextRun {
                        len: text.len(),
                        font: face,
                        color: Hsla::from(color),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let system = window.text_system().clone();
                    let line = system.shape_line(text.to_string().into(), px(high), &[run], None);
                    cache.push(((text.to_string(), high_bits, color_bits, family), line));
                    cache.len() - 1
                }
            };
            let line = &cache[idx].1;
            let corner = self.on(middle) - point(line.width / 2.0, px(tall / 2.0));
            // Without its glyphs a label is only missing.
            let _ = line.paint(corner, px(tall), TextAlign::Left, None, window, cx);
        });
    }

    fn pedal(
        &self,
        spot: Spot,
        push: f32,
        color: u32,
        name: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.plate(spot, 13.0, rgba(DARK), window);
        if push > 0.0 {
            let inner = spot.size - 6.0;
            let high = (inner.y * push).max(20.0);
            let corner = spot.at + Vec2::new(3.0, 3.0 + inner.y - high);
            let filled = Bounds::new(self.on(corner), size(px(inner.x), px(high)));
            window.paint_quad(fill(filled, rgba(color)).corner_radii(px(10.0)));
        }
        // Treads, which leave room for the name.
        for k in 0..4 {
            let at = spot.at + Vec2::new(14.0, 16.0 + k as f32 * 21.0);
            let bar = Bounds::new(self.on(at), size(px(spot.size.x - 28.0), px(5.0)));
            window.paint_quad(fill(bar, rgba(0xff_ff_ff_48)).corner_radii(px(2.5)));
        }
        let at = Vec2::new(spot.middle().x, spot.at.y + spot.size.y - 21.0);
        self.label(name, 13.0, at, rgb(0xff_ff_ff), window, cx);
    }

    fn wheel(&self, cab: &Cab, window: &mut Window) {
        let hub = cab.places.wheel;
        let at = |angle: f32, far: f32| {
            // From the top, clockwise.
            let (sin, cos) = angle.sin_cos();
            self.on(hub + Vec2::new(sin, -cos) * far)
        };
        let ring = |far: f32, wide: f32, color: u32, window: &mut Window| {
            window.paint_quad(quad(
                Bounds::new(self.on(hub - far), size(px(far * 2.0), px(far * 2.0))),
                px(far),
                rgba(0),
                px(wide),
                rgba(color),
                BorderStyle::Solid,
            ));
        };
        self.dot(self.on(hub), RIM - THICK, rgba(0x0b_10_18_60), window);
        ring(RIM, THICK, 0x2e_36_42_f0, window);
        ring(RIM, 1.5, 0xff_ff_ff_80, window);
        ring(RIM - THICK + 1.5, 1.5, 0xff_ff_ff_50, window);
        let turned = -cab.turned;
        let mut spokes = Batch(None);
        for (way, wide) in [(-1.75_f32, 15.0), (1.75, 15.0), (PI, 17.0)] {
            spokes.line(
                at(turned + way, HUB - 3.0),
                at(turned + way, RIM - THICK + 1.0),
                wide,
            );
        }
        spokes.paint(rgba(0x2e_36_42_f0), window);
        self.dot(self.on(hub), HUB + 3.0, rgb(0x23_29_33), window);
        self.dot(self.on(hub), HUB - 3.0, rgb(0x39_42_4f), window);
        // A mark on the rim shows how it is turned, a bow on it how the front wheels are.
        let mut marks = Batch(None);
        let (from, to) = (turned - 0.09, turned + 0.09);
        marks.convex(&[
            at(from, RIM - THICK + 1.0),
            at(from, RIM - 1.0),
            at(to, RIM - 1.0),
            at(to, RIM - THICK + 1.0),
        ]);
        let end = -cab.lock * SWEEP;
        let steps = (end.abs() / 0.1).ceil().max(1.0) as usize;
        for k in 0..steps {
            let angle = |k: usize| end * k as f32 / steps as f32;
            let (a, b) = (angle(k), angle(k + 1));
            marks.convex(&[
                at(a, RIM + 4.0),
                at(a, RIM + 8.0),
                at(b, RIM + 8.0),
                at(b, RIM + 4.0),
            ]);
        }
        marks.paint(rgb(MARK), window);
        let mut ends = Batch(None);
        for side in [-1.0, 0.0, 1.0] {
            ends.line(
                at(side * SWEEP, RIM + 3.0),
                at(side * SWEEP, RIM + 9.0),
                2.0,
            );
        }
        ends.paint(rgba(0xff_ff_ff_c0), window);
    }
}
