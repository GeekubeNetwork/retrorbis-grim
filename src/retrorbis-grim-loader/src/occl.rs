// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Parses `occl` rows from `retrorbis_grim-scene.tsv`: polygon of a static foreground object painted
//! into the background (e.g. pipe in mo_0_ddtws) that the game draws from a separate object `.zbm`
//! rather than the background R16F depth map. Pixels inside the polygon count as occluded (`vis() = false`):
//! no probe, no halo over it, and behind-particles stay hidden. Active only when `scene_occl` is enabled.
//! Format: `room<TAB>occl<TAB>name<TAB>polygon[<TAB>note]`, polygon = 3..8 `u,v` vertices (4:3, y top-down) separated by `;`.
//! A only line `occl` for room (the successive: warning, ignored). Code our.

pub const MAX_OCC: usize = 8;
pub const OCCL_HEADER: &str = "room\toccl\tname\tpolygon\tnote";

#[derive(Clone, Debug, PartialEq)]
pub struct Occl {
    pub room: String,
    pub name: String,
    pub poly: Vec<(f32, f32)>,
}

/// true if the row is of type occl (read by `parse_occl`; `parse_scene` skips it without warning)
pub fn is_occl_row(l: &str) -> bool {
    let t = l.split('\t').nth(1).map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    matches!(t.as_str(), "occl" | "occlusore")
}

pub fn parse_occl(text: &str) -> (Vec<Occl>, Vec<String>) {
    let (mut out, mut warn) = (Vec::<Occl>::new(), Vec::new());
    for (n, line) in text.lines().enumerate() {
        let l = line.trim_end_matches('\r');
        if l.trim().is_empty() || l.trim_start().starts_with('#') || l.starts_with("room\t") || l.starts_with("stanza\t") || !is_occl_row(l) {
            continue;
        }
        match parse_row(l) {
            Ok(o) => {
                if out.iter().any(|x| x.room == o.room) {
                    warn.push(format!("scene table line {}: second occl line for {}: line ignored", n + 1, o.room));
                } else {
                    out.push(o);
                }
            }
            Err(e) => warn.push(format!("scene table line {}: {}: line skipped", n + 1, e)),
        }
    }
    (out, warn)
}

fn parse_row(l: &str) -> Result<Occl, String> {
    let c: Vec<&str> = l.split('\t').map(|s| s.trim()).collect();
    if c.len() != 4 && c.len() != 5 {
        return Err(format!("occl: {} columns (need 4, +1 optional note: {})", c.len(), OCCL_HEADER.replace('\t', ", ")));
    }
    let room = crate::wdiag::room_key(c[0]);
    if room.is_empty() || !room.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return Err(format!("room '{}' not valid", c[0]));
    }
    let name = c[2].to_string();
    if name.is_empty() || name.len() > 31 {
        return Err(format!("name '{}' empty or longer than 31", name));
    }
    let mut poly = Vec::new();
    for v in c[3].split(';').filter(|s| !s.trim().is_empty()) {
        let Some((x, y)) = v.split_once(',') else { return Err(format!("vertex '{}' without a comma", v)) };
        let (x, y): (f32, f32) = (x.trim().parse().map_err(|_| format!("vertice '{}'", v))?, y.trim().parse().map_err(|_| format!("vertice '{}'", v))?);
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return Err(format!("vertex '{}' outside 0..1", v));
        }
        poly.push((x, y));
    }
    if poly.len() < 3 || poly.len() > MAX_OCC {
        return Err(format!("occl polygon with {} vertices (3..{} needed)", poly.len(), MAX_OCC));
    }
    if crate::scene::poly_area(&poly).abs() < 1e-4 {
        return Err("degenerate occl polygon (area ~0)".to_string());
    }
    Ok(Occl { room, name, poly })
}

pub fn occl_for<'a>(rows: &'a [Occl], room: &str) -> Option<&'a Occl> {
    let k = crate::wdiag::room_key(room);
    rows.iter().find(|o| o.room == k)
}

/// puts the polygon into the struct passed to native/retrorbis_grim_scene.cpp (u, v 4:3 with y from top; the C++ side carries them in GL px).
/// `on` = `scene_occl` on: off -> nocc = 0 (same behaviour as before).
pub fn apply(nl: &mut crate::lights::NativeLights, o: Option<&Occl>, on: bool) {
    nl.nocc = 0;
    nl.occ = [[0.0; 2]; MAX_OCC];
    if let (Some(o), true) = (o, on) {
        for (i, &(u, v)) in o.poly.iter().take(MAX_OCC).enumerate() {
            nl.occ[i] = [u, v];
        }
        nl.nocc = o.poly.len().min(MAX_OCC) as i32;
    }
}

/// polygon in px GL (y from bottom), as the computes the C++: x = u*W, y = (1 - v)*H
pub fn occ_px(nl: &crate::lights::NativeLights, w: i32, h: i32) -> Vec<[f32; 2]> {
    (0..nl.nocc.clamp(0, MAX_OCC as i32) as usize).map(|i| [nl.occ[i][0] * w as f32, (1.0 - nl.occ[i][1]) * h as f32]).collect()
}

/// Even-odd point-in-polygon test matching shader `inocc()` (same formula as `inpoly()` in FS_REFL).
pub fn inside(p: &[[f32; 2]], x: f32, y: f32) -> bool {
    if p.len() < 3 {
        return false;
    }
    let mut c = false;
    let mut j = p.len() - 1;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[j]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

/// GLSL common to the 4 shaders with vis(): `u_nocc` (0 = no polygon), `u_occp[8]` in GL px
pub const GLSL_OCC: &str = "uniform int u_nocc;         // Polygon vertices for occlusion (0 = none)
uniform vec2 u_occp[8];     // Occlusion polygon in GL px
bool inocc(vec2 p) {
    bool c = false;
    int j = u_nocc - 1;
    for (int i = 0; i < 8; i++) {
        if (i >= u_nocc) break;
        vec2 a = u_occp[i]; vec2 b = u_occp[j];
        if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;
        j = i;
    }
    return c;
}
";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::NativeLights;
    const TUBO: &str = "mo_0_ddtws\toccl\ttubo_primo_piano\t0.000,0.744;0.188,0.744;0.252,0.815;0.428,0.887;0.484,0.852;0.777,0.998;0.778,1.000;0.002,1.000\tnota";

    fn tubo() -> String {
        TUBO.to_string()
    }

    #[test]
    fn parse_occl_rows() {
        let t = format!("room\ttype\n# c\n{}\nmo_0_ddtws\tfloor\t0.66\t0.50\t0.72\t0.5\t0.25\t0\t0.12\t0.2,0.7;0.4,0.66;0.5,0.8\n", tubo());
        let (o, w) = parse_occl(&t);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(o.len(), 1);
        assert_eq!((o[0].room.as_str(), o[0].name.as_str(), o[0].poly.len()), ("mo_0_ddtws", "tubo_primo_piano", 8));
        // occl rows do not affect surfaces, lamps, or particles
        let (rows, ws) = crate::scene::parse_scene(&t);
        assert!(ws.is_empty(), "{:?}", ws);
        assert_eq!(rows.len(), 1);
        let (l, p, wl) = crate::lights::parse_lights(&t);
        assert!(l.is_empty() && p.is_empty() && wl.is_empty());
        // second row: ignored; errors: skipped
        let bad = format!("{}\n{}\nmo_0_ddtws\toccl\tx\t0.1,0.1;0.2,0.2\nha_0\toccl\ty\t0.1,0.1;0.2,0.2;1.5,0.3\nha_0\toccl\t\t0.1,0.1;0.9,0.1;0.5,0.9\nha_0\toccl\tz\t0.1,0.1;0.1,0.2;0.1,0.3\nha_0\toccl\tz\n", tubo(), tubo());
        let (o2, w2) = parse_occl(&bad);
        assert_eq!(o2.len(), 1);
        assert_eq!(w2.len(), 6, "{:?}", w2);
        assert!(w2[0].contains("second occl line"));
        let (_, ws2) = crate::scene::parse_scene(&bad);
        assert!(ws2.is_empty(), "parse_scene skips occl rows: {:?}", ws2);
        assert!(occl_for(&o, "MO_0_DDTWS.bm").is_some() && occl_for(&o, "ha_0_mnyws").is_none());
    }

    #[test]
    fn inside_and_apply() {
        let (o, _) = parse_occl(&tubo());
        let mut nl = NativeLights::none();
        apply(&mut nl, o.first(), true);
        assert_eq!(nl.nocc, 8);
        let p = occ_px(&nl, 1920, 1440);
        // inside: bottom left (u 0.05, v 0.9) -> GL y = 0.1*1440; outside: top, and to the right of the pipeline
        assert!(inside(&p, 0.05 * 1920.0, 0.1 * 1440.0));
        assert!(!inside(&p, 0.05 * 1920.0, 0.5 * 1440.0));
        assert!(!inside(&p, 0.95 * 1920.0, 0.05 * 1440.0));
        assert!(!inside(&p[..2], 10.0, 10.0), "fewer than 3 vertices: never inside");
        apply(&mut nl, o.first(), false);
        assert_eq!(nl.nocc, 0, "scene_occl off: no polygons");
        apply(&mut nl, None, true);
        assert_eq!((nl.nocc, nl.occ), (0, [[0.0; 2]; MAX_OCC]));
    }

    #[test]
    fn glsl_same_formula_as_inpoly() {
        assert!(crate::scene::FS_REFL.contains("if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;"));
        assert!(GLSL_OCC.contains("if (((a.y > p.y) != (b.y > p.y)) && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) c = !c;"));
    }
}

#[cfg(test)]
mod tests_shader_twin {
    use super::*;
    use crate::scene::Mask;
    const ADD: &str = "    if (u_nocc >= 3 && inocc(vec2(q) + 0.5)) return false;";

    #[test]
    fn four_shaders_have_same_test() {
        for (n, s) in [("FS_PMIP", crate::lights::FS_PMIP), ("FS_GLOW", crate::lights::FS_GLOW), ("FS_PART", crate::particles::FS_PART), ("FS_REFL", crate::scene::FS_REFL)] {
            assert!(s.contains(GLSL_OCC), "{}: missing inocc()", n);
            assert_eq!(s.matches(ADD).count(), 1, "{}: vis()/visat() missing occl check", n);
        }
    }

    #[test]
    fn mask_twin_hides_inside_only() {
        let (w, h) = (64, 48);
        let z = vec![0.5f32; (w * h) as usize];
        let poly = [[0.0, 0.0], [32.0, 0.0], [32.0, 24.0], [0.0, 24.0]]; // bottom-left quadrant (GL)
        let m = Mask { w, h, z: &z, bg: None, occ: &poly };
        assert!(!m.vis(5, 5) && m.vis(40, 5) && m.vis(5, 30));
        let m0 = Mask { w, h, z: &z, bg: None, occ: &[] };
        assert!((0..h).all(|y| (0..w).all(|x| m0.vis(x, y))), "without occl row: matches the table without the row");
        let zero = vec![0.0f32; (w * h) as usize];
        assert!(!Mask { w, h, z: &zero, bg: None, occ: &poly }.vis(40, 5), "z = 0 remains hidden");
    }
}

#[cfg(test)]
mod tests_proposta {
    /// the repo table has 1 occl row (mo_0_ddtws) and all parsers read it without warnings
    #[test]
    fn repo_table_one_occl_row() {
        let t = include_str!("../retrorbis_grim-scene.tsv");
        let (o, w) = super::parse_occl(t);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(o.len(), 1);
        assert_eq!((o[0].room.as_str(), o[0].poly.len()), ("mo_0_ddtws", 8));
        let (rows, ws) = crate::scene::parse_scene(t);
        let (l, p, wl) = crate::lights::parse_lights(t);
        let (e, wp) = crate::particles::parse_particles(t);
        assert!(ws.is_empty() && wl.is_empty() && wp.is_empty());
        // Full scene table row counts across Years 1-4 (surfaces, lamps, probes, emitters).
        // Includes all calibrated lamps, cones, probes, and particles.
        assert_eq!((rows.len(), l.len(), p.len(), e.len()), (68, 288, 128, 128), "scene table counts (surfaces, lamps, probes, emitters)");
    }

    /// Verifies that every row of the local proposal report passes the loader parsers (optional local report).
    #[test]
    fn proposal_259_rows_valid_if_present() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reports/step18/PROPOSTA_259.tsv");
        let Ok(t) = std::fs::read_to_string(p) else { return };
        let (rows, w1) = crate::scene::parse_scene(&t);
        let (lamps, probes, w2) = crate::lights::parse_lights(&t);
        let (parts, w3) = crate::particles::parse_particles(&t);
        let (occ, w4) = super::parse_occl(&t);
        assert!(w1.is_empty() && w2.is_empty() && w3.is_empty() && w4.is_empty(), "{:?} {:?} {:?} {:?}", w1.first(), w2.first(), w3.first(), w4.first());
        let n = t.lines().filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("room\t") && !l.starts_with("stanza\t")).count();
        assert_eq!(rows.len() + lamps.len(), n, "every row parsed");
        assert!(probes.is_empty() && parts.is_empty() && occ.is_empty());
    }
}
