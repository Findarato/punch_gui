//! Super Cool fireworks dialog.
//! Port of punch_gui.py SuperCoolDialog — composition over inheritance.

use crate::fireworks::{FireworkShell, Particle};
use cairo::Context;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;

pub struct SuperCoolDialog {
    pub dialog: gtk4::Dialog,
    shells: RefCell<Vec<FireworkShell>>,
    frame: RefCell<u32>,
    tick_id: RefCell<Option<gtk4::TickCallbackId>>,
    width: RefCell<i32>,
    height: RefCell<i32>,
    canvas: RefCell<Option<gtk4::DrawingArea>>,
}

impl SuperCoolDialog {
    const DT: f64 = 1.0 / 60.0;
    const SHELL_GAP: u32 = 38;

    pub fn new() -> Rc<Self> {
        let dialog = gtk4::Dialog::builder()
            .title("Super Cool!")
            .build();
        dialog.set_default_size(480, 360);

        // Header bar
        let header_bar = gtk4::HeaderBar::new();
        header_bar.add_css_class("flat");
        dialog.set_titlebar(Some(&header_bar));

        // Content area with overlay
        let content = dialog.content_area();
        let overlay = gtk4::Overlay::new();
        content.append(&overlay);

        let canvas = gtk4::DrawingArea::new();
        canvas.set_draw_func(|area, cr, width, height| {
            let _ = (area, cr, width, height);
        });
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);
        overlay.set_child(Some(&canvas));

        let btn = gtk4::Button::with_label("✨  Dismiss");
        btn.add_css_class("suggested-action");
        btn.add_css_class("pill");
        btn.set_halign(gtk4::Align::Center);
        btn.set_valign(gtk4::Align::End);
        btn.set_margin_bottom(24);
        overlay.add_overlay(&btn);

        // CSS background
        let css = gtk4::CssProvider::new();
        let _ = css.load_from_data(".firework-bg { background-color: #050510; }");
        canvas.style_context().add_provider(
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        canvas.add_css_class("firework-bg");

        let this = Rc::new(Self {
            dialog,
            shells: RefCell::new(Vec::new()),
            frame: RefCell::new(0),
            tick_id: RefCell::new(None),
            width: RefCell::new(480),
            height: RefCell::new(360),
            canvas: RefCell::new(Some(canvas.clone())),
        });

        // Keep dialog separate for connect_close
        let dialog_for_close = this.dialog.clone();

        // Set up draw callback with Rc clone
        let this_clone = this.clone();
        let canvas_clone = canvas.clone();
        canvas.set_draw_func(move |area, cr, width, height| {
            this_clone.draw_callback(area, cr, width, height);
            let _ = canvas_clone;
        });

        // Dismiss button
        let btn_clone = this.clone();
        btn.connect_clicked(move |_| {
            btn_clone.dialog.close();
        });

        // Connect close to stop timer
        let close_clone = this.clone();
        dialog_for_close.connect_close(move |_| {
            close_clone.stop_tick();
        });

        // Start tick callback (GTK native, no Send requirement)
        let tick_clone = this.clone();
        let tick_id = canvas.add_tick_callback(move |_, _| {
            tick_clone.tick();
            ControlFlow::Continue(()).into()
        });
        *this.tick_id.borrow_mut() = Some(tick_id);

        this.launch_shell();

        this
    }

    pub fn present_with_parent(&self, parent: &impl IsA<gtk4::Window>) {
        self.dialog.set_transient_for(Some(parent));
        self.dialog.present();
    }

    fn stop_tick(&self) {
        if let Some(id) = self.tick_id.borrow_mut().take() {
            id.remove();
        }
    }

    fn tick(&self) {
        let frame = {
            let mut f = self.frame.borrow_mut();
            *f += 1;
            *f
        };

        self.shells
            .borrow_mut()
            .retain_mut(|s| s.step(Self::DT));

        if frame % Self::SHELL_GAP == 0 {
            self.launch_shell();
        }

        if let Some(canvas) = self.canvas.borrow().as_ref() {
            canvas.queue_draw();
        }
    }

    fn launch_shell(&self) {
        let w = *self.width.borrow();
        let h = *self.height.borrow();
        let shell = FireworkShell::new(w as f64, h as f64);
        self.shells.borrow_mut().push(shell);
    }

    fn draw_callback(
        &self,
        _area: &gtk4::DrawingArea,
        cr: &Context,
        width: i32,
        height: i32,
    ) {
        *self.width.borrow_mut() = width;
        *self.height.borrow_mut() = height;

        cr.set_source_rgb(0.02, 0.02, 0.06);
        let _ = cr.paint();
        cr.set_source_rgba(0.02, 0.02, 0.06, 0.18);
        let _ = cr.paint();

        for shell in self.shells.borrow().iter() {
            for p in shell.particles.iter() {
                self.draw_particle(cr, p);
            }
        }
    }

    fn draw_particle(&self, cr: &Context, p: &Particle) {
        use std::f64::consts::PI;
        let (r, g, b) = hls_to_rgb(p.hue, 0.65, 1.0);

        for i in 0..p.trail.len() {
            let alpha = (i as f64 / p.trail.len() as f64) * p.life * 0.4;
            let radius = p.radius * (i as f64 / p.trail.len() as f64) * 0.6;
            let radius = radius.max(0.5);
            cr.set_source_rgba(r, g, b, alpha);
            let (tx, ty) = p.trail[i];
            cr.arc(tx, ty, radius, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }

        cr.set_source_rgba(r, g, b, p.life);
        cr.arc(p.x, p.y, p.radius * p.life, 0.0, 2.0 * PI);
        let _ = cr.fill();

        cr.set_source_rgba(1.0, 1.0, 1.0, p.life * 0.7);
        cr.arc(p.x, p.y, p.radius * p.life * 0.4, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

fn hls_to_rgb(h: f64, l: f64, s: f64) -> (f64, f64, f64) {
    if s == 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let r = hue_to_rgb(p, q, h + 1.0 / 3.0);
    let g = hue_to_rgb(p, q, h);
    let b = hue_to_rgb(p, q, h - 1.0 / 3.0);
    (r, g, b)
}

fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 { t += 1.0; }
    if t > 1.0 { t -= 1.0; }
    if t < 1.0 / 6.0 { return p + (q - p) * 6.0 * t; }
    if t < 1.0 / 2.0 { return q; }
    if t < 2.0 / 3.0 { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
    p
}
