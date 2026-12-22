// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
use retrorbis_grim_formats::{bm, gltf, lua, mat, mcb, model, png, text};
use retrorbis_grim_lab::{ext_of, md5::md5_hex, Lab};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type R<T> = Result<T, Box<dyn std::error::Error>>;

fn usage() -> ExitCode {
    eprintln!("usage: retrorbis-grim-cli list <file.lab> | inventory <dir> <outdir> | extract <file.lab> <outdir> <ext,..>\n  | head <file> [n] | bm2png <in.bm|zbm> <out-prefix> | 3do2gltf <in.3do> <out.gltf>\n  | set-dump <in.set> | cos-dump <in.cos> | lua-inspect <in.lua> | check-all <extracted-dir> <out.tsv> [types]\n  | mat2png <in.mat> <in.cmp> <out-prefix> | mat2png-all <extracted-dir> <outdir> <out.tsv>\n  | mcb2png <in.mcb> <out.png> | mcb2png-all <dir-with-mcb> <outdir> <out.tsv>\n  | 3do2gltf-tex <in.3do> <out.gltf> <in.cmp> <extracted-dir> [hd-png-dir]\n  | set-cameras <in.set> <out.tsv> | set-sectors <in.set> <out.tsv> | set-lights <in.set> <out.tsv> | zbm-scale <in.zbm> <factor> <out-prefix> | bm-hash-all <extracted-dir> <out.tsv>");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 2 {
        return usage();
    }
    let res = match a[1].as_str() {
        "list" if a.len() == 3 => cmd_list(Path::new(&a[2])),
        "inventory" if a.len() == 4 => cmd_inventory(Path::new(&a[2]), Path::new(&a[3])),
        "extract" if a.len() == 5 => cmd_extract(Path::new(&a[2]), Path::new(&a[3]), &a[4]),
        "head" if a.len() >= 3 => cmd_head(Path::new(&a[2]), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(256)),
        "bm2png" if a.len() == 4 => cmd_bm2png(Path::new(&a[2]), &a[3]),
        "3do2gltf" if a.len() == 4 => cmd_3do2gltf(Path::new(&a[2]), Path::new(&a[3])),
        "set-dump" if a.len() == 3 => cmd_set_dump(Path::new(&a[2])),
        "cos-dump" if a.len() == 3 => cmd_cos_dump(Path::new(&a[2])),
        "lua-inspect" if a.len() == 3 => cmd_lua(Path::new(&a[2])),
        "set-cameras" if a.len() == 4 => cmd_set_cameras(Path::new(&a[2]), Path::new(&a[3])),
        "set-lights" if a.len() == 4 => cmd_set_lights(Path::new(&a[2]), Path::new(&a[3])),
        "set-sectors" if a.len() == 4 => cmd_set_sectors(Path::new(&a[2]), Path::new(&a[3])),
        "bm-hash-all" if a.len() == 4 => cmd_bm_hash_all(Path::new(&a[2]), Path::new(&a[3])),
        "zbm-scale" if a.len() == 5 => a[3].parse::<usize>().map_err(|e| e.into()).and_then(|f| cmd_zbm_scale(Path::new(&a[2]), f, &a[4])),
        "check-all" if a.len() == 4 => cmd_check_all(Path::new(&a[2]), Path::new(&a[3]), STEP1_TYPES),
        "check-all" if a.len() == 5 => cmd_check_all(Path::new(&a[2]), Path::new(&a[3]), &a[4]),
        "mat2png" if a.len() == 5 => cmd_mat2png(Path::new(&a[2]), Path::new(&a[3]), &a[4]),
        "mat2png-all" if a.len() == 5 => cmd_mat2png_all(Path::new(&a[2]), Path::new(&a[3]), Path::new(&a[4])),
        "mcb2png" if a.len() == 4 => cmd_mcb2png(Path::new(&a[2]), Path::new(&a[3])).map(|_| ()),
        "mcb2png-all" if a.len() == 5 => cmd_mcb2png_all(Path::new(&a[2]), Path::new(&a[3]), Path::new(&a[4])),
        "3do2gltf-tex" if a.len() == 6 || a.len() == 7 => cmd_3do2gltf_tex(Path::new(&a[2]), Path::new(&a[3]), Path::new(&a[4]), Path::new(&a[5]), a.get(6).map(Path::new)),
        _ => return usage(),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_list(p: &Path) -> R<()> {
    let lab = Lab::open(p)?;
    println!("# {} version=0x{:x} entries={} size={}", p.display(), lab.version, lab.entries.len(), lab.file_size);
    for e in &lab.entries {
        println!("{}\t{}\t{}", e.name, e.offset, e.size);
    }
    Ok(())
}

fn lab_files(dir: &Path) -> R<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("lab")).unwrap_or(false))
        .collect();
    v.sort();
    Ok(v)
}

/// Listing (name, offset, size, md5) of every entry of every LAB + bounds checks.
fn cmd_inventory(dir: &Path, out: &Path) -> R<()> {
    fs::create_dir_all(out)?;
    let mut summary = fs::File::create(out.join("lab-summary.tsv"))?;
    writeln!(summary, "lab\tversion\tentries\tfile_bytes\tsum_entry_bytes\tdata_start\tout_of_bounds\toverlaps\tdup_names\tbounds_ok")?;
    let mut by_ext: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for p in lab_files(dir)? {
        let lab = Lab::open(&p)?;
        let rep = lab.check_bounds();
        let fname = p.file_name().unwrap().to_string_lossy().to_string();
        let mut f = fs::File::create(out.join(format!("{fname}.tsv")))?;
        writeln!(f, "name\toffset\tsize\tmd5")?;
        for e in &lab.entries {
            let data = lab.read(e)?;
            writeln!(f, "{}\t{}\t{}\t{}", e.name, e.offset, e.size, md5_hex(&data))?;
            let s = by_ext.entry(format!("{fname}:{}", ext_of(&e.name))).or_default();
            s.0 += 1;
            s.1 += e.size as u64;
        }
        writeln!(
            summary,
            "{fname}\t0x{:x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            lab.version, rep.entries, lab.file_size, rep.sum_sizes, rep.data_start,
            rep.out_of_bounds.len(), rep.overlaps, rep.duplicate_names, rep.ok(lab.file_size)
        )?;
        eprintln!("{fname}: {} entries, bounds_ok={}", rep.entries, rep.ok(lab.file_size));
    }
    let mut f = fs::File::create(out.join("lab-types.tsv"))?;
    writeln!(f, "lab\text\tcount\tbytes")?;
    for (k, (n, b)) in by_ext {
        let (lab, ext) = k.split_once(':').unwrap();
        writeln!(f, "{lab}\t{ext}\t{n}\t{b}")?;
    }
    Ok(())
}

fn cmd_extract(p: &Path, out: &Path, exts: &str) -> R<()> {
    let want: Vec<String> = exts.split(',').map(|s| s.trim().to_ascii_lowercase()).collect();
    let lab = Lab::open(p)?;
    let mut n = 0usize;
    let mut bytes = 0u64;
    for e in &lab.entries {
        let ext = ext_of(&e.name);
        if !want.iter().any(|w| w == &ext || w == "*") {
            continue;
        }
        if e.name.contains('/') || e.name.contains('\\') || e.name.contains("..") {
            return Err(format!("unsafe entry name {:?}", e.name).into());
        }
        let lab_name = p.file_name().unwrap().to_string_lossy().to_string();
        let dir = out.join(&lab_name).join(&ext);
        fs::create_dir_all(&dir)?;
        let target = dir.join(&e.name);
        if target.exists() {
            return Err(format!("refusing to overwrite {}", target.display()).into());
        }
        fs::write(&target, lab.read(e)?)?;
        n += 1;
        bytes += e.size as u64;
    }
    eprintln!("{}: extracted {n} files, {bytes} bytes", p.display());
    Ok(())
}

fn cmd_head(p: &Path, n: usize) -> R<()> {
    let d = fs::read(p)?;
    for (i, c) in d[..n.min(d.len())].chunks(16).enumerate() {
        let hex: Vec<String> = c.iter().map(|b| format!("{b:02x}")).collect();
        let asc: String = c.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
        println!("{:04x}  {:<48} {}", i * 16, hex.join(" "), asc);
    }
    Ok(())
}

fn no_overwrite(p: &Path) -> R<()> {
    if p.exists() {
        return Err(format!("refusing to overwrite {}", p.display()).into());
    }
    Ok(())
}

/// Writes <prefix>.png (first image) and <prefix>_<i>.png for extra images.
fn cmd_bm2png(p: &Path, prefix: &str) -> R<()> {
    let b = bm::parse(&fs::read(p)?)?;
    for (i, img) in b.images.iter().enumerate() {
        let out = if i == 0 { format!("{prefix}.png") } else { format!("{prefix}_{i}.png") };
        no_overwrite(Path::new(&out))?;
        let note = if b.format == 5 {
            let (g, lo, hi) = bm::depth_to_gray(&img.pixels);
            png::write(Path::new(&out), img.width, img.height, 1, &g)?;
            format!("depth range {lo}..{hi}")
        } else {
            png::write(Path::new(&out), img.width, img.height, 3, &bm::rgb565_to_rgb(&img.pixels))?;
            "rgb565".to_string()
        };
        println!("{}\timage {i}\t{}x{}\tcodec {}\tformat {}\t{note}\t{out}", p.display(), img.width, img.height, b.codec, b.format);
    }
    Ok(())
}

fn cmd_3do2gltf(p: &Path, out: &Path) -> R<()> {
    let m = model::parse(&fs::read(p)?)?;
    no_overwrite(out)?;
    let (json, st) = gltf::to_gltf(&m);
    fs::write(out, json)?;
    println!(
        "{}\tname {}\tmaterials {}\tmeshes {}\tnodes {}\tverts {}\ttris {}\tgltf_nodes {}\tgltf_tris {}\ttrailing {}\t{}",
        p.display(), m.name, m.materials.len(), m.geosets.first().map(|g| g.len()).unwrap_or(0), m.nodes.len(),
        m.vertex_count(), m.triangle_count(), st.nodes, st.triangles, m.trailing_bytes, out.display()
    );
    Ok(())
}

fn cmd_set_dump(p: &Path) -> R<()> {
    let s = text::parse_set(&fs::read(p)?)?;
    println!("# {}\ncolormaps: {:?}\nsetups declared {:?}, parsed {}\nlights: {}\nsectors: {} {:?}", p.display(), s.colormaps, s.declared_setups, s.setups.len(), s.lights, s.sectors, s.sector_types);
    println!("setup\tbackground\tzbuffer\tfov\tposition\tinterest");
    for u in &s.setups {
        println!("{}\t{}\t{}\t{}\t{}\t{}", u.name, u.background, u.zbuffer, u.fov, u.position, u.interest);
    }
    Ok(())
}

fn cmd_cos_dump(p: &Path) -> R<()> {
    let c = text::parse_cos(&fs::read(p)?)?;
    println!("# {}\n{}\ntags: {:?}\ncomponents: {:?}\nchores: {:?}", p.display(), c.version, c.tags, c.components, c.chores);
    Ok(())
}

fn cmd_lua(p: &Path) -> R<()> {
    let d = fs::read(p)?;
    let i = lua::inspect(&d)?;
    println!("# {}\nbytes {}\theader {}\tversion 0x{:02x}\tstrings {}\nasset refs: {:?}", p.display(), d.len(), i.header_hex, i.version, i.strings.len(), lua::asset_refs(&i));
    Ok(())
}

/// Tries every parser on every extracted file; writes one row per file and prints totals.
/// Default check-all types = the step-1 set, so the step-1 TSV stays byte-identical (C11).
const STEP1_TYPES: &str = "bm,zbm,3do,set,cos,lua";

fn cmd_check_all(dir: &Path, out: &Path, types: &str) -> R<()> {
    no_overwrite(out)?;
    let want: Vec<String> = types.split(',').map(|s| s.trim().to_ascii_lowercase()).collect();
    let mut files = Vec::new();
    for lab in fs::read_dir(dir)? {
        let lab = lab?.path();
        if !lab.is_dir() { continue; }
        for t in fs::read_dir(&lab)? {
            let t = t?.path();
            if !t.is_dir() { continue; }
            let tn = t.file_name().unwrap().to_string_lossy().to_ascii_lowercase();
            if !want.iter().any(|w| w == &tn) { continue; }
            for f in fs::read_dir(&t)? { files.push(f?.path()); }
        }
    }
    files.sort();
    let mut tot: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut w = fs::File::create(out)?;
    writeln!(w, "file\ttype\tok\tdetail")?;
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let ext = ext_of(&name);
        let d = fs::read(f)?;
        let r: Result<String, String> = match ext.as_str() {
            "bm" | "zbm" => bm::parse(&d).map(|b| format!("{} img, {}x{}, codec {}, format {}, trailing {}", b.images.len(), b.images[0].width, b.images[0].height, b.codec, b.format, b.trailing_bytes)),
            "3do" => model::parse(&d).and_then(|m| if m.trailing_bytes == 0 { Ok(format!("{} meshes, {} nodes, {} tris", m.geosets.first().map(|g| g.len()).unwrap_or(0), m.nodes.len(), m.triangle_count())) } else { Err(format!("{} trailing bytes", m.trailing_bytes)) }),
            "set" => text::parse_set(&d).map(|s| format!("{} setups, {} sectors, {} lights", s.setups.len(), s.sectors, s.lights)),
            "cos" => text::parse_cos(&d).map(|c| format!("{} components, {} chores", c.components.len(), c.chores.len())),
            "lua" => lua::inspect(&d).map(|i| format!("version 0x{:02x}, {} strings", i.version, i.strings.len())),
            "mat" => mat::parse_mat(&d).map(|m| format!("{} img, {}x{}, transparent {}, trailing {}", m.images.len(), m.images[0].width, m.images[0].height, m.images[0].transparent, m.trailing_bytes)),
            "cmp" => mat::parse_cmp(&d).map(|_| "256 colours".to_string()),
            "mcb" => mcb::parse_mcb(&d).map(|h| format!("{}x{}, {} mips, {}", h.width, h.height, h.mips, h.fourcc)),
            _ => Err("unknown type".into()),
        };
        let rel = f.strip_prefix(dir).unwrap_or(f).display().to_string();
        let e = tot.entry(ext.clone()).or_default();
        match r {
            Ok(s) => { e.0 += 1; writeln!(w, "{rel}\t{ext}\ttrue\t{s}")?; }
            Err(s) => { e.1 += 1; writeln!(w, "{rel}\t{ext}\tfalse\t{s}")?; }
        }
    }
    for (k, (ok, bad)) in &tot {
        println!("{k}\tok {ok}\tfail {bad}");
    }
    Ok(())
}

/// Finds `<root>/<LAB>/<sub>/<name>` case-insensitively (first LAB in sorted order wins).
fn find_in(root: &Path, sub: &str, name: &str) -> R<Option<PathBuf>> {
    let mut labs: Vec<PathBuf> = fs::read_dir(root)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()).collect();
    labs.sort();
    for l in labs {
        let d = l.join(sub);
        if !d.is_dir() { continue; }
        let mut v: Vec<PathBuf> = fs::read_dir(&d)?.filter_map(|e| e.ok().map(|e| e.path())).collect();
        v.sort();
        if let Some(p) = v.into_iter().find(|p| p.file_name().map(|f| f.to_string_lossy().eq_ignore_ascii_case(name)).unwrap_or(false)) {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

fn files_of(root: &Path, sub: &str) -> R<Vec<PathBuf>> {
    let mut v = Vec::new();
    for l in fs::read_dir(root)? {
        let d = l?.path().join(sub);
        if d.is_dir() {
            for f in fs::read_dir(&d)? { v.push(f?.path()); }
        }
    }
    v.sort();
    Ok(v)
}

fn mat_images(p: &Path, cmp: &Path) -> R<(mat::Mat, Vec<Vec<u8>>)> {
    let m = mat::parse_mat(&fs::read(p)?)?;
    let pal = mat::parse_cmp(&fs::read(cmp)?)?;
    let v = m.images.iter().map(|i| mat::to_rgba(i, &pal)).collect();
    Ok((m, v))
}

/// <prefix>_<i>.png per image (RGBA).
fn cmd_mat2png(p: &Path, cmp: &Path, prefix: &str) -> R<()> {
    let (m, imgs) = mat_images(p, cmp)?;
    for (i, (im, px)) in m.images.iter().zip(&imgs).enumerate() {
        let out = format!("{prefix}_{i}.png");
        no_overwrite(Path::new(&out))?;
        png::write(Path::new(&out), im.width, im.height, 4, px)?;
        println!("{}\timage {i}\t{}x{}\ttransparent {}\t{out}", p.display(), im.width, im.height, im.transparent);
    }
    Ok(())
}

/// Palette choice per material (🔶 heuristic, recorded in the TSV):
/// 1) a costume (.cos) that names a 3DO using this material -> first .cmp named in that costume;
/// 2) otherwise the most common set colormap.
fn cmd_mat2png_all(root: &Path, outdir: &Path, tsv: &Path) -> R<()> {
    no_overwrite(tsv)?;
    fs::create_dir_all(outdir)?;
    let tokens = |d: &[u8], ext: &str| -> Vec<String> {
        let s = String::from_utf8_lossy(d).to_ascii_lowercase();
        let mut v = Vec::new();
        for (i, _) in s.match_indices(ext) {
            let st = s[..i].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).map(|x| x + 1).unwrap_or(0);
            if st < i { v.push(s[st..i + ext.len()].to_string()); }
        }
        v
    };
    let mut cmp_of_3do: BTreeMap<String, (String, String)> = BTreeMap::new();
    for c in files_of(root, "cos")? {
        let d = fs::read(&c)?;
        let cmps = tokens(&d, ".cmp");
        if let Some(first) = cmps.first() {
            for m in tokens(&d, ".3do") {
                cmp_of_3do.entry(m).or_insert((first.clone(), c.file_name().unwrap().to_string_lossy().to_string()));
            }
        }
    }
    let mut set_cmps: BTreeMap<String, usize> = BTreeMap::new();
    for s in files_of(root, "set")? {
        if let Ok(x) = text::parse_set(&fs::read(&s)?) {
            for c in x.colormaps { *set_cmps.entry(c.to_ascii_lowercase()).or_default() += 1; }
        }
    }
    let fallback = set_cmps.iter().max_by_key(|(k, v)| (**v, std::cmp::Reverse((*k).clone()))).map(|(k, _)| k.clone()).ok_or("no set colormap")?;
    let mut users: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for t in files_of(root, "3do")? {
        if let Ok(m) = model::parse(&fs::read(&t)?) {
            let tn = t.file_name().unwrap().to_string_lossy().to_ascii_lowercase();
            for mn in m.materials { users.entry(mn.to_ascii_lowercase()).or_default().push(tn.clone()); }
        }
    }
    let mut w = fs::File::create(tsv)?;
    writeln!(w, "mat\tlab\timages\twidth\theight\ttransparent\ttrailing\tcmp\tcmp_source\tused_by_3do\tpng")?;
    let (mut ok, mut bad, mut fb) = (0, 0, 0);
    for p in files_of(root, "mat")? {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let lab = p.parent().and_then(|x| x.parent()).and_then(|x| x.file_name()).unwrap().to_string_lossy().to_string();
        let lname = name.to_ascii_lowercase();
        let u = users.get(&lname).cloned().unwrap_or_default();
        let (cmp, src) = match u.iter().find_map(|t| cmp_of_3do.get(t).map(|x| (t, x))) {
            Some((t, (c, cos))) => (c.clone(), format!("cos:{cos} via {t}")),
            None => { fb += 1; (fallback.clone(), "fallback:most-common-set-colormap".to_string()) }
        };
        let cp = find_in(root, "cmp", &cmp)?.ok_or_else(|| format!("cmp {cmp} not found"))?;
        let used = if u.is_empty() { "-".to_string() } else { u.join(",") };
        let sub = outdir.join(&lab);
        fs::create_dir_all(&sub)?;
        let stem = name.rsplit_once('.').map(|x| x.0).unwrap_or(&name).to_string();
        match mat_images(&p, &cp) {
            Ok((m, imgs)) => {
                let mut outs = Vec::new();
                for (i, (im, px)) in m.images.iter().zip(&imgs).enumerate() {
                    let out = sub.join(format!("{stem}_{i}.png"));
                    no_overwrite(&out)?;
                    png::write(&out, im.width, im.height, 4, px)?;
                    outs.push(out.file_name().unwrap().to_string_lossy().to_string());
                }
                let i0 = &m.images[0];
                writeln!(w, "{name}\t{lab}\t{}\t{}\t{}\t{}\t{}\t{cmp}\t{src}\t{used}\t{}", m.images.len(), i0.width, i0.height, i0.transparent, m.trailing_bytes, outs.join(","))?;
                ok += 1;
            }
            Err(e) => { writeln!(w, "{name}\t{lab}\t-\t-\t-\t-\t-\t{cmp}\t{src}\t{used}\tERROR {e}")?; bad += 1; }
        }
    }
    println!("mat ok {ok}\tfail {bad}\tpalette fallback {fb} ({fallback})");
    Ok(())
}

fn cmd_mcb2png(p: &Path, out: &Path) -> R<mcb::Dds> {
    let d = fs::read(p)?;
    let h = mcb::parse_mcb(&d)?;
    let px = mcb::decode(&d, &h)?;
    no_overwrite(out)?;
    png::write(out, h.width, h.height, 4, &px)?;
    Ok(h)
}

fn cmd_mcb2png_all(dir: &Path, outdir: &Path, tsv: &Path) -> R<()> {
    no_overwrite(tsv)?;
    fs::create_dir_all(outdir)?;
    let mut v: Vec<PathBuf> = fs::read_dir(dir)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("mcb")).unwrap_or(false)).collect();
    v.sort();
    let mut w = fs::File::create(tsv)?;
    writeln!(w, "mcb\tmaterial\tindex\twidth\theight\tmips\tfourcc\tpng")?;
    let (mut ok, mut bad) = (0, 0);
    for p in v {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        // <material>.mat.<n>.mcb
        let base = name.trim_end_matches(".mcb").trim_end_matches(".MCB");
        let (mname, idx) = base.rsplit_once('.').unwrap_or((base, "-"));
        let out = outdir.join(format!("{base}.png"));
        match cmd_mcb2png(&p, &out) {
            Ok(h) => { writeln!(w, "{name}\t{mname}\t{idx}\t{}\t{}\t{}\t{}\t{}", h.width, h.height, h.mips, h.fourcc, out.file_name().unwrap().to_string_lossy())?; ok += 1; }
            Err(e) => { writeln!(w, "{name}\t{mname}\t{idx}\t-\t-\t-\t-\tERROR {e}")?; bad += 1; }
        }
    }
    println!("mcb ok {ok}\tfail {bad}");
    Ok(())
}

/// Textured glTF. Original texture = image 0 of each material with the given palette.
/// With `hd`: the image is `<hd>/<material>.0.png` (from mcb2png-all) when present, UVs still
/// normalised by the original material size.
fn cmd_3do2gltf_tex(p: &Path, out: &Path, cmp: &Path, root: &Path, hd: Option<&Path>) -> R<()> {
    let m = model::parse(&fs::read(p)?)?;
    no_overwrite(out)?;
    let pal = mat::parse_cmp(&fs::read(cmp)?)?;
    let mut tex = Vec::new();
    let mut notes = Vec::new();
    for name in &m.materials {
        let Some(mp) = find_in(root, "mat", name)? else {
            notes.push(format!("{name}:missing"));
            tex.push(None);
            continue;
        };
        let mm = mat::parse_mat(&fs::read(&mp)?)?;
        let i0 = &mm.images[0];
        let mut png_bytes = png::encode(i0.width, i0.height, 4, &mat::to_rgba(i0, &pal));
        let mut src = "orig";
        if let Some(h) = hd {
            let hp = h.join(format!("{}.0.png", name.to_ascii_lowercase()));
            let hp2 = h.join(format!("{name}.0.png"));
            if let Some(x) = [hp, hp2].into_iter().find(|x| x.exists()) {
                png_bytes = fs::read(x)?;
                src = "hd";
            } else {
                src = "orig(no-hd)";
            }
        }
        notes.push(format!("{name}:{}x{}:{src}", i0.width, i0.height));
        tex.push(Some(gltf::Tex { png: png_bytes, uv_w: i0.width as f32, uv_h: i0.height as f32, alpha: i0.transparent }));
    }
    let tag = if hd.is_some() { "HD textures" } else { "original textures" };
    let (json, st) = gltf::to_gltf_tex(&m, &tex, tag);
    fs::write(out, json)?;
    println!("{}\t{}\ttris {}\t{}\t{}", p.display(), tag, st.triangles, notes.join(" "), out.display());
    Ok(())
}

fn f3(v: &str) -> Vec<f64> {
    v.split_whitespace().filter_map(|x| x.parse().ok()).collect()
}

/// One row per setup: camera exactly as in the .set, plus derived FOVs (assumes the .set fov is
/// HORIZONTAL on a 4:3 image 🔶; vertical = 2 atan(tan(h/2) * 3/4); 16:9 horizontal keeps that vertical).
fn cmd_set_cameras(p: &Path, out: &Path) -> R<()> {
    no_overwrite(out)?;
    let s = text::parse_set(&fs::read(p)?)?;
    let mut w = fs::File::create(out)?;
    writeln!(w, "setup\tbackground\tzbuffer\tpos_x\tpos_y\tpos_z\tint_x\tint_y\tint_z\troll\tfov_set\tnclip\tfclip\tvfov_if_h_43\thfov_169_same_v")?;
    for u in &s.setups {
        let (pos, int) = (f3(&u.position), f3(&u.interest));
        let fov: f64 = u.fov.trim().parse().unwrap_or(f64::NAN);
        let v = 2.0 * ((fov.to_radians() / 2.0).tan() * 0.75).atan().to_degrees();
        let h169 = 2.0 * ((v.to_radians() / 2.0).tan() * 16.0 / 9.0).atan().to_degrees();
        writeln!(w, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.4}", u.name, u.background, u.zbuffer,
            pos[0], pos[1], pos[2], int[0], int[1], int[2], u.roll, u.fov, u.nclip, u.fclip, v, h169)?;
    }
    println!("{} setups -> {}", s.setups.len(), out.display());
    Ok(())
}

fn cmd_set_lights(p: &Path, out: &Path) -> R<()> {
    no_overwrite(out)?;
    let s = text::parse_set(&fs::read(p)?)?;
    let mut w = fs::File::create(out)?;
    writeln!(w, "light\ttype\tposition\tdirection\tintensity\tumbraangle\tpenumbraangle\tcolor")?;
    for c in &s.light_list {
        writeln!(w, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", c.name, c.kind, c.position, c.direction, c.intensity, c.umbra, c.penumbra, c.color)?;
    }
    println!("{} lights (declared count {}) -> {}", s.light_list.len(), s.lights, out.display());
    Ok(())
}

fn cmd_set_sectors(p: &Path, out: &Path) -> R<()> {
    no_overwrite(out)?;
    let s = text::parse_set(&fs::read(p)?)?;
    let mut w = fs::File::create(out)?;
    writeln!(w, "sector\ttype\theight\tnverts\tvertices_xyz")?;
    for c in &s.sector_list {
        let v: Vec<String> = c.vertices.iter().map(|q| format!("{},{},{}", q[0], q[1], q[2])).collect();
        writeln!(w, "{}\t{}\t{}\t{}\t{}", c.name, c.kind, c.height, c.vertices.len(), v.join(";"))?;
    }
    println!("{} sectors -> {}", s.sector_list.len(), out.display());
    Ok(())
}

/// Nearest-neighbour x`f` of a .zbm: `<prefix>_u16.bin` (little-endian u16, w*f x h*f) and
/// `<prefix>_preview.png` (8-bit). Verifies in place that every source pixel is an f x f block and
/// that the set of distinct depth values is unchanged.
fn cmd_zbm_scale(p: &Path, f: usize, prefix: &str) -> R<()> {
    let b = bm::parse(&fs::read(p)?)?;
    if b.format != 5 {
        return Err("not a depth bitmap (format != 5)".into());
    }
    let im = &b.images[0];
    let (w, h) = (im.width as usize, im.height as usize);
    let sc = bm::scale_nearest_u16(&im.pixels, w, h, f);
    let (nw, nh) = (w * f, h * f);
    let mut blocks_ok = true;
    'o: for y in 0..h {
        for x in 0..w {
            let v = im.pixels[y * w + x];
            for dy in 0..f {
                for dx in 0..f {
                    if sc[(y * f + dy) * nw + x * f + dx] != v {
                        blocks_ok = false;
                        break 'o;
                    }
                }
            }
        }
    }
    let a: std::collections::BTreeSet<u16> = im.pixels.iter().copied().collect();
    let c: std::collections::BTreeSet<u16> = sc.iter().copied().collect();
    let bin = format!("{prefix}_u16.bin");
    let pre = format!("{prefix}_preview.png");
    no_overwrite(Path::new(&bin))?;
    no_overwrite(Path::new(&pre))?;
    let mut raw = Vec::with_capacity(sc.len() * 2);
    for v in &sc {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    fs::write(&bin, raw)?;
    let (g, lo, hi) = bm::depth_to_gray(&sc);
    png::write(Path::new(&pre), nw as u32, nh as u32, 1, &g)?;
    println!("{}\t{}x{} -> {}x{}\tblocks_ok {}\tdistinct_src {}\tdistinct_dst {}\tsame_set {}\trange {}..{}\t{}", p.display(), w, h, nw, nh, blocks_ok, a.len(), c.len(), a == c, lo, hi, bin);
    if !blocks_ok || a != c {
        return Err("z-buffer scale check failed".into());
    }
    Ok(())
}

/// for every `.bm` 640x480 RGB565 (first image) writes `stem<TAB>md5 of the u16 bytes<TAB>md5 with flipped rows`.
/// Needed by the loader to recognise from the content which background the game is loading into GL.
fn cmd_bm_hash_all(dir: &Path, out: &Path) -> R<()> {
    no_overwrite(out)?;
    let mut rows: Vec<(String, String, String, String)> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)?.filter_map(|e| e.ok()) {
            if e.path().is_dir() {
                stack.push(e.path());
            }
        }
        dirs.push(d);
    }
    dirs.sort();
    for sd in dirs {
        let mut files: Vec<PathBuf> = fs::read_dir(&sd)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
        files.sort();
        for f in files {
            let is_bm = f.extension().map(|x| x.eq_ignore_ascii_case("bm")).unwrap_or(false);
            if !is_bm {
                continue;
            }
            let Ok(b) = bm::parse(&fs::read(&f)?) else { continue };
            if b.format != 1 {
                continue;
            }
            let im = &b.images[0];
            if im.width != 640 || im.height != 480 {
                continue;
            }
            let mut raw = Vec::with_capacity(im.pixels.len() * 2);
            for v in &im.pixels {
                raw.extend_from_slice(&v.to_le_bytes());
            }
            let mut flip = Vec::with_capacity(raw.len());
            for y in (0..480usize).rev() {
                flip.extend_from_slice(&raw[y * 1280..(y + 1) * 1280]);
            }
            let stem = f.file_stem().unwrap().to_string_lossy().to_lowercase();
            rows.push((stem, md5_hex(&raw), md5_hex(&flip), sd.strip_prefix(dir).unwrap_or(&sd).display().to_string()));
        }
    }
    let mut f = fs::File::create(out)?;
    writeln!(f, "stem\tmd5_raw\tmd5_flip\tlab")?;
    for (s, a, b, l) in &rows {
        writeln!(f, "{s}\t{a}\t{b}\t{l}")?;
    }
    println!("{} backgrounds 640x480 RGB565 -> {}", rows.len(), out.display());
    Ok(())
}
