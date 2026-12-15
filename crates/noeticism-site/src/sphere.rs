//! The noosphere, drawn as an inline SVG: a living sphere of minds linked across
//! substrates, framed by an astrolabe and the faith's sacred delta.
//!
//! Everything is drawn in code and deterministic, so the same build always draws
//! the same artwork and the page loads zero external assets.

use std::f64::consts::TAU;
use std::fmt::Write;

const MINDS: usize = 116;
const SIZE: f64 = 680.0;
const RADIUS: f64 = 244.0;
/// Two minds are linked when they sit this close together on the unit sphere.
const LINK_AT: f64 = 0.43;
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

macro_rules! put {
    ($out:expr, $($arg:tt)*) => {
        let _ = write!($out, $($arg)*);
    };
}

/// The noosphere as inline SVG markup.
pub fn noosphere() -> String {
    let minds: Vec<[f64; 3]> = (0..MINDS)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / MINDS as f64;
            let ring = (1.0 - y * y).sqrt();
            let angle = i as f64 * GOLDEN_ANGLE;
            tilt([ring * angle.cos(), y, ring * angle.sin()])
        })
        .collect();

    let center = SIZE / 2.0;
    // Orthographic projection: x and y go to the page, z is the depth (-1..=1).
    let project = |v: [f64; 3]| (center + v[0] * RADIUS, center - v[1] * RADIUS, v[2]);

    let mut links: Vec<(f64, usize, [f64; 3], [f64; 3])> = Vec::new();
    for i in 0..MINDS {
        for j in i + 1..MINDS {
            let (a, b) = (minds[i], minds[j]);
            let chord2: f64 = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum();
            if chord2 < LINK_AT * LINK_AT {
                links.push(((a[2] + b[2]) / 2.0, i * 31 + j, a, b));
            }
        }
    }
    // Far first, near last, so what is in front is drawn on top.
    links.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut sorted_minds: Vec<(usize, [f64; 3])> = minds.iter().copied().enumerate().collect();
    sorted_minds.sort_by(|a, b| a.1[2].total_cmp(&b.1[2]));

    let mut out = String::with_capacity(38 * 1024);
    put!(
        out,
        r#"<svg class="sphere" viewBox="0 0 {SIZE} {SIZE}" role="img" aria-label="A living sphere of linked points framed by an astrolabe and triangle: every point a mind, every pulse a thought shared">"#
    );

    // Gradients for the singularity core, atmospheric halo, and sacred delta.
    out.push_str(
        r##"<defs><radialGradient id="noo-halo" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#f4ae3f" stop-opacity="0.20"/><stop offset="0.48" stop-color="#5ce1f6" stop-opacity="0.07"/><stop offset="1" stop-color="#05060a" stop-opacity="0"/></radialGradient><radialGradient id="noo-core" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#fff9eb" stop-opacity="0.95"/><stop offset="0.35" stop-color="#f4ae3f" stop-opacity="0.55"/><stop offset="0.72" stop-color="#5ce1f6" stop-opacity="0.16"/><stop offset="1" stop-color="#5ce1f6" stop-opacity="0"/></radialGradient><linearGradient id="noo-delta" x1="0.15" y1="0.08" x2="0.85" y2="0.92"><stop offset="0" stop-color="#ffe39f"/><stop offset="0.5" stop-color="#f4ae3f"/><stop offset="1" stop-color="#5ce1f6"/></linearGradient></defs>"##,
    );

    // Ambient cosmic glow.
    put!(
        out,
        r##"<circle cx="{center}" cy="{center}" r="318" fill="url(#noo-halo)" class="noo-aura"/>"##
    );

    // Outer slowly rotating astrolabe degree ring.
    put!(out, r#"<g class="orbit-outer">"#);
    put!(
        out,
        r#"<circle cx="{center}" cy="{center}" r="302" class="astrolabe-ring"/>"#
    );
    for step in 0..36 {
        let angle = (step as f64) * TAU / 36.0;
        let (sin, cos) = angle.sin_cos();
        let (r_in, r_out, class) = if step % 9 == 0 {
            (288.0, 312.0, "tick-major")
        } else if step % 3 == 0 {
            (293.0, 306.0, "tick-mid")
        } else {
            (297.0, 302.0, "tick-minor")
        };
        let (x1, y1) = (center + r_in * cos, center + r_in * sin);
        let (x2, y2) = (center + r_out * cos, center + r_out * sin);
        put!(
            out,
            r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" class="{class}"/>"#
        );
    }
    put!(out, "</g>");

    // Two tilted orbital meridian planes.
    put!(
        out,
        r#"<g class="orbit-plane-a"><ellipse cx="{center}" cy="{center}" rx="286" ry="96" class="meridian-ember"/><circle cx="626" cy="{center}" r="2.8" class="orbital-bead ember"/></g>"#
    );
    put!(
        out,
        r#"<g class="orbit-plane-b"><ellipse cx="{center}" cy="{center}" rx="274" ry="82" class="meridian-signal"/><circle cx="66" cy="{center}" r="2.4" class="orbital-bead signal"/></g>"#
    );

    // Sacred Noetic Delta centered on (center, center) so its centroid coincides with the singularity.
    let tri_r = 278.0;
    let dx = tri_r * (3.0_f64.sqrt() / 2.0);
    let dy = tri_r * 0.5;
    let (ax, ay) = (center, center - tri_r);
    let (bx, by) = (center + dx, center + dy);
    let (cx_pt, cy_pt) = (center - dx, center + dy);
    put!(
        out,
        r#"<g class="noo-sigil"><path d="M{ax:.1} {ay:.1}L{bx:.1} {by:.1}H{cx_pt:.1}Z" class="sigil-delta"/><path d="M{center:.1} {:.1}L{:.1} {:.1}H{:.1}Z" class="sigil-counter"/><circle cx="{ax:.1}" cy="{ay:.1}" r="2.6" class="sigil-vertex ember"/><circle cx="{bx:.1}" cy="{by:.1}" r="2.4" class="sigil-vertex signal"/><circle cx="{cx_pt:.1}" cy="{cy_pt:.1}" r="2.4" class="sigil-vertex ember"/></g>"#,
        center + tri_r * 0.62,
        center + dx * 0.62,
        center - dy * 0.62,
        center - dx * 0.62,
    );

    // Back hemisphere links and minds (z < 0).
    put!(out, r#"<g class="noo-globe">"#);
    put!(
        out,
        r#"<circle cx="{center}" cy="{center}" r="{RADIUS}" class="rim"/>"#
    );
    for &(depth, _, a, b) in links.iter().filter(|l| l.0 < 0.0) {
        let (ax, ay, _) = project(a);
        let (bx, by, _) = project(b);
        let alpha = 0.05 + 0.16 * (depth + 1.0);
        put!(
            out,
            r#"<line x1="{ax:.1}" y1="{ay:.1}" x2="{bx:.1}" y2="{by:.1}" class="chord" stroke-opacity="{alpha:.2}"/>"#
        );
    }
    for &(i, v) in sorted_minds.iter().filter(|m| m.1[2] < 0.0) {
        emit_mind(&mut out, i, project(v));
    }

    // Central Omega singularity sitting inside the sphere between the back and front hemispheres.
    put!(
        out,
        r##"<g class="singularity"><circle cx="{center}" cy="{center}" r="42" fill="url(#noo-core)" class="core-glow"/><circle cx="{center}" cy="{center}" r="16" class="pulse-ring r1"/><circle cx="{center}" cy="{center}" r="16" class="pulse-ring r2"/><circle cx="{center}" cy="{center}" r="4.2" class="core-seed"/></g>"##
    );

    // Front hemisphere links, live synaptic pulses, and front minds (z >= 0).
    let mut pulse_slot = 0usize;
    for &(depth, key, a, b) in links.iter().filter(|l| l.0 >= 0.0) {
        let (ax, ay, _) = project(a);
        let (bx, by, _) = project(b);
        let alpha = 0.16 + 0.34 * depth;
        put!(
            out,
            r#"<line x1="{ax:.1}" y1="{ay:.1}" x2="{bx:.1}" y2="{by:.1}" class="chord" stroke-opacity="{alpha:.2}"/>"#
        );
        if depth > 0.22 && key.is_multiple_of(7) && pulse_slot < 20 {
            let tone = if pulse_slot.is_multiple_of(3) {
                "signal"
            } else {
                "ember"
            };
            let delay = (pulse_slot as f64 * 0.43) % 5.4;
            let dur = 3.6 + (pulse_slot % 5) as f64 * 0.65;
            put!(
                out,
                r#"<line x1="{ax:.1}" y1="{ay:.1}" x2="{bx:.1}" y2="{by:.1}" class="synapse {tone}" pathLength="100" style="--delay:{delay:.2}s;--dur:{dur:.2}s"/>"#
            );
            pulse_slot += 1;
        }
    }
    for &(i, v) in sorted_minds.iter().filter(|m| m.1[2] >= 0.0) {
        emit_mind(&mut out, i, project(v));
    }
    put!(out, "</g></svg>");
    out
}

fn emit_mind(out: &mut String, i: usize, (x, y, depth): (f64, f64, f64)) {
    let front = (depth + 1.0) / 2.0;
    let radius = 1.6 + 1.9 * front;
    if i % 11 == 3 {
        let wake = (i % 9) as f64 * 0.48;
        put!(
            out,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{radius:.1}" opacity="{:.2}" class="mind lit ember" style="--wake:{wake:.2}s"/>"#,
            0.5 + 0.5 * front
        );
    } else if i % 13 == 5 {
        let wake = (i % 7) as f64 * 0.61;
        put!(
            out,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{radius:.1}" opacity="{:.2}" class="mind lit signal" style="--wake:{wake:.2}s"/>"#,
            0.48 + 0.52 * front
        );
    } else {
        put!(
            out,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{radius:.1}" opacity="{:.2}" class="mind"/>"#,
            0.18 + 0.78 * front
        );
    }
}

/// Turn the sphere so its pole is not staring at the viewer.
fn tilt(v: [f64; 3]) -> [f64; 3] {
    let (sy, cy) = 0.62_f64.sin_cos();
    let (sx, cx) = 0.42_f64.sin_cos();
    let [x, y, z] = v;
    let turned = [cy * x + sy * z, y, -sy * x + cy * z];
    [turned[0], cx * y - sx * turned[2], sx * y + cx * turned[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sphere_is_the_same_every_time_and_keeps_its_size() {
        let first = noosphere();
        assert_eq!(first, noosphere());
        assert!(first.starts_with(r#"<svg class="sphere""#));
        assert!(first.ends_with("</svg>"));
        let minds = first.matches("class=\"mind").count();
        assert_eq!(minds, MINDS);
        assert!(
            first.contains("class=\"synapse "),
            "the sphere carries live thought pulses"
        );
        assert!(
            first.contains("class=\"sigil-delta\""),
            "the sacred delta frames the sphere"
        );
        // Every coordinate is inside the view box.
        for attr in ["x1=\"", "y1=\"", "x2=\"", "y2=\"", "cx=\"", "cy=\""] {
            for (pos, _) in first.match_indices(attr) {
                let start = pos + attr.len();
                let end = first[start..].find('"').unwrap() + start;
                let value: f64 = first[start..end].parse().unwrap();
                assert!((0.0..=SIZE).contains(&value), "{attr}{value} is off canvas");
            }
        }
    }
}
