//! Vector fields typed as text: dx/dt = f(x, t) in the plane or in space, compiled once ([`Program::compile_real`])
//! and evaluated per point without allocating.
//!
//! ```text
//! [y, -sin(x) - damping*y]                                  # plane: x, y, t; damping is a parameter
//! [sigma*(y - x), x*(rho - z) - y, x*y - beta*z]            # space: x, y, z, t (the Lorenz system)
//! ```
//!
//! A name the formula uses that is not a variable, a constant or a function is a parameter, read by name
//! ([`Field::set_params`]), so a live effect can key it. [`PRESETS`] are the named systems the effects and commands
//! offer, with their usual parameter values and a window or start that shows them well.

use crate::expr::{ExprError, Program};

/// The variables of a plane field.
pub const VARS2: [&str; 3] = ["x", "y", "t"];
/// The variables of a field in space.
pub const VARS3: [&str; 4] = ["x", "y", "z", "t"];

/// A compiled vector field with its parameters' values.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    prog: Program,
    /// 2 (the plane) or 3 (space).
    pub dim: usize,
    params: Vec<f64>,
}

impl Field {
    /// Compile `src` as a field of `dim` (2 or 3) components: `[u, v]` in x, y, t or `[u, v, w]` in x, y, z, t.
    pub fn compile(src: &str, dim: usize) -> Result<Field, ExprError> {
        let dim = dim.clamp(2, 3);
        let vars: &[&str] = if dim == 2 { &VARS2 } else { &VARS3 };
        let prog = Program::compile_real(src, vars)?;
        if prog.outputs().len() != dim {
            let want = if dim == 2 { "[u, v] (two components in x, y and t)" } else { "[u, v, w] (three components in x, y, z and t)" };
            return Err(ExprError { message: format!("a field is a vector {want}"), at: 0 });
        }
        let params = vec![0.0; prog.params().len()];
        Ok(Field { prog, dim, params })
    }

    /// The compiled program.
    pub fn program(&self) -> &Program {
        &self.prog
    }

    /// The names of the parameters, in order of first use.
    pub fn param_names(&self) -> &[String] {
        self.prog.params()
    }

    /// The parameters' values, in [`Field::param_names`] order.
    pub fn params(&self) -> &[f64] {
        &self.params
    }

    /// Set the parameters from numbers by name (missing or not finite: `fallback`, else 0).
    pub fn set_params(&mut self, get: impl Fn(&str) -> Option<f64>, fallback: impl Fn(&str) -> Option<f64>) {
        self.params = self.prog.params().iter().map(|n| get(n).filter(|v| v.is_finite()).or_else(|| fallback(n)).unwrap_or(0.0)).collect();
    }

    /// Does the field change with time?
    pub fn uses_t(&self) -> bool {
        self.prog.uses_var(self.dim as u8)
    }

    /// The field at point `x` (the third coordinate unused in the plane) and time `t`, using `scratch`.
    #[inline]
    pub fn at(&self, x: [f64; 3], t: f64, scratch: &mut Vec<f64>) -> [f64; 3] {
        let mut out = [0.0; 3];
        if self.dim == 2 {
            self.prog.eval_real(&[x[0], x[1], t], &self.params, scratch, &mut out[..2]);
        } else {
            self.prog.eval_real(&[x[0], x[1], x[2], t], &self.params, scratch, &mut out);
        }
        out
    }
}

/// A named system.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name: &'static str,
    /// 2 or 3.
    pub dim: usize,
    pub f: &'static str,
    /// Its parameters and their usual values.
    pub params: &'static [(&'static str, f64)],
    /// A window that shows it ([x0, y0, x1, y1]; for a system in space, the x–y extent of the attractor).
    pub window: [f64; 4],
    /// A start on or near its attractor.
    pub start: [f64; 3],
    /// A step that follows it well.
    pub dt: f64,
    pub about: &'static str,
}

/// The named systems.
pub const PRESETS: &[Preset] = &[
    Preset {
        name: "pendulum",
        dim: 2,
        f: "[y, -sin(x) - damping*y]",
        params: &[("damping", 0.25)],
        window: [-7.0, -3.5, 7.0, 3.5],
        start: [0.5, 2.3, 0.0],
        dt: 0.02,
        about: "the damped pendulum: angle x, angular velocity y",
    },
    Preset {
        name: "dipole",
        dim: 2,
        f: "a1 = (x - d)^2 + y^2\na2 = (x + d)^2 + y^2\nr1 = a1*sqrt(a1)\nr2 = a2*sqrt(a2)\n[(x - d)/r1 - (x + d)/r2, y/r1 - y/r2]",
        params: &[("d", 1.0)],
        window: [-3.2, -1.8, 3.2, 1.8],
        start: [1.1, 0.1, 0.0],
        dt: 0.01,
        about: "the electric field of a positive charge at (d, 0) and a negative one at (−d, 0)",
    },
    Preset {
        name: "vortex",
        dim: 2,
        f: "r2 = x^2 + y^2 + core\n[(-y - sink*x)/r2, (x - sink*y)/r2]",
        params: &[("core", 0.05), ("sink", 0.15)],
        window: [-3.2, -1.8, 3.2, 1.8],
        start: [2.0, 0.0, 0.0],
        dt: 0.01,
        about: "a vortex draining into its centre: swirl 1/r, inflow sink/r",
    },
    Preset {
        name: "saddle",
        dim: 2,
        f: "[x, -y]",
        params: &[],
        window: [-2.0, -1.2, 2.0, 1.2],
        start: [0.05, 1.0, 0.0],
        dt: 0.01,
        about: "the saddle x' = x, y' = −y",
    },
    Preset {
        name: "vanDerPol",
        dim: 2,
        f: "[y, mu*(1 - x^2)*y - x]",
        params: &[("mu", 1.0)],
        window: [-4.0, -3.0, 4.0, 3.0],
        start: [0.1, 0.0, 0.0],
        dt: 0.02,
        about: "the van der Pol oscillator and its limit cycle",
    },
    Preset {
        name: "duffing",
        dim: 2,
        f: "[y, x - x^3 - damping*y]",
        params: &[("damping", 0.2)],
        window: [-2.2, -1.4, 2.2, 1.4],
        start: [0.1, 1.2, 0.0],
        dt: 0.02,
        about: "the unforced Duffing oscillator: two wells and a saddle between them",
    },
    Preset {
        name: "predatorPrey",
        dim: 2,
        f: "[a*x - b*x*y, c*x*y - d*y]",
        params: &[("a", 1.0), ("b", 0.5), ("c", 0.5), ("d", 1.0)],
        window: [-0.2, -0.2, 6.0, 4.0],
        start: [3.0, 1.0, 0.0],
        dt: 0.02,
        about: "Lotka–Volterra: prey x grow at a and are eaten at b, predators y grow at c by eating and die at d",
    },
    Preset {
        name: "lorenz",
        dim: 3,
        f: "[sigma*(y - x), x*(rho - z) - y, x*y - beta*z]",
        params: &[("sigma", 10.0), ("rho", 28.0), ("beta", 8.0 / 3.0)],
        window: [-22.0, -30.0, 22.0, 30.0],
        start: [0.1, 0.0, 20.0],
        dt: 0.005,
        about: "the Lorenz system (σ, ρ, β): two lobes, chaotic for ρ near 28",
    },
    Preset {
        name: "rossler",
        dim: 3,
        f: "[-y - z, x + a*y, b + z*(x - c)]",
        params: &[("a", 0.2), ("b", 0.2), ("c", 5.7)],
        window: [-12.0, -12.0, 14.0, 10.0],
        start: [0.1, 0.0, 0.0],
        dt: 0.01,
        about: "the Rössler system (a, b, c): a band folding over once per turn",
    },
];

/// The preset named `name`.
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}

impl Preset {
    /// Its usual value of parameter `name`.
    pub fn param(&self, name: &str) -> Option<f64> {
        self.params.iter().find(|p| p.0 == name).map(|p| p.1)
    }

    /// Its field with its usual parameter values (None never happens: presets compile).
    pub fn field(&self) -> Option<Field> {
        let mut f = Field::compile(self.f, self.dim).ok()?;
        f.set_params(|n| self.param(n), |_| None);
        Some(f)
    }
}
