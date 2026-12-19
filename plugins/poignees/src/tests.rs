//! Les commandes envoyées, vérifiées avec le faux hôte d'omicore, les refus dans chaque langue,
//! la réponse au dialogue et les contours.

use super::*;
use omicore::edit;
use omicore::fake::Plugin;
use serde_json::{json, Value};
use std::collections::HashMap;

pub(crate) struct Poignees;

impl Plugin for Poignees {
    const COMMANDS: &'static [&'static str] = &OWN;
}

type Fake = omicore::fake::Fake<Poignees>;

#[derive(Default)]
struct Memory(HashMap<String, Value>);

impl Prefs for Memory {
    fn get(&mut self, key: &str) -> Option<Value> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_owned(), value);
    }
}

fn built(params: Value) -> (Fake, Value) {
    let mut h = Fake::default();
    let out = execute(&mut h, &mut Memory::default(), "poignee", &params).unwrap_or_else(|e| panic!("{params}: {e:?}"));
    (h, out)
}

/// Le réglage qu'un refus nomme et sa raison, après avoir vérifié que rien n'a touché au dessin.
fn refused(params: Value) -> (&'static str, String) {
    let mut h = Fake::default();
    match execute(&mut h, &mut Memory::default(), "poignee", &params) {
        Err(Failure::Input(field, why)) => {
            let changed: Vec<&str> = h.names().into_iter().filter(|c| !edit::READS.contains(c) && !c.starts_with("storage.get")).collect();
            assert!(changed.is_empty(), "{params} : refus après {changed:?}");
            (field, why)
        }
        other => panic!("{params}: {other:?}"),
    }
}

fn named(h: &Fake, command: &str) -> Vec<String> {
    h.calls.iter().filter(|(c, _)| c == command).map(|(_, a)| a["name"].as_str().unwrap_or("").to_owned()).collect()
}

#[test]
fn manifeste() {
    let mut sorted = OWN.to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, OWN.to_vec());
    let json: Value = serde_json::from_str(&plugin_json()).unwrap();
    assert_eq!(json["updates"], serde_json::json!({"github": "PatrickBerger89/solidcraft-poignees"}));
    assert!(json["runtime"].get("ribbon_groups").is_none(), "un bouton simple, sans menu");
    assert!(json["runtime"]["entries"][0]["input_schema"]["x-solidcraft-icon"].as_str().unwrap().starts_with("icons/"));
    assert!(json["capabilities"].as_array().unwrap().contains(&json!("user-storage@0.1")));
    let names: Vec<&str> = json["runtime"]["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["poignee"]);
    assert!(!plugin_json().contains("icons/edit.svg"), "pas de bouton Modifier");
}

#[test]
fn poignee_par_defaut() {
    let (h, out) = built(json!({}));
    assert_eq!(h.bodies().len(), 1, "{:?}", h.bodies());
    assert_eq!(out["part"], "Poignée 96 mm");
    assert_eq!(out["handle"], json!({"spacing_mm": 96.0, "room_mm": 25.0, "reach_mm": 33.0, "width_mm": 12.0, "length_mm": 108.0, "rounded": true}));
    assert_eq!(out["screw"]["hole_mm"], 3.3);
    assert_eq!(named(&h, "solid.hole"), ["Poignée 96 mm trou 1", "Poignée 96 mm trou 2"]);
    let fillet = h.calls.iter().find(|(c, _)| c == "solid.fillet").expect("arrondi");
    assert_eq!(fillet.1["radius"], 3.7);
    let hole = h.calls.iter().find(|(c, _)| c == "solid.hole").unwrap();
    assert_eq!(hole.1["position"], json!([-48.0, 0.0, 6.0]));
    assert_eq!(hole.1["depth"], 31.0);
}

#[test]
fn poignee_a_ecrou() {
    let (h, out) = built(json!({"hold": "nut", "section": "flat"}));
    assert!(h.calls.iter().all(|(c, _)| c != "solid.fillet"));
    assert_eq!(named(&h, "solid.extrude").len(), 3, "l'arche et deux fentes");
    assert_eq!(out["screw"]["hint"], "Écrou M4 : 7 mm sur plat, 3,2 mm d'épaisseur");
}

#[test]
fn inserts() {
    let (h, out) = built(json!({"hold": "insert"}));
    assert_eq!(out["screw"]["hint"], "Insert M4 de 8,1 mm de long, trou de 5,6 mm");
    assert_eq!(out["screw"]["hole_mm"], 5.6);
    assert_eq!(named(&h, "solid.hole"), ["Poignée 96 mm trou de l'insert 1", "Poignée 96 mm trou 1", "Poignée 96 mm trou de l'insert 2", "Poignée 96 mm trou 2"]);
    let holes: Vec<&Value> = h.calls.iter().filter(|(c, _)| c == "solid.hole").map(|(_, a)| a).collect();
    assert_eq!((holes[0]["diameter"].clone(), holes[0]["depth"].clone()), (json!(5.6), json!(9.1)));
    assert_eq!((holes[1]["diameter"].clone(), holes[1]["depth"].clone()), (json!(4.3), json!(31.0)));
    let (h, out) = built(json!({"lang": "en", "kind_en": "knob", "hold_en": "insert", "screw_en": "M3"}));
    assert_eq!(out["screw"]["hint"], "M3 insert 5.7 mm long, 4 mm hole");
    assert_eq!(named(&h, "solid.hole"), ["Knob 30 mm insert hole", "Knob 30 mm hole"]);
}

#[test]
fn boutons() {
    let (h, out) = built(json!({"kind": "knob", "knob_shape": "mushroom", "hold": "nut"}));
    assert_eq!(out["part"], "Bouton 30 mm");
    assert!(h.calls.iter().any(|(c, _)| c == "solid.revolve"));
    let (h, out) = built(json!({"kind": "clamp"}));
    assert_eq!(out["part"], "Bouton de serrage M6");
    assert_eq!(out["clamp"]["hint"], "Tête de 10 mm sur plat, 4 mm de haut");
    let pattern = h.calls.iter().find(|(c, _)| c == "solid.pattern.circular").expect("tour");
    assert_eq!(pattern.1["count"], 5);
    let (h, out) = built(json!({"lang": "en", "kind_en": "dial"}));
    assert_eq!(out["part"], "Shaft knob 6 mm");
    assert!(named(&h, "solid.extrude").iter().any(|n| n.ends_with("mark")));
    let (h, _) = built(json!({"kind": "clamp", "clamp_grip": "plain"}));
    assert!(h.calls.iter().all(|(c, _)| c != "solid.pattern.circular"));
}

#[test]
fn refus() {
    for (params, key, why) in [
        (json!({"spacing": 30}), "spacing", "au moins 42 mm pour passer les doigts"),
        (json!({"hold": "nut", "width": 8}), "width", "au moins 10,5 mm pour cet écrou"),
        (json!({"kind": "knob", "hold": "nut", "screw": "M5", "knob_d": 12}), "knob_d", "au moins 13,6 mm pour cet écrou"),
        (json!({"kind": "knob", "knob_h": 8}), "knob_h", "au moins 10 mm pour cette vis"),
        (json!({"hold": "insert", "screw": "M5", "width": 10}), "width", "au moins 11,1 mm pour cet insert"),
        (json!({"kind": "knob", "hold": "insert", "knob_h": 11}), "knob_h", "au moins 12,1 mm pour cet insert"),
        (json!({"kind": "knob", "hold": "insert", "screw": "M5", "knob_d": 11}), "knob_d", "au moins 11,1 mm pour cet insert"),
        (json!({"kind": "clamp", "clamp_size": "M10", "clamp_d": 20}), "clamp_d", "au moins 31,1 mm pour cette tête"),
        (json!({"kind": "dial", "depth": 20}), "depth", "13,5 mm au plus pour cette hauteur"),
        (json!({"lang": "en", "kind_en": "dial", "depth_en": 20}), "depth_en", "13.5 mm at most for this height"),
    ] {
        let (k, w) = refused(params.clone());
        assert_eq!((k, w.as_str()), (key, why), "{params}");
    }
}

#[test]
fn dialogue() {
    let mut h = Fake::default();
    let mut m = Memory::default();
    let out = update_fields(&mut h, &mut m, "poignee", &json!({"lang": "fr"})).unwrap();
    assert_eq!(out["hold"]["hint"], "Trou de 3,3 mm", "{out}");
    let out = update_fields(&mut h, &mut m, "poignee", &json!({"lang": "fr", "spacing": 30})).unwrap();
    assert_eq!(out["spacing"]["hint"], "au moins 42 mm pour passer les doigts", "{out}");
    execute(&mut h, &mut m, "poignee", &json!({"lang": "en"})).unwrap();
    let out = update_fields(&mut h, &mut m, "poignee", &json!({})).unwrap();
    assert_eq!(out["lang"]["default"], "en");
}

#[test]
fn contours() {
    let p = |v: Value| poignee::SPEC.check(&v).unwrap();
    // L'arche : une seule boucle fermée.
    let arch = p(json!({})).arch();
    let loops = omicore::outline::loops(&arch, 0.5);
    assert_eq!(loops.len(), 1, "{loops:?}");
    // L'axe en D : le plat à 1,55 mm de l'axe.
    let d = p(json!({"kind": "dial"}));
    assert!((d.flat() - 1.55).abs() < 1e-9);
    assert_eq!(omicore::outline::loops(&d.shaft_hole(), 0.2).len(), 1);
    let k = p(json!({"kind": "knob", "knob_shape": "mushroom"}));
    assert_eq!(omicore::outline::loops(&k.knob_profile(), 0.5).len(), 1);
}
