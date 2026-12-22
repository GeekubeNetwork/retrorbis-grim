// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! Readable summaries of the text formats `.set` (rooms) and `.cos` (costumes).

#[derive(Debug, Default, Clone)]
pub struct Setup {
    pub name: String,
    pub background: String,
    pub zbuffer: String,
    pub position: String,
    pub interest: String,
    pub fov: String,
    pub roll: String,
    pub nclip: String,
    pub fclip: String,
}

#[derive(Debug, Default, Clone)]
pub struct Sector {
    pub name: String,
    pub kind: String,
    pub height: String,
    pub vertices: Vec<[f32; 3]>,
}

#[derive(Debug, Default, Clone)]
pub struct Light {
    pub name: String,
    pub kind: String,
    pub position: String,
    pub direction: String,
    pub intensity: String,
    pub umbra: String,
    pub penumbra: String,
    pub color: String,
}

#[derive(Debug, Default)]
pub struct SetSummary {
    pub colormaps: Vec<String>,
    pub setups: Vec<Setup>,
    pub declared_setups: Option<u32>,
    pub lights: usize,
    pub sectors: usize,
    pub sector_types: Vec<(String, usize)>,
    pub sector_list: Vec<Sector>,
    pub light_list: Vec<Light>,
}

fn latin1(d: &[u8]) -> String {
    d.iter().map(|&c| c as char).collect()
}

pub fn parse_set(d: &[u8]) -> Result<SetSummary, String> {
    let s = latin1(d);
    if !s.contains("section:") {
        return Err("no 'section:' (not a text .set)".into());
    }
    let mut out = SetSummary::default();
    let mut section = String::new();
    let mut cur: Option<Setup> = None;
    let mut cur_sec: Option<Sector> = None;
    let mut cur_light: Option<Light> = None;
    let mut types: std::collections::BTreeMap<String, usize> = Default::default();
    for line in s.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let mut it = line.split_whitespace();
        let key = match it.next() {
            Some(k) => k,
            None => continue,
        };
        let rest: Vec<&str> = it.collect();
        if key == "section:" {
            section = rest.first().unwrap_or(&"").to_string();
            continue;
        }
        match (section.as_str(), key) {
            ("colormaps", "colormap") => out.colormaps.push(rest.join(" ")),
            ("setups", "numsetups") => out.declared_setups = rest.first().and_then(|v| v.parse().ok()),
            ("setups", "setup") => {
                if let Some(c) = cur.take() {
                    out.setups.push(c);
                }
                cur = Some(Setup { name: rest.join(" "), ..Default::default() });
            }
            ("setups", k) => {
                if let Some(c) = cur.as_mut() {
                    let v = rest.join(" ");
                    match k {
                        "background" => c.background = v,
                        "zbuffer" => c.zbuffer = v,
                        "position" => c.position = v,
                        "interest" => c.interest = v,
                        "fov" => c.fov = v,
                        "roll" => c.roll = v,
                        "nclip" => c.nclip = v,
                        "fclip" => c.fclip = v,
                        _ => {}
                    }
                }
            }
            ("lights", "light") => {
                out.lights += 1;
                if let Some(c) = cur_light.take() {
                    out.light_list.push(c);
                }
                cur_light = Some(Light { name: rest.join(" "), ..Default::default() });
            }
            ("lights", k) => {
                if let Some(c) = cur_light.as_mut() {
                    let v = rest.join(" ");
                    match k {
                        "type" => c.kind = v,
                        "position" => c.position = v,
                        "direction" => c.direction = v,
                        "intensity" => c.intensity = v,
                        "umbraangle" => c.umbra = v,
                        "penumbraangle" => c.penumbra = v,
                        "color" => c.color = v,
                        _ => {}
                    }
                }
            }
            ("sectors", "sector") => {
                out.sectors += 1;
                if let Some(c) = cur_sec.take() {
                    out.sector_list.push(c);
                }
                cur_sec = Some(Sector { name: rest.join(" "), ..Default::default() });
            }
            ("sectors", "type") => {
                *types.entry(rest.join(" ")).or_default() += 1;
                if let Some(c) = cur_sec.as_mut() {
                    c.kind = rest.join(" ");
                }
            }
            ("sectors", "height") => {
                if let Some(c) = cur_sec.as_mut() {
                    c.height = rest.join(" ");
                }
            }
            ("sectors", k) => {
                // "vertices: x y z" then continuation lines "x y z"
                let nums: Vec<&str> = if k == "vertices:" { rest.clone() } else { std::iter::once(k).chain(rest.iter().copied()).collect() };
                if (k == "vertices:" || k.parse::<f32>().is_ok()) && nums.len() >= 3 {
                    if let (Ok(x), Ok(y), Ok(z), Some(c)) = (nums[0].parse::<f32>(), nums[1].parse::<f32>(), nums[2].parse::<f32>(), cur_sec.as_mut()) {
                        c.vertices.push([x, y, z]);
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(c) = cur.take() {
        out.setups.push(c);
    }
    if let Some(c) = cur_sec.take() {
        out.sector_list.push(c);
    }
    if let Some(c) = cur_light.take() {
        out.light_list.push(c);
    }
    out.sector_types = types.into_iter().collect();
    Ok(out)
}

#[derive(Debug, Default)]
pub struct CosSummary {
    pub version: String,
    pub tags: Vec<String>,
    pub components: Vec<String>,
    pub chores: Vec<String>,
}

pub fn parse_cos(d: &[u8]) -> Result<CosSummary, String> {
    let s = latin1(d);
    let mut out = CosSummary::default();
    let mut section = String::new();
    for raw in s.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("costume") {
            out.version = line.to_string();
            continue;
        }
        if let Some(sec) = line.strip_prefix("section") {
            section = sec.trim().to_string();
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.first().map(|x| x.starts_with("num")).unwrap_or(false) {
            continue;
        }
        match section.as_str() {
            "tags" if f.len() >= 2 => out.tags.push(f[1..].join(" ")),
            "components" if f.len() >= 5 => out.components.push(f[4..].join(" ")),
            "chores" if f.len() >= 4 => out.chores.push(f[3..].join(" ")),
            _ => {}
        }
    }
    if !out.version.starts_with("costume") {
        return Err("missing 'costume' header".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn set_synthetic() {
        let s = b"section: colormaps\n numcolormaps 1\n colormap x.cmp\nsection: setups\n numsetups 1\n setup a\n background a.bm\n zbuffer a.zbm\nsection: sectors\n sector floor\n type walk\n";
        let r = parse_set(s).unwrap();
        assert_eq!(r.setups.len(), 1);
        assert_eq!(r.setups[0].zbuffer, "a.zbm");
        assert_eq!(r.sectors, 1);
    }
    #[test]
    fn set_sector_vertices_and_camera() {
        let s = b"section: setups\n numsetups 1\n setup a\n position 1 2 3\n roll 0.5\n fov 60\n nclip 0.01\n fclip 100\nsection: sectors\n sector s1\n type walk\n height 0.0\n numvertices 3\n vertices: 0 0 0\n 1 0 0\n 1 1 0\n";
        let r = parse_set(s).unwrap();
        assert_eq!((r.setups[0].roll.as_str(), r.setups[0].fclip.as_str()), ("0.5", "100"));
        assert_eq!(r.sector_list[0].vertices, vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]);
        assert_eq!(r.sector_list[0].kind, "walk");
    }
    #[test]
    fn set_lights_synthetic() {
        let s = b"section: lights\n numlights 2\n light l0\n type omni\n position 1 2 3\n direction 0 0 0\n intensity 0.5\n umbraangle 0\n penumbraangle 0\n color 15 15 15\n light sun\n type direct\n position 0 0 0\n direction 0 1 0\n intensity 0.2\n color 10 20 30\nsection: sectors\n sector s\n type walk\n";
        let r = parse_set(s).unwrap();
        assert_eq!(r.lights, 2);
        assert_eq!(r.light_list.len(), 2);
        assert_eq!((r.light_list[0].kind.as_str(), r.light_list[0].position.as_str(), r.light_list[0].color.as_str()), ("omni", "1 2 3", "15 15 15"));
        assert_eq!((r.light_list[1].name.as_str(), r.light_list[1].direction.as_str(), r.light_list[1].intensity.as_str()), ("sun", "0 1 0", "0.2"));
        assert_eq!(r.sector_list.len(), 1);
    }
    #[test]
    fn cos_synthetic() {
        let s = b"costume v0.1\nsection tags\n numtags 1\n 0 'MMDL' mm Model\nsection components\n numcomponents 1\n 0 0 0 -1 thing.3do\nsection chores\n numchores 1\n 0 100 1 idle\n";
        let r = parse_cos(s).unwrap();
        assert_eq!(r.components, vec!["thing.3do"]);
        assert_eq!(r.chores, vec!["idle"]);
    }
}
