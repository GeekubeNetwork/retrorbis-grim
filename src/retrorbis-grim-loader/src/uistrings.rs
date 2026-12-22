// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
//! RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader. Developer: Geekube Network.
//! offline checks of the overlay string table (native/retrorbis_grim_strings.h) and of the English-only logs.
//! Test-only module: nothing here runs in the game.

/// Every string literal of a source line, with its byte start, escape-aware. Text after a trailing line comment is ignored.
fn literals(line: &str) -> Vec<(usize, String)> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            break;
        }
        if b[i] == b'\'' && i + 2 < b.len() && b[i + 2] == b'\'' {
            i += 3; // char literal such as '"'
            continue;
        }
        if b[i] == b'"' {
            let start = i;
            let mut s = String::new();
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' && i + 1 < b.len() {
                    s.push(b[i] as char);
                    i += 1;
                }
                s.push(b[i] as char);
                i += 1;
            }
            out.push((start, s));
        }
        i += 1;
    }
    out
}

fn id_suffix(s: &str) -> &str {
    s.find("##").map(|i| &s[i..]).unwrap_or("")
}

fn specifiers(s: &str) -> Vec<String> {
    let b: Vec<char> = s.chars().collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '%' {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_digit() || "-+#0.".contains(b[j])) {
                j += 1;
            }
            if j < b.len() && b[j].is_ascii_alphabetic() {
                v.push(b[i..=j].iter().collect());
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    v
}

const STRINGS_H: &str = include_str!("../native/retrorbis_grim_strings.h");

/// (name or name[i], English, Italian) for every entry of the table.
fn table() -> Vec<(String, String, String)> {
    let mut v = Vec::new();
    let mut arr: Option<(String, usize)> = None;
    for line in STRINGS_H.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("constexpr Tr ") {
            let name = rest.split(|c: char| c == ' ' || c == '[').next().unwrap_or("").to_string();
            let lits = literals(t);
            if rest.split('=').next().unwrap_or("").contains('[') {
                arr = Some((name, 0));
            } else {
                assert_eq!(lits.len(), 2, "entry {} must have exactly an English and an Italian string", name);
                v.push((name, lits[0].1.clone(), lits[1].1.clone()));
            }
        } else if t.starts_with('{') && arr.is_some() {
            let lits = literals(t);
            let (name, k) = arr.clone().unwrap();
            assert_eq!(lits.len(), 2, "{}[{}] must have exactly an English and an Italian string", name, k);
            v.push((format!("{}[{}]", name, k), lits[0].1.clone(), lits[1].1.clone()));
            arr = Some((name, k + 1));
        } else if t == "};" {
            arr = None;
        }
    }
    v
}

#[test]
fn ui_strings_en_it() {
    let t = table();
    assert!(t.len() >= 260, "only {} entries parsed", t.len());
    let mut names = std::collections::HashSet::new();
    for (n, en, it) in &t {
        assert!(names.insert(n.clone()), "duplicate key {}", n);
        assert!(!en.trim().is_empty() && !it.trim().is_empty(), "{}: empty string", n);
        assert_eq!(id_suffix(en), id_suffix(it), "{}: the ImGui ID suffix must be the same in EN and IT", n);
        assert_eq!(specifiers(en), specifiers(it), "{}: printf specifiers differ between EN and IT", n);
    }
    // every S:: name used by the overlay exists in the table
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let mut i = 0;
    while let Some(p) = ovl[i..].find("S::") {
        let s = &ovl[i + p + 3..];
        let name: String = s.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if name != "Tr" && !name.is_empty() {
            assert!(t.iter().any(|(n, _, _)| n == &name || n.starts_with(&format!("{}[", name))), "S::{} is not in retrorbis_grim_strings.h", name);
        }
        i += p + 3;
    }
    println!("{} UI strings, each in English and Italian", t.len());
}

/// Italian words that must not appear in log or message strings (logs are always in English).
const IT_WORDS: &[&str] = &[
    "acceso", "accesa", "accesi", "accese", "spento", "spenta", "spenti", "spente", "nessun", "nessuna", "nessuno", "stanza", "stanze",
    "sfondo", "sfondi", "fallito", "fallita", "falliti", "attivo", "attiva", "attivi", "caricato", "caricata", "della", "dello", "delle",
    "degli", "nella", "nello", "nelle", "alla", "allo", "sono", "questo", "questa", "prossimo", "avvio", "riavvio", "filmato", "filmati",
    "tasto", "tasti", "salvato", "salvata", "errore", "trovato", "trovata", "mancante", "mancanti", "senza", "anche", "dopo", "prima",
    "ancora", "ogni", "chiave", "valore", "riga", "righe", "immagine", "sonda", "ripiego", "letto", "letta", "pronto", "pronta",
    "finestra", "cambio", "schermo", "intero", "ricreata", "perche", "quindi", "piu", "gia", "fotogramma", "fotogrammi", "personaggio",
    "personaggi", "passata", "ignorata", "ignorato", "sconosciuto", "sconosciuta", "tabella", "vetro", "bagliore", "colore", "nitidezza",
    "grana", "esito", "uscita", "ingresso", "maschera", "scena", "luci", "lampade", "dimensione", "sfocatura", "forza", "riflessi",
    "riflesso", "cattura", "catture", "spegne", "accende", "chiuso", "aperto", "aperta", "funzione", "funzioni", "disattivato",
    "disattivata", "memoria", "libero", "blocco", "colonne", "servono", "serve", "fuori", "facoltativa", "troncato", "valido", "valida",
    "come", "resta", "restano", "tutti", "tutte", "sul", "sulla", "sulle", "dal", "dalla", "dai", "del", "dei", "con", "una", "uno", "di",
    "da", "il", "gli", "presente", "assente", "cursore", "freccia", "banda", "bande", "stirata", "stirato", "schermata", "attesa",
    "chiusa", "chiusura", "apertura", "decodifica", "medi", "massimi", "avanti", "dietro", "sparito", "pila", "spiegati", "saltati",
    "saltato", "grezzo", "dati", "membro", "programma", "programmi", "inizio", "fine", "mirata", "ripresa", "partenza", "ultimo", "ultima",
    "visto", "vista", "vero", "caselle", "patchato", "nucleo", "quarto", "esterno", "sinistro", "destro", "nascosto", "nascosta",
    "massimizzata", "piedi", "alto",
];

/// Data tokens of our TSV tables (parsed values, not log text): allowed as whole literals.
const ALLOWED: &[&str] = &["del", "Del", 
    "nessuno", "bagliore", "lampadina", "cali", "pavimento", "acqua", "vetro", "intero", "ritaglio_F0F0", "dietro", "il.set",
    "flicker '{}' unknown (nessuno/lampadina/neon/cali/bagliore)", "layer '{}' (dietro or davanti)",
    "CON",   // reserved DOS file name, not an Italian word
];

fn italian_words(s: &str) -> Vec<String> {
    s.split(|c: char| !(c.is_ascii_alphabetic() || c == '_'))
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| IT_WORDS.contains(&w.as_str()))
        .collect()
}

#[test]
fn no_italian_in_log_strings() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for sub in ["src", "native"] {
        for e in std::fs::read_dir(dir.join(sub)).unwrap() {
            let p = e.unwrap().path();
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
            let name = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
            // teleport.rs: the teleport/tour test tool (debug only) keeps its Italian been strings, parsed back by the tour
            // resume and shared with the Lua side; it is translated together with the debug build split.
            if (ext == "rs" || ext == "cpp" || ext == "h") && name != "teleport.rs" && name != "retrorbis_grim_strings.h" && name != "uistrings.rs" {
                files.push(p);
            }
        }
    }
    files.sort();
    let skip_line = ["starts_with(", "matches!(", "HEADER", "strip_prefix", "ends_with(", "find(", "static_assert", "retrorbis-screens\\\\giro", "num(", "uniform "];
    let mut bad = Vec::new();
    let mut n_lits = 0;
    for p in &files {
        let text = std::fs::read_to_string(p).unwrap();
        for (k, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("#[cfg(test)]") {
                break; // test modules: assertions, not logs
            }
            if line.trim_start().starts_with("//") || skip_line.iter().any(|s| line.contains(s)) {
                continue;
            }
            for (_, lit) in literals(line) {
                n_lits += 1;
                if ALLOWED.contains(&lit.as_str()) {
                    continue;
                }
                let w = italian_words(&lit);
                if !w.is_empty() {
                    bad.push(format!("{}:{}: {:?} in \"{}\"", p.file_name().unwrap().to_string_lossy(), k + 1, w, lit));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} literals with Italian words:\n{}", bad.len(), bad.join("\n"));
    println!("{} source files, {} string literals checked, no Italian words", files.len(), n_lits);
}

#[test]
fn literal_parser() {
    let l = literals(r#"log(&format!("a \"b\" {}", x)); // "comment""#);
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].1, r#"a \"b\" {}"#);
    assert_eq!(specifiers("%s %.2f %d"), vec!["%s", "%.2f", "%d"]);
    assert_eq!(italian_words("scene: room {} ON"), Vec::<String>::new());
    assert_eq!(italian_words("stanza {} ACCESO"), vec!["stanza", "acceso"]);
}


#[test]
fn wgl_hook_before_archives() {
    // the wglGetProcAddress hook must be installed in DllMain (before it returns) and, as a fallback,
    // as the first step of the startup thread, before the material archives are loaded. Otherwise the game can
    // resolve its GL extension functions first and no shader/draw hook is installed (playtest regression).
    let src = win_src();
    let body = |start: &str| -> &str {
        let i = src.find(start).unwrap_or_else(|| panic!("{} not found", start));
        let rest = &src[i..];
        let end = rest.find("\n}\n").map(|e| e + 2).unwrap_or(rest.len());
        &rest[..end]
    };
    let dllmain = body("pub extern \"system\" fn DllMain(");
    let hook_in_dllmain = dllmain.find("hook_wgl_early(hinst, 1)").expect("DllMain must install the wglGetProcAddress hook (hook_wgl_early) before it returns");
    let thread = dllmain.find("CreateThread(").expect("CreateThread in DllMain");
    assert!(hook_in_dllmain < thread, "DllMain must hook wglGetProcAddress before starting the startup thread");
    let init = body("\nfn init(hinst: Handle) {");
    let early = init.find("hook_wgl_early(hinst, 2)").expect("init must retry the early wglGetProcAddress hook");
    let archives = init.find("Archives::load(").expect("Archives::load in init");
    assert!(early < archives, "the early wglGetProcAddress hook must come before Archives::load");
    let first_stmt = init.lines().skip_while(|l| !l.contains("fn init(")).skip(1).map(str::trim).find(|l| !l.is_empty() && !l.starts_with("//")).unwrap_or("");
    assert!(first_stmt.contains("hook_wgl_early(hinst, 2)"), "the early hook must be the first step of init, found: {}", first_stmt);
    let helper = body("unsafe fn hook_wgl_early(");
    assert!(helper.contains("\"wglGetProcAddress\"") && helper.contains("patch_iat("), "hook_wgl_early must patch the wglGetProcAddress IAT slot");
    assert!(!helper.contains("LoadLibrary"), "hook_wgl_early must not call LoadLibrary (loader lock)");
    println!("wglGetProcAddress hook in DllMain and before Archives::load");
}

    #[cfg(feature = "dev-tools")]
#[test]
fn en_ui_labels_no_italian() {
    // every label the F10 overlay shows in EN mode must be English (Look names, LUT presets,
    // string table, debug destination notes, tour status and Lua results shown in Debug).
    const UI_IT: &[&str] = &[
        "originale", "nessuno", "nessuna", "nessun", "predefinito", "predefinita", "attivo", "attiva", "spento", "spenta",
        "acceso", "accesa", "scuro", "scura", "caldo", "freddo", "notte", "neutro", "seppia", "acquamarina", "vertici", "avviato",
        "mini-sonda", "sonda", "difficile", "pilota", "giro", "tutti", "recupero", "leggero", "anno", "rifiutato", "filmato",
        "saltato", "salt", "aspettando", "pausa", "minimizzata", "coda", "letto", "atteso", "assente", "sbloccato", "polvere",
        "fumo", "nebbia", "scintille", "scintillio", "neve", "stanza", "sfondo", "lingua", "salva", "salvato",
    ];
    let italian = |s: &str| -> Vec<String> {
        let s = s.replace("retrorbis-screens\\\\giro", ""); // folder name, not a label
        s.split(|c: char| !(c.is_ascii_alphabetic() || c == '-' || c == '_'))
            .map(|w| w.to_ascii_lowercase())
            .filter(|w| UI_IT.contains(&w.as_str()))
            .collect()
    };
    let mut bad: Vec<String> = Vec::new();
    let mut checked = 0usize;
    // string table: English half of every {en, it} entry
    for (name, en, _) in table() {
        checked += 1;
        let w = italian(&en);
        if !w.is_empty() {
            bad.push(format!("{}: {:?} {:?}", name, en, w));
        }
    }
    // Look names in EN mode; IT mode keeps the Italian names
    let en_looks = String::from_utf8_lossy(&crate::fx::look_items(0)).replace('\0', " | ");
    let it_looks = String::from_utf8_lossy(&crate::fx::look_items(1)).replace('\0', " | ");
    checked += crate::fx::LOOKS.len();
    if !italian(&en_looks).is_empty() {
        bad.push(format!("Look names EN: {:?}", en_looks));
    }
    assert!(en_looks.starts_with("Original | "), "EN Look 0 must be 'Original', got {:?}", en_looks);
    assert!(it_looks.starts_with("Originale | "), "IT Look 0 must stay 'Originale', got {:?}", it_looks);
    // toml ids stay stable and both the old id and the English alias are accepted
    assert_eq!(crate::fx::LOOKS[0].id, "originale");
    assert_eq!(crate::fx::look_index("originale"), Some(0));
    assert_eq!(crate::fx::look_index("original"), Some(0));
    assert_eq!(crate::fx::look_index("Originale"), Some(0));
    // debug destination notes
    let en_dests = String::from_utf8_lossy(&crate::teleport::items_lang(4096, 0)).replace('\0', " | ");
    checked += 1;
    if !italian(&en_dests).is_empty() {
        bad.push(format!("debug destinations EN: {:?}", italian(&en_dests)));
    }
    assert_eq!(crate::teleport::items_lang(1023, 1), crate::teleport::items(1023), "IT destination notes unchanged");
    // tour status and Lua results shown in Debug
    let mut tr = crate::teleport::Tour::new(0, 0, 0);
    let st = tr.status();
    let samples = [
        st.as_str(),
        "#3 rejected: movie playing",
        "#4 ok ly_3_chaws setup a (1) expected 2 read 3 unlocked 1",
        "#5 queued",
        "#6 step movie unlock 1",
        "#7 started credits.snm",
    ];
    for s in samples {
        checked += 1;
        let en = s.to_string();
        let w = italian(&en);
        if !w.is_empty() {
            bad.push(format!("debug status EN: {:?} -> {:?} {:?}", s, en, w));
        }
    }
    tr.pos = 0;
    // scene row shown in F10 (particle kinds, occl vertices)
    let win = win_src();
    assert!(win.contains("({} vertices, {})"), "F10 scene row must say 'vertices'");
    assert!(win.contains("look_items(UI_LANG.load(Relaxed))"), "Look names must follow the UI language");
    assert!(bad.is_empty(), "Italian left in EN-mode UI labels:\n{}", bad.join("\n"));
    println!("{} EN-mode UI labels checked, no Italian words; Looks EN {:?} IT {:?}", checked, en_looks, it_looks);
}

/// label notes that are full sentences stay in sentence case (EN and IT); the Title Case checks skip them and
/// sentence_case_notes checks them. Each entry is the start of the note; the note runs to the closing parenthesis.
const SENTENCE_NOTES: &[&str] = &["Removes steps", "Toglie le", "in-scene subtitles", "i sottotitoli", "Fills up", "Riempie fino", "Changes by itself", "Cambia da solo",
    "with 16:9 active", "col 16:9 attivo", "On: clicks", "Acceso: nelle"];
fn strip_sentence_notes(label: &str) -> String {
    let mut s = label.replace("RetrOrbis for Grim Fandango", "RetrOrbis Grim Fandango");   // brand: "for" is part of the name
    for n in SENTENCE_NOTES {
        if let Some(i) = s.find(n) {
            let j = s[i..].find(')').map(|k| i + k).unwrap_or(s.len());
            s.replace_range(i..j, "");
        }
    }
    s
}

/// words of an English UI label that break Title Case (standard style: short articles, prepositions and
/// conjunctions may stay lowercase unless first; key names, file names, numbers and units are left as they are).
fn title_case_issues(label: &str) -> Vec<String> {
    let label = &strip_sentence_notes(label);
    const MINOR: &[&str] = &["a", "an", "the", "and", "but", "or", "nor", "for", "so", "yet", "as", "at", "by", "in", "of", "on", "per", "to", "via", "from", "with", "into", "onto", "than", "vs"];
    const KEEP: &[&str] = &["fps", "ms", "px", "toml", "k", "x"];
    let vis = label.split("##").next().unwrap_or("");
    let c: Vec<char> = vis.chars().collect();
    let is_w = |ch: char| ch.is_ascii_alphanumeric() || "_%\\'-".contains(ch);
    let mut bad = Vec::new();
    let mut cap_next = true;
    let mut seen_word = false;
    let mut i = 0;
    while i < c.len() {
        if !is_w(c[i]) {
            if ":;([".contains(c[i]) {
                cap_next = true;
            }
            i += 1;
            continue;
        }
        let st = i;
        while i < c.len() && (is_w(c[i]) || (c[i] == '.' && i + 1 < c.len() && (c[i + 1].is_ascii_alphanumeric() || c[i + 1] == '_'))) {
            i += 1;
        }
        let w: String = c[st..i].iter().collect();
        let low = w.to_ascii_lowercase();
        let key_in_parens = st > 0 && c[st - 1] == '(' && i < c.len() && c[i] == ')' && include_str!("config.rs").contains(&format!("\"{}\"", w));
        let skip = !w.chars().any(|ch| ch.is_ascii_alphabetic()) || w.chars().any(|ch| ch.is_ascii_digit() || "_.\\%".contains(ch)) || w.starts_with("retrorbis-") || KEEP.contains(&low.as_str()) || key_in_parens;
        if !skip && !(seen_word && MINOR.contains(&low.as_str()) && w == low) && !w.chars().next().unwrap().is_ascii_uppercase() {
            bad.push(w);
        }
        cap_next = false;
        seen_word = true;
    }
    let _ = cap_next;
    bad
}

#[test]
fn en_labels_title_case() {
    // Labels = strings used as checkbox, slider, button, combo, radio, tree node, category, window title or section title.
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let mut names: Vec<String> = Vec::new();
    for pat in ["Checkbox(T(S::", "Toggle(T(S::", "SliderFloat(T(S::", "SliderInt(T(S::", "Button(T(S::", "Combo(T(S::", "TreeNode(T(S::", "RadioButton(T(S::", "Begin(T(S::", "InputText(T(S::", "cat_begin(", "TextColored(kGold, \"%s\", T(S::", "snprintf(lb, sizeof(lb), T(S::"] {
        let mut i = 0;
        while let Some(p) = ovl[i..].find(pat) {
            let rest = &ovl[i + p + pat.len()..];
            let rest = rest.find("S::").filter(|_| pat == "cat_begin(").map(|q| &rest[q + 3..]).unwrap_or(rest);
            let n: String = rest.chars().take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_').collect();
            if !n.is_empty() && !names.contains(&n) {
                names.push(n);
            }
            i += p + pat.len();
        }
    }
    for extra in ["TP_TITLE", "TOUR_TITLE", "BG_TITLE", "MV_TITLE", "FX_LUT_NAMES", "SAVED", "SAVE_ERR", "UI_TUT_DONE", "MV_FX", "MV_NOFX", "MV_UNKNOWN", "WEL_TITLE",
                  "CREDITS_NAME", "CREDITS_DEV", "LANG_LABEL", "SEARCH_HINT", "FX_LOOK", "PRESET_NAME_HINT", "PRESET_LOAD", "PRESET_DELETE", "PRESET_CONFIRM", "PRESET_MSGS", "PRESET_SAVE", "PRESET_RESET"] {
        if !names.iter().any(|n| n == extra) {
            names.push(extra.to_string());
        }
    }
    let t = table();
    let mut bad = Vec::new();
    let mut checked = 0;
    for (n, en, _) in &t {
        let base = n.split('[').next().unwrap_or("");
        if names.iter().any(|x| x == base) {
            checked += 1;
            let w = title_case_issues(en);
            if !w.is_empty() {
                bad.push(format!("{}: {:?} -> {:?}", n, en, w));
            }
        }
    }
    // Look names shown in EN mode
    for i in 0..crate::fx::LOOKS.len() {
        checked += 1;
        let l = crate::fx::look_label(i, 0);
        let w: Vec<String> = title_case_issues(l).into_iter().filter(|x| x != "de" && x != "los").collect();   // "Dia de los Muertos" (Spanish)
        if !w.is_empty() {
            bad.push(format!("Look {}: {:?} -> {:?}", i, l, w));
        }
    }
    assert!(checked >= 150, "only {} labels found", checked);
    assert!(bad.is_empty(), "{} EN labels not in Title Case:\n{}", bad.len(), bad.join("\n"));
    assert_eq!(title_case_issues("Save to toml file"), vec!["file"]);
    assert_eq!(title_case_issues("Escape from Monkey Island"), Vec::<String>::new());
    assert_eq!(title_case_issues("the Curse"), vec!["the"]);
    println!("{} EN labels in Title Case", checked);
}

#[test]
fn welcome_presets_credits_ui() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let win = win_src();
    let t = table();
    let get = |n: &str| t.iter().find(|(k, _, _)| k == n).map(|(_, en, it)| (en.clone(), it.clone())).unwrap_or_else(|| panic!("{} missing", n));
    // no auto-close text, no timer
    assert!(!ovl.contains("WEL_AUTO") && !t.iter().any(|(k, _, _)| k == "WEL_AUTO"), "the 'closes by itself' text must be gone");
    assert!(!win.contains("closed by itself"), "no auto-close in win.rs");
    // version + date in the welcome
    assert!(ovl.contains("T(S::WEL_VERSION_FMT), s->version") && ovl.contains("s->build_date"), "welcome shows version and date");
    assert!(ovl.contains("T(S::CREDITS_DISCLAIMER)") && ovl.matches("CREDITS_DISCLAIMER").count() >= 2, "disclaimer in the welcome and in Credits");
    // panel title in both languages
    let (en, it) = get("WIN_PANEL");
    assert!(en.starts_with("RetrOrbis for Grim Fandango") && it.starts_with("RetrOrbis for Grim Fandango"), "{} / {}", en, it);
    // presets UI and Look list in Looks & Presets
    for s in ["PRESET_SAVE", "PRESET_LOAD", "PRESET_DELETE", "PRESET_RESET", "LOOKS_LIST_TITLE", "preset_req = 1", "preset_req = 2", "preset_req = 3", "preset_req = 4", "##retrorbis_look%d"] {
        assert!(ovl.contains(s), "retrorbis_grim_ovl.cpp must contain {}", s);
    }
    // the C++ name check rejects the same characters as presets::validate_name
    assert!(ovl.contains("c == '#' || c == '[' || c == ']' || c == '\"' || c == '\\'' || c == '\\\\'") && ovl.contains("len > 32"));
    // "Saved" fades out; Debug remembers its been
    assert!(ovl.contains("s->save_alpha") && win.contains("crate::overlay::msg_alpha(age)"));
    assert!(ovl.contains("ImGui::SetNextItemOpen(g_dbg_open, ImGuiCond_Once)") && win.contains("toml_save_bool(\"ui_debug_open\""));
    // RetrOrbisOvl tail identical on both sides
    for f in ["build_date", "debug_open", "save_alpha", "preset_req", "preset_name[64]", "preset_items[1100]", "preset_msg_code", "preset_msg_name[64]", "preset_msg_alpha"] {
        assert!(ovl.contains(f), "C++ RetrOrbisOvl lacks {}", f);
    }
    let rs_tail = win.find("    build_date: *const c_char,\n    debug_open: i32,\n    save_alpha: f32,\n    preset_req: i32,\n    preset_name: [u8; 64],\n    preset_items: [u8; 1100],\n    preset_msg_code: i32,\n    preset_msg_name: [u8; 64],\n    preset_msg_alpha: f32,\n    // out: 1 on the frame Ctrl+Shift+D is pressed while F10 is open (toggle debug_tools)\n    req_debug_toggle: i32,\n");
    assert!(rs_tail.is_some(), "Rust RetrOrbisOvl tail must match the C++ order");
    println!("welcome without timer, version/date, presets UI, Credits, Debug state, RetrOrbisOvl tail in sync");
}

#[test]
fn debug_hidden_entries() {
 // (approved): Probe 0, Probe 1, Mini-probe, Probe 2 room list, Recovery 13 rooms and Light Tour are hidden
    // from F10 > Debug (their code stays behind kShowDebugProbes = 0); the kept tools are still drawn.
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(ovl.contains("const int kShowDebugProbes = 0;"), "the probe buttons must be hidden (kShowDebugProbes = 0)");
    let guards: Vec<usize> = ovl.match_indices("if (kShowDebugProbes) {").map(|(i, _)| i).collect();
    assert_eq!(guards.len(), 2, "two hidden blocks expected");
    let inside = |needle: &str| -> bool {
        let Some(p) = ovl.find(needle) else { return false };
        guards.iter().any(|&g| {
            if g > p { return false; }
            // the block ends at the first line that is only "}" with the same indentation after g
            let rest = &ovl[g..];
            let end = rest.find("\n            }\n").map(|e| g + e).unwrap_or(0);
            p < end
        })
    };
    for n in ["T(S::TP_S0)", "T(S::TP_S1)", "T(S::TP_MINI)", "T(S::TP_GO)", "T(S::TOUR_RECOVER)", "T(S::TOUR_LIGHT)", "s->tp_items"] {
        assert!(inside(n), "{} must be inside a hidden block", n);
    }
    for n in ["T(S::TP_BACK)", "T(S::TOUR_TITLE)", "T(S::TOUR_ALL)", "T(S::TOUR_RESUME)", "T(S::TOUR_STOP)", "T(S::BG_TITLE)", "T(S::BG_FILTER)", "T(S::MV_TITLE)", "T(S::DBG_CAPTURE)", "T(S::DBG_GLTRACE)", "s->tp_bgs"] {
        assert!(ovl.contains(n) && !inside(n), "{} must stay visible in Debug", n);
    }
    assert!(ovl.contains("if ((s->debug_tools || s->tp_on) && cat_begin(10, S::CAT_DEBUG))"), "Debug visibility unchanged");
    let t = table();
    let title = t.iter().find(|(k, _, _)| k == "TOUR_TITLE").unwrap();
    assert_eq!(title.1, "Automatic Tour of the 259 Backgrounds");
    for (k, en, _) in &t {
        if ["TOUR_TITLE", "TOUR_ALL", "TOUR_RESUME", "TOUR_STOP", "BG_TITLE", "TP_BACK", "MV_TITLE", "TP_TITLE"].contains(&k.as_str()) {
            assert!(!en.to_ascii_lowercase().contains("mini-probe") && !en.contains("v0."), "{}: {:?} still mentions the mini-probe or a version", k, en);
        }
    }
    println!("r6b1a: Debug probes hidden, kept tools visible, tour title reworded");
}

#[test]
fn welcome_cursor() {
    // the welcome box draws the overlay cursor like F10; the click routing of the welcome is unchanged.
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(ovl.contains("io.MouseDrawCursor = g_visible || g_welcome;"), "welcome must draw the overlay cursor");
    assert!(!ovl.contains("io.MouseDrawCursor = g_visible;"));
    assert!(ovl.contains("g_want_mouse = (g_welcome && io.WantCaptureMouse) ? 1 : 0;"), "welcome clicks only over the box");
    // the welcome now swallows the mouse like F10 (see welcome_layout_mouse_and_category_descriptions)
    assert!(ovl.contains("if (!g_welcome) g_want_mouse = 0;"));
    println!("r6b1a: welcome cursor flag and click routing ok");
}

    #[cfg(feature = "dev-tools")]
#[test]
fn tour_and_background_jump_without_probes() {
    // The kept Debug tools do not depend on Probe 0/1 or the mini-probe: Lua is resolved on demand (tp_lua),
    // and every command builds its own Lua chunk.
    let win = win_src();
    assert!(win.contains("*TP_LUA.get_or_init("), "Lua exports resolved on demand");
    let send = &win[win.find("fn tp_send(").unwrap()..];
    assert!(send[..send.find("\n}\n").unwrap()].contains("let Some(l) = tp_lua() else"), "tp_send resolves Lua itself");
    for (c, seq) in [(crate::teleport::Cmd::Bg(0), 1u32), (crate::teleport::Cmd::Bg(258), 2), (crate::teleport::Cmd::Back, 3)] {
        assert!(crate::teleport::lua_for_fa(c, seq, 0, -1).is_some(), "{:?} must build its Lua chunk without any probe", c);
    }
    for req in [102, 200, 201, 204, 205, 206, 1000, 1258] {
        assert!(crate::teleport::cmd_of(req).is_some(), "request {} of a kept button", req);
    }
    // the tour jumps through the same background commands (Act::Go -> tp_send(Cmd::Bg))
    assert!(win.contains("tp_send(crate::teleport::Cmd::Bg(i), tp_ms(), true);"));
    assert!(crate::teleport::Tour::new(0, 0, 0).list.len() > 0);
    println!("r6b1a: tour, background jump and back work without the probes");
}

#[test]
fn debug_mode_toggle() {
    // secret Ctrl+Shift+D with F10 open toggles debug_tools, writes it in place, toast labels in Title Case.
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let win = win_src();
    assert!(ovl.contains("bool combo = g_visible && (f_gaks(0x11) & 0x8000) && (f_gaks(0x10) & 0x8000) && (f_gaks('D') & 0x8000);"), "combo only while F10 is open");
    assert!(ovl.contains("if (fire && g_ok && !ImGui::GetIO().WantTextInput) s->req_debug_toggle = 1;"), "ignored while a text field has focus");
    assert!(ovl.contains("bool fire = combo && !g_dbgkey_prev;"), "one toggle per press");
    // with F10 open every key press is kept away from the game
    assert!(ovl.contains("case WM_KEYDOWN: push(4, (int)w, 1, 0); return 0;"));
    assert!(win.contains("let on = !DEBUG_TOOLS.load(Relaxed);") && win.contains("toml_save_bool(\"debug_tools\", on);"));
    assert!(ovl.contains("int req_debug_toggle;") && win.contains("req_debug_toggle: i32,\n"), "shared field at the end on both sides");
    // no visible control for it in the panel
    assert!(!ovl.contains("DEBUG_MODE_ON)") || ovl.matches("DEBUG_MODE_").count() == 2, "toast only");
    let t = table();
    let on = t.iter().find(|(k, _, _)| k == "DEBUG_MODE_ON").unwrap();
    let off = t.iter().find(|(k, _, _)| k == "DEBUG_MODE_OFF").unwrap();
    assert_eq!((on.1.as_str(), off.1.as_str()), ("Debug Mode On", "Debug Mode Off"));
    assert!(title_case_issues(&on.1).is_empty() && title_case_issues(&off.1).is_empty());
    // toml: debug_tools replaced in place, order and comments kept, both directions
    let src = "# head\nfx = true\ndebug_tools = false  # debug\nui_debug_open = false\n";
    let a = crate::overlay::save_keys(src, &[("debug_tools", true)]);
    assert_eq!(a, "# head\nfx = true\ndebug_tools = true # debug\nui_debug_open = false\n");
    let b = crate::overlay::save_keys(&a, &[("debug_tools", false)]);
    assert_eq!(b, src.replace("  # debug", " # debug"));
    assert!(crate::config::Config::parse(&a).0.debug_tools && !crate::config::Config::parse(&b).0.debug_tools);
    // key missing: appended at the end, nothing reordered
    let c = crate::overlay::save_keys("fx = true\n", &[("debug_tools", true)]);
    assert_eq!(c, "fx = true\ndebug_tools = true\n");
    println!("r6b1a: Debug Mode toggle (Ctrl+Shift+D), toml roundtrip and toast labels ok");
}

/// words of an Italian UI label that stay lowercase unless first (articles, prepositions, conjunctions).
fn it_title_case_issues(label: &str) -> Vec<String> {
    let label = &strip_sentence_notes(label);
    const MINOR: &[&str] = &[
        "di", "del", "della", "dei", "degli", "delle", "da", "dal", "dalla", "a", "al", "alla", "e", "ed", "o", "il", "lo", "la", "i", "gli", "le", "un", "una", "uno",
        "per", "con", "su", "in", "tra", "fra", "che", "non",
        "sui", "sul", "sulla", "sulle", "dello", "dalle", "dalla", "dagli", "ai", "agli", "allo", "nei", "nel", "nella", "negli", "nelle", "col", "coi", "ad", "dall'", "all'", "dell'", "l'", "d'", "com'", "nell'", "sull'",
    ];
    const KEEP: &[&str] = &["fps", "ms", "px", "toml", "k", "x"];
    let vis = label.split("##").next().unwrap_or("");
    let c: Vec<char> = vis.chars().collect();
    let is_w = |ch: char| ch.is_alphanumeric() || "_%\\'-".contains(ch);
    let mut bad = Vec::new();
    let mut seen_word = false;
    let mut i = 0;
    while i < c.len() {
        if !is_w(c[i]) {
            i += 1;
            continue;
        }
        let st = i;
        while i < c.len() && (is_w(c[i]) || (c[i] == '.' && i + 1 < c.len() && (c[i + 1].is_alphanumeric() || c[i + 1] == '_'))) {
            i += 1;
        }
        let w: String = c[st..i].iter().collect();
        let low = w.to_lowercase();
        let key_in_parens = st > 0 && c[st - 1] == '(' && i < c.len() && c[i] == ')' && include_str!("config.rs").contains(&format!("\"{}\"", w));
        let skip = !w.chars().any(|ch| ch.is_alphabetic()) || w.chars().any(|ch| ch.is_ascii_digit() || "_.\\%".contains(ch)) || w.starts_with("retrorbis-") || KEEP.contains(&low.as_str()) || key_in_parens;
        // a single capital letter (A/B) is fine
        let single_cap = w.chars().count() == 1 && w.chars().all(|ch| ch.is_uppercase());
        // Handle apostrophe elisions: check capitalization of the word after the apostrophe.
        let mut w_chk = w.clone();
        if let Some(q) = w.find('\'') {
            if q + 1 < w.len() {
                let pre = w[..q + 1].to_lowercase();
                if MINOR.contains(&pre.as_str()) {
                    w_chk = w[q + 1..].to_string();
                }
            }
        }
        let w = w_chk;
        let low = w.to_lowercase();
        if w == "e'" { seen_word = true; continue; }   // com'e' = "as it is"
        if !skip && !single_cap && !(seen_word && MINOR.contains(&low.as_str()) && w == low) && !w.chars().find(|ch| ch.is_alphabetic()).map(|ch| ch.is_uppercase()).unwrap_or(true) {
            bad.push(w);
        }
        seen_word = true;
    }
    bad
}

#[test]
fn it_labels_title_case() {
    // Same label set as en_labels_title_case, plus the welcome keys block; long hint sentences stay sentence case.
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let mut names: Vec<String> = Vec::new();
    for pat in ["Checkbox(T(S::", "Toggle(T(S::", "SliderFloat(T(S::", "SliderInt(T(S::", "Button(T(S::", "Combo(T(S::", "TreeNode(T(S::", "RadioButton(T(S::", "Begin(T(S::", "InputText(T(S::", "cat_begin(", "TextColored(kGold, \"%s\", T(S::", "snprintf(lb, sizeof(lb), T(S::", "row(\"F", "head(S::"] {
        let mut i = 0;
        while let Some(p) = ovl[i..].find(pat) {
            let mut rest = &ovl[i + p + pat.len()..];
            if pat == "cat_begin(" || pat == "row(\"F" || pat == "head(S::" {
                if let Some(q) = rest.find("S::") {
                    rest = &rest[q + 3..];
                }
            }
            let n: String = rest.chars().take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_').collect();
            if !n.is_empty() && !names.contains(&n) {
                names.push(n);
            }
            i += p + pat.len();
        }
    }
    for extra in ["TP_TITLE", "TOUR_TITLE", "BG_TITLE", "MV_TITLE", "FX_LUT_NAMES", "SAVED", "SAVE_ERR", "UI_TUT_DONE", "MV_FX", "MV_NOFX", "MV_UNKNOWN", "WEL_TITLE",   // WEL_BODY is a sentence now (sentence case)
                 
                  "CREDITS_NAME", "CREDITS_DEV", "LANG_LABEL", "SEARCH_HINT", "FX_LOOK", "PRESET_NAME_HINT", "PRESET_LOAD", "PRESET_DELETE", "PRESET_CONFIRM", "PRESET_MSGS", "PRESET_SAVE", "PRESET_RESET",
                  "WEL_KEYS_TITLE", "WEL_NEVER", "WEL_CLOSE", "WEL_OPEN_PANEL", "DEBUG_MODE_ON", "DEBUG_MODE_OFF"] {
        if !names.iter().any(|n| n == extra) {
            names.push(extra.to_string());
        }
    }
    let t = table();
    let mut bad = Vec::new();
    let mut checked = 0;
    for (n, _, it) in &t {
        let base = n.split('[').next().unwrap_or("");
        if base == "WEL_QUIPS" {
            continue;   // rotating welcome quips are sentences
        }
        if names.iter().any(|x| x == base) {
            checked += 1;
            let w = it_title_case_issues(it);
            if !w.is_empty() {
                bad.push(format!("{}: {:?} -> {:?}", n, it, w));
            }
        }
    }
    for i in 0..crate::fx::LOOKS.len() {
        checked += 1;
        let l = crate::fx::look_label(i, 1);
        let w: Vec<String> = it_title_case_issues(l).into_iter().filter(|x| x != "de" && x != "los").collect();
        if !w.is_empty() {
            bad.push(format!("Look {}: {:?} -> {:?}", i, l, w));
        }
    }
    // the new welcome strings are in Title Case in English too
    for (n, en, _) in &t {
        if n.starts_with("WEL_") && n != "WEL_SAVE_HINT" && n != "WEL_BODY" && !n.starts_with("WEL_QUIPS") && !n.ends_with("_FMT") {   // rotating quips are sentences
            let w = title_case_issues(en);
            if !w.is_empty() {
                bad.push(format!("{} EN: {:?} -> {:?}", n, en, w));
            }
        }
    }
    assert!(checked >= 170, "only {} labels found", checked);
    assert!(bad.is_empty(), "{} labels not in Title Case:\n{}", bad.len(), bad.join("\n"));
    assert_eq!(it_title_case_issues("Riflessi dei personaggi"), vec!["personaggi"]);
    assert_eq!(it_title_case_issues("Riflessi dei Personaggi"), Vec::<String>::new());
    assert_eq!(it_title_case_issues("dei Riflessi"), vec!["dei"]);
    println!("r6b1b: {} IT labels in Title Case", checked);
}

#[test]
fn welcome_layout_mouse_and_category_descriptions() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    // welcome: mouse swallowed like F10 while the welcome is shown and F10 is closed; keyboard untouched
    let wp = &ovl[ovl.find("LRESULT WINAPI ovl_wndproc").unwrap()..];
    let wp = &wp[..wp.find("\n}\n").unwrap()];
    let wel = &wp[wp.find("if (!g_swallow && g_welcome) {").unwrap()..wp.find("    if (g_swallow) {").unwrap()];
    for m in ["WM_MOUSEMOVE", "WM_LBUTTONDOWN", "WM_LBUTTONUP", "WM_RBUTTONDOWN", "WM_RBUTTONUP", "WM_MOUSEWHEEL"] {
        let line = wel.lines().find(|l| l.contains(m)).unwrap_or_else(|| panic!("{} not handled for the welcome", m));
        assert!(line.contains("return 0;"), "{} must be swallowed while the welcome is shown: {}", m, line);
    }
    assert!(!wel.contains("WM_KEYDOWN") && !wel.contains("WM_CHAR"), "keyboard stays with the game while the welcome is shown");
    assert!(!wel.contains("g_want_mouse"), "no click passes to the game while the welcome is shown");
    // welcome layout: keys block in order F10, F4, F5, F6, F7, F9, F11, F8, F12; buttons Close, Open Panel, Do Not Show Again
    let order = ["WEL_A_PANEL)", "WEL_A_DEGAUSS)", "WEL_A_CRT)", "WEL_A_SCENE)", "WEL_A_REFLECT)", "WEL_A_WIDE)", "WEL_A_AB)", "WEL_A_SHOT)", "WEL_A_MASTER)"];
    let mut last = 0;
    for k in order {
        let p = ovl.find("row(kstr(s->key_").and(ovl.find(k)).unwrap_or_else(|| panic!("{} missing", k));
        assert!(p > last, "{} out of order", k);
        last = p;
    }
    assert!(!ovl.contains("WEL_K_"), "old unordered key lines removed");
    let bc = ovl.find("if (ImGui::Button(T(S::WEL_CLOSE))) close = true;").unwrap();
    let bo = ovl.find("if (ImGui::Button(open_lbl))").unwrap();
    let bn = ovl.find("if (ImGui::Button(T(S::WEL_NEVER))) { close = true; g_wel_never = true; }").unwrap();
    assert!(bc < bo && bo < bn, "buttons order Close, Open Panel, Do Not Show Again");
    assert!(ovl.contains("RetrOrbis logo drawn in code"), "logo placeholder kept");
    // category descriptions: one per category, drawn without the Search wrappers
    for d in ["DESC_LOOKS", "DESC_GFX", "DESC_INPUT", "DESC_UI", "DESC_CREDITS", "DESC_DEBUG"] {   // 5 sections + Debug
        assert!(ovl.contains(&format!("cat_desc(S::{});", d)), "{} not shown", d);
    }
    let cd = &ovl[ovl.find("void cat_desc(").unwrap()..];
    let cd = &cd[..cd.find("\n}\n").unwrap()];
    assert!(cd.contains("ImGui::TextDisabled") && !cd.contains("F::") && !cd.contains("show("), "descriptions must not be indexed by Search");
    assert!(cd.contains("if (g_searching || g_count_only) return;"));
    println!("r6b1b: welcome mouse swallowed, welcome layout, category descriptions ok");
}

#[test]
fn debug_background_tools_with_debug_mode() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let win = win_src();
    assert!(ovl.contains("if (s->tp_on || s->debug_tools) {"), "background tools drawn with Debug Mode on");
    for b in ["T(S::TP_BACK)", "T(S::TOUR_ALL)", "T(S::BG_TITLE)"] {
        assert!(ovl.contains(b), "{} kept", b);
    }
    assert!(win.contains("if TP_ON.load(Relaxed) || DEBUG_TOOLS.load(Relaxed) {\n            s.tp_on"), "destination list filled with Debug Mode on");
    assert!(win.contains("if s.tp_req != 0 && (TP_ON.load(Relaxed) || DEBUG_TOOLS.load(Relaxed))"), "tp_req accepted with Debug Mode on");
    assert!(win.contains("if TP_ON.load(Relaxed) || DEBUG_TOOLS.load(Relaxed) {   // Debug Mode runs the background tools too"), "requests run with Debug Mode on");
    println!("r6b1b: Debug background tools shown and accepted with debug_tools on and teleport_probe off");
}

// ---------------------------------------------------------------- tests
fn label_pair(n: &str) -> (String, String) {
    table().into_iter().find(|(k, _, _)| k == n).map(|(_, en, it)| (en, it)).unwrap_or_else(|| panic!("{} missing", n))
}

#[test]
fn palette_and_opacity_keys() {
    use crate::config::{clamp_opacity, palette_code, palette_name, ui_look_save_pairs, Config};
    let d = Config::default();
    // Calavera Café is the default and replaces Muertos (legacy "muertos" kept as an alias)
    assert!(d.ui_palette == "calavera_royale" && d.ui_opacity == 1.0 && d.preset_last.is_empty() && !d.preset_custom, "defaults: calavera_royale, opaque, no Custom");
    let (c, w) = Config::parse("ui_palette = \"muertos\"\nui_opacity = 0.55\npreset_last = \"Noir Night\"\npreset_custom = true\n");
    assert!(w.is_empty(), "{:?}", w);
    assert!(c.ui_palette == "calavera_cafe" && (c.ui_opacity - 0.55).abs() < 1e-6 && c.preset_last == "Noir Night" && c.preset_custom);
    let (c, w) = Config::parse("ui_palette = navy\nui_opacity = abc\npreset_last = \"a]b\"\n");
    assert_eq!(w.len(), 3, "{:?}", w);
    assert!(c.ui_palette == "calavera_royale" && c.ui_opacity == 1.0 && c.preset_last.is_empty(), "unknown palette = warning + default (navy is dropped)");
    assert_eq!(Config::parse("ui_opacity = 0.1\n").0.ui_opacity, 0.40);
    assert_eq!(Config::parse("ui_opacity = 3\n").0.ui_opacity, 1.00);
    assert_eq!(clamp_opacity(f32::NAN), 1.0);
    assert_eq!((palette_code("muertos"), palette_code("calavera_cafe"), palette_code("noir"), palette_code("x")), (1, 1, 0, 2));
    assert_eq!((palette_code("calavera_royale"), palette_name(2)), (2, "calavera_royale"));
    assert_eq!((palette_name(1), palette_name(0)), ("calavera_cafe", "noir"));
    let out = crate::overlay::save_kv("ui_palette = \"noir\"  # palette\nui_opacity = 1.00\nfx = true\n", &ui_look_save_pairs(1, 0.7, true));
    assert_eq!(out, "ui_palette = \"calavera_cafe\" # palette\nui_opacity = 0.70\nfx = true\npreset_custom = true\n");
    let back = Config::parse(&out).0;
    assert!(back.ui_palette == "calavera_cafe" && (back.ui_opacity - 0.70).abs() < 1e-6 && back.preset_custom, "palette and opacity persist through Save to TOML");
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(ovl.contains("ImGui::SetNextWindowBgAlpha(op);") && ovl.contains("F::SliderInt(T(S::UI_OPACITY), &pct, 40, 100, \"%d%%\")"), "opacity slider 40..100% on the F10 panel");
    assert!(ovl.contains("apply_theme(s->ui_palette);") && ovl.contains("hexv(0x07090A)") && ovl.contains("hexv(0x0E0A08)"), "both palettes (Noir & Gold, Calavera Café)");
    assert!(!crate::presets::is_look_key("ui_palette") && !crate::presets::is_look_key("ui_opacity"), "interface keys are not in presets");
    println!("ui_palette / ui_opacity / preset_last / preset_custom parsed, clamped and saved in place");
}

#[test]
fn preset_key_count_with_scene() {
    use crate::presets::{is_look_key, is_scene_look_key, SCENE_LOOK_KEYS};
    let mut all: Vec<(&'static str, String)> = Vec::new();
    all.extend(crate::fx::FxParams::default().toml_pairs());
    all.extend(crate::wide::WideParams::default().toml_pairs());
    all.extend(crate::config::movie_post_save_pairs(true, true, 1.0, 1.0));
    all.extend(crate::config::game_cas_save_pairs(true, 1.0));
    let before = all.iter().filter(|(k, _)| is_look_key(k) && !is_scene_look_key(k)).count();
    let sc = crate::scene::SceneParams::default().toml_pairs();
    all.extend(sc.clone());
    let total = all.iter().filter(|(k, _)| is_look_key(k)).count();
    assert_eq!(before, 47, "look keys before the Scene keys");
    assert_eq!(SCENE_LOOK_KEYS.len(), 35);
    assert!(SCENE_LOOK_KEYS.iter().all(|k| sc.iter().any(|(s, _)| s == k)), "every Scene preset key is a real Scene toml key");
    let out: Vec<&str> = sc.iter().map(|(k, _)| *k).filter(|k| !is_look_key(k)).collect();
    assert_eq!(out, ["scene", "scene_occl", "scene_aa", "scene_aa_strength"], "kept out of presets");
    assert_eq!(total, 82, "preset keys after the Scene keys = 47 + 35 Scene keys");
    for k in ["wide_q2", "wide_balance", "fx_area_43", "wide_crt_menu", "wide_crt_intro", "wide_click_edges", "movie_fx", "f12_degauss", "hd_images", "ui_scale"] {
        assert!(!is_look_key(k), "{} is a display/PC setting, not a preset key", k);
    }
    let win = win_src();
    assert!(win.contains("v.extend(p.toml_pairs());   // artistic Scene keys"), "preset save collects the Scene keys");
    assert!(win.contains("if crate::presets::is_scene_look_key(k) {\n                        if matches!(c.set_key(k, v), Ok(true))"), "preset load applies the Scene keys");
    println!("preset keys 47 -> {} (+35 Scene keys; kept out: {:?})", total, out);
}

#[test]
fn custom_look_entry() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let win = win_src();
    let (en, it) = label_pair("LOOK_CUSTOM");
    assert_eq!((en.as_str(), it.as_str()), ("Custom", "Personalizzato"));
    assert!(!ovl.contains("ImGui::Combo(T(S::FX_LOOK), &lk, items)"), "top Look selector removed (Looks & Presets list is the selector)");
    assert!(ovl.contains("##retrorbis_look_custom") && ovl.contains("!s->custom_active && f->look == li"), "Custom in the Built-in Looks list; built-in radios off while Custom");
    assert!(ovl.matches("s->preset_req = 2; snprintf(s->preset_name, sizeof s->preset_name, \"%s\", s->custom_last);").count() == 1, "Custom recalls the last used preset (list only, top selector removed)");
    assert!(ovl.contains("if (!has) ImGui::BeginDisabled();"), "Custom disabled until a preset was saved or loaded");
    assert!(win.contains("custom_preset_set(&n);") && win.contains("custom_preset_set(&p.name);"), "save and load select Custom");
    assert!(win.contains("let was = CUSTOM_ACTIVE.swap(false, Relaxed);") && win.contains("if s.req_look != 0 {\n            builtin_look(s.preset_req == 4);"), "built-in Look / Reset leave Custom");
    assert!(win.contains("toml_save_kv(\"preset_last\""), "last used preset remembered in the toml");
    for f in ["int ui_palette;", "float ui_opacity;", "int custom_active;", "char custom_last[64];"] {
        assert!(ovl.contains(f), "C++ RetrOrbisOvl lacks {}", f);
    }
    assert!(win.contains("    req_debug_toggle: i32,\n    // palette, panel opacity, Custom look (same order as retrorbis_grim_ovl.cpp)\n    ui_palette: i32,\n    ui_opacity: f32,\n    custom_active: i32,\n    custom_last: [u8; 64],\n    // global Transition Speed (same order as retrorbis_grim_ovl.cpp)\n    look_fade_ms: i32,\n    // playtime tracker, 1998 PS1 Demake Mode, top-right pre-CRT HUD button (same order as retrorbis_grim_ovl.cpp)\n    playtime_session_sec: u32,\n    playtime_total_sec: u32,\n    playtime_launches: u32,\n    demake_on: i32,\n    noir_on: i32,\n    ui_hud_button: i32,\n    movie_playing: i32,\n    want_text_input: i32,\n    // formatted display labels for the 9 user hotkeys (same order as retrorbis_grim_ovl.cpp)\n    key_overlay: [u8; 16],\n    key_degauss: [u8; 16],\n    key_crt: [u8; 16],\n    key_scene_all: [u8; 16],\n    key_scene: [u8; 16],\n    key_wide: [u8; 16],\n    key_ab: [u8; 16],\n    key_screenshot: [u8; 16],\n    key_master: [u8; 16],\n}"), "Rust RetrOrbisOvl tail");
    assert!(ovl.contains("    int req_debug_toggle;\n    // palette, panel opacity, Custom look"), "C++ RetrOrbisOvl tail in the same order");
    println!("Custom look entry auto-selected on save/load, recalls the last used preset, built-in Looks leave it");
}

#[test]
fn toggles_sections_and_search() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(!ovl.contains("Checkbox("), "no ImGui checkbox left in F10");
    let n = ovl.matches("F::Toggle(T(S::").count() + ovl.matches("if (toggle_raw(ml, &mb))").count();
    assert_eq!(n, 56, "55 settings + the mod Master as iOS-style switches (+Demake, +Noir, +HUD button)");
    assert!(ovl.contains("bool Toggle(const char* l, bool* v) { return show(l) && toggle_raw(l, v); }"), "switches stay searchable (F:: wrapper)");
    assert!(ovl.contains("ImGui::InvisibleButton(label") && ovl.contains("th * 0.5f + (tw - th) * t"), "clickable track + label, sliding knob");
    let cats: Vec<String> = ovl.match_indices("cat_begin(").map(|(i, _)| ovl[i + 10..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).filter(|s| !s.is_empty()).collect();
    assert_eq!(cats, ["0", "1", "7", "8", "9", "10"], "5 sections + Debug");
    for c in ["CAT_LOOKS", "CAT_GFX", "CAT_INPUT", "CAT_UI", "CAT_CREDITS", "CAT_DEBUG"] {
        assert!(ovl.contains(&format!("S::{})", c)), "{} shown", c);
    }
    assert_eq!(label_pair("CAT_GFX"), ("Graphic Settings".to_string(), "Impostazioni Grafiche".to_string()));
    for gone in ["CAT_WIDE", "CAT_HD", "CAT_SCENE", "DESC_FX", "DESC_CRT", "DESC_MOVIES", "DESC_SCENE", "DESC_HD", "DESC_WIDE"] {
        assert!(!table().iter().any(|(k, _, _)| k == gone), "{} should be gone", gone);
    }
    // moved, not copied: each preset control appears once, in Looks & Presets; display controls once, in Graphic Settings
    let looks = &ovl[ovl.find("if (cat_begin(0, S::CAT_LOOKS))").unwrap()..ovl.find("cat_end(0);").unwrap()];
    let gfx = &ovl[ovl.find("if (cat_begin(1, S::CAT_GFX))").unwrap()..ovl.find("cat_end(1);").unwrap()];
    for k in ["FX_MASTER", "FX_BLOOM", "CRT_ON", "CRT_K", "GLASS_ON", "MOVIE_DEBAND", "MOVIE_CAS", "GAME_CAS", "SC_REFLECT", "SC_GLOW", "SC_NG_RIM", "SC_NG_AIR"] {
        let tag = format!("T(S::{})", k);
        assert!(looks.contains(&tag) && ovl.matches(&tag).count() == 1, "{} once, in Looks & Presets", k);
    }
    for k in ["WIDE_Q2", "WIDE_BALANCE", "FX_AREA43", "CRT_MENU", "CRT_INTRO", "F12_DEGAUSS", "MOVIE_FX", "SC_MASTER", "SC_OCCL", "SC_NG_AA", "HD_IMAGES", "HD_DEPTH"] {
        let tag = format!("T(S::{})", k);
        assert!(gfx.contains(&tag) && ovl.matches(&tag).count() == 1, "{} once, in Graphic Settings", k);
    }
    assert!(ovl.contains("fold à è é ì ò ù"), "Search folds Italian accents");
    println!("{} iOS-style switches, sections {:?}, preset controls moved into Looks & Presets", n, cats);
}

#[test]
fn brand_extended_and_welcome_strings() {
    let t = table();
    assert!(!t.iter().any(|(_, en, it)| en.contains("Fake") || it.contains("Fake") || en.contains("fake 16:9") || it.contains("Vero Fake")), "no Fake 16:9 left in the UI");
    assert!(!t.iter().any(|(_, en, it)| en.contains("RetrOrbis: Grim") || it.contains("RetrOrbis: Grim")), "old brand gone");
    assert_eq!(label_pair("WEL_TITLE").0, "RetrOrbis for Grim Fandango");
    assert!(label_pair("WIN_PANEL").0.starts_with("RetrOrbis for Grim Fandango"));
    assert_eq!(label_pair("WEL_BODY"), ("HD visuals, 16:9 and CRT effects for Grim Fandango Remastered.".to_string(), "Grafica HD, 16:9 ed effetti CRT per Grim Fandango Remastered.".to_string()));
    assert!(label_pair("WIDE_Q2").0.starts_with("Extended 16:9") && label_pair("WIDE_Q2").1.starts_with("16:9 Esteso"));
    assert_eq!(label_pair("WEL_A_WIDE"), ("Extended 16:9 On/Off".to_string(), "16:9 Esteso Acceso/Spento".to_string()));
    assert_eq!(label_pair("UI_OPACITY").0, "Panel Opacity##retrorbis_opacity");
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(ovl.contains("SetNextWindowSizeConstraints(ImVec2(ww, 0.0f)") && ovl.contains("float ww = 720.0f * us / 0.69f;"), "landscape welcome (720 px at the default text size)");
    let l = ovl.find("##retrorbis_wel_keys_l").unwrap();
    let rr = ovl.find("##retrorbis_wel_keys_r").unwrap();
    assert!(l < ovl.find("WEL_A_REFLECT)").unwrap() && ovl.find("WEL_A_REFLECT)").unwrap() < rr && rr < ovl.find("WEL_A_WIDE)").unwrap(), "keys in two columns: F10 F4-F7 left, F9 F11 F8 F12 right");
    assert!(ovl.contains("if (!draw_banner(420.0f)) draw_logo(true);") && ovl.contains("if (!draw_banner(300.0f)) draw_logo(false);"), "logo in the welcome and in the panel header (banner, code-drawn logo as fallback)");
    assert!(ovl.matches("deco_frame();").count() == 2, "Art Deco frame on the welcome and on F10");
    assert!(ovl.contains("AddFontFromMemoryTTF((void*)retrorbis_font_inter_data") && ovl.contains("AddFontFromMemoryTTF((void*)retrorbis_font_cinzel_data") && ovl.matches("FontDataOwnedByAtlas = false").count() == 2, "embedded fonts not freed by the atlas");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../third_party/fonts");
    for f in ["Cinzel-Regular.ttf", "Inter-Regular.ttf", "OFL-Cinzel.txt", "OFL-Inter.txt"] {
        assert!(root.join(f).is_file(), "{} missing", f);
    }
    assert!(label_pair("CREDITS_FONT").0.contains("Cinzel and Inter") && label_pair("CREDITS_FONT").0.contains("Open Font License"));
    println!("brand, Extended 16:9, welcome text, landscape welcome, logo, frame, fonts and credits ok");
}

#[test]
fn sentence_case_notes_and_accents() {
    // full-sentence notes: only the first word (or a word after ': ') may start with a capital, apart from names and keys
    const OK_CAPS: &[&str] = &["ESC", "CRT", "HD", "Remastered", "Grim", "Fandango", "Manny", "On", "Acceso"];
    let t = table();
    let mut checked = 0;
    for (n, en, it) in &t {
        for l in [en, it] {
            for start in SENTENCE_NOTES {
                if let Some(i) = l.find(start) {
                    let note = &l[i..l[i..].find(')').map(|k| i + k).unwrap()];
                    let bad: Vec<&str> = note.split(|c: char| c == ' ' || c == ',' || c == ';').filter(|w| !w.is_empty()).skip(1)
                        .filter(|w| w.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) && !OK_CAPS.contains(&w.trim_end_matches(':')))
                        .collect();
                    assert!(bad.is_empty(), "{}: note not in sentence case: {:?} {:?}", n, note, bad);
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 12, "6 notes in EN and IT");
    // Italian accents are real letters now (embedded fonts): no word-final vowel + apostrophe left, except "po'"
    for (n, _, it) in &t {
        let b: Vec<char> = it.chars().collect();
        for i in 1..b.len() {
            if b[i] == '\'' && "aeiouAEIOU".contains(b[i - 1]) && b.get(i + 1).map(|c| !c.is_alphabetic()).unwrap_or(true) {
                let w: String = b[..i].iter().rev().take_while(|c| c.is_alphabetic()).collect::<Vec<_>>().into_iter().rev().collect();
                assert!(w.eq_ignore_ascii_case("po") || i == b.len() - 1 || b[i - 1] == ' ', "{}: accent written as apostrophe: {:?}", n, it);
            }
        }
    }
    assert_eq!(label_pair("CRT_MENU"), ("CRT on Menus Too  (ESC, Main, Inventory; in-scene subtitles are always curved)".to_string(), "CRT Anche sui Menu  (ESC, Principale, Inventario; i sottotitoli in scena sono sempre curvi)".to_string()));
    assert_eq!(title_case_issues("Movie Debanding  (Removes steps in dark gradients, with light dithering)"), Vec::<String>::new());
    assert_eq!(title_case_issues("Movie Debanding  (removes Steps)"), vec!["removes"]);
    println!("{} sentence-case notes ok, Italian accents as letters", checked);
}

#[test]
fn log_typo_fixes() {
    let win = win_src();
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(!win.contains("{}*{}.toml files") && win.contains("presets: {} user presets in RetrOrbis\\\\grim\\\\presets\\\\*.toml{}"), "no double .toml in the presets line");
    assert_eq!(format!("{}*{} files", crate::presets::FILE_PREFIX, crate::presets::FILE_SUFFIX), "retrorbis_grim-preset-*.toml files");
    assert!(!ovl.contains("say(\"overlay:"), "ovl_log already adds 'overlay: '");
    assert!(ovl.contains("say(\"Dear ImGui initialised\");"));
    println!("log lines without double .toml and double overlay: prefix");
}

// ---------------------------------------------------------------- tests
fn scramble(look: i32) -> (crate::fx::FxParams, crate::wide::WideParams) {
    let mut f = crate::wide::look_values(look);
    for (k, v) in [("fx", "false"), ("fx_bloom", "false"), ("fx_bloom_strength", "0.91"), ("fx_saturation", "1.90"), ("fx_grain_size", "2.9"),
                  ("fx_lut_strength", "0.11"), ("fx_ca", "true"), ("fx_crt", "false"), ("fx_crt_amount", "0.95"), ("fx_crt_mask", "0.77"), ("fx_area_43", "false")] {
        assert_eq!(f.set_key(k, v), Ok(true), "{}", k);
    }
    let mut w = crate::wide::WideParams::default();
    for (k, v) in [("wide_crt", "false"), ("wide_glass", "false"), ("wide_dither", "false"), ("wide_crt_k", "0.27"), ("wide_glass_ca", "0.9"),
                   ("wide_q2", "false"), ("wide_balance", "0.80"), ("wide_crt_menu", "false"), ("wide_crt_intro", "true"), ("wide_click_edges", "false")] {
        assert_eq!(w.set_key(k, v), Ok(true), "{}", k);
    }
    (f, w)
}

#[test]
fn defaults_buttons_restore_active_look() {
    use crate::presets::{is_color_effects_key, is_crt_glass_key};
    let idx = |id: &str| crate::fx::LOOKS.iter().position(|l| l.id == id).unwrap() as i32;
    let (noir, hd) = (idx("cinema_noir"), idx("remaster_hd"));
    assert!(is_color_effects_key("fx_saturation") && is_color_effects_key("fx") && !is_color_effects_key("fx_crt") && !is_color_effects_key("fx_look") && !is_color_effects_key("fx_area_43"));
    assert!(is_crt_glass_key("fx_crt_curve") && is_crt_glass_key("wide_glass_ca") && !is_crt_glass_key("wide_balance") && !is_crt_glass_key("fx_bloom"));
    for look in [noir, hd, idx("originale"), idx("dia_de_los_muertos")] {
        let want = crate::wide::look_values(look);
        // Color & Effects: built-in Look active (no pairs) -> Look values, toggles included
        let (mut f, w0) = scramble(look);
        crate::wide::reset_color(&mut f, &[]);
        for k in ["fx", "fx_bloom", "fx_bloom_strength", "fx_saturation", "fx_grain_size", "fx_lut_strength", "fx_ca", "fx_contrast", "fx_flare"] {
            let a = f.toml_pairs().into_iter().find(|(kk, _)| *kk == k).unwrap().1;
            let b = want.toml_pairs().into_iter().find(|(kk, _)| *kk == k).unwrap().1;
            assert_eq!(a, b, "{} of Look {}", k, crate::fx::LOOKS[look as usize].id);
        }
        assert_eq!((f.crt, f.crt_amount, f.crt_mask), (0, 0.95, 0.77), "Color & Effects Defaults keeps the CRT fields");
        assert_eq!((f.area43, f.look), (0, look), "fx_area_43 and the selected Look are kept");
        assert_ne!(want.saturation, 1.90);
        // CRT & Glass: built-in Look active -> Look CRT fields + default wide CRT/glass, display keys kept
        let (mut f2, mut w) = scramble(look);
        let sat_before = f2.saturation;
        crate::wide::reset_crt(&mut f2, &mut w, &[]);
        assert_eq!((f2.crt, f2.crt_amount, f2.crt_mask, f2.crt_curve), (want.crt, want.crt_amount, want.crt_mask, want.crt_curve));
        let d = crate::wide::WideParams::default();
        assert_eq!((w.crt, w.glass, w.dither, w.crt_k, w.glass_ca, w.crt_round), (d.crt, d.glass, d.dither, d.crt_k, d.glass_ca, d.crt_round));
        assert_eq!((w.q2, w.balance, w.crt_menu, w.crt_intro, w.click_edges), (0, 0.80, 0, 1, 0), "display keys untouched");
        assert_eq!(f2.saturation, sat_before, "CRT & Glass Defaults keeps the Color & Effects fields");
        let _ = w0;
    }
    // cinema_noir and remaster_hd differ (saturation), so the active Look really matters
    assert_ne!(crate::wide::look_values(noir).saturation, crate::wide::look_values(hd).saturation);
    let win = win_src();
    assert!(!win.contains("f = crate::fx::FxParams { master: f.master, bloom: f.bloom"), "old generic FxParams::default() reset gone");
    assert!(!win.contains("w = WideParams { q2: w.q2, crt: w.crt, glass: w.glass"), "old generic WideParams::default() reset gone");
    println!("r6b2a: Defaults of Color & Effects and CRT & Glass restore the active built-in Look");
}

#[test]
fn defaults_buttons_restore_custom_preset() {
    let hd = crate::fx::LOOKS.iter().position(|l| l.id == "remaster_hd").unwrap() as i32;
    let text = "[preset \"Mine\"]\nfx_saturation = 0.42\nfx_bloom_strength = 0.66\nfx_bloom = false\nfx_crt_amount = 0.50\nfx_crt = false\nwide_crt_k = 0.200\nwide_glass = false\nfx_look = \"cinema_noir\"\n";
    let (l, w) = crate::presets::parse(text);
    assert!(w.is_empty(), "{:?}", w);
    let pairs = l[0].pairs.clone();
    let base = crate::wide::look_values(hd);
    let (mut f, _) = scramble(hd);
    crate::wide::reset_color(&mut f, &pairs);
    assert!((f.saturation - 0.42).abs() < 1e-5 && (f.bloom_strength - 0.66).abs() < 1e-5 && f.bloom == 0, "Color & Effects keys from the Custom preset");
    assert_eq!(f.look, hd, "fx_look of the preset does not change the selected Look");
    assert!((f.contrast - base.contrast).abs() < 1e-5, "keys missing in the preset fall back to the active Look");
    assert_eq!((f.crt, f.crt_amount), (0, 0.95), "CRT keys of the preset are not applied by Color & Effects Defaults");
    let (mut f2, mut wp) = scramble(hd);
    crate::wide::reset_crt(&mut f2, &mut wp, &pairs);
    assert_eq!(f2.crt, 0);
    assert!((f2.crt_amount - 0.50).abs() < 1e-5 && (wp.crt_k - 0.200).abs() < 1e-5 && wp.glass == 0, "CRT & Glass keys from the Custom preset");
    assert!((wp.balance - 0.80).abs() < 1e-5, "wide_balance is not a preset CRT key: kept");
    assert!((f2.saturation - 1.90).abs() < 1e-5, "Color keys of the preset are not applied by CRT & Glass Defaults");
    let win = win_src();
    assert!(win.contains("if !CUSTOM_ACTIVE.load(Relaxed) {") && win.contains("presets_scan_all(&d).0"), "Custom: preset file re-read from disk, missing file = built-in Look");
    assert_eq!(win.matches("defaults_source(").count(), 3, "both Defaults buttons use the same source");
    println!("r6b2a: Defaults of Color & Effects and CRT & Glass reload only their keys from the active Custom preset");
}

#[test]
fn header_quick_bar() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(!ovl.contains("ImGui::Combo(T(S::FX_LOOK), &lk, items)"), "no Look/Preset dropdown in the top bar");
    assert!(!ovl.contains("RadioButton(\"EN##retrorbis_lang_en\""), "Language radio buttons replaced by a dropdown");
    assert!(ovl.contains("ImGui::Combo(\"##retrorbis_lang_top\", &lg, ln, 2)"), "Language dropdown in the top bar");
    assert!(ovl.contains("ImGui::Combo(\"##retrorbis_pal_top\", &pi, pn, 3)"), "Theme dropdown in the top bar (3 themes)");
    let lang = ovl.find("##retrorbis_lang_top").unwrap();
    let pal = ovl.find("##retrorbis_pal_top").unwrap();
    let search = ovl.find("InputTextWithHint(\"##retrorbis_search\"").unwrap();
    let op = ovl.find("##retrorbis_opacity_top").unwrap();
    let fps = ovl.find("toggle_raw(T(S::QB_FPS)").unwrap();
    let sc = ovl.find("##retrorbis_scale_top").unwrap();
    assert!(lang < pal && pal < search && search < op && op < fps && fps < sc, "row 1: Language, Theme, Search; row 2: Opacity, FPS Counter, Text Size");
    let between = &ovl[pal..search];
    // compact Search (fs * 14) right-aligned instead of filling the row; Text Size commits on release
    assert!(between.contains("float sw = fs * 14.0f, av = ImGui::GetContentRegionAvail().x;") && !between.contains("-FLT_MIN"), "Search at the right end of row 1, compact");
    assert!(ovl.contains("ImGui::SliderInt(\"##retrorbis_opacity_top\", &pct, 40, 100, \"%d%%\")") && ovl.contains("ImGui::SliderFloat(\"##retrorbis_scale_top\", &g_scale_pending, 0.6f, 1.5f, \"%.2f\")"));
    // Interface & Language keeps its own synced controls, so Search still finds them
    assert!(ovl.contains("F::SliderInt(T(S::UI_OPACITY), &pct, 40, 100, \"%d%%\")") && ovl.contains("F::Toggle(T(S::FPS_COUNTER), &b)") && ovl.contains("F::SliderFloat(T(S::UI_SCALE), &s->ui_scale, 0.6f, 1.5f, \"%.2f\")"));
    assert!(ovl.contains("if (F::Combo(T(S::UI_LANGUAGE), &lg, ln, 2)) g_lang = lg;") && ovl.contains("if (F::Combo(T(S::UI_PALETTE), &pi, pn, 3)) s->ui_palette = pi;"));
    for n in ["QB_THEME", "QB_OPACITY", "QB_FPS", "QB_TEXT_SIZE"] {
        let (en, it) = label_pair(n);
        assert!(!en.is_empty() && !it.is_empty());
    }
    assert_eq!(label_pair("QB_OPACITY").1, label_pair("UI_OPACITY").1.replace("##retrorbis_opacity", ":"), "same Italian label as Interface & Language");
    println!("r6b2a: top quick bar = Language + Theme + Search (right end) / Opacity + FPS Counter + Text Size; no top Look dropdown");
}

#[test]
fn preset_settings_block_order() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let fx = ovl.find("if (s->fx && F::TreeNode(T(S::CAT_FX)))").unwrap();
    let crt = ovl.find("if (wd && F::TreeNode(T(S::CAT_CRT)))").unwrap();
    let scene = ovl.find("if (s->scene && F::TreeNode(T(S::GRP_SCENE)))").unwrap();
    let sharp = ovl.find("if (F::TreeNode(T(S::GRP_SHARP)))").unwrap();
    assert!(fx < crt && crt < scene && scene < sharp, "Preset Settings: Color & Effects, CRT & Glass, Scene Lighting & Effects, Movies & Game Sharpness");
    println!("r6b2a: Preset Settings order CAT_FX < CAT_CRT < GRP_SCENE < GRP_SHARP");
}

// ---------------------------------------------------------------- tests

#[test]
fn quick_bar_text_size_and_search() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let sc = ovl.find("##retrorbis_scale_top").unwrap();
    let blk = &ovl[sc.saturating_sub(900)..(sc + 600).min(ovl.len())];
    assert!(blk.contains("ImGui::SetNextItemWidth(fs * 13.0f);"), "wider Text Size slider (about 175 px at the default size)");
    assert!(blk.contains("if (!g_scale_drag) g_scale_pending = us;"), "pending value follows ui_scale (Interface & Language) when not dragging");
    assert!(blk.contains("g_scale_drag = ImGui::IsItemActive();") && blk.contains("if (ImGui::IsItemDeactivatedAfterEdit()) s->ui_scale = g_scale_pending;"), "Text Size applied on release");
    assert!(!blk.contains("&us, 0.6f, 1.5f"), "no live resize of row 2 while dragging");
    let search = ovl.find("InputTextWithHint(\"##retrorbis_search\"").unwrap();
    let pre = &ovl[search - 900..search];
    assert!(pre.contains("float sw = fs * 14.0f, av = ImGui::GetContentRegionAvail().x;") && pre.contains("if (shift > 0.0f) ImGui::SetCursorPosX(ImGui::GetCursorPosX() + shift);") && pre.contains("ImGui::SetNextItemWidth(sw);"), "compact Search, right-aligned");
    println!("r6b2b: Text Size slider wider and applied on release; Search Settings compact (fs * 14) at the right end of row 1");
}

#[test]
fn calavera_cafe_theme() {
    let h = include_str!("../native/retrorbis_grim_strings.h");
    assert!(h.contains("{\"Calavera Café\", \"Calavera Café\"},") && !h.contains("{\"Muertos\", \"Muertos\"}"), "Calavera Café replaces Muertos (EN and IT)");
    assert!(h.contains("{\"Noir & Gold\", \"Noir e Oro\"},"), "Noir & Gold kept");
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(ovl.contains("void deco_calavera(") && ovl.contains("void deco_skull(") && ovl.contains("if (g_pal_idx == 1) deco_calavera(dl, a, b, u, al);"), "Art Deco frame with calavera corners (Calavera Cafe; Royale has its own stepped silhouette.2)");
    assert!(ovl.contains("g_frame_alpha = 0.55f + 0.45f * op;"), "frame follows the panel opacity");
    assert!(ovl.contains("float u = ImGui::GetFontSize() / 13.5f;"), "frame scales with the text size");
    assert_eq!(crate::config::Config::default().ui_palette, "calavera_royale");
    let win = win_src();
    assert!(win.contains("static UI_PALETTE: AtomicU32 = AtomicU32::new(1);"), "Calavera Café before the toml is read");
    println!("r6b2b: Calavera Café theme (default, legacy muertos alias), Art Deco double frame with calavera corners");
}

fn qoi(d: &[u8]) -> (usize, usize, Vec<u8>) {
    assert_eq!(&d[..4], b"qoif");
    let w = u32::from_be_bytes([d[4], d[5], d[6], d[7]]) as usize;
    let h = u32::from_be_bytes([d[8], d[9], d[10], d[11]]) as usize;
    let mut px = vec![0u8; w * h * 4];
    let mut idx = [[0u8; 4]; 64];
    let (mut r, mut g, mut b, mut a) = (0i32, 0i32, 0i32, 255i32);
    let (mut p, mut run) = (14usize, 0u32);
    for i in 0..w * h {
        if run > 0 {
            run -= 1;
        } else {
            let c = d[p];
            p += 1;
            if c == 0xFE {
                r = d[p] as i32; g = d[p + 1] as i32; b = d[p + 2] as i32; p += 3;
            } else if c == 0xFF {
                r = d[p] as i32; g = d[p + 1] as i32; b = d[p + 2] as i32; a = d[p + 3] as i32; p += 4;
            } else {
                match c >> 6 {
                    0 => { let e = idx[c as usize]; r = e[0] as i32; g = e[1] as i32; b = e[2] as i32; a = e[3] as i32; }
                    1 => { r = (r + ((c >> 4) & 3) as i32 - 2) & 255; g = (g + ((c >> 2) & 3) as i32 - 2) & 255; b = (b + (c & 3) as i32 - 2) & 255; }
                    2 => {
                        let e = d[p] as i32;
                        p += 1;
                        let vg = (c & 63) as i32 - 32;
                        r = (r + vg - 8 + ((e >> 4) & 15)) & 255; g = (g + vg) & 255; b = (b + vg - 8 + (e & 15)) & 255;
                    }
                    _ => run = (c & 63) as u32,
                }
            }
            idx[((r * 3 + g * 5 + b * 7 + a * 11) % 64) as usize] = [r as u8, g as u8, b as u8, a as u8];
        }
        px[i * 4..i * 4 + 4].copy_from_slice(&[r as u8, g as u8, b as u8, a as u8]);
    }
    assert_eq!(&d[p..p + 8], &[0, 0, 0, 0, 0, 0, 0, 1], "QOI end marker");
    (w, h, px)
}

#[test]
fn logo_banner_texture() {
    let h = include_str!("../native/retrorbis_grim_logo_data.h");
    let num = |k: &str| -> usize {
        let i = h.find(k).unwrap() + k.len();
        h[i..].trim_start().split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
    };
    let (w, hh, n) = (num("retrorbis_logo_w ="), num("retrorbis_logo_h ="), num("retrorbis_logo_qoi_size ="));
    let body = &h[h.find("retrorbis_logo_qoi[").unwrap()..];
    let body = &body[body.find('{').unwrap() + 1..body.find("};").unwrap()];
    let bytes: Vec<u8> = body.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
    assert_eq!(bytes.len(), n);
    assert!(n < 150_000, "embedded banner stays small ({} bytes)", n);
    let (qw, qh, px) = qoi(&bytes);
    assert_eq!((qw, qh), (w, hh));
    assert!((360..=420).contains(&w), "compact banner width {}", w);
    let aspect = w as f32 / hh as f32;
    assert!((aspect - 1196.0 / 437.0).abs() < 0.05, "aspect ratio of the cropped Lockup C kept ({})", aspect);
    let vis = (0..w * hh).filter(|i| px[i * 4 + 3] > 0).count() as f32 / (w * hh) as f32;
    assert!(vis > 0.2 && vis < 0.8, "visible pixels {}", vis);
    assert!(px[3] == 0 && px[(w * hh - 1) * 4 + 3] == 0, "transparent corners");
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    assert!(ovl.contains("#include \"retrorbis_grim_logo_data.h\""));
    assert!(ovl.contains("f_texp(0x0DE1, 0x2801, 0x2601); f_texp(0x0DE1, 0x2800, 0x2601);") && ovl.contains("f_texp(0x0DE1, 0x2802, 0x812F); f_texp(0x0DE1, 0x2803, 0x812F);"), "GL_LINEAR + GL_CLAMP_TO_EDGE");
    assert!(ovl.contains("if (g_logo_tex && f_istex(g_logo_tex)) return g_logo_tex;"), "recreated when the GL context was reset");
    assert!(ovl.contains("if (!draw_banner(300.0f)) draw_logo(false);   // official RetrOrbis banner (Lockup C)"), "official banner in the F10 header (code logo only as a fallback)");
    println!("r6b2b: RetrOrbis Lockup C banner {}x{} RGBA, QOI {} bytes (raw {}), visible {:.0}%", w, hh, n, w * hh * 4, vis * 100.0);
}

#[test]
fn look_fade_wiring() {
    let win = win_src();
    assert_eq!(crate::fade::FADE_MS, 300);
    assert!(win.contains("if s.req_look != 0 || s.req_fx_reset != 0 || s.req_wide_reset != 0 || s.preset_req == 2 || s.preset_req == 4 {"), "Look, Defaults x2, Custom load, Reset to Built-in");
    let begin = win.find("look_fade_begin(why);").unwrap();
    let store = win.find("if s.req_look != 0 {").unwrap();
    assert!(begin < store, "dissolve starts before the new values are stored");
    let resolve = win.find("p.resolve_lut(&stem").unwrap();
    let blend = win.find("// blend with what was on screen").unwrap();
    assert!(resolve < blend, "LUT coefficients blended after resolve_lut");
    assert!(win.contains("let active = p.active() || fade_from.map(|q| q.active()).unwrap_or(false);"), "pass kept on while fading out");
    assert_eq!(win.matches("p = g.shown(p, now);").count(), 2, "effects pass + CRT/glass pass");
    assert!(win.contains("let p = scene_shown(p);   // look dissolve"), "Scene pass");
    assert!(win.contains("if FADE_LOGN.fetch_add(1, Relaxed) < 200 {"), "one log line per switch, capped");
    println!("r6b2b: look dissolve wired on Look / Custom load / Reset / Defaults; effects, CRT/glass and Scene passes blend");
}

#[cfg(test)]
mod look_fade_tests {
    use crate::config::Config;

    fn src(rel: &str) -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join(rel)).unwrap().replace("\r\n", "\n")
    }

    #[test]
    fn f10_width_title_credits_corners_theme() {
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        // 1. banner dummy reserves only the banner width; Search aligns to the natural width
        assert!(ovl.contains("ImGui::Dummy(ImVec2(bw, bh + 4.0f * u));") && !ovl.contains("ImGui::Dummy(ImVec2(av, bh + 4.0f * u));"), "banner dummy not full width");
        assert!(ovl.contains("float nat_right = g_f10_nat_w - pad_r;") && ovl.contains("g_f10_nat_w *= fnow / g_f10_nat_font;"), "Search aligned to the natural width, scaled with Text Size");
        // 2. title bar breathing room on F10 and Welcome
        assert_eq!(ovl.matches("title_pad_push();").count(), 2, "title padding defined once, pushed for Welcome and F10");
        // 3. no banner in Credits
        assert!(!ovl.contains("draw_banner(260.0f)") && ovl.contains("draw_banner(300.0f)") && ovl.contains("draw_banner(420.0f)"), "banner only in the F10 header and Welcome");
        // 4. larger corner calaveras
        assert!(ovl.contains("q1(c.x + sx * 25.0f * u, c.y + sy * 25.0f * u)") && ovl.contains("1.9f * u, amber, hole"), "corner cartouche 25u, skull 1.9u");
        // 5. Theme combo width from the text
        assert!(ovl.contains("ImGui::SetNextItemWidth(fmaxf(fs * 9.0f, pw));") && !ovl.contains("ImGui::SetNextItemWidth(fs * 7.0f);"), "Theme combo wide enough");
        let win = super::win_src();
        assert!(win.contains("(ui_palette: noir, calavera_cafe or calavera_royale)") && !win.contains("noir or muertos"), "startup log names the 3 palettes");
        println!("r6b2c: F10 width fix, title padding, Credits banner removed, larger calaveras, Theme combo, log string");
    }

    #[test]
    fn crt_toggle_and_transition_speed_wiring() {
        let win = super::win_src();
        assert!(win.contains("look_fade_begin(\"CRT On/Off (F5)\");"), "F5 starts the dissolve");
        assert!(win.contains("ToggleSnapshot::capture") && win.contains("look_fade_begin(lbl)"), "F10 toggles start the dissolve via ToggleSnapshot");
        assert!(win.contains("crate::wide::trans_curve_ms(now.saturating_sub(t0), fade_ms)"), "F12 uses the global Transition Speed");
        assert!(win.contains("if pend >= 0 && fade_ms == 0 {"), "F12 instant at 0 ms");
        assert!(win.contains("look_fade_save_pairs(crate::fade::fade_ms())"), "Save to TOML writes look_fade_ms");
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        assert!(ovl.contains("F::Combo(T(S::TRANSITION_SPEED), &ti, tn, 4)") && ovl.contains("int look_fade_ms;"), "Transition Speed selector");
        let st = src("src/retrorbis-grim-loader/native/retrorbis_grim_strings.h");
        for t in ["Transition Speed", "Velocità Transizione", "Instant (0 ms)", "Normal (300 ms)", "Smooth (500 ms)", "Cinematic (1000 ms)", "Istantanea (0 ms)", "Normale (300 ms)", "Morbida (500 ms)", "Cinematografica (1000 ms)"] {
            assert!(st.contains(t), "missing string {}", t);
        }
        println!("r6b2c: CRT On/Off dissolve wiring (F5, F10), global Transition Speed incl. F12, selector strings");
    }

    #[test]
    fn look_fade_ms_toml_round_trip() {
        assert_eq!(Config::default().look_fade_ms, 500);   // Smooth (500 ms) is the default
        for (txt, want) in [("look_fade_ms = 0\n", 0u32), ("look_fade_ms = 300\n", 300), ("look_fade_ms = 500\n", 500), ("look_fade_ms = 1000\n", 1000), ("look_fade_ms = 4000\n", 1000), ("look_fade_ms = -5\n", 0)] {
            let (c, _) = Config::parse(txt);
            assert_eq!(c.look_fade_ms, want, "{}", txt.trim());
        }
        let (c, w) = Config::parse("look_fade_ms = fast\n");
        assert_eq!(c.look_fade_ms, 500);
        assert!(w.iter().any(|m| m.contains("look_fade_ms")), "warning for a bad value");
        let out = crate::overlay::save_kv("ui_opacity = 1.00\n", &crate::config::look_fade_save_pairs(500));
        assert!(out.contains("look_fade_ms = 500"), "saved: {}", out);
        let (c2, _) = Config::parse(&out);
        assert_eq!(c2.look_fade_ms, 500, "round trip");
        let out0 = crate::overlay::save_kv("", &crate::config::look_fade_save_pairs(0));
        assert_eq!(Config::parse(&out0).0.look_fade_ms, 0);
        println!("r6b2c: look_fade_ms parsed (0/300/500/1000, clamped 0..=1000) and saved");
    }
}

#[cfg(test)]
mod royale_tests {
    use crate::config::{degauss_osd_alpha, deeds_title, palette_code, palette_name, secret_code_match, Config, HIDDEN_LOG_LINE};

    fn src(rel: &str) -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join(rel)).unwrap().replace("\r\n", "\n")
    }

    #[test]
    fn royale_default_palette_and_compat() {
        assert_eq!(Config::default().ui_palette, "calavera_royale");
        for v in ["calavera_royale", "\"calavera_royale\"", "Calavera_Royale", "royale", "\"Calavera Café Royale\""] {
            let (c, w) = Config::parse(&format!("ui_palette = {}\n", v));
            assert!(w.is_empty() && c.ui_palette == "calavera_royale", "{} -> {} {:?}", v, c.ui_palette, w);
        }
        for (v, want) in [("noir", "noir"), ("\"noir_gold\"", "noir"), ("calavera_cafe", "calavera_cafe"), ("\"muertos\"", "calavera_cafe"), ("calavera", "calavera_cafe")] {
            let (c, w) = Config::parse(&format!("ui_palette = {}\n", v));
            assert!(w.is_empty() && c.ui_palette == want, "{} -> {}", v, c.ui_palette);
        }
        assert_eq!((palette_code("noir"), palette_code("calavera_cafe"), palette_code("muertos"), palette_code("calavera_royale")), (0, 1, 1, 2));
        assert_eq!((palette_name(0), palette_name(1), palette_name(2)), ("noir", "calavera_cafe", "calavera_royale"));
        let st = src("src/retrorbis-grim-loader/native/retrorbis_grim_strings.h");
        assert!(st.contains("constexpr Tr PALETTE_NAMES[3]") && st.contains("{\"Calavera Café Royale\", \"Calavera Café Royale\"}"), "Royale name EN + IT");
        assert!(st.contains("{\"Calavera Café\", \"Calavera Café\"},") && st.contains("{\"Noir & Gold\", \"Noir e Oro\"},"), "older themes kept");
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        assert!(ovl.contains("if (ImGui::Combo(\"##retrorbis_pal_top\", &pi, pn, 3))") && ovl.contains("if (F::Combo(T(S::UI_PALETTE), &pi, pn, 3))"), "3 themes in both Theme dropdowns");
        assert!(ovl.contains("ImGui::CalcTextSize(pn[2]).x)) + ImGui::GetFrameHeight()"), "Theme width includes Calavera Café Royale");
        for f in ["void royale_background()", "void royale_frame_extras(", "void royale_header_caps()", "void royale_divider_mark()", "if (g_pal_idx == 2) royale_frame_extras(dl, a, b, u, al);"] {
            assert!(ovl.contains(f), "Royale drawing missing: {}", f);
        }
        let win = super::win_src();
        assert!(win.contains("(ui_palette: noir, calavera_cafe or calavera_royale)"), "startup log lists the 3 palettes");
        assert!(win.contains("let pal = match s.ui_palette { 0 => 0, 1 => 1, _ => 2 };"), "F10 palette code keeps Royale");
        println!("calavera_royale default, noir / calavera_cafe / muertos kept, 3-theme dropdowns, Royale ornaments");
    }

    #[test]
    fn playtest_fixes_royale_headers_and_top_osd() {
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        // black square body background no longer revealed in the bottom corner notches (Royale skips SetNextWindowBgAlpha)
        assert_eq!(ovl.matches("if (g_pal_idx != 2) ImGui::SetNextWindowBgAlpha(").count(), 2, "Royale WindowBg stays fully transparent");
        // title centred on the visible glyphs
        assert!(ovl.contains("y = band_mid - (gy0 + gy1) * 0.5f;"), "title centred on glyph bounds");
        // warm orbital gold
        assert!(ovl.contains("static const unsigned ROY_GOLD = 0xE29F3C, ROY_BRONZE = 0xA46C28, ROY_AMBER = 0xF0B256;"));
        assert!(!ovl.contains("0xD8AC52") && !ovl.contains("0x9E7934"), "old lemony Royale golds replaced");
        // welcome epigraph between two dividers, slightly larger
        assert!(ovl.contains("ImGui::PushFont(NULL, ImGui::GetFontSize() * 1.12f);"));
        // section headers and sub-headers larger and bolder, content shifted right
        assert_eq!(ovl.matches("section_header(lb").count(), 2);
        assert!(ovl.contains("static const float SEC_SHIFT = 9.0f;"));
        assert!(ovl.contains("if (ttl) title_push(1.16f);") && ovl.contains("title_push(1.16f);   // section headers in Cinzel"));
        // OSD timing: full until 1850 ms, gone at 2200 ms
        assert!(ovl.contains("float a = age < 1850 ? 1.0f : (age < 2200 ?"));
        println!("Royale corners clean, glyph-centred title, warm gold, epigraph, bold headers, top-centre borderless OSD");
    }

    #[test]
    fn royale_stepped_silhouette_and_clean_background() {
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        // stepped Art Deco silhouette replaces the square window box (Royale only)
        assert!(ovl.contains("void royale_silhouette(ImVec2* pts, ImVec2 a, ImVec2 b, float s1, float s2, float m)"), "stepped silhouette");
        assert!(ovl.contains("int royale_style_push()") && ovl.contains("ImGui::PushStyleColor(ImGuiCol_WindowBg, clear);") && ovl.contains("ImGui::PushStyleVar(ImGuiStyleVar_WindowBorderSize, 0.0f);"), "square window bg and border hidden for Royale");
        assert_eq!(ovl.matches("royale_style_push();   // Royale style").count(), 2, "Welcome and F10");
        assert_eq!(ovl.matches("AddRectFilled(ImVec2(a.x").count() >= 3, true, "silhouette from overlapping rectangles");
        // smooth background: no fan-filigree grid, sunburst kept
        assert!(!ovl.contains("filigree: rows of scalloped fans") && !ovl.contains("fans from the inner bottom corners"), "no background fan grid");
        assert!(ovl.contains("// golden sunburst rays behind the RetrOrbis logo"), "sunburst kept");
        assert_eq!(ovl.matches("royale_background();   // silhouette + title band first").count(), 2, "background drawn before the title text");
        // no noisy chevrons or keystone, double stepped border, 4 calaveras
        let fs = ovl.find("void royale_frame_extras(ImDrawList* dl, ImVec2 a, ImVec2 b, float u, float al) {").unwrap();
        let fe = ovl[fs..].find("\n}\n").unwrap();
        let body = &ovl[fs..fs + fe];
        assert!(!body.contains("chevron") && !body.contains("keystone"), "no chevrons or keystone on the Royale border");
        assert!(body.contains("// outer rail: bright warm gold") && body.contains("// inner parallel rail"), "double-rail stepped border");
        assert!(body.contains("// 4 corner calaveras") && body.contains("deco_skull("), "4 corner calaveras");
        assert!(ovl.contains("if (g_pal_idx == 1) deco_calavera(dl, a, b, u, al);"), "Calavera Cafe frame unchanged, Royale no longer draws the square Cafe frame");
        // section headers with diamond end-caps kept, clean title accents
        assert!(ovl.contains("void royale_header_caps()") && ovl.contains("void royale_divider_mark()"), "diamond section headers and dividers kept");
        assert!(ovl.contains("minimal golden hairline + small diamond flanking the title"), "title flanked by hairlines and diamonds");
        assert!(!ovl.contains("stepped Art Deco accent bars flanking the title"), "old stepped title bars removed");
        println!("Royale stepped silhouette, smooth background, no chevrons, 4 calaveras, sunburst, diamond headers");
    }

    #[test]
    fn transition_speed_default_500() {
        assert_eq!(Config::default().look_fade_ms, 500);
        assert_eq!(crate::fade::FADE_DEFAULT_MS, 500);
        assert_eq!(crate::fade::FADE_MS, 300, "Normal (300 ms) stays an option");
        let out = crate::overlay::save_kv("ui_opacity = 1.00\n", &crate::config::look_fade_save_pairs(500));
        assert!(out.contains("look_fade_ms = 500"), "{}", out);
        assert_eq!(Config::parse(&out).0.look_fade_ms, 500);
        let win = super::win_src();
        assert!(win.contains("default 500; Look, preset, Defaults, CRT On/Off, F12)"), "startup log says default 500");
        println!("Transition Speed default 500 ms (Smooth), options 0 / 300 / 500 / 1000 kept");
    }

    #[test]
    fn deeds_of_the_dead_rule() {
        for roll in 0..40 {
            assert!(deeds_title(11, 2, roll), "2 November: always");
        }
        let hits = (0..20).filter(|r| deeds_title(12, 18, *r)).count();
        assert_eq!(hits, 1, "other days: 1 in 20");
        assert!(!deeds_title(11, 3, 5) && !deeds_title(2, 11, 7));
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        assert!(ovl.contains("bool deeds_variant(int month, int day, unsigned roll) { return (month == 11 && day == 2) || roll % 20u == 0u; }"), "same rule in the overlay");
        assert!(ovl.contains("if (wv && !g_wel_prev) g_wel_deeds = deeds_variant(mm, dd, egg_roll());"), "welcome: rolled once per open");
        assert!(ovl.contains("if (fv && !g_f10_prev) g_f10_deeds = deeds_variant(mm, dd, egg_roll());"), "F10: rolled once per open");
        let st = src("src/retrorbis-grim-loader/native/retrorbis_grim_strings.h");
        assert!(st.contains("Deeds of the Dead###retrorbis_welcome") && st.contains("Deeds of the Dead  (F10 = Close)###retrorbis_panel"));
        println!("Deeds of the Dead always on 2 November, 1 in 20 otherwise, rolled per open");
    }

    #[test]
    fn crt_watcher_sync_no_double_fade() {
        let win = super::win_src();
        assert!(win.contains("CRT_FADE_PREV.store(f.crt, Relaxed);   // the F10 CRT watcher already knows this state"), "F5 syncs the watcher");
        assert!(win.contains("if s.req_look != 0 || s.req_fx_reset != 0 || s.req_wide_reset != 0 || s.preset_req == 2 || s.preset_req == 4 {\n            if let Some(c) = FX.lock().ok().and_then(|g| g.map(|f| f.crt)) {\n                CRT_FADE_PREV.store(c, Relaxed);"), "Look / preset / Reset / Defaults sync the watcher after they are applied");
        let sync = win.find("CRT_FADE_PREV.store(c, Relaxed);").unwrap();
        let preset = win.find("preset_action(s.preset_req, &n);").unwrap();
        assert!(preset < sync, "sync after the preset action");
        println!("F5 and Look/preset/Reset/Defaults sync the CRT watcher: one look fade per action");
    }

    #[test]
    fn title_bar_redraw() {
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        assert!(ovl.contains("ImGui::Begin(\"###retrorbis_welcome\"") && ovl.contains("ImGui::Begin(\"###retrorbis_panel\""), "built-in title hidden");
        assert_eq!(ovl.matches("draw_title_bar(T(").count(), 2, "custom title on Welcome and F10");
        assert!(ovl.contains("float tfs = fs * 1.15f;") && ovl.contains("float y = band_mid - ts.y * 0.5f;"), "larger title, vertically centred");
        // the title was invisible because the clip rect was intersected with the content clip rect (below the title bar)
        assert!(ovl.contains("win->Pos.y + tbh), false);"), "title clip rect ignores the content clip rect");
        assert!(!ovl.contains("bot), true);"), "no intersected clip rect for the title");
        assert!(ovl.contains("ImVec4 tc = g_pal.text; tc.w = 1.0f;"), "opaque theme title colour");
        println!("title bar text redrawn in Cinzel at 1.15x, vertically centred (Welcome, F10, 3 themes)");
    }

    #[test]
    fn easter_eggs_and_secret_codes() {
        let ovl = src("src/retrorbis-grim-loader/native/retrorbis_grim_ovl.cpp");
        let st = src("src/retrorbis-grim-loader/native/retrorbis_grim_strings.h");
        let win = super::win_src();
        // 1 Degauss OSD
        assert!(st.contains("constexpr Tr DEGAUSS_OSD = {\"DEGAUSSING...\", \"SMAGNETIZZAZIONE...\"};"));
        // retro CRT monitor OSD box, dead centre, F4 only
        assert!(st.contains("constexpr Tr DEGAUSS_OSD_TITLE = {\"DEGAUSSING...\", \"SMAGNETIZZAZIONE...\"};"), "OSD title EN + IT");
        assert!(ovl.contains("const char* t = T(S::DEGAUSS_OSD_TITLE);"), "OSD shows DEGAUSS / SMAGNETIZZAZIONE");
        assert!(ovl.contains("GetForegroundDrawList()") && ovl.contains("float x0 = (ds.x - bw) * 0.5f, y0 = 32.0f * k;"), "OSD banner at the top centre of the foreground draw list");
        assert!(!ovl.contains("dl->AddRect(p0, p1, G(56, 255, 114, 245)") && !ovl.contains("G(5, 20, 8, 224)"), "borderless OSD, no box border lines");
        assert!(ovl.contains("float al = (i == 0 ? 0.36f : 0.07f) * a;") && ovl.contains("float fg = 0.83f * a;"), "soft scrim 0.36, foreground 0.83");
        assert!(ovl.contains("float dx = (3.8f - 2.1f * ph) * k;") && ovl.contains("const float offs[3] = { -dx, dx, 0.0f };"), "RGB chromatic aberration on the OSD");
        assert!(ovl.contains("// coil icon"), "vector coil icon kept");
        assert!(ovl.contains("const int NB = 15;") && ovl.contains("float prog = (float)age / 1500.0f;"), "segmented progress bar over the Degauss cycle");
        assert!(ovl.contains("float tfs = fs * 1.30f;") && ovl.contains("float track = 4.0f * k"), "compact wide OSD title");
        assert!(ovl.contains("void degauss_osd_draw(int w)") && ovl.contains("degauss_osd_draw(w);   // Degauss OSD"));
        assert!(win.contains("degauss_osd_note();   // Degauss OSD"), "F4 shows the OSD");
        // the OSD is shown only by F4, and it sits in the exact centre of the screen
        assert_eq!(win.matches("degauss_osd_note();").count(), 1, "degauss_osd_note(): called only by the F4 key");
        assert!(!win.contains("degauss_osd_note();\n            log(\"Degauss (secret F10 button)\")"), "secret F10 buttons do not show the OSD");
        assert!(!ovl.contains("            retrorbis_ovl_degauss_note();"), "1998 preview does not show the OSD");
        assert!(ovl.contains("s->demake_on = s->demake_on ? 0 : 1;"), "1998 secret code toggles PS1 Demake Mode");
        assert!(win.contains("retrorbis_ovl_degauss_skip_on_take()"), "power-on Degauss wave honours the 1998 skip");
        assert!(ovl.contains("float x0 = (ds.x - bw) * 0.5f, y0 = 32.0f * k;"), "OSD at the top centre");
        assert!(!ovl.contains("y0 = (ds.y - bh) * 0.5f;"), "OSD no longer at the centre");
        assert_eq!(degauss_osd_alpha(0), 1.0);
        assert_eq!(degauss_osd_alpha(1500), 1.0);   // bar reaches 100% while fully visible
        assert_eq!(degauss_osd_alpha(1849), 1.0);
        assert!((degauss_osd_alpha(2025) - 0.5).abs() < 1e-5);
        assert_eq!(degauss_osd_alpha(2200), 0.0);
        // 2 rotating welcome lines
        assert!(st.contains("constexpr Tr WEL_QUIPS[8]"));
        assert!(ovl.contains("T(S::WEL_QUIPS[g_quip < 0 ? 0 : g_quip])"), "welcome shows one rotating line");
        // 4 secret codes (7 codes + 2 aliases)
        for c in ["rubacava", "number9", "glottis", "sproutella", "deeds", "el marrow", "1998", "retrorbis", "geekube"] {
            assert!(ovl.contains(&format!("\"{}\"", c)), "secret code missing: {}", c);
        }
        assert!(secret_code_match("  Rubacava ") && secret_code_match("RUBACAVA") && !secret_code_match("rubacav"));
        assert!(ovl.contains("int n = 0;\n    for (int k = 0; g_search[k] && n < 63; k++)") , "query lower-cased");
        assert!(ovl.contains("while (n > 0 && g_q[n - 1] == ' ') n--;"), "query trimmed");
        for f in ["S::SECRET_TITLE", "S::SEC_N9_TITLE", "S::SEC_GL_TITLE", "S::SEC_SP_TITLE", "S::SEC_DEEDS_TITLE", "S::SEC_1998_TITLE", "S::SEC_RB_TITLE", "void sproutella_petals()", "g_deeds_unlocked = true"] {
            assert!(ovl.contains(f), "secret card missing: {}", f);
        }
        assert!(ovl.contains("if (secret_button(S::SECRET_BUTTON)) __sync_lock_test_and_set(&g_dg_req, 1);"), "rubacava Degauss button");
        assert!(ovl.contains("if (secret_button(S::SEC_GL_BUTTON)) __sync_lock_test_and_set(&g_dg_req, 1);"), "glottis Degauss button");
        assert!(win.contains("Degauss (secret F10 button)"), "secret button fires the real Degauss");
        // badge uses live data only
        for f in ["s->room[0] ? s->room", "count_nul_list(s->preset_items", "s->look_items", "GetTickCount() - g_session_t0"] {
            assert!(ovl.contains(f), "badge live data missing: {}", f);
        }
        // 5 hidden log line
        assert_eq!(HIDDEN_LOG_LINE, "department of death: number nine ticket validated — enjoy the afterlife in HD");
        assert!(win.contains("log(crate::config::HIDDEN_LOG_LINE);"), "hidden line written at startup");
        println!("Degauss OSD, 8 welcome lines, 7 secret codes (+2 aliases), hidden log line");
    }
}

// ---------------------------------------------------------------- external language files
/// Minimal reader of the flat language files: "KEY" = "value" lines (basic strings), comments and blank lines skipped.
fn parse_lang(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some(rest) = line.strip_prefix('"') else { panic!("line {}: key must be quoted", n + 1) };
        let (key, rest) = rest.split_once('"').expect("closing quote of the key");
        let rest = rest.trim_start().strip_prefix('=').expect("= after the key").trim_start();
        let body = rest.strip_prefix('"').expect("quoted value");
        let mut val = String::new();
        let mut chars = body.chars();
        let mut closed = false;
        while let Some(c) = chars.next() {
            if c == '"' {
                closed = true;
                break;
            }
            if c == '\\' {
                match chars.next() {
                    Some('"') => val.push('"'),
                    Some('\\') => val.push('\\'),
                    Some('n') => val.push('\n'),
                    Some('t') => val.push('\t'),
                    Some(o) => panic!("line {}: unsupported escape \\{}", n + 1, o),
                    None => panic!("line {}: trailing backslash", n + 1),
                }
            } else {
                val.push(c);
            }
        }
        assert!(closed, "line {}: unterminated value", n + 1);
        out.push((key.to_string(), val));
    }
    out
}

fn unescape(lit: &str) -> String {
    // the built-in literals use the same escapes as the language files
    let mut v = String::new();
    let mut it = lit.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => v.push('\n'),
                Some('t') => v.push('\t'),
                Some(o) => v.push(o),
                None => {}
            }
        } else {
            v.push(c);
        }
    }
    // literals() maps each source byte to one char: rebuild the UTF-8 text
    let bytes: Vec<u8> = v.chars().map(|c| c as u32 as u8).collect();
    String::from_utf8(bytes).unwrap_or(v)
}

#[test]
fn language_files_key_parity_and_fallback() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let en = std::fs::read_to_string(root.join("assets/RetrOrbis/grim/lang/en.toml")).expect("assets/RetrOrbis/grim/lang/en.toml");
    let it = std::fs::read_to_string(root.join("assets/RetrOrbis/grim/lang/it.toml")).expect("assets/RetrOrbis/grim/lang/it.toml");
    let en = parse_lang(&en);
    let it = parse_lang(&it);
    let built = table();
    assert_eq!(en.len(), built.len(), "en.toml key count = built-in key count");
    assert_eq!(it.len(), built.len(), "it.toml key count = built-in key count");
    for (i, (name, ben, bit)) in built.iter().enumerate() {
        assert_eq!(&en[i].0, name, "en.toml key order/name");
        assert_eq!(&it[i].0, name, "it.toml key order/name");
        assert_eq!(en[i].1, unescape(ben), "en.toml text of {}", name);
        assert_eq!(it[i].1, unescape(bit), "it.toml text of {}", name);
        assert!(!en[i].1.is_empty() && !it[i].1.is_empty(), "{} empty", name);
        assert_eq!(id_suffix(&en[i].1), id_suffix(&it[i].1), "{} ID suffix", name);
    }
    // registry used by the C++ loader lists exactly the same keys
    let reg = include_str!("../native/retrorbis_grim_lang_table.h");
    let reg_keys: Vec<String> = reg.lines().filter_map(|l| l.trim().strip_prefix("{\"")).map(|l| l.split('"').next().unwrap().to_string()).collect();
    assert_eq!(reg_keys, built.iter().map(|b| b.0.clone()).collect::<Vec<_>>(), "retrorbis_grim_lang_table.h keys");
    // fallback: the loader keeps the built-in text when a file or key is missing, and rejects unsafe overrides
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let lang = include_str!("../native/retrorbis_grim_lang.h");
    assert!(ovl.contains("return o ? o : (li == 1 ? t.it : t.en);"), "built-in fallback in T()");
    assert!(lang.contains("if (!f) return -1;"), "missing file: built-in texts");
    assert!(lang.contains("lang_compatible(base, val)"), "invalid overrides rejected");
    assert!(lang.contains("RetrOrbis\\\\grim\\\\lang\\\\%s"), "language files read from RetrOrbis\\grim\\lang");
    // OSD label
    let osd = built.iter().find(|b| b.0 == "DEGAUSS_OSD_TITLE").unwrap();
    assert_eq!((osd.1.as_str(), osd.2.as_str()), ("DEGAUSSING...", "SMAGNETIZZAZIONE..."));
    println!("{} keys in the built-in table, en.toml and it.toml (parity ok), built-in fallback wired", built.len());
}

#[test]
fn language_parser_sample() {
    let v = parse_lang("# c\n\"A\" = \"x \\\"q\\\" \\\\ y\"\n\n\"B[0]\" = \"z\"\n");
    assert_eq!(v, vec![("A".to_string(), "x \"q\" \\ y".to_string()), ("B[0]".to_string(), "z".to_string())]);
}


// ---------------------------------------------------------------- Language width, playtime, 1998 PS1 Demake, HUD button
#[test]
fn language_width_demake_playtime_and_hud_button() {
    let ovl = include_str!("../native/retrorbis_grim_ovl.cpp");
    let win = win_src();

    // 1. Language dropdown widened dynamically
    assert!(!ovl.contains("ImGui::SetNextItemWidth(fs * 5.6f);"), "old narrow Language combo width removed");
    assert!(ovl.contains("ImGui::CalcTextSize(ln[0]).x, ImGui::CalcTextSize(ln[1]).x"), "Language combo width computed from text size");

    // 2. Secret codes playtime / /played and 1998
    assert_eq!(crate::config::secret_code_name("playtime"), Some("playtime"));
    assert_eq!(crate::config::secret_code_name("  /PLAYED "), Some("playtime"));
    assert_eq!(crate::config::secret_code_name("played"), Some("playtime"));
    assert_eq!(crate::config::secret_code_name("  PLAYED "), Some("playtime"));
    assert_eq!(crate::config::secret_code_name("1998"), Some("1998"));
    assert_eq!(crate::config::secret_code_name("unknown"), None);
    assert!(ovl.contains("\"/played\"") && ovl.contains("\"playtime\""), "playtime and /played wired in retrorbis_grim_ovl.cpp");
    assert!(ovl.contains("S::SEC_PLAYTIME_OSD_FMT"), "playtime OSD wired");

    // 3. PS1 1998 Demake shader + FxParams + Transition Speed fade
    let fx_off = crate::fx::FxParams::default();
    assert!(!fx_off.active());
    let mut fx_on = fx_off;
    fx_on.demake = 1.0;
    assert!(fx_on.active(), "1998 Demake runs even when master == 0 (Original Look)");
    assert!(crate::fx::FX_SRC_ALL().contains("u_demake") && crate::fx::FX_SRC_ALL().contains("vec2(320.0, 240.0)") && crate::fx::FX_SRC_ALL().contains("BAYER[16]"));

    // Transition Speed smoothstep blend of demake (pure, no global static race)
    use crate::fade::Blend;
    let mid = crate::fx::FxParams::blend(&fx_off, &fx_on, crate::fade::smoothstep(0.5));
    assert!((mid.demake - 0.5).abs() < 1e-4, "midpoint of fade should be 0.5, got {}", mid.demake);
    assert!(mid.active(), "blending demake keeps pass active even when master == 0");
    let done = crate::fx::FxParams::blend(&fx_off, &fx_on, crate::fade::smoothstep(1.0));
    assert!((done.demake - 1.0).abs() < 1e-4, "end of fade should be 1.0");
    let back = crate::fx::FxParams::blend(&fx_on, &fx_off, crate::fade::smoothstep(1.0));
    assert!((back.demake - 0.0).abs() < 1e-4, "fade back to off ends at 0.0");
    assert!(!back.active(), "pass turns off cleanly when demake finishes fading out with master == 0");

    // 4. Top-right pre-CRT HUD button config, click consumption, and movie auto-hide
    assert!(crate::config::Config::default().ui_hud_button, "ui_hud_button enabled by default");
    let (c_false, w) = crate::config::Config::parse("ui_hud_button = false\n");
    assert!(!c_false.ui_hud_button && w.is_empty());
    let (c_bad, w2) = crate::config::Config::parse("ui_hud_button = maybe\n");
    assert!(c_bad.ui_hud_button && w2.iter().any(|m| m.contains("ui_hud_button")));
    assert_eq!(crate::config::hud_button_save_pairs(false), vec![("ui_hud_button", "false".to_string())]);
    assert!(ovl.contains("if (in_hud_btn(mx, my)) { g_hud_down = 1; return 0; }"), "HUD button consumes WM_LBUTTONDOWN");
    assert!(ovl.contains("s->movie_playing == 0"), "HUD button auto-hides during movies");
    assert!(ovl.contains("unsigned tex = logo_texture();") && ovl.contains("const char* tip = (s->key_overlay[0] && strcmp(s->key_overlay, \"Off\") != 0 && _stricmp(s->key_overlay, \"none\") != 0) ? s->key_overlay : \"RetrOrbis\";") && !ovl.contains("const char* tip = \"F10\";"), "HUD button renders real RetrOrbis logo texture with the active overlay key as hover tooltip");
    assert!(win.contains("FILM_ACTIVE.load(Relaxed) || MFX_ACTIVE.load(Relaxed)"), "movie_playing tracks all movies");

    // 5. F10 Search flicker regression check (live frame counters + secret code category suppression)
    assert!(ovl.contains("void TextLive(const char* match_label"), "F::TextLive matches static label instead of live counters");
    assert!(ovl.contains("F::TextLive(T(S::HD_COUNTS_FMT), T(S::HD_COUNTS_FMT), s->replaced, s->missing, s->frame);"), "HD_COUNTS_FMT uses F::TextLive so s->frame never flickers numeric searches");
    assert!(ovl.contains("if (secret_code() != SEC_NONE) { g_count_only = false; g_cat_all = false; return false; }"), "categories suppressed while an exact secret code is active");
    assert!(ovl.contains("if (!g_searching || secret_code() != SEC_NONE) for (int i = 0; i < 16; i++) g_cat_hits_prev[i] = 0;"), "g_cat_hits_prev cleared on search end or secret code");

    // 6. Welcome build date aligned to 2026-12-22
    assert_eq!(crate::RELEASE_DATE, "2026-12-22");

    // 7. 5 new Easter Eggs + Calavera Silver Screen Noir shader + F10 clues (1 + 2 + 3)
    for (q, name) in [
        ("calavera", "calavera"),
        ("  CALAVERA ", "calavera"),
        ("bluecasket", "bluecasket"),
        ("bonewagon", "bonewagon"),
        ("meche", "meche"),
        ("mercedes", "meche"),
        ("scythe", "scythe"),
    ] {
        assert_eq!(crate::config::secret_code_name(q), Some(name), "secret_code_name({})", q);
    }
    let mut fx_noir = crate::fx::FxParams::default();
    fx_noir.master = 0;
    fx_noir.noir = 1.0;
    assert!(fx_noir.active(), "Calavera Noir keeps pass active even when master == 0");
    assert!(crate::fx::FX_SRC_ALL().contains("u_noir"), "FX shader includes u_noir uniform");
    let mid_n = crate::fx::FxParams::blend(&fx_off, &fx_noir, crate::fade::smoothstep(0.5));
    assert!((mid_n.noir - 0.5).abs() < 1e-4, "noir blends via Transition Speed");
    assert!(ovl.contains("F10_CLUES[g_f10_clue % 13]"), "rotating F10 footer noir whisper");
    assert!(ovl.contains("SEARCH_CLUE_TIP"), "subtle ? tooltip next to Search");
    assert!(ovl.contains("SEC_CLUES[code - 1]"), "cross-clues inside secret cards");
    assert!(ovl.contains("void golden_embers()"), "Meche Golden Embers effect");
    assert!(ovl.contains("void track_visited_room("), "Scythe unique room tracker");
}


#[cfg(test)]
fn win_src() -> String {
    [
        include_str!("win/mod.rs"),
        include_str!("win/hooks.rs"),
        include_str!("win/textures.rs"),
        include_str!("win/movies.rs"),
        include_str!("win/gl_hooks.rs"),
        include_str!("win/overlay.rs"),
        include_str!("win/scene.rs"),
        include_str!("win/probes.rs"),
    ]
    .concat()
}
