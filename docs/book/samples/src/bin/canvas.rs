//! A Canvas chart: drawing commands, mouse clicks and redrawing.

use bevel::{
    Application, Canvas, Color, EdgeStyle, Handle, MouseButton, MouseKind, Point, Rect, Ui,
};

const WIDTH: i32 = 512;
const HEIGHT: i32 = 302;
const MARGIN: i32 = 11;

#[derive(Clone)]
pub enum Msg {
    Click(Point),
}

pub struct App {
    canvas: Handle<Canvas<Msg>>,
    points: Vec<Point>,
}

fn paint(canvas: &mut Canvas<Msg>, points: &[Point]) {
    canvas.draw(|d| {
        d.fill_rect(Rect::new(0, 0, 490, 280), Color::rgb(0xffffff));
        for x in (0..490).step_by(40) {
            d.line(Point::new(x, 0), Point::new(x, 280), Color::rgb(0xdddddd));
        }
        for y in (0..280).step_by(40) {
            d.line(Point::new(0, y), Point::new(490, y), Color::rgb(0xdddddd));
        }
        d.fill_rect(Rect::new(40, 180, 60, 80), Color::rgb(0x4a7eb8));
        d.fill_rect(Rect::new(120, 120, 60, 140), Color::rgb(0x5a9e6a));
        d.fill_rect(Rect::new(200, 70, 60, 190), Color::rgb(0xc07840));
        d.line(
            Point::new(20, 250),
            Point::new(470, 30),
            Color::rgb(0x802020),
        );
        for point in points {
            d.fill_rect(
                Rect::new(point.x - 3, point.y - 3, 7, 7),
                Color::rgb(0xd02020),
            );
        }
        d.edge(Rect::new(0, 0, 490, 280), EdgeStyle::Sunken);
        d.bold_text(Point::new(12, 10), "Weekly totals", Color::rgb(0x202020));
        d.text(
            Point::new(345, 256),
            "Click to add a marker",
            Color::rgb(0x606060),
        );
    });
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Chart").client_size(WIDTH, HEIGHT);
        let canvas = form.add(
            Canvas::new()
                .color(Color::rgb(0xffffff))
                .bounds(MARGIN, MARGIN, WIDTH - 2 * MARGIN, HEIGHT - 2 * MARGIN)
                .on_mouse(|event| match event.kind {
                    MouseKind::Down(MouseButton::Left) => Some(Msg::Click(event.position)),
                    _ => None,
                }),
        );
        let points = vec![Point::new(90, 160), Point::new(170, 100)];
        paint(&mut ui[canvas], &points);
        App { canvas, points }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Click(point) => {
                self.points.push(point);
                paint(&mut ui[self.canvas], &self.points);
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
