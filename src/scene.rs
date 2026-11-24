//! Draws the game: the road with its frog and cars, the rope bridge over the
//! river, and the block puzzle board. Everything is painted with egui shapes
//! in the game's own world units (`game::W` x `game::H`), scaled to fit the
//! space the window gives it. The colours are the game's picture, the same
//! in light and dark mode.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use crate::blocks::{self, SHAPES};
use crate::game::{self, BlockGame, Bridge, BridgePhase, Car, H, Particle, PlankItem, W};
use crate::theme;

const POND: Color32 = Color32::from_rgb(0x2B, 0x7F, 0xC4);
const LILY: Color32 = Color32::from_rgb(0x58, 0xB3, 0x68);
const ROAD: Color32 = Color32::from_rgb(0x47, 0x4B, 0x55);
const KERB: Color32 = Color32::from_rgb(0xD9, 0xD2, 0xC0);
const GRASS: Color32 = Color32::from_rgb(0x3F, 0x9B, 0x4F);
const TUFT: Color32 = Color32::from_rgb(0x2F, 0x7D, 0x3D);
const FROG_DARK: Color32 = Color32::from_rgb(0x2E, 0x8B, 0x3D);
const FROG: Color32 = Color32::from_rgb(0x4F, 0xC1, 0x5F);
const FROG_BELLY: Color32 = Color32::from_rgb(0xC9, 0xF2, 0xB0);
const FROG_MOUTH: Color32 = Color32::from_rgb(0x1F, 0x6B, 0x2C);
const INK: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
const TYRE: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1C);
const GLASS: Color32 = Color32::from_rgb(0xBF, 0xE6, 0xFF);
const LAMP: Color32 = Color32::from_rgb(0xFF, 0xF6, 0xB0);
const DANGER: Color32 = Color32::from_rgb(0xD7, 0x26, 0x3D);
const WOOD: Color32 = Color32::from_rgb(0xC0, 0x8A, 0x4F);
const WOOD_EDGE: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x2B);
const WOOD_BROKEN: Color32 = Color32::from_rgb(0x9B, 0x6B, 0x3C);
const ROPE: Color32 = Color32::from_rgb(0x6B, 0x4A, 0x2A);
const POST: Color32 = Color32::from_rgb(0x5A, 0x3D, 0x22);
const PLANK_INK: Color32 = Color32::from_rgb(0x2B, 0x1A, 0x0A);
const PLANK_GOOD: Color32 = Color32::from_rgb(0x17, 0x68, 0x3A);
const PLANK_BAD: Color32 = Color32::from_rgb(0x8A, 0x1C, 0x1C);
const PLANK_BROKEN: Color32 = Color32::from_rgb(0xC1, 0x12, 0x1F);
const PAPER: Color32 = Color32::from_rgb(0xFF, 0xFD, 0xF4);
const BOARD_BG: Color32 = Color32::from_rgb(0x1B, 0x2A, 0x22);
const BOARD_FRAME: Color32 = Color32::from_rgb(0x12, 0x1E, 0x18);
const BOARD_CELL: Color32 = Color32::from_rgb(0x25, 0x38, 0x2E);
const BLOCK_INK: Color32 = Color32::from_rgb(0x1B, 0x2A, 0x22);

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Maps world units onto the screen.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub rect: Rect,
    scale: f32,
}

impl View {
    /// The largest stage of the world's shape that fits in `space`, centred.
    pub fn fit(space: Rect) -> Self {
        let scale = (space.width() / W).min(space.height() / H).max(0.01);
        let rect = Rect::from_center_size(space.center(), vec2(W * scale, H * scale));
        Self { rect, scale }
    }

    /// Fills all of `space`, cropping the sides and keeping world `x` in
    /// the middle: for the start page's picture.
    pub fn cover(space: Rect, x: f32) -> Self {
        let scale = (space.width() / W).max(space.height() / H).max(0.01);
        let size = vec2(W * scale, H * scale);
        let left = (space.center().x - x * scale).clamp(space.right() - size.x, space.left());
        let top = space.center().y - size.y / 2.0;
        Self { rect: Rect::from_min_size(pos2(left, top), size), scale }
    }

    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y) * self.scale
    }

    pub fn s(&self, v: f32) -> f32 {
        v * self.scale
    }

    pub fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.p(x, y), vec2(w, h) * self.scale)
    }


}

fn ellipse(c: Pos2, rx: f32, ry: f32, rot: f32, fill: Color32) -> Shape {
    let (s, co) = rot.sin_cos();
    let points = (0..28)
        .map(|i| {
            let a = i as f32 / 28.0 * std::f32::consts::TAU;
            let (x, y) = (a.cos() * rx, a.sin() * ry);
            c + vec2(x * co - y * s, x * s + y * co)
        })
        .collect();
    Shape::convex_polygon(points, fill, Stroke::NONE)
}

fn arc(c: Pos2, r: f32, from: f32, to: f32, stroke: Stroke) -> Shape {
    let points = (0..=16).map(|i| {
        let a = from + (to - from) * i as f32 / 16.0;
        c + vec2(a.cos(), a.sin()) * r
    });
    Shape::line(points.collect(), stroke)
}

fn tuft(painter: &egui::Painter, v: &View, x: f32, y: f32) {
    let points = vec![v.p(x - 5.0, y), v.p(x, y - 9.0), v.p(x + 5.0, y)];
    painter.add(Shape::line(points, Stroke::new(v.s(2.0), TUFT)));
}

/// Text laid out to fit `max_w` (shrinking if it must), centred on `at`.
fn fitted_text(painter: &egui::Painter, at: Pos2, text: &str, size: f32, max_w: f32, color: Color32) {
    let mut font = FontId::new(size, theme::semibold());
    let mut galley = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    if galley.size().x > max_w && galley.size().x > 0.0 {
        font.size = size * max_w / galley.size().x;
        galley = painter.layout_no_wrap(text.to_owned(), font, color);
    }
    painter.galley(at - galley.size() / 2.0, galley, color);
}

pub fn particles(painter: &egui::Painter, v: &View, list: &[Particle]) {
    for p in list {
        let alpha = (p.life * 2.0).min(1.0);
        let c = rgb(p.colour).gamma_multiply(alpha);
        painter.rect_filled(v.r(p.x - 4.0, p.y - 4.0, 8.0, 8.0), 1, c);
    }
}

// ------------------------------------------------------------------- road

fn road_world(painter: &egui::Painter, v: &View) {
    let row_h = game::ROW_H;
    // Far bank: a pond with a lily pad to aim for.
    painter.rect_filled(v.r(0.0, 0.0, W, row_h), 0, POND);
    let wave = Stroke::new(v.s(2.0), Color32::from_white_alpha(90));
    for i in 0..9 {
        let x = 50.0 + i as f32 * 115.0;
        let y = 22.0 + ((i * 37) % 40) as f32;
        painter.add(arc(v.p(x, y), v.s(14.0), 0.15 * std::f32::consts::PI, 0.85 * std::f32::consts::PI, wave));
    }
    let goal = v.p(game::FROG_X, game::row_y(game::GOAL_ROW));
    painter.add(ellipse(goal, v.s(38.0), v.s(30.0), 0.0, LILY));
    painter.add(Shape::convex_polygon(
        vec![goal, goal + vec2(v.s(40.0), v.s(-6.0)), goal + vec2(v.s(40.0), v.s(8.0))],
        POND,
        Stroke::NONE,
    ));

    // The road, with dashed lane lines.
    painter.rect_filled(v.r(0.0, row_h, W, row_h * game::LANES as f32), 0, ROAD);
    let dash = Stroke::new(v.s(3.0), Color32::from_white_alpha(140));
    for i in 1..game::LANES {
        let y = row_h * (1 + i) as f32;
        painter.extend(Shape::dashed_line(&[v.p(0.0, y), v.p(W, y)], dash, v.s(26.0), v.s(22.0)));
    }
    painter.rect_filled(v.r(0.0, row_h - 4.0, W, 8.0), 0, KERB);
    painter.rect_filled(v.r(0.0, row_h * (game::LANES + 1) as f32 - 4.0, W, 8.0), 0, KERB);

    // Near bank: grass.
    let top = row_h * (game::LANES + 1) as f32 + 4.0;
    painter.rect_filled(v.r(0.0, top, W, H - top), 0, GRASS);
    for i in 0..19 {
        let x = 20.0 + i as f32 * 51.0;
        let y = H - 14.0 - ((i * 29) % 40) as f32;
        tuft(painter, v, x, y);
    }
}

pub fn car(painter: &egui::Painter, v: &View, car: &Car) {
    let y = game::row_y(car.row);
    let h = game::ROW_H * 0.56;
    let d = car.dir;
    // Positions along the car, front positive, flipped for leftward traffic.
    let at = |along: f32, across: f32| v.p(car.x + along * d, y + across);
    let rect = |a0: f32, a1: f32, c0: f32, c1: f32| Rect::from_two_pos(at(a0, c0), at(a1, c1));
    for wx in [-car.w * 0.3, car.w * 0.3] {
        painter.rect_filled(rect(wx - 11.0, wx + 11.0, -h / 2.0 - 4.0, -h / 2.0 + 4.0), v.s(2.0), TYRE);
        painter.rect_filled(rect(wx - 11.0, wx + 11.0, h / 2.0 - 4.0, h / 2.0 + 4.0), v.s(2.0), TYRE);
    }
    painter.rect_filled(rect(-car.w / 2.0, car.w / 2.0, -h / 2.0, h / 2.0), v.s(12.0), rgb(car.colour));
    if car.truck {
        painter.rect_filled(
            rect(-car.w / 2.0 + 8.0, -car.w / 2.0 + 8.0 + car.w * 0.6, -h / 2.0 + 6.0, h / 2.0 - 6.0),
            v.s(3.0),
            Color32::from_white_alpha(70),
        );
    }
    painter.rect_filled(rect(car.w / 2.0 - 38.0, car.w / 2.0 - 22.0, -h / 2.0 + 6.0, h / 2.0 - 6.0), v.s(4.0), GLASS);
    painter.rect_filled(rect(car.w / 2.0 - 5.0, car.w / 2.0, -h / 2.0 + 5.0, -h / 2.0 + 13.0), 0, LAMP);
    painter.rect_filled(rect(car.w / 2.0 - 5.0, car.w / 2.0, h / 2.0 - 13.0, h / 2.0 - 5.0), 0, LAMP);
}

/// The frog at (x, y): `lift` 0..1 while hopping, `flat` after a splat,
/// `sink` 0..1 while going under the water.
pub fn frog(painter: &egui::Painter, v: &View, x: f32, y: f32, lift: f32, flat: bool) {
    let (sx, sy) = if flat { (1.35, 0.45) } else { (1.0 + lift * 0.3, 1.0 + lift * 0.3) };
    let at = |dx: f32, dy: f32| v.p(x + dx * sx, y + dy * sy);
    let k = v.s(1.0);
    for side in [-1.0f32, 1.0] {
        painter.add(ellipse(at(side * 21.0, 13.0), 10.0 * sx * k, 7.0 * sy * k, side * 0.5, FROG_DARK));
        painter.add(ellipse(at(side * 19.0, -8.0), 7.0 * sx * k, 5.0 * sy * k, -side * 0.5, FROG_DARK));
    }
    painter.add(ellipse(at(0.0, 0.0), 22.0 * sx * k, 20.0 * sy * k, 0.0, FROG));
    painter.add(ellipse(at(0.0, 6.0), 13.0 * sx * k, 10.0 * sy * k, 0.0, FROG_BELLY));
    for side in [-1.0f32, 1.0] {
        painter.add(ellipse(at(side * 11.0, -16.0), 9.0 * sx * k, 9.0 * sy * k, 0.0, FROG));
        painter.add(ellipse(at(side * 11.0, -17.0), 6.0 * sx * k, 6.0 * sy * k, 0.0, Color32::WHITE));
        if flat {
            let s = Stroke::new(v.s(2.0), INK);
            painter.line_segment([at(side * 11.0 - 3.0, -20.0), at(side * 11.0 + 3.0, -14.0)], s);
            painter.line_segment([at(side * 11.0 + 3.0, -20.0), at(side * 11.0 - 3.0, -14.0)], s);
        } else {
            painter.add(ellipse(at(side * 11.0, -18.0), 2.8 * sx * k, 2.8 * sy * k, 0.0, INK));
        }
    }
    let mouth: Vec<Pos2> = (0..=10)
        .map(|i| {
            let (from, to, cy) = if flat { (1.15f32, 1.85f32, 4.0) } else { (0.15f32, 0.85f32, -6.0) };
            let a = std::f32::consts::PI * (from + (to - from) * i as f32 / 10.0);
            at(a.cos() * 8.0, cy + a.sin() * 8.0)
        })
        .collect();
    painter.add(Shape::line(mouth, Stroke::new(v.s(2.0), FROG_MOUTH)));
}

/// The road game, or the start page's traffic when `road` is `None`.
pub fn road(painter: &egui::Painter, v: &View, road: Option<&game::Road>, cars: &[Car], bits: &[Particle], time: f64) {
    let painter = painter.with_clip_rect(v.rect);
    road_world(&painter, v);
    let (fy, lift, flat) = match road {
        Some(r) => (r.frog.y, r.frog.hop.map(|h| (std::f32::consts::PI * h.t.min(1.0)).sin()).unwrap_or(0.0), r.frog.flat),
        None => (game::row_y(0), 0.0, false),
    };
    if flat {
        frog(&painter, v, game::FROG_X, fy, 0.0, true);
    }
    for c in cars {
        car(&painter, v, c);
    }
    if !flat {
        frog(&painter, v, game::FROG_X, fy, lift, false);
    }
    // Danger: the car is close.
    if let Some(r) = road
        && r.phase == game::RoadPhase::Playing
        && let Some(threat) = r.threat()
        && threat.t / threat.limit > 0.65
        && (time / 0.15) as i64 % 2 == 1
    {
        painter.text(v.p(game::FROG_X, fy - 46.0), Align2::CENTER_CENTER, "!", FontId::new(v.s(34.0), theme::semibold()), DANGER);
    }
    particles(&painter, v, bits);
}

// ----------------------------------------------------------------- bridge

fn plank_board(painter: &egui::Painter, v: &View, rect: Rect, color: Color32) {
    let edge = rect.translate(vec2(0.0, v.s(3.0)));
    painter.rect_filled(edge, v.s(7.0), WOOD_EDGE);
    painter.rect_filled(Rect::from_min_max(rect.min, rect.max - vec2(0.0, v.s(2.0))), v.s(7.0), color);
    let grain = Stroke::new(v.s(1.5), Color32::from_rgba_unmultiplied(90, 55, 20, 70));
    for f in [0.32, 0.68] {
        let y = rect.top() + rect.height() * f;
        painter.line_segment([pos2(rect.left() + v.s(10.0), y), pos2(rect.right() - v.s(10.0), y)], grain);
    }
}

fn plank_item(painter: &egui::Painter, v: &View, item: &PlankItem, at: Pos2, h: f32, color: Color32, outlined: bool) {
    match item {
        PlankItem::Colour(c) => {
            let r = v.s((h * 0.36).min(20.0));
            painter.circle_filled(at, r, rgb(*c));
            painter.circle_stroke(at, r, Stroke::new(v.s(3.0), PAPER.gamma_multiply(0.9)));
        }
        PlankItem::Text(t) if !t.is_empty() => {
            let size = v.s((h * 0.62).min(34.0));
            if outlined {
                let font = FontId::new(size, theme::semibold());
                let galley = painter.layout_no_wrap(t.clone(), font, color);
                let bg = Rect::from_center_size(at, galley.size() + vec2(v.s(14.0), v.s(2.0)));
                painter.rect_filled(bg, v.s(8.0), PAPER.gamma_multiply(0.92));
            }
            fitted_text(painter, at, t, size, v.s(game::PLANK_W - 96.0), color);
        }
        PlankItem::Text(_) => {}
    }
}

pub fn bridge(painter: &egui::Painter, v: &View, b: &Bridge, bits: &[Particle]) {
    let painter = painter.with_clip_rect(v.rect);
    let painter = &painter;
    painter.rect_filled(v.rect, 0, POND);
    let wave = Stroke::new(v.s(2.0), Color32::from_white_alpha(80));
    for i in 0..14 {
        let x = ((i as f32 * 137.0 + b.time * 14.0) % (W + 60.0)) - 30.0;
        let y = game::BANK + 30.0 + ((i * 71) as f32 % (H - 2.0 * game::BANK - 60.0));
        painter.add(arc(v.p(x, y), v.s(13.0), 0.15 * std::f32::consts::PI, 0.85 * std::f32::consts::PI, wave));
    }
    let bank = game::BANK;
    painter.rect_filled(v.r(0.0, 0.0, W, bank), 0, GRASS);
    painter.rect_filled(v.r(0.0, H - bank, W, bank), 0, GRASS);
    painter.rect_filled(v.r(0.0, bank - 5.0, W, 8.0), 0, KERB);
    painter.rect_filled(v.r(0.0, H - bank - 3.0, W, 8.0), 0, KERB);
    for i in 0..16 {
        let x = 22.0 + i as f32 * (W / 16.0);
        tuft(painter, v, x, bank - 24.0 - ((i * 29) % 30) as f32);
        tuft(painter, v, x, H - 18.0 - ((i * 37) % 34) as f32);
    }
    // Ropes and posts.
    for side in [-1.0f32, 1.0] {
        let x = game::BRIDGE_CX + side * (game::PLANK_W / 2.0 + 9.0);
        painter.line_segment([v.p(x, bank - 16.0), v.p(x, H - bank + 16.0)], Stroke::new(v.s(5.0), ROPE));
        for y in [bank - 24.0, H - bank + 8.0] {
            painter.rect_filled(v.r(x - 7.0, y, 14.0, 18.0), v.s(2.0), POST);
        }
    }
    let left = game::BRIDGE_CX - game::PLANK_W / 2.0;
    let text_x = game::BRIDGE_CX + 22.0;
    for p in &b.planks {
        let breakage = if p.broken { 1.0 - b.fix } else { 0.0 };
        let mid = p.y + p.h / 2.0;
        if breakage > 0.0 {
            // Two halves hinged at the ropes, sagging towards the water.
            let half = game::PLANK_W / 2.0 - 5.0 * breakage;
            for side in [-1.0f32, 1.0] {
                let hinge = (game::BRIDGE_CX + side * game::PLANK_W / 2.0, mid);
                let angle = side * -0.2 * breakage;
                let (s, c) = angle.sin_cos();
                let corner = |dx: f32, dy: f32| v.p(hinge.0 + dx * c - dy * s, hinge.1 + dx * s + dy * c);
                let (x0, x1) = if side > 0.0 { (-half, 0.0) } else { (0.0, half) };
                let quad = vec![corner(x0, -p.h / 2.0), corner(x1, -p.h / 2.0), corner(x1, p.h / 2.0), corner(x0, p.h / 2.0)];
                painter.add(Shape::convex_polygon(quad.clone(), WOOD_BROKEN, Stroke::new(v.s(2.0), WOOD_EDGE)));
            }
            plank_item(painter, v, &p.item, v.p(text_x, mid + 8.0 * breakage), p.h, PLANK_BROKEN, true);
        } else {
            plank_board(painter, v, v.r(left, p.y, game::PLANK_W, p.h), WOOD);
            let color = if p.broken {
                if b.revealed { PLANK_BAD } else { PLANK_GOOD }
            } else {
                PLANK_INK
            };
            plank_item(painter, v, &p.item, v.p(text_x, mid + 1.0), p.h, color, false);
        }
    }
    for &(x, y, t) in &b.ripples {
        let points: Vec<Pos2> = (0..=32)
            .map(|i| {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                v.p(x + a.cos() * (14.0 + t * 46.0), y + a.sin() * (6.0 + t * 18.0))
            })
            .collect();
        painter.add(Shape::line(points, Stroke::new(v.s(3.0), Color32::from_white_alpha((200.0 * (1.0 - t)) as u8))));
    }
    if b.phase == BridgePhase::Fall {
        // Sinks out of sight in the first third of a second.
        let sink = (b.fall / 0.35).min(1.0);
        if sink < 1.0 {
            frog(painter, v, b.frog.0, b.frog.1 + sink * 14.0, -0.3 * sink, false);
        }
    } else {
        let lift = b.hop.map(|h| (std::f32::consts::PI * h.t.min(1.0)).sin()).unwrap_or(0.0);
        frog(painter, v, b.frog.0, b.frog.1, lift, false);
    }
    particles(painter, v, bits);
}

// ----------------------------------------------------------------- blocks

fn block(painter: &egui::Painter, v: &View, x: f32, y: f32, size: f32, color: Color32) {
    let pad = (size * 0.06).max(1.0);
    painter.rect_filled(v.r(x + pad, y + pad, size - 2.0 * pad, size - 2.0 * pad), v.s(size * 0.18), color);
    // A lighter top edge so blocks look like blocks.
    painter.rect_filled(
        v.r(x + pad * 2.0, y + pad * 2.0, size - 4.0 * pad, size * 0.22),
        v.s(size * 0.1),
        Color32::from_white_alpha(70),
    );
}

fn shape_at(painter: &egui::Painter, v: &View, shape: usize, x: f32, y: f32, size: f32, alpha: f32) {
    let s = &SHAPES[shape];
    let color = rgb(s.colour).gamma_multiply(alpha);
    for &(r, c) in s.cells {
        block(painter, v, x + c as f32 * size, y + r as f32 * size, size, color);
    }
}

/// The board, the tray and a block in flight. The swap button is a real
/// button that the app puts over `swap_rect`.
pub fn blocks_scene(painter: &egui::Painter, v: &View, b: &BlockGame, bits: &[Particle]) {
    let painter = painter.with_clip_rect(v.rect);
    let painter = &painter;
    painter.rect_filled(v.rect, v.s(6.0), BOARD_BG);
    let n = blocks::SIZE as f32;
    painter.rect_filled(
        v.r(game::BOARD_X - 8.0, game::BOARD_Y - 8.0, game::CELL * n + 16.0, game::CELL * n + 16.0),
        v.s(14.0),
        BOARD_FRAME,
    );
    for (y, row) in b.board.iter().enumerate() {
        for (x, cell) in row.iter().enumerate() {
            let (px, py) = (game::BOARD_X + x as f32 * game::CELL, game::BOARD_Y + y as f32 * game::CELL);
            match cell {
                Some(c) => block(painter, v, px, py, game::CELL, rgb(*c)),
                None => {
                    painter.rect_filled(v.r(px + 2.0, py + 2.0, game::CELL - 4.0, game::CELL - 4.0), v.s(6.0), BOARD_CELL);
                }
            }
        }
    }
    for f in &b.flashes {
        let k = 1.0 - f.t / game::FLASH;
        let grow = (1.0 - k) * game::CELL * 0.3;
        let (px, py) = (game::BOARD_X + f.x as f32 * game::CELL, game::BOARD_Y + f.y as f32 * game::CELL);
        block(painter, v, px - grow / 2.0, py - grow / 2.0, game::CELL + grow, Color32::WHITE.gamma_multiply(k));
    }

    // The tray: each block with its question beside it.
    for (i, piece) in b.tray.iter().enumerate() {
        let (sx, sy, sw, sh) = game::tray_slot(i);
        let slot = v.r(sx, sy, sw, sh);
        painter.rect_stroke(slot, v.s(12.0), Stroke::new(v.s(1.5), Color32::from_white_alpha(28)), StrokeKind::Inside);
        if piece.used {
            continue;
        }
        let fits = b.fits(i);
        let (x, y, size) = game::tray_shape_at(i, piece.shape);
        shape_at(painter, v, piece.shape, x, y, size, if fits { 1.0 } else { 0.3 });
        let label_w = sw - game::SHAPE_AREA - 16.0;
        let centre = v.p(sx + game::SHAPE_AREA + label_w / 2.0, sy + sh / 2.0);
        let pill = Rect::from_center_size(centre, vec2(v.s(label_w), v.s(64.0)));
        painter.rect_filled(pill, v.s(32.0), if fits { PAPER } else { PAPER.gamma_multiply(0.35) });
        fitted_text(painter, centre, &piece.q.short_text(), v.s(40.0), v.s(label_w - 24.0), BLOCK_INK);
    }

    if let Some(fly) = b.fly {
        let k = (fly.t / game::FLY).min(1.0);
        let e = k * k * (3.0 - 2.0 * k);
        let (fx, fy, fsize) = fly.from;
        let size = fsize + (game::CELL - fsize) * e;
        let x = fx + (game::BOARD_X + fly.to.col as f32 * game::CELL - fx) * e;
        let y = fy + (game::BOARD_Y + fly.to.row as f32 * game::CELL - fy) * e - (e * std::f32::consts::PI).sin() * 40.0;
        shape_at(painter, v, b.tray[fly.piece].shape, x, y, size, 1.0);
    }
    particles(painter, v, bits);
}

/// Colours for the question line.
pub struct Ink {
    pub text: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub ring: Color32,
}

/// The question, as large as fits in `rect`, from its left edge.
pub fn question_line(painter: &egui::Painter, rect: Rect, display: &game::Display, ink: &Ink, color: Color32, size: f32) {
    use game::{Display, SeqItem};
    let font = |s: f32| FontId::new(s, theme::semibold());
    match display {
        Display::Text(t) => {
            let mut s = size;
            let mut galley = painter.layout_no_wrap(t.clone(), font(s), color);
            if galley.size().x > rect.width() {
                s *= rect.width() / galley.size().x;
                galley = painter.layout_no_wrap(t.clone(), font(s), color);
            }
            painter.galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, color);
        }
        Display::Sequence { items, answer } => {
            let s = size * 0.85;
            let gap = s * 0.35;
            let mut x = rect.left();
            let all: Vec<(&SeqItem, bool)> = items.iter().map(|i| (i, false)).chain(std::iter::once((answer, true))).collect();
            for (item, is_answer) in all {
                match item {
                    SeqItem::Colour(c) => {
                        let r = s * 0.4;
                        painter.circle_filled(pos2(x + r, rect.center().y), r, rgb(*c));
                        if is_answer {
                            painter.circle_stroke(pos2(x + r, rect.center().y), r + 3.0, Stroke::new(3.0, color));
                        } else {
                            painter.circle_stroke(pos2(x + r, rect.center().y), r, Stroke::new(1.5, ink.ring));
                        }
                        x += 2.0 * r + gap;
                    }
                    SeqItem::Text(t) => {
                        let c = if is_answer { color } else { ink.text };
                        let galley = painter.layout_no_wrap(t.clone(), font(s), c);
                        let w = galley.size().x;
                        painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, c);
                        x += w + gap;
                    }
                }
            }
        }
        Display::Sentence { words, broken, mended } => {
            // Shrink until the sentence fits on one line.
            let mut s = size * 0.62;
            let space = |s: f32| s * 0.3;
            loop {
                let width: f32 = words
                    .iter()
                    .map(|w| painter.layout_no_wrap(w.clone(), font(s), ink.text).size().x)
                    .sum::<f32>()
                    + space(s) * words.len().saturating_sub(1) as f32;
                if width <= rect.width() || s < 14.0 {
                    break;
                }
                s *= 0.92;
            }
            let mut x = rect.left();
            for (i, w) in words.iter().enumerate() {
                let c = if i == *broken {
                    if *mended { if color == ink.bad { ink.bad } else { ink.good } } else { ink.bad }
                } else {
                    ink.text
                };
                let galley = painter.layout_no_wrap(w.clone(), font(s), c);
                let size = galley.size();
                let top = rect.center().y - size.y / 2.0;
                painter.galley(pos2(x, top), galley, c);
                if i == *broken {
                    // A wavy line under the word to mend, like a spell checker.
                    let y = top + size.y * 0.92;
                    let points: Vec<Pos2> = (0..=(size.x / 3.0) as usize)
                        .map(|k| pos2(x + k as f32 * 3.0, y + if k % 2 == 0 { 0.0 } else { 2.5 }))
                        .collect();
                    painter.add(Shape::line(points, Stroke::new(2.0, c)));
                }
                x += size.x + space(s);
            }
        }
    }
}

/// A row of dots to count, for the numbers hint.
pub fn dots(painter: &egui::Painter, left: Pos2, n: u32, color: Color32) {
    for i in 0..n {
        painter.circle_filled(left + vec2(7.0 + i as f32 * 18.0, 0.0), 6.0, color);
    }
}

/// Where the swap button goes, on screen.
pub fn swap_rect(v: &View) -> Rect {
    v.r(game::TRAY_X, game::SWAP_Y, game::TRAY_W, game::SWAP_H)
}
