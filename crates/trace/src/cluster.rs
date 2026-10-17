//! Hierarchical region clustering.
//!
//! The image is first cut into *seed regions*: 4-connected runs of pixels with the same key (a
//! colour reduced to a few bits per channel, or a palette index). Seeds are then merged
//! agglomeratively, smallest region first, each into its most similar neighbour (a classic
//! region-merging segmentation). Every merge is recorded in a tree. When the merged region is
//! large enough (`speckle`) and clearly differs in colour from the region absorbing it
//! (`layer_difference`), it becomes a *layer* of its own: it keeps its colour and is drawn on top
//! of its parent, whose shape extends underneath it. Otherwise it is absorbed: its pixels take the
//! parent's colour. Merging continues until each connected opaque area is one root, so the layers
//! form a tree whose roots tile the image:
//!
//! * **stacked** output draws each layer as the union of its whole subtree (big shapes at the
//!   bottom, details on top, so fitted curves can never open gaps between neighbours);
//! * **cutout** output draws only each layer's own visible pixels (shapes abut, with holes).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// No region / transparent pixel.
pub(crate) const NONE: u32 = u32::MAX;

/// One output layer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layer {
    /// The layer it is drawn on (an earlier index), if any.
    pub parent: Option<usize>,
    pub color: [u8; 3],
    /// Bounding box of the layer's subtree `[x0, y0, x1, y1)`.
    pub bbox: [u32; 4],
    /// Pixel count of the subtree (what a stacked shape covers).
    pub area: usize,
    /// Pixel count drawn in this layer's own colour.
    pub visible: usize,
}

/// The clustering result. Layers are in pre-order: a layer's subtree is `i..end[i]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Layers {
    /// Per pixel, the layer it shows (its colour), or [`NONE`].
    pub owner: Vec<u32>,
    pub layers: Vec<Layer>,
    pub end: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ClusterOptions {
    /// Regions smaller than this (pixels) never become layers of their own.
    pub speckle: usize,
    /// Colour distance (≈ 0–255) above which a merged region becomes its own layer.
    pub layer_difference: f64,
    /// Layer colours are the seed colour of the absorbing region (palette modes) instead of the
    /// mean of the visible pixels.
    pub exact_colors: bool,
    /// At most this many layers (the smallest are absorbed).
    pub max_layers: usize,
}

/// Perceptually weighted RGB distance, scaled so a gray step of `d` has distance `d`.
pub(crate) fn color_dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dr, dg, db) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    ((2.0 * dr * dr + 4.0 * dg * dg + 3.0 * db * db) / 9.0).sqrt()
}

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    loop {
        let p = parent[i as usize];
        if p == i {
            return i;
        }
        let gp = parent[p as usize];
        parent[i as usize] = gp;
        i = gp;
    }
}

/// Seed regions: 4-connected same-key pixels. Returns per-pixel region ids (`NONE` where the key
/// is `NONE`) and the region count.
fn seeds(key: &[u32], w: usize, h: usize) -> (Vec<u32>, usize) {
    let mut uf: Vec<u32> = (0..key.len() as u32).collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let k = key[i];
            if k == NONE {
                continue;
            }
            if x > 0 && key[i - 1] == k {
                let (a, b) = (find(&mut uf, i as u32), find(&mut uf, (i - 1) as u32));
                if a != b {
                    uf[a.max(b) as usize] = a.min(b);
                }
            }
            if y > 0 && key[i - w] == k {
                let (a, b) = (find(&mut uf, i as u32), find(&mut uf, (i - w) as u32));
                if a != b {
                    uf[a.max(b) as usize] = a.min(b);
                }
            }
        }
    }
    let mut id = vec![NONE; key.len()];
    let mut n = 0usize;
    for i in 0..key.len() {
        if key[i] == NONE {
            continue;
        }
        let r = find(&mut uf, i as u32) as usize;
        // Roots are the smallest index of their set, so they are numbered before their members.
        if r == i {
            id[i] = n as u32;
            n += 1;
        } else {
            id[i] = id[r];
        }
    }
    (id, n)
}

#[derive(Clone)]
struct Region {
    area: usize,
    /// Colour sums of the pixels shown in this region's colour (absorbed ones included).
    sum: [f64; 3],
    vis: usize,
    seed_color: [f64; 3],
    bbox: [u32; 4],
    adj: Vec<u32>,
}

impl Region {
    fn color(&self, exact: bool) -> [f64; 3] {
        if exact || self.vis == 0 {
            return self.seed_color;
        }
        let n = self.vis as f64;
        [self.sum[0] / n, self.sum[1] / n, self.sum[2] / n]
    }
}

/// Cluster the image. `key` holds one seed key per pixel (`NONE` = transparent, not traced) and
/// `color(i)` the colour of pixel `i`.
pub(crate) fn cluster(key: &[u32], w: usize, h: usize, color: impl Fn(usize) -> [u8; 3], o: &ClusterOptions) -> Layers {
    if w == 0 || h == 0 || key.len() != w * h {
        return Layers::default();
    }
    let (rid, n) = seeds(key, w, h);
    let mut regs: Vec<Region> =
        vec![Region { area: 0, sum: [0.0; 3], vis: 0, seed_color: [0.0; 3], bbox: [u32::MAX, u32::MAX, 0, 0], adj: Vec::new() }; n];
    let mut pairs: Vec<u64> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let r = rid[i];
            if r == NONE {
                continue;
            }
            let c = color(i);
            let g = &mut regs[r as usize];
            if g.area == 0 {
                g.seed_color = [c[0] as f64, c[1] as f64, c[2] as f64];
            }
            g.area += 1;
            g.vis += 1;
            for (s, v) in g.sum.iter_mut().zip(c) {
                *s += v as f64;
            }
            let (xu, yu) = (x as u32, y as u32);
            g.bbox = [g.bbox[0].min(xu), g.bbox[1].min(yu), g.bbox[2].max(xu + 1), g.bbox[3].max(yu + 1)];
            for j in [if x + 1 < w { i + 1 } else { usize::MAX }, if y + 1 < h { i + w } else { usize::MAX }] {
                if let Some(&q) = rid.get(j)
                    && q != NONE
                    && q != r
                {
                    pairs.push(((r.min(q) as u64) << 32) | r.max(q) as u64);
                }
            }
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    for p in pairs {
        let (a, b) = ((p >> 32) as usize, (p & 0xffff_ffff) as u32);
        regs[a].adj.push(b);
        regs[b as usize].adj.push(a as u32);
    }

    // Agglomerative merging, smallest region first.
    let mut uf: Vec<u32> = (0..n as u32).collect();
    let mut tree_parent = vec![NONE; n];
    let mut emitted = vec![false; n];
    let mut heap: BinaryHeap<Reverse<(usize, u32)>> = regs.iter().enumerate().map(|(i, r)| Reverse((r.area, i as u32))).collect();
    while let Some(Reverse((area, id))) = heap.pop() {
        let iu = id as usize;
        if uf[iu] != id || regs[iu].area != area {
            continue;
        }
        // Current neighbours (merged ones resolved, duplicates dropped).
        let mut adj = std::mem::take(&mut regs[iu].adj);
        for a in &mut adj {
            *a = find(&mut uf, *a);
        }
        adj.retain(|&a| a != id);
        adj.sort_unstable();
        adj.dedup();
        let me = regs[iu].color(o.exact_colors);
        let mut best: Option<(f64, usize, u32)> = None;
        for &a in &adj {
            let d = color_dist(me, regs[a as usize].color(o.exact_colors));
            let ar = regs[a as usize].area;
            if best.is_none_or(|(bd, ba, _)| d < bd || (d == bd && ar > ba)) {
                best = Some((d, ar, a));
            }
        }
        let Some((d, _, into)) = best else { continue };
        let into_u = into as usize;
        let emit = area >= o.speckle.max(1) && d > o.layer_difference;
        tree_parent[iu] = into;
        emitted[iu] = emit;
        uf[iu] = into;
        let (sum, vis, bbox) = (regs[iu].sum, regs[iu].vis, regs[iu].bbox);
        let t = &mut regs[into_u];
        if !emit {
            for (s, v) in t.sum.iter_mut().zip(sum) {
                *s += v;
            }
            t.vis += vis;
        }
        t.area += area;
        t.bbox = [t.bbox[0].min(bbox[0]), t.bbox[1].min(bbox[1]), t.bbox[2].max(bbox[2]), t.bbox[3].max(bbox[3])];
        if t.adj.len() < adj.len() {
            std::mem::swap(&mut t.adj, &mut adj);
        }
        t.adj.extend_from_slice(&adj);
        heap.push(Reverse((t.area, into)));
    }
    let is_root = |i: usize| tree_parent[i] == NONE;

    // Too many layers: absorb the smallest.
    let mut cand: Vec<usize> = (0..n).filter(|&i| emitted[i]).collect();
    if cand.len() > o.max_layers {
        cand.sort_by_key(|&i| Reverse(regs[i].area));
        for &i in &cand[o.max_layers..] {
            emitted[i] = false;
        }
    }

    // Each region's layer: itself if emitted (or a root), else its parent's.
    let mut layer_of = vec![NONE; n];
    let mut stack = Vec::new();
    for s in 0..n {
        let mut r = s;
        while layer_of[r] == NONE && !(emitted[r] || is_root(r)) {
            stack.push(r);
            r = tree_parent[r] as usize;
        }
        let l = if layer_of[r] == NONE { r as u32 } else { layer_of[r] };
        layer_of[r] = l;
        for q in stack.drain(..) {
            layer_of[q] = l;
        }
    }
    // Layer tree in pre-order, children by decreasing area.
    let mut kids: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut roots = Vec::new();
    for i in 0..n {
        if is_root(i) {
            roots.push(i as u32);
        } else if emitted[i] {
            kids[layer_of[tree_parent[i] as usize] as usize].push(i as u32);
        }
    }
    let by_area = |v: &mut Vec<u32>| v.sort_by_key(|&i| (Reverse(regs[i as usize].area), i));
    by_area(&mut roots);
    let mut index = vec![NONE; n];
    let mut out = Layers::default();
    let mut dfs: Vec<(u32, Option<usize>, bool)> = roots.iter().rev().map(|&r| (r, None, false)).collect();
    while let Some((r, parent, done)) = dfs.pop() {
        let ru = r as usize;
        if done {
            if let Some(e) = out.end.get_mut(index[ru] as usize) {
                *e = out.layers.len();
            }
            continue;
        }
        let li = out.layers.len();
        index[ru] = li as u32;
        out.layers.push(Layer { parent, color: [0; 3], bbox: regs[ru].bbox, area: regs[ru].area, visible: 0 });
        out.end.push(li + 1);
        dfs.push((r, None, true));
        let mut k = std::mem::take(&mut kids[ru]);
        by_area(&mut k);
        for &c in k.iter().rev() {
            dfs.push((c, Some(li), false));
        }
    }
    // Pixel owners and layer colours.
    let mut sums = vec![[0.0f64; 3]; out.layers.len()];
    out.owner = rid
        .iter()
        .enumerate()
        .map(|(i, &r)| {
            if r == NONE {
                return NONE;
            }
            let l = index[layer_of[r as usize] as usize];
            if let (Some(s), Some(ly)) = (sums.get_mut(l as usize), out.layers.get_mut(l as usize)) {
                let c = color(i);
                for (a, v) in s.iter_mut().zip(c) {
                    *a += v as f64;
                }
                ly.visible += 1;
            }
            l
        })
        .collect();
    for (r, &li) in index.iter().enumerate() {
        if li == NONE {
            continue;
        }
        let Some(ly) = out.layers.get_mut(li as usize) else { continue };
        let c = if o.exact_colors || ly.visible == 0 {
            regs[r].seed_color
        } else {
            let s = sums[li as usize];
            let v = ly.visible as f64;
            [s[0] / v, s[1] / v, s[2] / v]
        };
        ly.color = c.map(|v| v.round().clamp(0.0, 255.0) as u8);
    }
    out
}

impl Layers {
    /// Recolour layers (`colors[i]` for layer `i`) and fold every layer whose colour equals its
    /// parent's into that parent.
    pub(crate) fn recolor(&mut self, colors: &[[u8; 3]]) {
        let n = self.layers.len();
        if colors.len() != n {
            return;
        }
        // keep[i]: the layer i maps to after folding (an ancestor or itself).
        let mut map: Vec<usize> = (0..n).collect();
        for i in 0..n {
            if let Some(p) = self.layers[i].parent {
                let pm = map[p];
                if colors[pm] == colors[i] {
                    map[i] = pm;
                }
            }
        }
        let mut new_index = vec![usize::MAX; n];
        let mut layers = Vec::new();
        for i in 0..n {
            if map[i] == i {
                new_index[i] = layers.len();
                let mut l = self.layers[i].clone();
                l.color = colors[i];
                l.visible = 0;
                l.parent = l.parent.and_then(|p| new_index.get(map[p]).copied());
                layers.push(l);
            }
        }
        for o in &mut self.owner {
            if *o != NONE
                && let Some(&m) = map.get(*o as usize)
            {
                let ni = new_index[m];
                *o = ni as u32;
                if let Some(l) = layers.get_mut(ni) {
                    l.visible += 1;
                }
            }
        }
        // Subtree ends from the parent links (pre-order is preserved).
        let mut end: Vec<usize> = (1..=layers.len()).collect();
        for i in (0..layers.len()).rev() {
            if let Some(p) = layers[i].parent
                && let Some(e) = end.get(i).copied()
                && let Some(pe) = end.get_mut(p)
            {
                *pe = (*pe).max(e);
            }
        }
        self.layers = layers;
        self.end = end;
    }
}
