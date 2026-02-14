//! UI rendering for Conway's Life.

extern crate alloc;
use alloc::format;
use alloc::string::String;

use gam::{Gam, Point, Line, TextView, TextBounds, GlyphStyle};
use crate::app::{LifeApp, AppState};
use crate::grid::{PATTERNS, CELL_SIZE, GRID_W, GRID_H};

const SCREEN_W: i16 = 336;
const HEADER_H: i16 = 30;
const FOOTER_Y: i16 = 490;

fn draw_header(gam: &Gam, title: &str) {
    gam.draw_rectangle(Point::new(0, 0), Point::new(SCREEN_W, HEADER_H)).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 2), Point::new(SCREEN_W - 8, HEADER_H)));
    tv.style = GlyphStyle::Bold; tv.invert = true;
    tv.text = String::from(title);
    gam.post_textview(&mut tv).ok();
}

fn draw_footer(gam: &Gam, text: &str) {
    gam.draw_line(Line::new(Point::new(0, FOOTER_Y), Point::new(SCREEN_W, FOOTER_Y))).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, FOOTER_Y + 4), Point::new(SCREEN_W - 8, FOOTER_Y + 40)));
    tv.style = GlyphStyle::Small;
    tv.text = String::from(text);
    gam.post_textview(&mut tv).ok();
}

pub fn draw(gam: &Gam, app: &LifeApp) {
    gam.clear().ok();
    match app.state {
        AppState::PatternSelect => draw_select(gam, app),
        AppState::Running => draw_running(gam, app),
        AppState::Editor => draw_editor(gam, app),
    }
    gam.redraw().ok();
}

fn draw_select(gam: &Gam, app: &LifeApp) {
    draw_header(gam, "Conway's Life");

    let start_y: i16 = 38;
    let line_h: i16 = 36;
    let total = PATTERNS.len() + 2; // +Random, +Empty

    for i in 0..total {
        let y = start_y + (i as i16) * line_h;
        if y > FOOTER_Y - line_h { break; }
        let selected = i == app.pattern_cursor;

        if selected {
            gam.draw_rectangle(Point::new(4, y - 2), Point::new(SCREEN_W - 4, y + line_h - 6)).ok();
        }

        let name = if i < PATTERNS.len() {
            PATTERNS[i].name
        } else if i == PATTERNS.len() {
            "Random (~25%)"
        } else {
            "Empty (Editor)"
        };

        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 12, y + 22)));
        tv.style = GlyphStyle::Regular;
        if selected { tv.invert = true; }
        tv.text = String::from(name);
        gam.post_textview(&mut tv).ok();
    }

    draw_footer(gam, "Up/Down: browse  Enter: start  E: editor  Menu: quit");
}

fn draw_running(gam: &Gam, app: &LifeApp) {
    let status = if app.paused {
        format!("PAUSED  Gen:{} Pop:{}", app.grid.generation, app.grid.population)
    } else {
        format!("Gen:{} Pop:{} {}ms", app.grid.generation, app.grid.population, app.speed)
    };
    draw_header(gam, &status);

    // Draw grid
    let offset_x: i16 = 0;
    let offset_y: i16 = HEADER_H;

    // Render cells as filled rectangles using horizontal run-length encoding
    for y in 0..GRID_H {
        let mut x = 0;
        while x < GRID_W {
            if app.grid.get(x, y) {
                // Find run of consecutive alive cells
                let start_x = x;
                while x < GRID_W && app.grid.get(x, y) { x += 1; }
                let px1 = offset_x + (start_x as i16) * CELL_SIZE;
                let py1 = offset_y + (y as i16) * CELL_SIZE;
                let px2 = offset_x + (x as i16) * CELL_SIZE;
                let py2 = py1 + CELL_SIZE;
                gam.draw_rectangle(Point::new(px1, py1), Point::new(px2, py2)).ok();
            } else {
                x += 1;
            }
        }
    }

    draw_footer(gam, "Space: pause  Enter: step  L/R: speed  R: reset  Menu: back");
}

fn draw_editor(gam: &Gam, app: &LifeApp) {
    let status = format!("Editor ({},{}) Pop:{}", app.edit_x, app.edit_y, app.grid.population);
    draw_header(gam, &status);

    let offset_x: i16 = 0;
    let offset_y: i16 = HEADER_H;

    // Draw alive cells
    for y in 0..GRID_H {
        let mut x = 0;
        while x < GRID_W {
            if app.grid.get(x, y) {
                let start_x = x;
                while x < GRID_W && app.grid.get(x, y) { x += 1; }
                let px1 = offset_x + (start_x as i16) * CELL_SIZE;
                let py1 = offset_y + (y as i16) * CELL_SIZE;
                let px2 = offset_x + (x as i16) * CELL_SIZE;
                let py2 = py1 + CELL_SIZE;
                gam.draw_rectangle(Point::new(px1, py1), Point::new(px2, py2)).ok();
            } else {
                x += 1;
            }
        }
    }

    // Draw cursor crosshair
    let cx = offset_x + (app.edit_x as i16) * CELL_SIZE + CELL_SIZE / 2;
    let cy = offset_y + (app.edit_y as i16) * CELL_SIZE + CELL_SIZE / 2;
    // Horizontal
    gam.draw_line(Line::new(Point::new(cx - 8, cy), Point::new(cx + 8, cy))).ok();
    // Vertical
    gam.draw_line(Line::new(Point::new(cx, cy - 8), Point::new(cx, cy + 8))).ok();

    draw_footer(gam, "Arrows: move  Enter/Space: toggle  BS: run  C: clear");
}
