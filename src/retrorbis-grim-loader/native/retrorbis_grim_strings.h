// Project:   RetrOrbis for Grim Fandango
// Mod ID:    retrorbis_grim
// Developer: Geekube Network
// License:   MIT (Copyright (c) 2026 Geekube Network, see LICENSE)
// RetrOrbis for Grim Fandango (retrorbis_grim) - retrorbis-grim-loader overlay strings (UTF-8 Italian accents, embedded fonts).
// Developer: Geekube Network. License: to be chosen before the public release.
// All texts of the F10 panel and of the welcome box, in one table, in English and Italian.
// Each entry is {English, Italian}; retrorbis_ovl.cpp picks one with T() from the UI language (ui_language in the toml).
// "##xxx" / "###xxx" suffixes are internal Dear ImGui IDs (not shown): they must be identical in both languages.
// printf specifiers (%s, %d, %u, %.2f) must appear in the same order in both languages.
// A test in src/uistrings.rs checks both rules and that no string is empty.
#pragma once
namespace S {
struct Tr {
    const char* en;
    const char* it;
};
// ---- windows
constexpr Tr WIN_PANEL = {"RetrOrbis for Grim Fandango  (F10 = Close)###retrorbis_panel", "RetrOrbis for Grim Fandango  (F10 = Chiudi)###retrorbis_panel"};
constexpr Tr WIN_WELCOME = {"Welcome###retrorbis_welcome", "Benvenuto###retrorbis_welcome"};
constexpr Tr VERSION_FMT = {"retrorbis-grim-loader %s", "retrorbis-grim-loader %s"};
constexpr Tr MASTER_FMT = {"MOD ON (Master ON/OFF of the Whole Mod)  [F%d]###retrorbis_master", "MOD ATTIVA (Master ON/OFF di tutta la mod)  [F%d]###retrorbis_master"};
constexpr Tr MASTER_OFF_NOTE = {"Mod off: 100% original game (backgrounds, Scene, effects, CRT, 16:9). Turn it back on to return to how it was.", "Mod spenta: gioco 100% originale (sfondi, Scena, effetti, CRT, 16:9). Riaccendi per tornare a com'era."};
// ---- categories (collapsible headers of the F10 panel)
constexpr Tr CAT_CRT = {"CRT & Glass", "CRT e Vetro"};
constexpr Tr CAT_FX = {"Color & Effects", "Colore ed Effetti"};
constexpr Tr CAT_INPUT = {"Input", "Input e Cursore"};
constexpr Tr CAT_UI = {"Interface & Language", "Interfaccia e Lingua"};
constexpr Tr CAT_DEBUG = {"Debug", "Debug e Cattura"};
// ---- Scene
constexpr Tr SC_STATE_FMT = {"   state: %s", "   stato: %s"};
constexpr Tr SC_STATES[6] = {
    {"off: no pass, image as in the original game", "spento: nessuna pass, immagine come nel gioco originale"},
    {"ACTIVE in this room (reflections, glow, probe and particles according to the boxes below)", "ATTIVO in questa stanza (riflessi, alone, sonda e particelle secondo le caselle qui sotto)"},
    {"this room has no lines in retrorbis_grim-scene.tsv: no effect", "questa stanza non ha righe in retrorbis_grim-scene.tsv: nessun effetto"},
    {"outside a scene (menu, movie, logos): no effect", "fuori scena (menu, filmato, loghi): nessun effetto"},
    {"pass failed: off for the session (see scene: in the log)", "pass fallita: spenta per la sessione (vedi scena: nel log)"},
    {"on, waiting for the first frame with the character mask", "acceso, in attesa del primo frame con la maschera dei personaggi"},
};
constexpr Tr SC_KEY_FMT = {"   reflections key: F%d (scene_key in the toml)", "   tasto riflessi: F%d (scene_key nel toml)"};
constexpr Tr SC_MASTER = {"Scene Effects On (scene)", "Effetti di Scena Accesi (scene)"};
constexpr Tr SC_REFLECT = {"Character Reflections (Same Switch as the F7 Key)", "Riflessi dei Personaggi (Stesso Interruttore del Tasto F7)"};
constexpr Tr SC_STRENGTH = {"Reflection Strength (x Room Line)##scstr", "Forza Riflessi (x Riga della Stanza)##scstr"};
constexpr Tr SC_BLUR = {"Reflection Blur (x Room Line)##scblur", "Sfocatura Riflessi (x Riga della Stanza)##scblur"};
constexpr Tr SC_HINT = {"1 = table values for the room; 0 = no reflection; 2 = double (cap 1). Only in rooms with a line.", "1 = valori della tabella per la stanza; 0 = niente riflesso; 2 = doppio (tetto 1). Solo nelle stanze con una riga."};
constexpr Tr SC_GLOW = {"Glow of the Painted Lamps (scene_glow)", "Alone delle Lampade Dipinte (scene_glow)"};
constexpr Tr SC_GLOW_STR = {"Glow Strength (x Room Lamp Lines)##scglow", "Forza Alone (x Righe Lamp della Stanza)##scglow"};
constexpr Tr SC_RAYS = {"Volumetric Light Rays from the Lamps (scene_rays; with the Glow On)", "Raggi di Luce Volumetrici dalle Lampade (scene_rays; con l'Alone Acceso)"};
constexpr Tr SC_RAYS_STR = {"Volumetric Ray Strength##screys", "Forza Raggi Volumetrici##screys"};
constexpr Tr SC_PROBE = {"Room Light on the Characters (Probe, scene_probe)", "Luce della Stanza sui Personaggi (Sonda, scene_probe)"};
constexpr Tr SC_PROBE_STR = {"Probe Strength (x Room Probe Line)##scprobe", "Forza Sonda (x Riga Probe della Stanza)##scprobe"};
constexpr Tr SC_FLICKER = {"Neon and Bulb Flicker (scene_flicker; Off by Default)", "Sfarfallio di Neon e Lampadine (scene_flicker; Spento di Default)"};
constexpr Tr SC_FLICKER_STR = {"Flicker Amplitude (x Table, Cap 15%; Dips 50%)##scflick", "Ampiezza Sfarfallio (x Tabella, Tetto 15%; Cali 50%)##scflick"};
constexpr Tr SC_OCCL = {"Occlusion: Probe and Glow Only on Visible Pixels (scene_occl; Background Z)", "Occlusione: Sonda e Alone Solo sui Pixel Visibili (scene_occl; Z dello Sfondo)"};
constexpr Tr SC_LIGHTS_HINT = {"1 = table values; 0 = off. The glow is covered only by visible characters; the probe touches only the visible character pixels.", "1 = valori della tabella; 0 = spento. L'alone è coperto solo dai personaggi visibili; la sonda tocca solo i pixel visibili dei personaggi."};
constexpr Tr SC_PARTICLES = {"Particles (Dust, Light Mist, Sparks, Sparkles; scene_particles)", "Particelle (Polvere, Nebbiolina, Scintille, Scintillii; scene_particles)"};
constexpr Tr SC_PARTICLES_STR = {"Particle Density (x Room Part Lines, Cap 2000 Quads)##scpart", "Densità Particelle (x Righe Part della Stanza, Tetto 2000 Quad)##scpart"};
constexpr Tr SC_NG_TITLE = {"Next-Gen (all on in Remaster HD; Master OFF = all off)", "Next-Gen (tutti accesi in Remaster HD; Master OFF = tutto spento)"};
constexpr Tr SC_NG_RIM = {"Rim Light on the 3D Characters (scene_rim)", "Rim Light sui Personaggi 3D (scene_rim)"};
constexpr Tr SC_NG_RIM_STR = {"Strength##scngrim", "Forza##scngrim"};
constexpr Tr SC_NG_CONTACT = {"Contact Shadows at the Feet / Micro-AO (scene_contact)", "Ombre di Contatto ai Piedi / Micro-AO (scene_contact)"};
constexpr Tr SC_NG_CONTACT_STR = {"Strength##scngcontact", "Forza##scngcontact"};
constexpr Tr SC_NG_BLOOM = {"Selective HDR Bloom on Highlights (scene_bloom)", "Bloom HDR Selettivo sulle Alte Luci (scene_bloom)"};
constexpr Tr SC_NG_BLOOM_STR = {"Strength##scngbloom", "Forza##scngbloom"};
constexpr Tr SC_NG_SSR = {"Manny's Reflection Where the Line Is Missing (scene_ssr)", "Riflesso di Manny Dove Manca la Riga (scene_ssr)"};
constexpr Tr SC_NG_SSR_STR = {"Strength##scngssr", "Forza##scngssr"};
constexpr Tr SC_NG_FOG = {"Depth Haze (scene_fog)", "Foschia di Profondità (scene_fog)"};
constexpr Tr SC_NG_FOG_STR = {"Strength##scngfog", "Forza##scngfog"};
constexpr Tr SC_NG_CAUSTICS = {"Animated Caustics in Water and Seabed (scene_caustics)", "Caustiche Animate in Acqua e Fondale (scene_caustics)"};
constexpr Tr SC_NG_CAUSTICS_STR = {"Strength##scngcaustics", "Forza##scngcaustics"};
constexpr Tr SC_NG_HALATION = {"35mm Film Halation (scene_halation)", "Halation Pellicola 35mm (scene_halation)"};
constexpr Tr SC_NG_HALATION_STR = {"Strength##scnghalation", "Forza##scnghalation"};
constexpr Tr SC_NG_VIGNETTE = {"Adaptive Cinematic Vignette (scene_vignette)", "Vignetta Cinematografica Adattiva (scene_vignette)"};
constexpr Tr SC_NG_VIGNETTE_STR = {"Strength##scngvignette", "Forza##scngvignette"};
constexpr Tr SC_NG_WINDOWS = {"Diagonal Beams from the Windows (scene_windows)", "Fasci Diagonali dalle Finestre (scene_windows)"};
constexpr Tr SC_NG_WINDOWS_STR = {"Strength##scngwindows", "Forza##scngwindows"};
constexpr Tr SC_NG_FLARE = {"Anamorphic Lens Flare from the Windows (scene_flare)", "Lens Flare Anamorfico delle Finestre (scene_flare)"};
constexpr Tr SC_NG_FLARE_STR = {"Strength##scngflare", "Forza##scngflare"};
constexpr Tr SC_NG_AIR = {"Living Air (Light Room Haze)", "Aria Viva (Foschia Leggera della Stanza)"};
constexpr Tr SC_NG_AIR_STR = {"Strength##scngair", "Forza##scngair"};
constexpr Tr SC_NG_AA = {"3D AA (Edges of Manny and 3D Objects)", "AA 3D (Bordi di Manny e Oggetti 3D)"};
constexpr Tr SC_NG_AA_STR = {"Strength##scngaa", "Forza##scngaa"};
constexpr Tr SC_PARTICLES_HINT = {"1 = as many as the table says; 0 = none. Behind visible characters. The ga_0 sparks start only with flicker on.", "1 = quante ne dice la tabella; 0 = nessuna. Dietro ai personaggi visibili. Le scintille di ga_0 partono solo con lo sfarfallio acceso."};
// ---- Screen 16:9
constexpr Tr WIDE_STATE_FMT = {"   state: %s", "   stato: %s"};
constexpr Tr WIDE_STATES[6] = {
    {"off by config (wide = false in the toml): no extra hooks", "spento da config (wide = false nel toml): nessun hook in più"},
    {"ACTIVE: the game stays 4:3 (or native), we widen the image to 16:9", "ATTIVO: il gioco resta in 4:3 (o nativo), noi allarghiamo l'immagine a 16:9"},
    {"16:9 turned off by you: the game as it is, decorative bars included", "16:9 spento da te: il gioco com'è, bande decorative comprese"},
    {"window not 16:9 (within 1%): nothing to do", "finestra non 16:9 (entro l'1%): nulla da fare"},
    {"game image not recognised (see 16:9: in the log): as the game", "immagine del gioco non riconosciuta (vedi 16:9: nel log): come il gioco"},
    {"CRT/glass pass failed: off for the session (16:9 continues)", "passata CRT/vetro fallita: spenta per la sessione (il 16:9 continua)"},
};
constexpr Tr WIDE_SRC_43 = {"   source: game option set to 4:3", "   sorgente: opzione del gioco su 4:3"};
constexpr Tr WIDE_SRC_NATIVE = {"   source: game option set to native 16:9", "   sorgente: opzione del gioco su 16:9 nativo"};
constexpr Tr WIDE_KEY_FMT = {"   16:9 key: F%d (wide_key in the toml)", "   tasto 16:9: F%d (wide_key nel toml)"};
constexpr Tr WIDE_Q2 = {"Extended 16:9  (Same Switch as the F9 Key, Instant)", "16:9 Esteso  (Stesso Interruttore del Tasto F9, Subito)"};
constexpr Tr WIDE_BALANCE = {"Stretch Balance##wbal", "Equilibrio Stiramento##wbal"};
constexpr Tr WIDE_BALANCE_HINT = {"0 = centre 1:1 and edges very stretched (Manny wide at the edges)   1 = equal stretch everywhere (everything a bit wide). Default 0.25.", "0 = centro 1:1 e bordi molto stirati (Manny largo ai bordi)   1 = stiramento uguale ovunque (tutto un po' largo). Di partenza 0,25."};
constexpr Tr WIDE_SCREEN_FMT = {"   current screen: %s", "   schermata adesso: %s"};
constexpr Tr WIDE_SCREENS[3] = {
    {"startup logos", "loghi d'avvio"},
    {"menu / inventory / movie", "menu / inventario / filmato"},
    {"scene", "scena"},
};
// ---- CRT & glass
constexpr Tr CRT_ON = {"CRT  (A Single CRT: Curvature, Vignette, Scanlines, Mask; Same Switch as F5)", "CRT  (un Solo CRT: Curvatura, Vignettatura, Scanline, Maschera; È lo Stesso Interruttore di F5)"};
constexpr Tr DEGAUSS_VOL = {"Degauss Sound Volume", "Volume del Suono del Degauss"};
// ---- Interface
constexpr Tr FRAME_CAP = {"FPS Limit  (0 = Unlimited, Usually 120)", "Limite FPS  (0 = Libero, di Solito 120)"};
constexpr Tr FPS_COUNTER = {"FPS Counter Top Right  (FPS and ms, Usually Off)", "Contatore FPS in Alto a Destra  (fps e ms, di Solito Spento)"};
// ---- Movies & sharpness
constexpr Tr MOVIE_FX = {"Movie Effects  (Look and CRT on 4:3 Movies, Degauss Only on the Intro; Off = as Before)", "Effetti sui Filmati  (Look e CRT sui Filmati 4:3, Degauss Solo all'Intro; Spento = Come Prima)"};
constexpr Tr MOVIE_FX_WIDE = {"16:9 Curve on Movies  (Same Curve as the Backgrounds, Straight Subtitles)", "Curva 16:9 sui Filmati  (Stessa Curva degli Sfondi, Sottotitoli Dritti)"};
constexpr Tr MOVIE_DEBAND = {"Movie Debanding  (Removes steps in dark gradients, with light dithering)", "Debanding sui Filmati  (Toglie le scalette nei gradienti scuri, con dithering leggero)"};
constexpr Tr MOVIE_CAS = {"Movie Sharpening (CAS)  (Sharper Edges, No Halos)", "Nitidezza sui Filmati (CAS)  (Contorni Più Netti, Senza Aloni)"};
constexpr Tr MOVIE_CAS_STR = {"Movie Sharpness", "Nitidezza Filmati"};
constexpr Tr MOVIE_DEBAND_STR = {"Debanding Strength", "Forza Debanding"};
constexpr Tr GAME_CAS = {"Game Sharpening (CAS)  (Sharper Backgrounds and Characters; Text and UI Untouched)", "Nitidezza del Gioco (CAS)  (Sfondi e Personaggi Più Netti; Testo e Interfaccia Intatti)"};
constexpr Tr GAME_CAS_STR = {"Game Sharpness", "Nitidezza Gioco"};
constexpr Tr GAME_CAS_RESTART = {"Game sharpening was off at startup: restart the game to apply it", "La nitidezza del gioco era spenta all'avvio: riavvia il gioco per applicarla"};
constexpr Tr GAME_CAS_FAILED = {"Game sharpening is not available: the shader did not compile (see the log)", "Nitidezza del gioco non disponibile: lo shader non si è compilato (vedi il log)"};
constexpr Tr MOVIE_FX_NOW = {"Movie playing: effects on the movie", "Filmato in corso: effetti sul filmato"};
// ---- Debug: movie launcher
constexpr Tr MV_TITLE = {"Movies (Test)  (Our Tool: Plays a Movie Full Screen)", "Filmati (Test)  (Strumento Nostro: Lancia un Filmato a Tutto Schermo)"};
constexpr Tr MV_WARN = {"Movie test with the game's own functions, only from a normal room (not in a menu, inventory, dialogue or another movie). When the movie ends you return to the room you were in. After using it DO NOT SAVE the game: the state may be odd.", "Prova dei filmati con le funzioni del gioco, solo da una stanza normale (non in menu, inventario, dialogo o altro filmato). Finito il filmato torni alla stanza in cui eri. Dopo averlo usato NON SALVARE la partita: lo stato può essere strano."};
constexpr Tr MV_STATE_FMT = {"Last result: %s", "Ultimo esito: %s"};
constexpr Tr MV_FX = {"[With Effects]", "[Con Effetti]"};
constexpr Tr MV_NOFX = {"[Without Effects: Excluded]", "[Senza Effetti: Escluso]"};
constexpr Tr MV_UNKNOWN = {"[Name Not in the Game Scripts: May Not Start]", "[Nome non negli Script del Gioco: Può non Partire]"};
// ---- Movies & sharpness
constexpr Tr MOVIE_FX_RESTART = {"16:9 curve, debanding and sharpening on movies: restart the game (movie effects were off at startup)", "Curva 16:9, debanding e nitidezza sui filmati: serve riavviare il gioco (effetti sui filmati spenti all'avvio)"};
// ---- CRT & glass
constexpr Tr F12_DEGAUSS = {"Degauss Also in the F12 Fade  (Original <-> Remaster; Usually Off)", "Degauss Anche nella Dissolvenza di F12  (Originale <-> Remaster; di Solito Spento)"};
// ---- Color & effects
// ---- CRT & glass
constexpr Tr CRT_K = {"Curvature k##wcrt", "Curvatura k##wcrt"};
constexpr Tr CRT_VIGNETTE = {"Vignette##wcrt", "Vignettatura##wcrt"};
constexpr Tr CRT_SCAN = {"Scanlines##wcrt", "Scanline##wcrt"};
constexpr Tr CRT_MASK = {"RGB Mask##wcrt", "Maschera RGB##wcrt"};
constexpr Tr CRT_ROUND = {"Rounded Corners##wcrt", "Angoli Arrotondati##wcrt"};
constexpr Tr CRT_MENU = {"CRT on Menus Too  (ESC, Main, Inventory; in-scene subtitles are always curved)", "CRT Anche sui Menu  (ESC, Principale, Inventario; i sottotitoli in scena sono sempre curvi)"};
constexpr Tr CRT_INTRO = {"CRT on the Startup Logos Too  (Double Fine, LucasArts)", "CRT Anche sui Loghi d'Avvio  (Double Fine, LucasArts)"};
constexpr Tr GLASS_ON = {"Glass  (Fills up to the corners of the real monitor)", "Vetro  (Riempie fino agli angoli del monitor vero)"};
constexpr Tr GLASS_REFLECT = {"Reflection (Peak)##wglass", "Riflesso (Picco)##wglass"};
constexpr Tr GLASS_SHADOW = {"Edge Shadow##wglass", "Ombra del Bordo##wglass"};
constexpr Tr GLASS_GLARE = {"Veil (Glare)##wglass", "Velo (Glare)##wglass"};
constexpr Tr GLASS_CA = {"Glass Edge Aberration##wglass", "Aberrazione Bordo Vetro##wglass"};
constexpr Tr GLASS_DITHER = {"Dithering on the Dark Greys of the Glass", "Dithering sui Grigi Scuri del Vetro"};
constexpr Tr CRT_RESET = {"CRT/Glass Defaults", "Valori di Partenza CRT/Vetro"};
// ---- Color & effects
constexpr Tr FX_LOOK = {"Look", "Look"};
constexpr Tr FX_LOOK_HINT = {"A Look sets all the effects (Image, Retro, Color); then you can fine-tune and 'Save to TOML'. Zone grading stays active (except in Original).", "Un Look imposta tutti gli effetti (Immagine, Retro, Colore); poi puoi ritoccare e 'Salva nel toml'. Il grading per zona resta attivo (tranne in Originale)."};
constexpr Tr FX_DEAD = {"Effects disabled for this session: initialisation failed (see retrorbis_grim.log).", "Effetti disattivati per questa sessione: inizializzazione fallita (vedi retrorbis_grim.log)."};
constexpr Tr FX_MASTER = {"Effects  (Master Switch; Off = the Game as It Is)", "Effetti  (Interruttore Generale; Spento = il Gioco com'è)"};
constexpr Tr FX_SUB_IMAGE = {"Image  (Bloom, Color, Sharpness)", "Immagine  (Bagliore, Colore, Nitidezza)"};
constexpr Tr FX_BLOOM = {"Bloom", "Bagliore (Bloom)"};
constexpr Tr FX_BLOOM_STR = {"Strength##bloom", "Forza##bloom"};
constexpr Tr FX_BLOOM_THR = {"Threshold##bloom", "Soglia##bloom"};
constexpr Tr FX_GRADE = {"Color (Exposure, Contrast, Saturation, Temperature)", "Colore (Esposizione, Contrasto, Saturazione, Temperatura)"};
constexpr Tr FX_EXPOSURE = {"Exposure (Stops)", "Esposizione (Stop)"};
constexpr Tr FX_CONTRAST = {"Contrast", "Contrasto"};
constexpr Tr FX_SATURATION = {"Saturation", "Saturazione"};
constexpr Tr FX_WARMTH = {"Temperature (Cool/Warm)", "Temperatura (Fredda/Calda)"};
constexpr Tr FX_SHARPEN = {"Adaptive Sharpening", "Nitidezza Adattiva"};
constexpr Tr FX_SHARPEN_AMT = {"Amount##sharpen", "Quantità##sharpen"};
constexpr Tr FX_VIGNETTE = {"Vignette", "Vignettatura"};
constexpr Tr FX_VIGNETTE_AMT = {"Amount##vignette", "Quantità##vignette"};
constexpr Tr FX_SUB_RETRO = {"Retro  (Effect Scanlines, Grain, Chromatic Aberration)", "Retro  (Scanline degli Effetti, Grana, Aberrazione Cromatica)"};
constexpr Tr FX_CRT = {"CRT / scanlines (effects)", "CRT / scanline (degli effetti)"};
constexpr Tr FX_CRT_AMT = {"Beam Scanlines (Modern CRT)##crt", "Scanline del Fascio (CRT Moderno)##crt"};
constexpr Tr FX_CRT_MASK = {"Slot RGB Mask (Modern CRT)##crt", "Maschera RGB a Fessure (CRT Moderno)##crt"};
constexpr Tr FX_CRT_CURVE = {"curvature##crt", "curvatura##crt"};
constexpr Tr FX_GRAIN = {"Grain", "Grana"};
constexpr Tr FX_GRAIN_AMT = {"Amount##grain", "Quantità##grain"};
constexpr Tr FX_GRAIN_SIZE = {"Size (px)##grain", "Dimensione (px)##grain"};
constexpr Tr FX_GRAIN_MID = {"Midtones##grain", "Mezzi Toni##grain"};
constexpr Tr FX_CA = {"Chromatic Aberration", "Aberrazione Cromatica"};
constexpr Tr FX_CA_AMT = {"Amount##ca", "Quantità##ca"};
constexpr Tr FX_SUB_COLOR = {"Color  (Zone Grading, Lens Flare)", "Colore  (Grading per Zona, Lens Flare)"};
constexpr Tr FX_LUT_NAMES[6] = {
    {"Neutral", "Neutro"},
    {"Warm", "Caldo"},
    {"Cool", "Freddo"},
    {"Noir", "Noir"},
    {"Sepia", "Seppia"},
    {"Aquamarine", "Acquamarina"},
};
constexpr Tr FX_LUT = {"Zone Grading  (Changes by itself when entering a room with a line in retrorbis_grim-zones.tsv)", "Grading per Zona  (Cambia da solo entrando in una stanza con una riga in retrorbis_grim-zones.tsv)"};
constexpr Tr FX_LUT_PRESET = {"Fallback Preset (Rooms Without a Line)##lut", "Preset di Ripiego (Stanze Senza Riga)##lut"};
constexpr Tr FX_LUT_STR = {"Strength##lut", "Forza##lut"};
constexpr Tr FX_LUT_ZONE_FMT = {"zone of %s: %s (%s)", "zona di %s: %s (%s)"};
constexpr Tr FX_LUT_FROM_TABLE = {"from the retrorbis_grim-zones.tsv table", "dalla tabella retrorbis_grim-zones.tsv"};
constexpr Tr FX_LUT_FALLBACK = {"fallback preset, no line", "preset di ripiego, nessuna riga"};
constexpr Tr FX_FLARE = {"Lens Flare (From the Bloom)", "Lens Flare (dal Bagliore)"};
constexpr Tr FX_FLARE_STR = {"Strength##flare", "Forza##flare"};
constexpr Tr FX_AREA43 = {"Only 4:3 Area  (Remastered Side Bars Untouched; with 16:9 active the effects always cover everything)", "Solo Area 4:3  (Bande Laterali del Remastered Intatte; col 16:9 attivo gli effetti coprono sempre tutto)"};
constexpr Tr FX_RESET = {"Defaults", "Valori di Partenza"};
// ---- HD backgrounds
constexpr Tr HD_ROOM_FMT = {"Room/background: %s -> %s", "Stanza/sfondo: %s -> %s"};
constexpr Tr HD_ROOM_STATES[8] = {
    {"no background loaded yet", "nessuno sfondo caricato ancora"},
    {"HD ACTIVE", "HD ATTIVO"},
    {"HD PNG MISSING (stays 640x480)", "PNG HD MANCANTE (resta 640x480)"},
    {"HD off (hd_images=false)", "HD spento (hd_images=false)"},
    {"background not in the table (stays original)", "sfondo non in tabella (resta originale)"},
    {"ORIGINAL 640x480 (A/B)", "ORIGINALE 640x480 (A/B)"},
    {"HD ACTIVE (background recognised by content)", "HD ATTIVO (sfondo riconosciuto dal contenuto)"},
    {"HD ACTIVE + HD .bm animation (0.13)", "HD ATTIVO + animazione .bm in HD (0.13)"},
};
constexpr Tr HD_COUNTS_FMT = {"HD backgrounds replaced: %u   PNGs missing: %u   frame: %u", "Sfondi HD sostituiti: %u   PNG mancanti: %u   frame: %u"};
constexpr Tr HD_ANIM_FMT = {"HD animations: %u door/lift frames in HD, %d rectangles redrawn", "Animazioni HD: %u fotogrammi di porte/ascensori in HD, %d rettangoli ridisegnati"};
constexpr Tr HD_ANIM_OFF = {"HD animations: off (anim_hd = false or tables/PNGs missing)", "Animazioni HD: spente (anim_hd = false o tabelle/PNG assenti)"};
constexpr Tr HD_SNM_FMT = {"HD .snm movies: %u frames shown in HD, last video: %s", "Filmati .snm HD: %u fotogrammi mostrati in HD, ultimo video: %s"};
constexpr Tr HD_SNM_OFF = {"HD .snm movies: off (snm_hd = false, table/videos missing or Media Foundation not available)", "Filmati .snm HD: spenti (snm_hd = false, tabella/video assenti o Media Foundation non disponibile)"};
constexpr Tr HD_IMAGES = {"hd_images  (HD Backgrounds, from the Next Background Loaded)", "hd_images  (Sfondi HD, dal Prossimo Sfondo Caricato)"};
constexpr Tr HD_SAMPLER = {"hd_sampler_fix  (Trilinear Filter, Instant)", "hd_sampler_fix  (Filtro Trilineare, Subito)"};
constexpr Tr HD_AB = {"Original/HD (A/B)  (On = Original 640x480, Instant; F11 Key)", "Originale/HD (A/B)  (Acceso = Originale 640x480, Subito; Tasto F11)"};
constexpr Tr HD_SHADER = {"hd_shader_fix  (Background Shader, at Next Startup)", "hd_shader_fix  (Shader Sfondo, al Prossimo Avvio)"};
constexpr Tr HD_DEPTH = {"hd_depth  (HD Background Depth Guided by the HD Image, Instant)", "hd_depth  (Profondità HD dello Sfondo Guidata dall'Immagine HD, Subito)"};
constexpr Tr HD_DEPTH_FMT = {"   HD depth: %s", "   profondità HD: %s"};
constexpr Tr HD_DEPTH_STATES[5] = {
    {"Z patch not active (hd_depth = false or gl_trace = false at startup, or shader not compiled): engine Z", "patch dello Z non attiva (hd_depth = false o gl_trace = false all'avvio, o shader non compilato): Z del motore"},
    {"active: Z edges aligned to the HD background", "attiva: bordi dello Z allineati allo sfondo HD"},
    {"no HD background in this scene: engine Z", "nessuno sfondo HD in questa scena: Z del motore"},
    {"off: engine Z (bilinear 640x480)", "spenta: Z del motore (bilineare 640x480)"},
    {"no Z draw right now (menu, movie)", "nessun disegno dello Z adesso (menu, filmato)"},
};
constexpr Tr HD_DIAG_FMT = {"   diag: %s", "   diag: %s"};
constexpr Tr HD_DIAG_NONE = {"(no measurement yet)", "(ancora nessuna misura)"};
constexpr Tr HD_DIAG_OFF = {"   diag off (diag key = false)", "   diag spenta (chiave diag = false)"};
// ---- Input
constexpr Tr IN_CURSOR = {"The Game Cursor Follows the Real Pointer  (Also with 16:9 and CRT)", "Il Cursore del Gioco Segue il Puntatore Vero  (Anche con 16:9 e CRT)"};
constexpr Tr IN_EDGES = {"Playable Side Bars  (On: clicks, hover, objects and exits in the former bars map onto the stretched scene; off: fallback to the scene edge)", "Bande Laterali Giocabili  (Acceso: nelle ex bande click, passaggio, oggetti e uscite vanno sulla scena stirata; spento: ripiego sul bordo della scena)"};
constexpr Tr IN_KEYS = {"Keys: F10 panel   F12 mod Master   F9 16:9 on/off   F8 screenshot   F7 reflections   F6 all Scene effects   F11 original/HD", "Tasti: F10 pannello   F12 Master mod   F9 16:9 acceso/spento   F8 screenshot   F7 riflessi   F6 tutti gli effetti Scena   F11 originale/HD"};
// ---- Interface & language
constexpr Tr UI_SCALE = {"Text Size", "Dimensione del Testo"};
constexpr Tr UI_WELCOME = {"Show the Welcome at Startup  (welcome_on_start)", "Mostra il Benvenuto all'Avvio  (welcome_on_start)"};
constexpr Tr UI_TUT_RESET = {"Reset Tutorials", "Ripristina Tutorial"};
constexpr Tr UI_TUT_RESET_HINT = {"Brings back the welcome (and future hints) at next startup; saved to the toml right away.", "Rimette il benvenuto (e i futuri suggerimenti) al prossimo avvio; salvato subito nel toml."};
constexpr Tr UI_TUT_DONE = {"Tutorials Reset", "Tutorial Ripristinati"};
constexpr Tr UI_WELCOME_NOW = {"Show the Welcome Now", "Mostra Ora il Benvenuto"};
// ---- Debug
constexpr Tr DBG_SHOT = {"Save PNG Screenshot  (Like F8)", "Salva Screenshot PNG  (Come F8)"};
constexpr Tr DBG_SHOT_KEY_FMT = {"   screenshot key: F%d (screenshot_key); RetrOrbis\\grim\\screenshots\\ folder", "   tasto screenshot: F%d (screenshot_key); cartella RetrOrbis\\grim\\screenshots\\"};
constexpr Tr DBG_SHOT_NOKEY = {"   screenshot without a key (screenshot_key = none): this button only", "   screenshot senza tasto (screenshot_key = none): solo questo pulsante"};
constexpr Tr DBG_SHOT_LAST_FMT = {"   last: %s", "   ultimo: %s"};
constexpr Tr DBG_CAPTURE = {"Diagnostic Capture of One Frame  (GL Calls in retrorbis_grim.log, No Image)", "Cattura Diagnostica di un Frame  (Chiamate GL nel retrorbis_grim.log, Nessuna Immagine)"};
constexpr Tr DBG_CAPTURE_KEY_FMT = {"   diag capture key: F%d (capture_key)", "   tasto della cattura diag: F%d (capture_key)"};
constexpr Tr DBG_CAPTURE_NOKEY = {"   diag capture without a key (capture_key = none): this button only", "   cattura diag senza tasto (capture_key = none): solo questo pulsante"};
constexpr Tr DBG_GLTRACE = {"gl_trace  (GL Observation and Captures, at Next Startup)", "gl_trace  (Osservazione GL e Catture, al Prossimo Avvio)"};
// ---- Debug: teleport probe and tour
constexpr Tr TP_TITLE = {"Teleport Probe and Tour (Test Packs Only, Our Tool)", "Sonda Teleport e Giro (Solo Pack di Prova, Strumento Nostro)"};
constexpr Tr TP_WARN = {"DO NOT SAVE during the probe. To go back: \"Back to the starting room\" or ESC > load the save.", "NON SALVARE durante la sonda. Per tornare: \"Torna alla stanza di partenza\" oppure ESC > carica il salvataggio."};
constexpr Tr TP_S0 = {"Probe 0: Read Lua.dll (Log Only)", "Sonda 0: Leggi Lua.dll (Solo Log)"};
constexpr Tr TP_S1 = {"Probe 1: Lua Answers", "Sonda 1: Lua Risponde"};
constexpr Tr TP_GO = {"Probe 2: go to the room (one click, then wait a few seconds):", "Sonda 2: vai alla stanza (un clic, poi aspetta qualche secondo):"};
constexpr Tr TP_BACK = {"Back to the Starting Room", "Torna alla Stanza di Partenza"};
constexpr Tr TP_STATE_FMT = {"Result: %s", "Esito: %s"};
constexpr Tr TP_MINI = {"Mini-probe (first of all: one click, wait 3 seconds, look at the room):", "Mini-sonda (prima di tutto: un clic, aspetta 3 secondi, guarda la stanza):"};
constexpr Tr TOUR_TITLE = {"Automatic Tour of the 259 Backgrounds", "Giro Automatico dei 259 Sfondi"};
constexpr Tr TOUR_WARN = {"DO NOT SAVE. Close F10 after the click and leave the game open (windowed is fine, not minimised). End key = stop. Captures in RetrOrbis\\grim\\screenshots\\tour.", "NON SALVARE. Chiudi F10 dopo il clic e lascia il gioco aperto (anche in finestra, non minimizzata). Tasto Fine = ferma. Catture in RetrOrbis\\grim\\screenshots\\tour."};
constexpr Tr TOUR_ALL = {"Tour: All 259", "Giro: Tutti i 259"};
constexpr Tr TOUR_YEAR_FMT = {"Year %d", "Anno %d"};
constexpr Tr TOUR_RESUME = {"Resume the Tour", "Riprendi il Giro"};
constexpr Tr TOUR_RECOVER = {"Recovery: 13 Rooms (Restarts from Zero)", "Recupero: 13 Stanze (Riparte da Zero)"};
constexpr Tr TOUR_LIGHT = {"Light Tour: Year 1 (Restarts from Zero)", "Giro Leggero: Anno 1 (Riparte da Zero)"};
constexpr Tr TOUR_RUNNING = {"Automatic tour running (End key = stop)", "Giro automatico in corso (tasto Fine = ferma)"};
constexpr Tr TOUR_STOP = {"Stop the Tour", "Ferma il Giro"};
// ---- Debug: single background jump
constexpr Tr BG_TITLE = {"Go to a Background (259, One Click = a Single Jump, No Tour)", "Vai a uno Sfondo (259, un Clic = un Salto Singolo, Senza Giro)"};
constexpr Tr BG_WARN = {"DO NOT SAVE. One click, close F10 and wait a few seconds; one command every 2 s. To go back: \"Back to the starting room\".", "NON SALVARE. Un clic, chiudi F10 e aspetta qualche secondo; un comando ogni 2 s. Per tornare: \"Torna alla stanza di partenza\"."};
constexpr Tr BG_ALL_FMT = {"All (%d)", "Tutti (%d)"};
constexpr Tr BG_YEAR_FMT = {"Year %d (%d)", "Anno %d (%d)"};
constexpr Tr BG_FILTER = {"Filter (e.g. lo_2, cc_, mo_)", "Cerca (Es. lo_2, cc_, mo_)"};
constexpr Tr BG_NONE = {"no background with this filter", "nessuno sfondo con questo filtro"};
constexpr Tr BG_COUNT_FMT = {"%d backgrounds listed", "%d sfondi in lista"};
// ---- Debug
constexpr Tr DBG_RESTART = {"Changes that apply at next startup: press 'Save to TOML'.", "Modifiche che valgono al prossimo avvio: premi 'Salva nel toml'."};
// ---- panel footer
constexpr Tr SAVE = {"Save to TOML", "Salva nel toml"};
constexpr Tr SAVED = {"Saved", "Salvato"};
constexpr Tr SAVE_ERR = {"Save Failed", "Errore nel Salvataggio"};
// ---- Welcome box
constexpr Tr WEL_TITLE = {"RetrOrbis for Grim Fandango", "RetrOrbis for Grim Fandango"};
constexpr Tr WEL_BODY = {"HD visuals, 16:9 and CRT effects for Grim Fandango Remastered.", "Grafica HD, 16:9 ed effetti CRT per Grim Fandango Remastered."};
// keys block, F10 first, then the other hotkeys in ascending F-key order, two columns (key | action)
constexpr Tr WEL_KEYS_TITLE = {"Keys", "Tasti"};
constexpr Tr WEL_GRP_PANEL = {"Panel", "Pannello"};
constexpr Tr WEL_GRP_DISPLAY = {"Display", "Schermo"};
constexpr Tr WEL_GRP_TOOLS = {"Tools", "Strumenti"};
constexpr Tr WEL_A_PANEL = {"Open and Close the Panel", "Apre e Chiude il Pannello"};
constexpr Tr WEL_A_DEGAUSS = {"Degauss Effect", "Effetto Degauss"};
constexpr Tr WEL_A_CRT = {"CRT On/Off", "CRT Acceso/Spento"};
constexpr Tr WEL_A_SCENE = {"All Scene Effects On/Off", "Tutti gli Effetti di Scena Accesi/Spenti"};
constexpr Tr WEL_A_REFLECT = {"Character Reflections On/Off", "Riflessi dei Personaggi Accesi/Spenti"};
constexpr Tr WEL_A_WIDE = {"Extended 16:9 On/Off", "16:9 Esteso Acceso/Spento"};
constexpr Tr WEL_A_AB = {"Compare Original and HD", "Confronta Originale e HD"};
constexpr Tr WEL_A_SHOT = {"Save a PNG Screenshot", "Salva uno Screenshot PNG"};
constexpr Tr WEL_A_MASTER = {"Mod Master On/Off", "Master della Mod Acceso/Spento"};
constexpr Tr WEL_SAVE_HINT = {"Panel changes are kept with 'Save to TOML'.", "Le modifiche dal pannello si tengono con 'Salva nel toml'."};
constexpr Tr WEL_NEVER = {"Do Not Show Again", "Non Mostrare Più"};
constexpr Tr WEL_CLOSE = {"Close", "Chiudi"};
constexpr Tr WEL_OPEN_PANEL = {"Open Panel (F10)", "Apri il Pannello (F10)"};
// ---- categories (collapsible headers of the F10 panel)
constexpr Tr CAT_LOOKS = {"Looks & Presets", "Look e Preset"};
constexpr Tr CAT_MOVIES = {"Movies & Sharpness", "Filmati e Nitidezza"};
constexpr Tr CAT_CREDITS = {"Credits", "Crediti"};
// ---- search, language, presets, credits
constexpr Tr SEARCH_HINT = {"Search Settings...", "Cerca Impostazioni..."};
constexpr Tr SEARCH_NONE_FMT = {"No setting matches \"%s\"", "Nessuna impostazione contiene \"%s\""};
constexpr Tr LANG_LABEL = {"Language:", "Lingua:"};
constexpr Tr CREDITS_NAME = {"RetrOrbis for Grim Fandango", "RetrOrbis for Grim Fandango"};
constexpr Tr CREDITS_VERSION_FMT = {"Version %s  |  Module retrorbis_grim", "Versione %s  |  Modulo retrorbis_grim"};
constexpr Tr CREDITS_DEV = {"Developer: Geekube Network", "Sviluppo: Geekube Network"};
constexpr Tr CREDITS_DISCLAIMER = {"Unofficial fan mod, not affiliated with the rights holders of Grim Fandango Remastered.", "Mod amatoriale non ufficiale, non affiliata ai titolari dei diritti di Grim Fandango Remastered."};
// ---- Interface
constexpr Tr FRAME_CAP_FREE = {"unlimited", "libero"};
constexpr Tr FRAME_CAP_FPS = {"%d fps", "%d fps"};
// ---- welcome (no timer), presets, credits
constexpr Tr WEL_VERSION_FMT = {"Version %s  |  %s", "Versione %s  |  %s"};
constexpr Tr LOOKS_LIST_TITLE = {"Built-in Looks", "Look Integrati"};
constexpr Tr PRESETS_TITLE = {"Your Presets", "I Tuoi Preset"};
constexpr Tr PRESETS_HINT = {"One file per preset (RetrOrbis\\grim\\presets\\<name>.toml): look settings only (effects, CRT/glass, movie and game sharpening, scene lighting). Copy a file to share that preset.", "Un file per preset (RetrOrbis\\grim\\presets\\<nome>.toml): solo impostazioni del look (effetti, CRT/vetro, nitidezza di filmati e gioco, luci di scena). Copia un file per condividere quel preset."};
constexpr Tr PRESET_NAME_HINT = {"Preset Name", "Nome del Preset"};
constexpr Tr PRESET_SAVE = {"Save Preset##retrorbis_psave", "Salva Preset##retrorbis_psave"};
constexpr Tr PRESET_LOAD = {"Load", "Carica"};
constexpr Tr PRESET_DELETE = {"Delete", "Elimina"};
constexpr Tr PRESET_CONFIRM = {"Confirm Delete", "Conferma Eliminazione"};
constexpr Tr PRESET_NONE = {"No presets yet: type a name and press Save Preset.", "Ancora nessun preset: scrivi un nome e premi Salva preset."};
constexpr Tr PRESET_BAD_NAME = {"Invalid name: 1-32 characters, no # [ ] or quotes.", "Nome non valido: 1-32 caratteri, senza # [ ] o virgolette."};
constexpr Tr PRESET_RESET = {"Reset to Built-in##retrorbis_preset_reset", "Ripristina il Look Integrato##retrorbis_preset_reset"};
constexpr Tr PRESET_RESET_HINT = {"Re-applies the selected built-in Look and drops your changes (your presets are not touched).", "Riapplica il Look integrato scelto e scarta le modifiche (i tuoi preset non vengono toccati)."};
// result of the last preset action, index = code - 1 (RetrOrbisOvl.preset_msg_code); %s = preset or Look name
constexpr Tr PRESET_MSGS[9] = {
    {"Preset Saved: %s", "Preset Salvato: %s"},
    {"Preset Loaded: %s", "Preset Caricato: %s"},
    {"Preset Deleted: %s", "Preset Eliminato: %s"},
    {"Invalid Preset Name: %s", "Nome del Preset non Valido: %s"},
    {"Preset Not Found: %s", "Preset non Trovato: %s"},
    {"Could Not Write the Presets File (%s)", "Impossibile Scrivere il File dei Preset (%s)"},
    {"Built-in Look Restored: %s", "Look Integrato Ripristinato: %s"},
    {"Preset List Full (Max 32): %s Not Saved", "Lista dei Preset Piena (Max 32): %s non Salvato"},
    {"Preset Not Saved: %s Has the Same File Name as Another Preset", "Preset non Salvato: %s Ha lo Stesso Nome di File di un Altro Preset"},
};
constexpr Tr CREDITS_LICENSES_TITLE = {"Third-Party Licenses", "Licenze di Terze Parti"};
constexpr Tr CREDITS_IMGUI = {"Dear ImGui (c) Omar Cornut and contributors - MIT License", "Dear ImGui (c) Omar Cornut e collaboratori - licenza MIT"};
constexpr Tr CREDITS_FONT = {"Cinzel and Inter fonts (c) The Cinzel Project Authors, The Inter Project Authors - SIL Open Font License 1.1", "Font Cinzel e Inter (c) The Cinzel Project Authors, The Inter Project Authors - licenza SIL Open Font License 1.1"};
constexpr Tr CREDITS_LICENSE_FILES = {"Full license texts: licenses folder of the pack.", "Testi completi delle licenze: cartella licenses del pack."};
// ---- secret Ctrl+Shift+D toggle of Debug Mode (toast, ~2 s)
constexpr Tr DEBUG_MODE_ON = {"Debug Mode On", "Modalità Debug Attiva"};
constexpr Tr DEBUG_MODE_OFF = {"Debug Mode Off", "Modalità Debug Disattivata"};
// ---- short description at the top of each F10 category (dimmed, sentence case like the hints, not indexed by Search)
constexpr Tr DESC_LOOKS = {"Choose a built-in Look or Custom, save, load and delete your own presets, and fine-tune every setting a preset stores (color and effects, CRT and glass, sharpness, scene lighting). One file per preset.", "Scegli un Look integrato o Personalizzato, salva, carica ed elimina i tuoi preset e ritocca tutte le impostazioni che un preset contiene (colore ed effetti, CRT e vetro, nitidezza, luci di scena). Un file per preset."};
constexpr Tr DESC_INPUT = {"How the game cursor follows the pointer and whether clicks work in the former side bars. Changes apply immediately; not saved in presets.", "Come il cursore del gioco segue il puntatore e se i clic funzionano nelle ex bande laterali. Le modifiche valgono subito; non vengono salvate nei preset."};
constexpr Tr DESC_UI = {"Language, panel palette and opacity, text size, frame limit, FPS counter, welcome and screenshots. Saved with 'Save to TOML'; not saved in presets.", "Lingua, palette e opacità del pannello, dimensione del testo, limite FPS, contatore FPS, benvenuto e screenshot. Si salvano con 'Salva nel toml'; non vengono salvate nei preset."};
constexpr Tr DESC_CREDITS = {"Name, version, developer and third-party licenses of this mod (Dear ImGui, Cinzel and Inter).", "Nome, versione, sviluppatore e licenze di terze parti di questa mod (Dear ImGui, Cinzel e Inter)."};
constexpr Tr DESC_DEBUG = {"Our test tools: diagnostic capture, GL trace, movie tests and background jumps and tours. Do not save the game while using them.", "I nostri strumenti di prova: cattura diagnostica, traccia GL, prova dei filmati, salti e giri degli sfondi. Non salvare la partita mentre li usi."};
// ---- 5 sections (+ Debug), unified Presets, Custom look, palettes, panel opacity
constexpr Tr CAT_GFX = {"Graphic Settings", "Impostazioni Grafiche"};
constexpr Tr GFX_SUB_WIDE = {"Extended 16:9", "16:9 Esteso"};
constexpr Tr GFX_SUB_CRT = {"CRT Display and Degauss", "Schermo CRT e Degauss"};
constexpr Tr GFX_SUB_MOVIES = {"Movies", "Filmati"};
constexpr Tr GFX_SUB_SCENE = {"Scene Rendering", "Resa della Scena"};
constexpr Tr GFX_SUB_HD = {"HD Backgrounds and Depth", "Sfondi HD e Profondità"};
constexpr Tr DESC_GFX = {"Display and PC settings, not saved in presets: Extended 16:9, CRT on menus and logos, Degauss, movie effects, scene rendering and HD backgrounds. Most changes apply immediately.", "Impostazioni di schermo e PC, non salvate nei preset: 16:9 esteso, CRT su menu e loghi, Degauss, effetti sui filmati, resa della scena e sfondi HD. Quasi tutte le modifiche valgono subito."};
constexpr Tr PRESET_SETTINGS_TITLE = {"Preset Settings", "Impostazioni dei Preset"};
constexpr Tr PRESET_SETTINGS_HINT = {"Everything in these groups is saved in your presets. Display and PC settings are in Graphic Settings.", "Tutto quello che è in questi gruppi viene salvato nei tuoi preset. Le impostazioni di schermo e PC sono in Impostazioni Grafiche."};
constexpr Tr GRP_SHARP = {"Movie and Game Sharpness", "Nitidezza di Filmati e Gioco"};
constexpr Tr GRP_SCENE = {"Scene Lighting and Effects", "Luci ed Effetti di Scena"};
constexpr Tr SCENE_OFF_NOTE = {"Scene effects are off: turn them on in Graphic Settings.", "Gli effetti di scena sono spenti: accendili in Impostazioni Grafiche."};
constexpr Tr MOVIE_OFF_NOTE = {"Movie effects are off: turn them on in Graphic Settings.", "Gli effetti sui filmati sono spenti: accendili in Impostazioni Grafiche."};
constexpr Tr LOOK_CUSTOM = {"Custom", "Personalizzato"};
constexpr Tr LOOK_CUSTOM_LAST_FMT = {"Custom = your last used preset: %s", "Personalizzato = l'ultimo preset usato: %s"};
constexpr Tr LOOK_CUSTOM_NONE = {"Custom becomes available after you save or load one of your presets.", "Personalizzato si attiva dopo che salvi o carichi uno dei tuoi preset."};
constexpr Tr UI_LANGUAGE = {"Language##retrorbis_lang_combo", "Lingua##retrorbis_lang_combo"};
constexpr Tr UI_PALETTE = {"Panel Palette##retrorbis_pal", "Palette del Pannello##retrorbis_pal"};
constexpr Tr PALETTE_NAMES[3] = {
    {"Noir & Gold", "Noir e Oro"},
    {"Calavera Café", "Calavera Café"},   // replaced Muertos (default until)
    {"Calavera Café Royale", "Calavera Café Royale"},   // third theme, luxury Art Deco (default)
};
constexpr Tr UI_OPACITY = {"Panel Opacity##retrorbis_opacity", "Opacità del Pannello##retrorbis_opacity"};
// global Transition Speed (toml look_fade_ms)
constexpr Tr TRANSITION_SPEED = {"Transition Speed", "Velocità Transizione"};
constexpr Tr TRANSITION_NAMES[4] = {
    {"Instant (0 ms)", "Istantanea (0 ms)"},
    {"Normal (300 ms)", "Normale (300 ms)"},
    {"Smooth (500 ms)", "Morbida (500 ms)"},
    {"Cinematic (1000 ms)", "Cinematografica (1000 ms)"},
};
constexpr Tr TRANSITION_HINT = {"Dissolve time for Look, preset, Defaults, CRT On/Off and MOD On/Off (F12) changes.", "Durata della dissolvenza per cambi di Look, preset, valori di partenza, CRT On/Off e MOD On/Off (F12)."};
constexpr Tr UI_OPACITY_HINT = {"100% = fully opaque (default). Lower values let the game show through the F10 panel.", "100% = del tutto opaco (predefinito). Valori più bassi lasciano vedere il gioco attraverso il pannello F10."};
// ---- top quick bar of F10 (short labels next to the compact controls)
constexpr Tr QB_THEME = {"Theme:", "Tema:"};
constexpr Tr QB_OPACITY = {"Panel Opacity:", "Opacità del Pannello:"};
constexpr Tr QB_FPS = {"FPS Counter##retrorbis_fps_top", "Contatore FPS##retrorbis_fps_top"};
constexpr Tr QB_TEXT_SIZE = {"Text Size:", "Dimensione del Testo:"};
// ---- easter eggs (Degauss OSD, rotating welcome lines, rare title, secret F10 card)
constexpr Tr DEGAUSS_OSD = {"DEGAUSSING...", "SMAGNETIZZAZIONE..."};
constexpr Tr DEGAUSS_OSD_TITLE = {"DEGAUSSING...", "SMAGNETIZZAZIONE..."};   // retro CRT monitor OSD box (F4 only)
constexpr Tr DEEDS_WELCOME = {"Deeds of the Dead###retrorbis_welcome", "Deeds of the Dead###retrorbis_welcome"};
constexpr Tr DEEDS_PANEL = {"Deeds of the Dead  (F10 = Close)###retrorbis_panel", "Deeds of the Dead  (F10 = Chiudi)###retrorbis_panel"};
constexpr Tr WEL_QUIPS[8] = {
    {"Fresh bones, new paint: the Land of the Dead never looked this sharp.", "Ossa fresche, vernice nuova: la Terra dei Morti non è mai stata così nitida."},
    {"Welcome aboard. Mind the curve: the horizon bends a little here.", "Benvenuto a bordo. Attento alla curva: qui l'orizzonte si piega un pochino."},
    {"One ticket, please. Number Nine, window seat, extra bloom.", "Un biglietto, per favore. Numero Nove, posto finestrino, bloom extra."},
    {"The neon of Rubacava hums a little warmer tonight.", "Il neon di Rubacava stanotte ronza un po' più caldo."},
    {"Scanlines on, worries off. The afterlife can wait one more puzzle.", "Scanline accese, pensieri spenti. L'aldilà può aspettare un altro enigma."},
    {"They say old monitors remember every face. This one remembers yours.", "Dicono che i vecchi monitor ricordino ogni volto. Questo ricorda il tuo."},
    {"Your sprout is watered, your pixels are polished. Off you go.", "Il tuo germoglio è annaffiato, i tuoi pixel sono lucidati. Vai pure."},
    {"Glass of the finest, grain of the softest. Compliments of the house.", "Vetro finissimo, grana morbidissima. Offre la casa."},
};
constexpr Tr SECRET_TITLE = {"Calavera Café — Back Room", "Calavera Café — Retrobottega"};
constexpr Tr SECRET_NOTE = {"Geekube Network and RetrOrbis thank you for peeking behind the curtain of the Land of the Dead.", "Geekube Network e RetrOrbis ti ringraziano per aver sbirciato dietro il sipario della Terra dei Morti."};
constexpr Tr SECRET_QUIP = {"Every old screen deserves a good shake now and then. Go on, give it one.", "Ogni vecchio schermo ogni tanto merita una bella scrollata. Dai, dagliela."};
constexpr Tr SECRET_BUTTON = {"Trigger Degauss##retrorbis_secret_dg", "Lancia Degauss##retrorbis_secret_dg"};
// ---- extra secret F10 Search codes
constexpr Tr SEC_N9_TITLE = {"Number Nine Ticket", "Biglietto Numero Nove"};
constexpr Tr SEC_N9_LINE = {"Department of Death — First Class Express", "Dipartimento della Morte — Espresso di Prima Classe"};
constexpr Tr SEC_N9_DATE_FMT = {"Date: %04d-%02d-%02d", "Data: %04d-%02d-%02d"};
constexpr Tr SEC_N9_VER_FMT = {"RetrOrbis for Grim Fandango %s", "RetrOrbis for Grim Fandango %s"};
constexpr Tr SEC_GL_TITLE = {"Bone Wagon V8", "Bone Wagon V8"};
constexpr Tr SEC_GL_QUIP = {"Eight cylinders, zero patience and a full tank of enthusiasm. Hear that purr?", "Otto cilindri, zero pazienza e il serbatoio pieno di entusiasmo. Senti che rombo?"};
constexpr Tr SEC_GL_BUTTON = {"Rev Engine / Degauss##retrorbis_secret_gl", "Su di Giri / Degauss##retrorbis_secret_gl"};
constexpr Tr SEC_SP_TITLE = {"Sproutella in Bloom", "Sproutella in Fiore"};
constexpr Tr SEC_SP_NOTE = {"A few marigold petals drift by, for everyone who ever grew a forest from one little sprout.", "Qualche petalo di calendula passa leggero, per chiunque abbia fatto crescere una foresta da un piccolo germoglio."};
constexpr Tr SEC_DEEDS_TITLE = {"Deeds of the Dead", "Deeds of the Dead"};
constexpr Tr SEC_DEEDS_NOTE = {"The rare title is unlocked for this session: Welcome and F10 now carry the name of the ledger.", "Il titolo raro è sbloccato per questa sessione: Benvenuto e F10 ora portano il nome del registro."};
constexpr Tr SEC_1998_TITLE = {"1998 — PS1 Demake Mode", "1998 — Modalità PS1 Demake"};
constexpr Tr SEC_1998_NOTE = {"Transforms the scene into 1998 320x240 15-bit hardware with Bayer dithering and subtle jitter, without overwriting your saved Look.", "Trasforma la scena in stile 1998 a 320x240 a 15 bit con dithering Bayer e leggero tremolio, senza sovrascrivere il Look salvato."};
constexpr Tr SEC_1998_BUTTON = {"Enable PS1 Demake Mode##retrorbis_secret_1998", "Attiva Modalità PS1 Demake##retrorbis_secret_1998"};
constexpr Tr SEC_1998_BUTTON_OFF = {"Disable PS1 Demake Mode##retrorbis_secret_1998_off", "Disattiva Modalità PS1 Demake##retrorbis_secret_1998_off"};
constexpr Tr SEC_1998_ON = {"PS1 1998 Demake Mode is active.", "La modalità PS1 1998 Demake è attiva."};
constexpr Tr DEMAKE_TOGGLE = {"PS1 1998 Demake Mode##retrorbis_demake_on", "Modalità PS1 1998 Demake##retrorbis_demake_on"};
constexpr Tr DEMAKE_OSD_ON = {"PS1 1998 DEMAKE: ON", "PS1 1998 DEMAKE: ATTIVO"};
constexpr Tr DEMAKE_OSD_OFF = {"PS1 1998 DEMAKE: OFF", "PS1 1998 DEMAKE: SPENTO"};
// ---- playtime tracker (playtime / /played) & top-right HUD button
constexpr Tr SEC_PLAYTIME_TITLE = {"Playtime Statistics", "Statistiche di Gioco"};
constexpr Tr SEC_PLAYTIME_SESSION_FMT = {"Current Session: %s", "Sessione Attuale: %s"};
constexpr Tr SEC_PLAYTIME_TOTAL_FMT = {"Total Playtime: %s", "Tempo Totale: %s"};
constexpr Tr SEC_PLAYTIME_LAUNCHES_FMT = {"Launches: %u", "Avvii: %u"};
constexpr Tr SEC_PLAYTIME_OSD_FMT = {"PLAYTIME  |  Session: %s  |  Total: %s", "TEMPO DI GIOCO  |  Sessione: %s  |  Totale: %s"};
constexpr Tr UI_HUD_BUTTON = {"Show HUD Menu Button##retrorbis_hud_btn", "Mostra Pulsante Menu HUD##retrorbis_hud_btn"};
constexpr Tr UI_HUD_BUTTON_HINT = {"Top-right RetrOrbis button to open or close F10 (auto-hides during movies).", "Pulsante RetrOrbis in alto a destra per aprire o chiudere F10 (si nasconde nei filmati)."};
constexpr Tr HUD_BTN_LABEL = {"RetrOrbis  F10", "RetrOrbis  F10"};
constexpr Tr SEC_RB_TITLE = {"Geekube Network — RetrOrbis Badge", "Geekube Network — Badge RetrOrbis"};
constexpr Tr SEC_RB_UPTIME_FMT = {"Session Uptime: %u:%02u:%02u", "Tempo di Sessione: %u:%02u:%02u"};
constexpr Tr SEC_RB_ROOM_FMT = {"Current Room: %s", "Stanza Attuale: %s"};
constexpr Tr SEC_RB_PRESETS_FMT = {"Saved Presets: %d", "Preset Salvati: %d"};
constexpr Tr SEC_RB_LOOK_FMT = {"Active Look: %s", "Look Attivo: %s"};
constexpr Tr SEC_RB_THEME_FMT = {"Theme: %s", "Tema: %s"};
// ---- additional secret codes & F10 spoiler-free clues
constexpr Tr SEC_CALAVERA_TITLE = {"Calavera — Silver Screen Noir", "Calavera — Cinema Noir"};
constexpr Tr SEC_CALAVERA_NOTE = {"Bathes the Land of the Dead in 1940s silver-halide monochrome with crisp contrast and fine cinema grain, without overwriting your saved Look.", "Avvolge la Terra dei Morti in un bianco e nero cinematografico anni '40 ad alto contrasto e grana fine, senza sovrascrivere il Look salvato."};
constexpr Tr SEC_CALAVERA_BUTTON = {"Enable Silver Screen Noir##retrorbis_secret_calavera", "Attiva Cinema Noir##retrorbis_secret_calavera"};
constexpr Tr SEC_CALAVERA_BUTTON_OFF = {"Disable Silver Screen Noir##retrorbis_secret_calavera_off", "Disattiva Cinema Noir##retrorbis_secret_calavera_off"};
constexpr Tr SEC_CALAVERA_ON = {"Calavera Silver Screen Noir is active.", "La modalità Cinema Noir Calavera è attiva."};
constexpr Tr NOIR_TOGGLE = {"Calavera Silver Screen Noir##retrorbis_noir_on", "Cinema Noir Calavera##retrorbis_noir_on"};
constexpr Tr NOIR_OSD_ON = {"CALAVERA NOIR: ON", "CALAVERA NOIR: ATTIVO"};
constexpr Tr NOIR_OSD_OFF = {"CALAVERA NOIR: OFF", "CALAVERA NOIR: SPENTO"};
constexpr Tr SEC_BC_TITLE = {"The Blue Casket — Open Mic", "The Blue Casket — Palco Aperto"};
constexpr Tr SEC_BC_NOTE = {"Espresso steam, snapped fingers, and midnight ink down by the Rubacava docks.", "Vapore di espresso, schiocchi di dita e inchiostro di mezzanotte sul molo di Rubacava."};
constexpr Tr SEC_BC_BUTTON = {"Recite Verse##retrorbis_secret_bc", "Recita Verso##retrorbis_secret_bc"};
constexpr Tr SEC_BW_TITLE = {"Bone Wagon Overdrive", "Bone Wagon Overdrive"};
constexpr Tr SEC_BW_NOTE = {"Supercharged headers, white-hot pipes, and enough torque to rattle the phosphor off a CRT.", "Collettori sovralimentati, scarichi incandescenti e abbastanza coppia da scuotere i fosfori di un CRT."};
constexpr Tr SEC_BW_BUTTON = {"Rev the Engine##retrorbis_secret_bw", "Dai Gas al Motore##retrorbis_secret_bw"};
constexpr Tr SEC_BW_OSD = {"BONE WAGON: OVERDRIVE!", "BONE WAGON: OVERDRIVE!"};
constexpr Tr SEC_BW_REVS_FMT = {"Session Revs: %d", "Sgasate nella Sessione: %d"};
constexpr Tr SEC_MECHE_TITLE = {"Golden Embers of Rubacava", "Scintille Dorate di Rubacava"};
constexpr Tr SEC_MECHE_NOTE = {"A quiet toast across the harbor fog — may the golden lights of the pier never fade.", "Un brindisi silenzioso nella nebbia del porto — che le luci dorate del molo non si spengano mai."};
constexpr Tr SEC_MECHE_BUTTON = {"Enable Golden Embers##retrorbis_secret_meche", "Attiva Scintille Dorate##retrorbis_secret_meche"};
constexpr Tr SEC_MECHE_BUTTON_OFF = {"Disable Golden Embers##retrorbis_secret_meche_off", "Disattiva Scintille Dorate##retrorbis_secret_meche_off"};
constexpr Tr SEC_MECHE_ON = {"Golden Embers are drifting across F10.", "Le Scintille Dorate brillano sul pannello F10."};
constexpr Tr SEC_SCYTHE_TITLE = {"The Reaper's Ledger", "Il Registro del Mietitore"};
constexpr Tr SEC_SCYTHE_NOTE = {"Every doorway crossed in the Land of the Dead leaves a mark in cold silver.", "Ogni soglia varcata nella Terra dei Morti lascia un segno in argento vivo."};
constexpr Tr SEC_SCYTHE_ROOMS_FMT = {"Unique Rooms Visited: %d", "Stanze Uniche Visitate: %d"};
constexpr Tr SEC_SCYTHE_CUR_FMT = {"Current Room: %s", "Stanza Attuale: %s"};
constexpr Tr SEC_SCYTHE_BUTTON = {"Sharpen Scythe##retrorbis_secret_scythe", "Affila la Falce##retrorbis_secret_scythe"};
constexpr Tr SEARCH_CLUE_TIP = {"Search knows more than settings — try a name, a place, a year, or a secret from the Land of the Dead...", "La ricerca sa più delle sole impostazioni — prova un nome, un luogo, un anno o un segreto della Terra dei Morti..."};
constexpr Tr SEC_BC_VERSES[5] = {
    {"Smoke curls slow above the espresso cup; even hollow ribs remember how to hum.", "Il fumo sale lento sopra l'espresso; persino le costole vuote ricordano come vibrare."},
    {"Fog on the harbor, neon on the tide; a skeleton walks where the living hide.", "Nebbia sul porto, neon sulla marea; uno scheletro cammina dove i vivi si nascondono."},
    {"Snap your fingers twice for the midnight train; no ticket buys back the rain.", "Schiocca le dita due volte per il treno di mezzanotte; nessun biglietto ricompra la pioggia."},
    {"Chalk on the slate, ink on the bone; we all drink black when we drink alone.", "Gesso sull'ardesia, inchiostro sull'osso; beviamo tutti nero quando beviamo soli."},
    {"Jazz in the cellar, rust on the pier; the afterlife lasts for four long years.", "Jazz in cantina, ruggine sul molo; l'aldilà dura quattro lunghi anni."},
};
constexpr Tr F10_CLUES[13] = {
    {"Whisper: The foggy harbor town of Year Two still keeps a back room open.", "Sussurro: La cittadina nebbiosa del secondo anno tiene ancora aperto un retrobottega."},
    {"Whisper: First-class souls ask at the window for the fastest train to the Ninth Underworld.", "Sussurro: Le anime di prima classe chiedono allo sportello il treno più veloce per il Nono Sottosuolo."},
    {"Whisper: A certain big orange mechanic can never resist a loud engine.", "Sussurro: Un certo grande meccanico arancione non sa mai resistere a un motore rombante."},
    {"Whisper: Speak the name of the hot-rod itself when you want pure overdrive.", "Sussurro: Pronuncia il nome della fuoriserie stessa se cerchi il vero overdrive."},
    {"Whisper: Even the coldest ledger blooms when you name the forbidden marigold toxin.", "Sussurro: Persino il registro più freddo fiorisce se nomini il veleno proibito di calendula."},
    {"Whisper: Ask for the ledger's older title, or the city where the journey begins.", "Sussurro: Chiedi del titolo più antico del registro, o della città dove inizia il viaggio."},
    {"Whisper: Type the year this journey first arrived to step back to 320x240.", "Sussurro: Scrivi l'anno in cui iniziò questo viaggio per tornare a 320x240."},
    {"Whisper: The silver screen still remembers the salesman's surname in monochrome.", "Sussurro: Il grande schermo ricorda ancora il cognome del venditore in bianco e nero."},
    {"Whisper: Beatnik poets gather after midnight in a club named after a blue box.", "Sussurro: I poeti beatnik si ritrovano a mezzanotte in un locale dal nome blu."},
    {"Whisper: Whisper her name into Search to watch golden harbor embers drift by.", "Sussurro: Sussurra il suo nome nella ricerca per veder brillare scintille dorate dal porto."},
    {"Whisper: Every travel agent carries a curved blade that keeps its own tally.", "Sussurro: Ogni agente di viaggio porta una lama ricurva che tiene il proprio conto."},
    {"Whisper: Curious how many hours you have spent on the clock? Ask Search.", "Sussurro: Curioso di sapere quante ore hai passato in servizio? Chiedilo alla ricerca."},
    {"Whisper: Even the makers of this mod left a badge behind for those who ask by name.", "Sussurro: Anche gli autori di questa mod hanno lasciato un distintivo per chi li chiama per nome."},
};
constexpr Tr SEC_CLUES[13] = {
    {"Next clue: First-class travelers always ask for the express ticket.", "Prossimo indizio: I viaggiatori di prima classe chiedono sempre il biglietto espresso."},
    {"Next clue: Before boarding, check in with the mechanic who built the wheels.", "Prossimo indizio: Prima di salire, fai un salto dal meccanico che ha costruito le ruote."},
    {"Next clue: The mechanic's prized hot-rod answers to its own two-word name.", "Prossimo indizio: La fuoriserie del meccanico risponde al proprio nome."},
    {"Next clue: Beyond the marigolds, someone waits by the golden harbor lights.", "Prossimo indizio: Oltre le calendule, qualcuno attende tra le luci dorate del porto."},
    {"Next clue: The Department keeps strict track of every hour spent on the job.", "Prossimo indizio: Il Dipartimento tiene il conto esatto di ogni ora passata in servizio."},
    {"Next clue: Every doorway you cross is tallied by the agent's sharpest tool.", "Prossimo indizio: Ogni soglia che varchi viene segnata dallo strumento più affilato dell'agente."},
    {"Next clue: All roads in Year Two lead back to a foggy port town.", "Prossimo indizio: Nel secondo anno tutte le strade riportano a una città portuale nella nebbia."},
    {"Next clue: Ask for the name on the orbital badge to inspect the mod's vitals.", "Prossimo indizio: Cerca il nome sul badge orbitale per leggere i parametri della mod."},
    {"Next clue: If monochrome feels too crisp, try the year it all began.", "Prossimo indizio: Se il bianco e nero ti sembra troppo nitido, prova l'anno in cui tutto ebbe inizio."},
    {"Next clue: Step out of the beatnik club and into the salesman's monochrome shadow.", "Prossimo indizio: Esci dal locale beatnik ed entra nell'ombra in bianco e nero del venditore."},
    {"Next clue: Beware the bloom that turns even steel and bone into marigolds.", "Prossimo indizio: Temi il fiore che trasforma persino acciaio e ossa in calendule."},
    {"Next clue: Down by the docks, midnight poets snap their fingers in a cobalt room.", "Prossimo indizio: Giù al molo, i poeti di mezzanotte schioccano le dita in un locale blu."},
    {"Next clue: Some ledgers carry an older name — or the city where souls start out.", "Prossimo indizio: Certi registri portano un nome più antico — o la città da cui partono le anime."},
};
}  // namespace S

