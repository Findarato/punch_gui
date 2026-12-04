//! Firework particle animation logic.
//! Port of punch_gui.py Particle and FireworkShell.
//! Only the step/physics logic is ported here; cairo drawing is added in
//! Phase 2 when GTK is available.

use rand::Rng;
use std::f64::consts::PI;

/// A single firework particle.
pub struct Particle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub hue: f64,
    pub life: f64,
    pub decay: f64,
    pub radius: f64,
    pub trail: Vec<(f64, f64)>,
}

impl Particle {
    pub fn new(x: f64, y: f64, hue: f64) -> Self {
        let mut rng = rand::thread_rng();
        let angle = rng.gen_range(0.0..2.0 * PI);
        let speed = rng.gen_range(60.0..260.0);
        Particle {
            x,
            y,
            vx: angle.cos() * speed,
            vy: angle.sin() * speed,
            hue,
            life: 1.0,
            decay: rng.gen_range(0.018..0.038),
            radius: rng.gen_range(2.5..5.0),
            trail: Vec::new(),
        }
    }

    /// Advance one time step. Returns `true` while the particle is alive.
    pub fn step(&mut self, dt: f64) -> bool {
        self.trail.push((self.x, self.y));
        if self.trail.len() > 6 {
            self.trail.remove(0);
        }
        self.vy += 120.0 * dt;
        self.vx *= 0.985;
        self.vy *= 0.985;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.life -= self.decay;
        self.life > 0.0
    }
}

/// A shell that explodes into multiple particles.
pub struct FireworkShell {
    pub particles: Vec<Particle>,
}

impl FireworkShell {
    pub fn new(w: f64, h: f64) -> Self {
        let mut rng = rand::thread_rng();
        let x = rng.gen_range(w * 0.2..w * 0.8);
        let y = rng.gen_range(h * 0.15..h * 0.55);
        let hue = rng.gen_range(0.0..1.0);
        let n = rng.gen_range(60..=110);

        let mut particles: Vec<Particle> = (0..n)
            .map(|_| Particle::new(x, y, hue))
            .collect();

        // 40% chance of a complementary burst (n/3 extra particles)
        if rng.gen_bool(0.4) {
            let h2 = (hue + 0.5) % 1.0;
            let extra = n / 3;
            for _ in 0..extra {
                particles.push(Particle::new(x, y, h2));
            }
        }

        FireworkShell { particles }
    }

    /// Advance all particles one step, removing dead ones.
    /// Returns `true` while any particle is still alive.
    pub fn step(&mut self, dt: f64) -> bool {
        self.particles.retain_mut(|p| p.step(dt));
        !self.particles.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particle_init_ranges() {
        let p = Particle::new(100.0, 200.0, 0.5);
        assert_eq!(p.x, 100.0);
        assert_eq!(p.y, 200.0);
        assert_eq!(p.hue, 0.5);
        assert_eq!(p.life, 1.0);
        assert!(p.trail.is_empty());
        assert!(p.decay >= 0.018 && p.decay <= 0.038);
        assert!(p.radius >= 2.5 && p.radius <= 5.0);

        let speed = (p.vx * p.vx + p.vy * p.vy).sqrt();
        assert!(speed >= 60.0 && speed <= 260.0);
    }

    #[test]
    fn particle_step_physics_and_decay() {
        let mut p = Particle::new(0.0, 0.0, 0.0);
        // Zero out random velocity to test deterministic gravity/drag.
        p.vx = 100.0;
        p.vy = 0.0;

        let dt = 1.0 / 60.0;
        let alive = p.step(dt);
        assert!(alive);
        // gravity applied: vy += 120*dt, then drag: vy *= 0.985
        assert!((p.vy - 120.0 * dt * 0.985).abs() < 1e-9);
        // drag applied: vx *= 0.985
        assert!((p.vx - 100.0 * 0.985).abs() < 1e-9);
        // position updated
        assert!((p.x - 100.0 * 0.985 * dt).abs() < 1e-9);
        // life decremented
        assert!(p.life < 1.0);
        // trail grows then caps at 6
        assert_eq!(p.trail.len(), 1);
    }

    #[test]
    fn particle_dies_when_life_depleted() {
        let mut p = Particle::new(0.0, 0.0, 0.0);
        p.decay = 1.0; // dies in one step
        p.vx = 0.0;
        p.vy = 0.0;
        assert!(!p.step(1.0 / 60.0));
    }

    #[test]
    fn shell_particle_count_in_range() {
        let shell = FireworkShell::new(800.0, 600.0);
        assert!(shell.particles.len() >= 60);
        assert!(shell.particles.len() <= 110 + 110 / 3); // max with complementary burst
    }

    #[test]
    fn shell_x_y_within_bounds() {
        let shell = FireworkShell::new(800.0, 600.0);
        for p in &shell.particles {
            assert!(p.x >= 800.0 * 0.2 && p.x <= 800.0 * 0.8);
            assert!(p.y >= 600.0 * 0.15 && p.y <= 600.0 * 0.55);
            assert!(p.hue >= 0.0 && p.hue < 1.0);
        }
    }

    #[test]
    fn shell_step_removes_dead_particles() {
        let mut shell = FireworkShell::new(800.0, 600.0);
        let dt = 1.0 / 60.0;

        // Step until all particles are dead.
        let mut steps = 0;
        while shell.step(dt) {
            steps += 1;
            assert!(steps < 10_000, "shell never died");
        }
        assert!(shell.particles.is_empty());
    }
}
