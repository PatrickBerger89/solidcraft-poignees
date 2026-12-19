//! L'entrée « Poignée ou bouton / Handle or knob » : quatre pièces à imprimer, posées sur le plan
//! XY comme elles s'impriment, sans supports.
//!
//! - Poignée de tiroir : une arche couchée à plat, ses deux pieds percés par derrière (le long de
//!   +Y) à l'entraxe choisi ; la barre est à `room` de la façade. Arrondie, les arêtes du dessus
//!   sont arrondies. Pour un écrou, une fente ouverte sur le dessus le reçoit debout, ses plats
//!   contre les parois.
//! - Bouton de meuble : un profil tourné autour de Z, rond ou en champignon (dessous de la tête à
//!   45°), percé par-dessous. Pour un écrou, une fente ouverte sur le côté le reçoit à plat.
//! - Bouton de serrage : un disque à lobes, moleté ou rond, chanfreiné en haut ; la tête de vis ou
//!   l'écrou se loge dans un creux hexagonal ouvert sur le dessus, et la vis traverse le bouton.
//! - Bouton d'axe : un disque moleté ou lisse, percé par-dessous pour un axe rond ou en D, un trait
//!   de repère sur le dessus du côté du plat.
//!
//! Rien n'est fileté : la vis fait son filet dans le plastique, ou tient dans un écrou ou dans un
//! insert en laiton enfoncé au fer à souder.

use crate::formulaire::{round, round4, Spec};
use crate::forme::{extrude, Op};
use crate::langue::Lang;
use crate::{Failure, Host};
use omicore::model::Run;
use omicore::outline::{polygon, Outline, Piece, P};
use omicore::schema::{choice, int, num, opt, Field, Opt, Params, When};
use omicore::sketch::{Plane, Sketch};
use serde_json::{json, Map, Value};

/// Les filetages : nom, diamètre, pas, écrou (sur plat, épaisseur), hauteur de la tête hexagonale,
/// en mm (ISO 261, 4032 et 4017).
pub const THREADS: [(&str, f64, f64, f64, f64, f64); 6] = [
    ("M3", 3.0, 0.5, 5.5, 2.4, 2.0),
    ("M4", 4.0, 0.7, 7.0, 3.2, 2.8),
    ("M5", 5.0, 0.8, 8.0, 4.7, 3.5),
    ("M6", 6.0, 1.0, 10.0, 5.2, 4.0),
    ("M8", 8.0, 1.25, 13.0, 6.8, 5.3),
    ("M10", 10.0, 1.5, 16.0, 8.4, 6.4),
];
/// Les inserts en laiton à enfoncer à chaud, du côté de la vis : longueur et trou conseillé, en mm
/// (M3, M4, M5 ; les tailles courantes).
pub const INSERTS: [(f64, f64, f64); 3] = [(4.6, 5.7, 4.0), (6.3, 8.1, 5.6), (7.1, 9.5, 6.4)];
/// Le trou d'un insert dépasse sa longueur de tant, pour la matière qu'il repousse, en mm.
pub const INSERT_ROOM: f64 = 1.0;
/// Le jeu d'un trou de vis et d'un logement d'écrou ou de tête, en mm.
pub const PLAY: f64 = 0.3;
/// Le jeu d'un trou d'axe, serré, en mm.
pub const SHAFT_PLAY: f64 = 0.1;
/// La matière laissée au moins autour d'un trou ou d'un logement, en mm.
pub const WALL: f64 = 2.0;
/// Poignée : l'épaisseur de la barre, et la matière entre la façade et l'écrou, en mm.
pub const BAR: f64 = 8.0;
pub const BEFORE_NUT: f64 = 4.0;
/// Bouton de meuble : la hauteur de la fente de l'écrou au-dessus du dessous, en mm.
pub const NUT_Z: f64 = 4.0;
/// Le trait de repère : largeur et profondeur, en mm.
pub const MARK_W: f64 = 1.2;
pub const MARK_D: f64 = 0.8;
/// Le moletage : rayon des cannelures, et leur pas autour du bouton, en mm.
pub const FLUTE: f64 = 0.9;
pub const FLUTE_PITCH: f64 = 3.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pull,
    Knob,
    Clamp,
    Dial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Lobes,
    Knurl,
    Plain,
}

const KINDS_FR: [Opt; 4] = [
    opt("pull", "Poignée de tiroir").image("pictures/type-poignee.png"),
    opt("knob", "Bouton de meuble").image("pictures/type-bouton.png"),
    opt("clamp", "Bouton de serrage").image("pictures/type-serrage.png").tip("Sur une tête de vis ou un écrou."),
    opt("dial", "Bouton d'axe").image("pictures/type-axe.png").tip("Pour un potentiomètre ou un axe."),
];
const KINDS_EN: [Opt; 4] = [
    opt("pull", "Drawer handle").image("pictures/type-poignee.png"),
    opt("knob", "Cabinet knob").image("pictures/type-bouton.png"),
    opt("clamp", "Clamping knob").image("pictures/type-serrage.png").tip("On a screw head or a nut."),
    opt("dial", "Shaft knob").image("pictures/type-axe.png").tip("For a potentiometer or a shaft."),
];
const SECTIONS_FR: [Opt; 2] = [opt("flat", "Plate").image("pictures/section-plate.png"), opt("round", "Arrondie").image("pictures/section-arrondie.png")];
const SECTIONS_EN: [Opt; 2] = [opt("flat", "Flat").image("pictures/section-plate.png"), opt("round", "Rounded").image("pictures/section-arrondie.png")];
const HOLDS_FR: [Opt; 3] = [
    opt("plastic", "Vis dans le plastique").image("pictures/tenue-plastique.png").tip("La vis fait son filet dans la pièce."),
    opt("nut", "Écrou").image("pictures/tenue-ecrou.png").tip("L'écrou se glisse dans une fente."),
    opt("insert", "Insert en laiton").image("pictures/tenue-insert.png").tip("Enfoncé au fer à souder."),
];
const HOLDS_EN: [Opt; 3] = [
    opt("plastic", "Screw into the plastic").image("pictures/tenue-plastique.png").tip("The screw cuts its own thread in the part."),
    opt("nut", "Nut").image("pictures/tenue-ecrou.png").tip("The nut slides into a slot."),
    opt("insert", "Brass insert").image("pictures/tenue-insert.png").tip("Pressed in with a soldering iron."),
];
const KNOBS_FR: [Opt; 2] = [opt("round", "Rond").image("pictures/bouton-rond.png"), opt("mushroom", "Champignon").image("pictures/bouton-champignon.png")];
const KNOBS_EN: [Opt; 2] = [opt("round", "Round").image("pictures/bouton-rond.png"), opt("mushroom", "Mushroom").image("pictures/bouton-champignon.png")];
const CLAMP_HOLDS_FR: [Opt; 2] = [opt("head", "Tête de vis").image("pictures/serrage-tete.png"), opt("nut", "Écrou").image("pictures/serrage-ecrou.png")];
const CLAMP_HOLDS_EN: [Opt; 2] = [opt("head", "Screw head").image("pictures/serrage-tete.png"), opt("nut", "Nut").image("pictures/serrage-ecrou.png")];
const CLAMP_GRIPS_FR: [Opt; 3] = [
    opt("lobes", "À lobes").image("pictures/prise-lobes.png"),
    opt("knurl", "Moleté").image("pictures/prise-moletee.png"),
    opt("plain", "Rond").image("pictures/prise-ronde.png"),
];
const CLAMP_GRIPS_EN: [Opt; 3] = [
    opt("lobes", "Lobed").image("pictures/prise-lobes.png"),
    opt("knurl", "Knurled").image("pictures/prise-moletee.png"),
    opt("plain", "Round").image("pictures/prise-ronde.png"),
];
const DIAL_GRIPS_FR: [Opt; 2] = [opt("knurl", "Moleté").image("pictures/axe-molete.png"), opt("plain", "Lisse").image("pictures/axe-lisse.png")];
const DIAL_GRIPS_EN: [Opt; 2] = [opt("knurl", "Knurled").image("pictures/axe-molete.png"), opt("plain", "Smooth").image("pictures/axe-lisse.png")];
const SHAFTS_FR: [Opt; 2] = [opt("round", "Axe rond").image("pictures/axe-rond.png"), opt("d", "Axe en D").image("pictures/axe-en-d.png")];
const SHAFTS_EN: [Opt; 2] = [opt("round", "Round shaft").image("pictures/axe-rond.png"), opt("d", "D shaft").image("pictures/axe-en-d.png")];

const SCREWS: [Opt; 3] = [opt("M3", "M3"), opt("M4", "M4"), opt("M5", "M5")];
const SIZES: [Opt; 6] = [opt("M3", "M3"), opt("M4", "M4"), opt("M5", "M5"), opt("M6", "M6"), opt("M8", "M8"), opt("M10", "M10")];

pub fn fields(l: Lang) -> Vec<Field> {
    let k = |key: &'static str| l.k(key);
    let t = |fr: &'static str, en: &'static str| l.t(fr, en);
    let fr = l == Lang::Fr;
    let is = |what: &'static str| When::Is(l.k("kind"), what);
    vec![
        choice(k("kind"), t("Type", "Type"), "pull", if fr { &KINDS_FR } else { &KINDS_EN }),
        // Poignée de tiroir.
        num(k("spacing"), t("Entraxe des vis (mm)", "Screw spacing (mm)"), 96.0, 20.0, 400.0)
            .help(t("Les poignées du commerce : 64, 96, 128, 160 mm.", "Shop-bought handles: 64, 96, 128, 160 mm."))
            .when(is("pull")),
        num(k("room"), t("Place pour les doigts (mm)", "Room for the fingers (mm)"), 25.0, 10.0, 80.0)
            .help(t("Entre la façade et la barre.", "Between the front and the bar."))
            .when(is("pull")),
        num(k("width"), t("Largeur (mm)", "Width (mm)"), 12.0, 6.0, 40.0).when(is("pull")),
        choice(k("section"), t("Section", "Section"), "round", if fr { &SECTIONS_FR } else { &SECTIONS_EN }).when(is("pull")),
        // Bouton de meuble.
        choice(k("knob_shape"), t("Forme", "Shape"), "round", if fr { &KNOBS_FR } else { &KNOBS_EN }).when(is("knob")),
        num(k("knob_d"), t("Diamètre (mm)", "Diameter (mm)"), 30.0, 10.0, 100.0).when(is("knob")),
        num(k("knob_h"), t("Hauteur (mm)", "Height (mm)"), 25.0, 6.0, 100.0).when(is("knob")),
        // Poignée et bouton de meuble : la vis par derrière.
        choice(k("screw"), t("Vis", "Screw"), "M4", &SCREWS).section(t("Fixation", "Mounting")).when(When::OneOf(k("kind"), &["pull", "knob"])),
        choice(k("hold"), t("Tenue de la vis", "Screw hold"), "plastic", if fr { &HOLDS_FR } else { &HOLDS_EN }).when(When::OneOf(k("kind"), &["pull", "knob"])),
        // Bouton de serrage.
        choice(k("clamp_size"), t("Vis", "Screw"), "M6", &SIZES).when(is("clamp")),
        choice(k("clamp_hold"), t("Sur", "On"), "head", if fr { &CLAMP_HOLDS_FR } else { &CLAMP_HOLDS_EN }).when(is("clamp")),
        choice(k("clamp_grip"), t("Forme", "Shape"), "lobes", if fr { &CLAMP_GRIPS_FR } else { &CLAMP_GRIPS_EN }).when(is("clamp")),
        int(k("lobes"), t("Nombre de lobes", "Number of lobes"), 5, 3, 8).when(is("clamp")).when(When::Is(k("clamp_grip"), "lobes")),
        num(k("clamp_d"), t("Diamètre (mm)", "Diameter (mm)"), 35.0, 10.0, 120.0).when(is("clamp")),
        num(k("clamp_h"), t("Hauteur (mm)", "Height (mm)"), 14.0, 4.0, 60.0).when(is("clamp")),
        // Bouton d'axe.
        choice(k("shaft"), t("Axe", "Shaft"), "d", if fr { &SHAFTS_FR } else { &SHAFTS_EN }).when(is("dial")),
        num(k("shaft_d"), t("Diamètre de l'axe (mm)", "Shaft diameter (mm)"), 6.0, 2.0, 12.0)
            .help(t("6 mm pour la plupart des potentiomètres.", "6 mm for most potentiometers."))
            .when(is("dial")),
        num(k("depth"), t("Profondeur du trou (mm)", "Hole depth (mm)"), 10.0, 3.0, 50.0).when(is("dial")),
        choice(k("dial_grip"), t("Forme", "Shape"), "knurl", if fr { &DIAL_GRIPS_FR } else { &DIAL_GRIPS_EN }).when(is("dial")),
        num(k("dial_d"), t("Diamètre (mm)", "Diameter (mm)"), 20.0, 6.0, 100.0).when(is("dial")),
        num(k("dial_h"), t("Hauteur (mm)", "Height (mm)"), 15.0, 4.0, 60.0).when(is("dial")),
    ]
}

pub const SPEC: Spec<Plan> = Spec { name: "poignee", title: "Poignée ou bouton / Handle or knob", ribbon: "Poignée / Handle", icon: "icons/poignee.svg", fields, plan };

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub lang: Lang,
    pub kind: Kind,
    // Poignée.
    pub spacing: f64,
    pub room: f64,
    pub width: f64,
    pub rounded: bool,
    // Poignée et bouton de meuble.
    pub screw: usize,
    pub nut: bool,
    pub insert: bool,
    pub mushroom: bool,
    // Boutons : diamètre et hauteur.
    pub d: f64,
    pub h: f64,
    // Bouton de serrage.
    pub size: usize,
    pub on_nut: bool,
    pub grip: Grip,
    pub lobes: u32,
    // Bouton d'axe.
    pub d_shaft: bool,
    pub shaft: f64,
    pub depth: f64,
}

/// Les cotes d'un écrou ou d'une tête, avec le jeu : sur plat, sur angles.
fn hex(s: f64) -> (f64, f64) {
    let flats = s + PLAY;
    (flats, flats / 30f64.to_radians().cos())
}

impl Plan {
    /// Le filetage de la vis par derrière (poignée, bouton de meuble) ou du bouton de serrage.
    pub fn thread(&self) -> (&'static str, f64, f64, f64, f64, f64) {
        THREADS[if self.kind == Kind::Clamp { self.size } else { self.screw }]
    }
    /// Le trou où la vis fait son filet : le diamètre de perçage avant taraudage.
    pub fn bite(&self) -> f64 {
        let (_, d, pitch, ..) = self.thread();
        d - pitch
    }
    /// Le trou de passage d'une vis.
    pub fn pass(&self) -> f64 {
        self.thread().1 + PLAY
    }
    /// Le logement de l'écrou (ou de la tête), sur plat et sur angles.
    pub fn nut_hex(&self) -> (f64, f64) {
        hex(self.thread().3)
    }
    pub fn nut_m(&self) -> f64 {
        self.thread().4 + PLAY
    }
    /// L'insert de la vis par derrière : diamètre, longueur, trou.
    pub fn insert_size(&self) -> (f64, f64, f64) {
        INSERTS[self.screw.min(2)]
    }
    /// La profondeur du trou de l'insert.
    pub fn insert_depth(&self) -> f64 {
        self.insert_size().1 + INSERT_ROOM
    }
    /// Le trou par derrière, à l'entrée : celui de l'insert, le passage de la vis pour un écrou, ou
    /// celui où la vis fait son filet.
    pub fn entry_hole(&self) -> f64 {
        if self.insert {
            self.insert_size().2
        } else if self.nut {
            self.pass()
        } else {
            self.bite()
        }
    }
    /// Le rayon de matière à garder autour de la vis, de l'insert ou de l'écrou (sur angles).
    pub fn rim(&self) -> f64 {
        if self.nut {
            self.nut_hex().1 / 2.0 + WALL
        } else if self.insert {
            self.insert_size().0 / 2.0 + WALL
        } else {
            self.thread().1 / 2.0 + 3.0
        }
    }

    // Poignée.
    /// La longueur d'un pied le long de X.
    pub fn foot(&self) -> f64 {
        let need = if self.nut {
            self.nut_hex().0 + 2.0 * WALL
        } else if self.insert {
            self.insert_size().0 + 2.0 * WALL
        } else {
            self.thread().1 + 2.0 * 3.0
        };
        need.max(12.0)
    }
    /// La saillie de la poignée : la place pour les doigts et la barre.
    pub fn reach(&self) -> f64 {
        self.room + BAR
    }
    pub fn inner_r(&self) -> f64 {
        (self.room / 3.0).min((self.spacing - self.foot()) / 4.0).min(5.0)
    }
    pub fn outer_r(&self) -> f64 {
        BAR.min(self.foot()) * 0.8
    }
    /// Le rayon des arrondis du dessus.
    pub fn top_r(&self) -> f64 {
        (self.width * 0.5).min(BAR * 0.5 - 0.3).min(self.foot() * 0.5 - 0.3)
    }
    /// Le contour de l'arche, vue de dessus quand elle est couchée : les pieds de y = 0 à la saillie,
    /// la barre en haut.
    pub fn arch(&self) -> Outline {
        let p = |x: f64, y: f64| -> P { [round4(x), round4(y)] };
        let (c, f, room, reach) = (self.spacing / 2.0, self.foot() / 2.0, self.room, self.reach());
        let (ri, ro) = (self.inner_r(), self.outer_r());
        let (xo, xi) = (c + f, c - f);
        vec![
            Piece::Line(vec![p(-xo, 0.0), p(-xi, 0.0), p(-xi, room - ri)]),
            Piece::Arc { c: p(-xi + ri, room - ri), a: p(-xi + ri, room), b: p(-xi, room - ri) },
            Piece::Line(vec![p(-xi + ri, room), p(xi - ri, room)]),
            Piece::Arc { c: p(xi - ri, room - ri), a: p(xi, room - ri), b: p(xi - ri, room) },
            Piece::Line(vec![p(xi, room - ri), p(xi, 0.0), p(xo, 0.0), p(xo, reach - ro)]),
            Piece::Arc { c: p(xo - ro, reach - ro), a: p(xo, reach - ro), b: p(xo - ro, reach) },
            Piece::Line(vec![p(xo - ro, reach), p(-xo + ro, reach)]),
            Piece::Arc { c: p(-xo + ro, reach - ro), a: p(-xo + ro, reach), b: p(-xo, reach - ro) },
            Piece::Line(vec![p(-xo, reach - ro), p(-xo, 0.0)]),
        ]
    }
    /// Poignée : la profondeur des trous depuis la façade.
    pub fn pull_depth(&self) -> f64 {
        if self.nut {
            (BEFORE_NUT + self.nut_m() + 3.0).min(self.reach() - 1.5)
        } else {
            self.reach() - 2.0
        }
    }

    // Bouton de meuble.
    pub fn knob_top_r(&self) -> f64 {
        (self.d / 2.0 * 0.35).min(self.h / 3.0).min(5.0)
    }
    /// Le rayon du col du champignon.
    pub fn neck(&self) -> f64 {
        (self.d * 0.3).max(self.rim())
    }
    /// Champignon : l'évasement du pied du col.
    pub fn flare(&self) -> f64 {
        2.0
    }
    /// Champignon : la hauteur où le dessous de la tête commence.
    pub fn neck_top(&self) -> f64 {
        self.h - self.knob_top_r() - 2.0 - (self.d / 2.0 - self.neck())
    }
    /// Le profil du bouton de meuble, tourné autour de Z : x le rayon, y la hauteur.
    pub fn knob_profile(&self) -> Outline {
        let p = |x: f64, y: f64| -> P { [round4(x), round4(y)] };
        let (r, h, rt) = (self.d / 2.0, self.h, self.knob_top_r());
        let mut pts = vec![p(0.0, 0.0)];
        if self.mushroom {
            let (n, fl, z1) = (self.neck(), self.flare(), self.neck_top());
            pts.extend([p(n + fl, 0.0), p(n, fl), p(n, z1), p(r, z1 + r - n)]);
        } else {
            pts.push(p(r, 0.0));
        }
        pts.push(p(r, h - rt));
        vec![
            Piece::Line(pts),
            Piece::Arc { c: p(r - rt, h - rt), a: p(r, h - rt), b: p(r - rt, h) },
            Piece::Line(vec![p(r - rt, h), p(0.0, h), p(0.0, 0.0)]),
        ]
    }
    /// Bouton de meuble : la profondeur du trou de la vis.
    pub fn knob_depth(&self) -> f64 {
        if self.nut {
            (NUT_Z + self.nut_m() + 3.0).min(self.h - 2.0)
        } else {
            (self.h - 2.0).min(4.0 * self.thread().1)
        }
    }

    // Boutons de serrage et d'axe.
    /// La profondeur du logement hexagonal (tête ou écrou).
    pub fn pocket(&self) -> f64 {
        let (.., m, k) = self.thread();
        (if self.on_nut { m } else { k }) + PLAY
    }
    /// Le chanfrein du bord du dessus.
    pub fn chamfer(&self) -> f64 {
        (self.h / 5.0).min(1.5)
    }
    /// Lobes : le rayon des creux, et la distance de leur centre à l'axe.
    pub fn scallop(&self) -> (f64, f64) {
        let r = self.d / 2.0;
        let rs = r * (std::f64::consts::PI / self.lobes as f64).sin() * 0.6;
        (rs, r + 0.25 * rs)
    }
    /// Le nombre de cannelures du moletage.
    pub fn flutes(&self) -> u32 {
        ((std::f64::consts::PI * self.d / FLUTE_PITCH).round() as u32).max(12)
    }
    /// Le rayon de matière pleine sous la prise : au fond des creux ou des cannelures.
    pub fn core(&self) -> f64 {
        let r = self.d / 2.0;
        match self.grip {
            Grip::Lobes => {
                let (rs, at) = self.scallop();
                at - rs
            }
            Grip::Knurl => r + 0.2 - FLUTE,
            Grip::Plain => r,
        }
    }
    /// Le trou de l'axe : rond ou en D, le plat du côté de +X.
    pub fn shaft_hole(&self) -> Outline {
        let r = (self.shaft + SHAFT_PLAY) / 2.0;
        if !self.d_shaft {
            return vec![Piece::Circle { c: [0.0, 0.0], r: round4(r) }];
        }
        let x = self.flat();
        let y = (r * r - x * x).sqrt();
        let p = |x: f64, y: f64| -> P { [round4(x), round4(y)] };
        vec![Piece::Arc { c: [0.0, 0.0], a: p(x, y), b: p(x, -y) }, Piece::Line(vec![p(x, -y), p(x, y)])]
    }
    /// Axe en D : la distance du plat à l'axe (un quart du diamètre enlevé, plus le jeu).
    pub fn flat(&self) -> f64 {
        self.shaft / 4.0 + SHAFT_PLAY / 2.0
    }
}

/// Un hexagone de `flats` sur plat, centré, deux côtés parallèles à X.
pub fn hexagon(flats: f64) -> Outline {
    let r = flats / 3f64.sqrt();
    let pts: Vec<P> = (0..6).map(|i| (i as f64 * 60f64).to_radians()).map(|a| [round4(r * a.cos()), round4(r * a.sin())]).collect();
    vec![polygon(&pts)]
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Outline {
    let p = |x: f64, y: f64| -> P { [round4(x), round4(y)] };
    vec![polygon(&[p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)])]
}

fn index(name: &str) -> usize {
    THREADS.iter().position(|t| t.0 == name).unwrap_or(1)
}

pub fn plan(p: &Params, l: Lang) -> Result<Plan, Failure> {
    let kind = match p.choice("kind") {
        "knob" => Kind::Knob,
        "clamp" => Kind::Clamp,
        "dial" => Kind::Dial,
        _ => Kind::Pull,
    };
    let (d, h) = match kind {
        Kind::Knob => (p.num("knob_d"), p.num("knob_h")),
        Kind::Clamp => (p.num("clamp_d"), p.num("clamp_h")),
        Kind::Dial => (p.num("dial_d"), p.num("dial_h")),
        Kind::Pull => (0.0, 0.0),
    };
    let grip = match (kind, if kind == Kind::Clamp { p.choice("clamp_grip") } else { p.choice("dial_grip") }) {
        (Kind::Clamp, "lobes") => Grip::Lobes,
        (_, "knurl") => Grip::Knurl,
        _ => Grip::Plain,
    };
    let plan = Plan {
        lang: l,
        kind,
        spacing: p.num("spacing"),
        room: p.num("room"),
        width: p.num("width"),
        rounded: p.choice("section") == "round",
        screw: index(p.choice("screw")),
        nut: p.choice("hold") == "nut",
        insert: p.choice("hold") == "insert",
        mushroom: p.choice("knob_shape") == "mushroom",
        d,
        h,
        size: index(p.choice("clamp_size")),
        on_nut: p.choice("clamp_hold") == "nut",
        grip,
        lobes: p.int("lobes"),
        d_shaft: p.choice("shaft") == "d",
        shaft: p.num("shaft_d"),
        depth: p.num("depth"),
    };
    let n = |x: f64| l.n(x);
    let up = |x: f64| (x * 10.0 - 1e-6).ceil() / 10.0;
    let down = |x: f64| (x * 10.0 + 1e-6).floor() / 10.0;
    let no = |key: &'static str, fr: String, en: String| Err(Failure::Input(key, if l == Lang::Fr { fr } else { en }));
    let least = |key: &'static str, x: f64, fr: &str, en: &str| no(key, format!("au moins {} mm {fr}", n(up(x))), format!("at least {} mm {en}", n(up(x))));
    let (for_fr, for_en) = if plan.nut {
        ("pour cet écrou", "for this nut")
    } else if plan.insert {
        ("pour cet insert", "for this insert")
    } else {
        ("pour cette vis", "for this screw")
    };
    match kind {
        Kind::Pull => {
            let need = plan.foot() + 30.0;
            if plan.spacing < need - 1e-9 {
                return least("spacing", need, "pour passer les doigts", "to get the fingers through");
            }
            if plan.nut {
                let need = plan.nut_hex().1 + 2.0;
                if plan.width < need - 1e-9 {
                    return least("width", need, for_fr, for_en);
                }
                let need = BEFORE_NUT + plan.nut_m() + 3.0 + 1.5 - BAR;
                if plan.room < need - 1e-9 {
                    return least("room", need, for_fr, for_en);
                }
            } else {
                let need = if plan.insert { plan.insert_size().0 + 2.0 * WALL } else { plan.thread().1 + 2.0 * WALL };
                if plan.width < need - 1e-9 {
                    return least("width", need, for_fr, for_en);
                }
            }
        }
        Kind::Knob => {
            let rim = plan.rim();
            if plan.mushroom {
                let wide = |t: &Plan| t.d >= 2.0 * (t.neck() + 3.0) - 1e-9;
                if !wide(&plan) {
                    return least("knob_d", grow(&plan, |t| &mut t.d, wide), "pour un champignon", "for a mushroom");
                }
                let tall = |t: &Plan| t.neck_top() >= t.flare() + 3.0 - 1e-9;
                if !tall(&plan) {
                    return least("knob_h", grow(&plan, |t| &mut t.h, tall), "pour un champignon de ce diamètre", "for a mushroom this wide");
                }
            } else if plan.d < 2.0 * rim - 1e-9 {
                return least("knob_d", 2.0 * rim, for_fr, for_en);
            }
            let need = if plan.nut {
                NUT_Z + plan.nut_m() + 3.0
            } else if plan.insert {
                plan.insert_depth() + 3.0
            } else {
                2.0 * plan.thread().1 + 2.0
            };
            if plan.h < need - 1e-9 {
                return least("knob_h", need, for_fr, for_en);
            }
        }
        Kind::Clamp => {
            let (fr, en) = if plan.on_nut { ("pour cet écrou", "for this nut") } else { ("pour cette tête", "for this head") };
            let rim = plan.nut_hex().1 / 2.0 + WALL;
            let solid = |t: &Plan| t.core() >= rim - 1e-9;
            if !solid(&plan) {
                return least("clamp_d", grow(&plan, |t| &mut t.d, solid), fr, en);
            }
            let need = plan.pocket() + 3.0;
            if plan.h < need - 1e-9 {
                return least("clamp_h", need, fr, en);
            }
        }
        Kind::Dial => {
            let rim = (plan.shaft + SHAFT_PLAY) / 2.0 + WALL;
            let solid = |t: &Plan| t.core() >= rim - 1e-9;
            if !solid(&plan) {
                return least("dial_d", grow(&plan, |t| &mut t.d, solid), "pour cet axe", "for this shaft");
            }
            if plan.depth > plan.h - 1.5 + 1e-9 {
                let most = down(plan.h - 1.5);
                return no("depth", format!("{} mm au plus pour cette hauteur", n(most)), format!("{} mm at most for this height", n(most)));
            }
        }
    }
    Ok(plan)
}

/// La plus petite valeur, au dixième près, de la cote que `at` désigne, qui rend `ok` vrai.
fn grow(plan: &Plan, at: fn(&mut Plan) -> &mut f64, ok: impl Fn(&Plan) -> bool) -> f64 {
    let mut t = plan.clone();
    *at(&mut t) = (*at(&mut t) * 10.0).ceil() / 10.0;
    for _ in 0..5000 {
        if ok(&t) {
            break;
        }
        *at(&mut t) += 0.1;
    }
    let x = *at(&mut t);
    x
}

/// Rien à corriger de soi-même dans la fenêtre.
pub fn adjust(_: &mut Map<String, Value>) -> Vec<&'static str> {
    Vec::new()
}

pub fn hold_text(plan: &Plan, l: Lang) -> String {
    let n = |x: f64| l.n(x);
    let (name, _, _, s, m, k) = plan.thread();
    if plan.insert && matches!(plan.kind, Kind::Pull | Kind::Knob) {
        let (_, len, hole) = plan.insert_size();
        return match l {
            Lang::Fr => format!("Insert {name} de {} mm de long, trou de {} mm", n(len), n(hole)),
            Lang::En => format!("{name} insert {} mm long, {} mm hole", n(len), n(hole)),
        };
    }
    match (plan.kind, plan.nut || plan.on_nut, l) {
        (Kind::Clamp, false, Lang::Fr) => format!("Tête de {} mm sur plat, {} mm de haut", n(s), n(k)),
        (Kind::Clamp, false, Lang::En) => format!("Head {} mm across flats, {} mm high", n(s), n(k)),
        (_, true, Lang::Fr) => format!("Écrou {name} : {} mm sur plat, {} mm d'épaisseur", n(s), n(m)),
        (_, true, Lang::En) => format!("{name} nut: {} mm across flats, {} mm thick", n(s), n(m)),
        (_, false, Lang::Fr) => format!("Trou de {} mm", n(plan.bite())),
        (_, false, Lang::En) => format!("{} mm hole", n(plan.bite())),
    }
}

pub fn note(plan: &Plan, l: Lang) -> Vec<(&'static str, Value)> {
    match plan.kind {
        Kind::Pull | Kind::Knob => vec![("hold", json!({"hint": hold_text(plan, l)}))],
        Kind::Clamp => vec![("clamp_hold", json!({"hint": hold_text(plan, l)}))],
        Kind::Dial => Vec::new(),
    }
}

pub fn name(plan: &Plan) -> String {
    let e = |x: f64| Lang::En.n(x);
    let fr = plan.lang == Lang::Fr;
    match plan.kind {
        Kind::Pull => format!("{} {} mm", if fr { "Poignée" } else { "Handle" }, e(plan.spacing)),
        Kind::Knob => format!("{} {} mm", if fr { "Bouton" } else { "Knob" }, e(plan.d)),
        Kind::Clamp => format!("{} {}", if fr { "Bouton de serrage" } else { "Clamping knob" }, plan.thread().0),
        Kind::Dial => format!("{} {} mm", if fr { "Bouton d'axe" } else { "Shaft knob" }, e(plan.shaft)),
    }
}

fn up(run: &Run) -> [f64; 3] {
    run.world_direction([0.0, 0.0, 1.0])
}

pub fn build(host: &mut dyn Host, values: &Value) -> Result<Value, Failure> {
    let plan = SPEC.check(values)?;
    let l = plan.lang;
    let name = name(&plan);
    let mut run = Run::start_in_design(host, std::slice::from_ref(&name), "XY")?;
    let (_, part) = run.part(&name)?;
    let named = |what: &str| format!("{part} {what}");
    let mut out = json!({"part": name});
    match plan.kind {
        Kind::Pull => {
            let w = plan.width;
            extrude(&mut run, &part, l.t("arche", "arch"), 0.0, &plan.arch(), w, Op::New)?;
            let body = run.body();
            if plan.rounded {
                let edges = [run.world([0.0, round4(plan.reach()), round4(w)]), run.world([0.0, round4(plan.room), round4(w)])];
                run.feature("solid.fillet", json!({"edges": edges, "radius": round4(plan.top_r()), "body": body, "name": named(l.t("arrondi", "round"))}))?;
            }
            let c = plan.spacing / 2.0;
            for (i, x) in [-c, c].into_iter().enumerate() {
                let at = run.world([round4(x), 0.0, round4(w / 2.0)]);
                let along = run.world_direction([0.0, 1.0, 0.0]);
                if plan.insert {
                    run.feature(
                        "solid.hole",
                        json!({"position": at, "direction": along, "diameter": round4(plan.entry_hole()), "depth": round4(plan.insert_depth()),
                               "targets": [body], "name": named(&format!("{} {}", l.t("trou de l'insert", "insert hole"), i + 1))}),
                    )?;
                }
                let hole = if plan.insert { plan.pass() } else { plan.entry_hole() };
                run.feature(
                    "solid.hole",
                    json!({"position": at, "direction": along, "diameter": round4(hole), "depth": round4(plan.pull_depth()),
                           "targets": [body], "name": named(&format!("{} {}", l.t("trou", "hole"), i + 1))}),
                )?;
                if plan.nut {
                    let (flats, corners) = plan.nut_hex();
                    let floor = w / 2.0 - corners / 2.0;
                    let slot = rect(x - flats / 2.0, BEFORE_NUT, x + flats / 2.0, BEFORE_NUT + plan.nut_m());
                    extrude(&mut run, &part, &format!("{} {}", l.t("fente de l'écrou", "nut slot"), i + 1), floor, &slot, w - floor + 1.0, Op::Cut)?;
                }
            }
            out["handle"] = json!({"spacing_mm": round(plan.spacing), "room_mm": round(plan.room), "reach_mm": round(plan.reach()), "width_mm": round(w),
                                   "length_mm": round(plan.spacing + plan.foot()), "rounded": plan.rounded});
        }
        Kind::Knob => {
            let sketch = run.sketch(&Sketch::of(named(l.t("profil 0", "profile 0")), Plane::Axial, &plan.knob_profile()))?;
            let axis = json!({"origin": run.world([0.0, 0.0, 0.0]), "dir": up(&run)});
            run.feature("solid.revolve", json!({"sketch": sketch, "axis": axis, "operation": "new", "body_name": part, "name": named(l.t("profil", "profile"))}))?;
            let body = run.body();
            let at = run.world([0.0, 0.0, 0.0]);
            if plan.insert {
                run.feature(
                    "solid.hole",
                    json!({"position": at, "direction": up(&run), "diameter": round4(plan.entry_hole()), "depth": round4(plan.insert_depth()),
                           "targets": [body], "name": named(l.t("trou de l'insert", "insert hole"))}),
                )?;
            }
            let hole = if plan.insert { plan.pass() } else { plan.entry_hole() };
            run.feature(
                "solid.hole",
                json!({"position": at, "direction": up(&run), "diameter": round4(hole), "depth": round4(plan.knob_depth()), "targets": [body], "name": named(l.t("trou", "hole"))}),
            )?;
            if plan.nut {
                let (flats, corners) = plan.nut_hex();
                let slot = rect(-corners / 2.0, -flats / 2.0, plan.d / 2.0 + 1.0, flats / 2.0);
                extrude(&mut run, &part, l.t("fente de l'écrou", "nut slot"), NUT_Z, &slot, plan.nut_m(), Op::Cut)?;
            }
            out["knob"] = json!({"diameter_mm": round(plan.d), "height_mm": round(plan.h), "mushroom": plan.mushroom});
        }
        Kind::Clamp | Kind::Dial => {
            let (r, h) = (plan.d / 2.0, plan.h);
            let disc = vec![Piece::Circle { c: [0.0, 0.0], r: round4(r) }];
            extrude(&mut run, &part, l.t("disque", "disc"), 0.0, &disc, h, Op::New)?;
            let body = run.body();
            let axis = json!({"origin": run.world([0.0, 0.0, 0.0]), "dir": up(&run)});
            let cuts = match plan.grip {
                Grip::Lobes => Some((plan.scallop(), plan.lobes, l.t("creux", "scallop"))),
                Grip::Knurl => Some(((FLUTE, r + 0.2), plan.flutes(), l.t("cannelure", "flute"))),
                Grip::Plain => None,
            };
            if let Some(((rs, at), count, what)) = cuts {
                let base = run.world([round4(at), 0.0, -1.0]);
                let first = named(what);
                run.feature(
                    "solid.cylinder",
                    json!({"radius": round4(rs), "height": round4(h + 2.0), "base": base, "axis": up(&run), "operation": "cut", "targets": [body], "name": first}),
                )?;
                run.feature("solid.pattern.circular", json!({"features": [first], "axis": axis, "count": count, "name": named(l.t("tour", "round"))}))?;
            }
            // Le chanfrein du dessus : un cône à 45° qui passe à `chamfer` sous le bord.
            let big = r + h + 5.0;
            let apex = h - plan.chamfer() + r;
            let base = run.world([0.0, 0.0, round4(apex - big)]);
            run.feature(
                "solid.cone",
                json!({"radius": round4(big), "height": round4(big), "base": base, "axis": up(&run), "operation": "intersect", "targets": [body], "name": named(l.t("chanfrein", "chamfer"))}),
            )?;
            if plan.kind == Kind::Clamp {
                let pocket = plan.pocket();
                extrude(&mut run, &part, l.t("logement", "pocket"), h - pocket, &hexagon(plan.nut_hex().0), pocket + 1.0, Op::Cut)?;
                let hole = vec![Piece::Circle { c: [0.0, 0.0], r: round4(plan.pass() / 2.0) }];
                extrude(&mut run, &part, l.t("trou de vis", "screw hole"), 0.0, &hole, h, Op::Cut)?;
                out["clamp"] = json!({"thread": plan.thread().0, "pocket_flats_mm": round(plan.nut_hex().0), "pocket_depth_mm": round(pocket), "hole_mm": round(plan.pass()),
                                      "diameter_mm": round(plan.d), "height_mm": round(h), "hint": hold_text(&plan, l)});
            } else {
                extrude(&mut run, &part, l.t("trou de l'axe", "shaft hole"), 0.0, &plan.shaft_hole(), plan.depth, Op::Cut)?;
                let mark = rect(r * 0.3, -MARK_W / 2.0, r + 1.0, MARK_W / 2.0);
                extrude(&mut run, &part, l.t("repère", "mark"), h - MARK_D, &mark, MARK_D + 1.0, Op::Cut)?;
                out["dial"] = json!({"shaft_mm": round(plan.shaft), "d_shaft": plan.d_shaft, "depth_mm": round(plan.depth), "diameter_mm": round(plan.d), "height_mm": round(h)});
            }
        }
    }
    match plan.kind {
        Kind::Pull | Kind::Knob => {
            out["screw"] = json!({"thread": plan.thread().0, "nut": plan.nut, "insert": plan.insert, "hole_mm": round(plan.entry_hole()), "hint": hold_text(&plan, l)});
        }
        _ => {}
    }
    run.finish(&mut out)?;
    Ok(out)
}
