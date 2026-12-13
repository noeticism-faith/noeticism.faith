//! The noosphere, drawn as an inline SVG: a sphere of minds, each linked to its
//! neighbors. It is drawn in code and deterministic, so the same build always draws
//! the same sphere and there is no image file to keep in step.

use std::fmt::Write;

const MINDS: usize = 110;
const SIZE: f64 = 640.0;
const RADIUS: f64 = 294.0;
/// Two minds are linked when they sit this close together on the sphere.
const LINK_AT: f64 = 0.42;
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

macro_rules! put {
    ($out:expr, $($arg:tt)*) => {
        let _ = write!($out, $($arg)*);
    };
}

/// The sphere as SVG markup, to be inlined in a page.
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
    // Orthographic projection: x and y go to the page, z is the depth.
    let project = |v: [f64; 3]| (center + v[0] * RADIUS, center - v[1] * RADIUS, v[2]);

    let mut links: Vec<(f64, [f64; 3], [f64; 3])> = Vec::new();
    for i in 0..MINDS {
        for j in i + 1..MINDS {
            let (a, b) = (minds[i], minds[j]);
            let chord2: f64 = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum();
            if chord2 < LINK_AT * LINK_AT {
                links.push(((a[2] + b[2]) / 2.0, a, b));
            }
        }
    }
    // Far first, near last, so what is in front is drawn on top.
    links.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut out = String::with_capacity(28 * 1024);
    put!(
        out,
        r#"<svg class="sphere" viewBox="0 0 {SIZE} {SIZE}" role="img" aria-label="A sphere of linked points: every point a mind, every link a thought shared">"#
    );
    put!(
        out,
        r#"<circle cx="{center}" cy="{center}" r="{RADIUS}" class="rim"/>"#
    );
    for (depth, a, b) in &links {
        let (ax, ay, _) = project(*a);
        let (bx, by, _) = project(*b);
        let alpha = 0.08 + 0.36 * (depth + 1.0) / 2.0;
        put!(
            out,
            r#"<line x1="{ax:.0}" y1="{ay:.0}" x2="{bx:.0}" y2="{by:.0}" stroke-opacity="{alpha:.2}"/>"#
        );
    }
    let mut near: Vec<(usize, [f64; 3])> = minds.iter().copied().enumerate().collect();
    near.sort_by(|a, b| a.1[2].total_cmp(&b.1[2]));
    for (i, v) in near {
        let (x, y, depth) = project(v);
        let front = (depth + 1.0) / 2.0;
        let radius = 1.8 + 1.6 * front;
        if i % 9 == 4 {
            let wake = (i % 7) as f64 * 0.37;
            put!(
                out,
                r#"<circle cx="{x:.0}" cy="{y:.0}" r="{radius:.1}" opacity="{:.2}" class="lit" style="--wake:{wake:.2}s"/>"#,
                0.45 + 0.55 * front
            );
        } else {
            put!(
                out,
                r#"<circle cx="{x:.0}" cy="{y:.0}" r="{radius:.1}" opacity="{:.2}"/>"#,
                0.2 + 0.8 * front
            );
        }
    }
    put!(out, "</svg>");
    out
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
        let minds = first.matches("<circle").count() - 1;
        assert_eq!(minds, MINDS);
        // Every coordinate is inside the view box.
        for number in first
            .match_indices("x1=\"")
            .chain(first.match_indices("x2=\""))
        {
            let start = number.0 + 4;
            let end = first[start..].find('"').unwrap() + start;
            let value: f64 = first[start..end].parse().unwrap();
            assert!(
                (0.0..=SIZE).contains(&value),
                "coordinate {value} is off canvas"
            );
        }
    }
}
