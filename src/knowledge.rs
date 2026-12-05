//! Structured product knowledge and deterministic selection.
//!
//! Built offline by `scripts/build_knowledge.py` from product-sheet tables.
//! Questions that are really table lookups are answered by code here instead
//! of by text similarity: clamping-length selection, fasteners for a
//! substrate, and products for an application (substrate, membrane, rigid or
//! non-rigid surface). Results become a source for Apertus that states the
//! computed facts with their document and page, so answers stay citable.

use std::{collections::HashMap, path::Path};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::models::RetrievedChunk;

#[derive(Debug, Default, Deserialize)]
pub struct Knowledge {
    #[serde(default)]
    clamping: Vec<ClampRow>,
    #[serde(default)]
    variants: Vec<Variant>,
    #[serde(default)]
    products: HashMap<String, Vec<ProductEntry>>,
}

#[derive(Debug, Deserialize)]
struct ClampRow {
    fastener: String,
    #[serde(default)]
    sleeves: Vec<String>,
    sleeve_length_mm: u32,
    min_mm: u32,
    max_mm: u32,
    #[serde(default)]
    material_no: Option<String>,
    source: String,
    page: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct Variant {
    code: String,
    material_no: String,
    #[serde(default)]
    length_mm: Option<u32>,
    #[serde(default)]
    source: String,
    #[serde(default)]
    page: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct ProductEntry {
    description: String,
    #[serde(default)]
    substrates: Vec<String>,
    #[serde(default)]
    membranes: Vec<String>,
    source: String,
    page: Option<u32>,
    #[serde(default)]
    listed_in: String,
}

/// Concepts named in a question, from a controlled multilingual vocabulary.
#[derive(Debug, Default, PartialEq)]
struct Concepts {
    substrates: Vec<&'static str>,
    membranes: Vec<&'static str>,
    kinds: Vec<&'static str>,
}

impl Knowledge {
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Clamping rows, variants and products, for the pipeline trace.
    pub fn stats(&self) -> (usize, usize, usize) {
        (
            self.clamping.len(),
            self.variants.len(),
            self.products.len(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.clamping.is_empty() && self.products.is_empty()
    }

    /// Computed facts for the question, as sources ahead of retrieval.
    pub fn facts(&self, question: &str) -> Vec<RetrievedChunk> {
        let lower = question.to_lowercase();
        let concepts = concepts(&lower);
        let mut facts = Vec::new();
        if let Some(fact) = self.variant_check(question) {
            facts.push(fact);
        }
        if let Some(fact) = self.clamping_selection(&lower) {
            facts.push(fact);
        }
        if facts.is_empty() {
            if let Some(fact) = self.application_selection(&lower, &concepts) {
                facts.push(fact);
            }
        }
        facts
    }

    fn clamping_selection(&self, lower: &str) -> Option<RetrievedChunk> {
        let asks_build_up = [
            "aufbau",
            "build-up",
            "buildup",
            "klemml",
            "clamping",
            "dämmdicke",
            "dämmstärke",
            "dämmung",
            "insulation",
            "isolant",
            "isolation",
            "insulation thickness",
            "épaisseur",
            "spessore",
            "thickness",
        ]
        .iter()
        .any(|k| lower.contains(k));
        let target = millimetres(lower)?;
        if !asks_build_up {
            return None;
        }
        // Families named in the question ("TIA", "ASTL50"); otherwise all.
        // Families are named by their letter prefix in questions ("TIA").
        let families: Vec<String> = self
            .clamping
            .iter()
            .map(|row| family_prefix(&row.fastener))
            .filter(|prefix| contains_word(lower, prefix))
            .collect();
        let mut fits: Vec<&ClampRow> = self
            .clamping
            .iter()
            .filter(|row| row.min_mm <= target && target <= row.max_mm)
            .filter(|row| families.is_empty() || families.contains(&family_prefix(&row.fastener)))
            .collect();
        if fits.is_empty() {
            return None;
        }
        // The table admits several combinations; SFS documents no rule for
        // choosing between them, so all are listed rather than one invented.
        fits.sort_by_key(|row| (fastener_length(&row.fastener), row.sleeve_length_mm));
        let best = fits[0];
        // Grouped by fastener so every option stays visible with its
        // material number; the table admits several and ranks none.
        let mut text = format!(
            "SFS product data (computed from the clamping-length table, {} page {}): combinations whose clamping length covers {target} mm, by fastener:",
            short_source(&best.source),
            best.page.unwrap_or_default()
        );
        let mut fasteners: Vec<&str> = Vec::new();
        for row in &fits {
            if !fasteners.contains(&row.fastener.as_str()) {
                fasteners.push(&row.fastener);
            }
        }
        for fastener in fasteners.iter().take(6) {
            let material = fits
                .iter()
                .find(|row| row.fastener == *fastener)
                .and_then(|row| row.material_no.clone())
                .or_else(|| self.material_no(fastener))
                .map(|m| format!(" (material no. {m})"))
                .unwrap_or_default();
            let options: Vec<String> = fits
                .iter()
                .filter(|row| row.fastener == *fastener)
                .map(|row| {
                    let sleeves = if row.sleeves.len() == 1 && row.sleeves[0] == row.fastener {
                        "pre-assembled sleeve".to_string()
                    } else {
                        format!("sleeve {}", row.sleeves.join(" or "))
                    };
                    format!(
                        "{sleeves} {} mm -> clamping length {}-{} mm",
                        row.sleeve_length_mm, row.min_mm, row.max_mm
                    )
                })
                .collect();
            text.push_str(&format!("\n- {fastener}{material}: {}", options.join("; ")));
        }
        text.push_str("\nEvery listed combination is valid for this build-up; the table does not rank them, so list them all.");
        Some(fact_chunk("clamping", text, &best.source, best.page))
    }

    fn application_selection(&self, lower: &str, concepts: &Concepts) -> Option<RetrievedChunk> {
        let lists = [
            "alle", "all ", "list", "liste", "welche", "which", "what", "quel", "quale", "suche",
            "find", "sollte", "should", "can i", "kann ich",
        ]
        .iter()
        .any(|k| lower.contains(k));
        let conditions = concepts.substrates.len() + concepts.membranes.len();
        if !lists || conditions == 0 || concepts.kinds.is_empty() {
            return None;
        }
        let mut matched: Vec<(&String, &ProductEntry)> = Vec::new();
        for (code, entries) in &self.products {
            let Some(entry) = entries.iter().find(|entry| {
                kind_matches(&entry.description, &concepts.kinds)
                    && concepts
                        .substrates
                        .iter()
                        .all(|s| entry.substrates.iter().any(|e| e == s))
                    && concepts
                        .membranes
                        .iter()
                        .all(|m| entry.membranes.iter().any(|e| e == m))
            }) else {
                continue;
            };
            matched.push((code, entry));
        }
        // Membrane questions: follow "in combination with sleeve X" to the
        // products documented with X for the asked substrate.
        if !concepts.membranes.is_empty() {
            let mut companions = Vec::new();
            for (code, entry) in self
                .products
                .iter()
                .flat_map(|(c, es)| es.iter().map(move |e| (c, e)))
            {
                if !concepts
                    .membranes
                    .iter()
                    .all(|m| entry.membranes.iter().any(|e| e == m))
                {
                    continue;
                }
                for partner in referenced_codes(&entry.description) {
                    let partner_sheet = partner.replace(',', ".");
                    for (other, entries) in &self.products {
                        if let Some(e) = entries.iter().find(|e| {
                            e.listed_in.eq_ignore_ascii_case(&partner_sheet)
                                && concepts
                                    .substrates
                                    .iter()
                                    .all(|s| e.substrates.iter().any(|x| x == s))
                                && kind_matches(&e.description, &["fastener"])
                        }) {
                            companions.push((other, e, partner.clone(), code));
                        }
                    }
                }
            }
            if !companions.is_empty() {
                let substrate = concepts
                    .substrates
                    .iter()
                    .map(|s| s.replace('_', " "))
                    .collect::<Vec<_>>()
                    .join(", ");
                let membrane = concepts.membranes.join("/").to_uppercase();
                let (_, first, partner, via) = &companions[0];
                let mut text = format!(
                    "SFS product data (computed from product-sheet tables): fastening {membrane} membranes to {substrate}."
                );
                // The plate documented for this membrane, its membrane version,
                // the sleeve it is combined with, and that sleeve's fasteners.
                if let Some(plate) = self.products.get(via.as_str()).and_then(|entries| {
                    entries.iter().find(|e| {
                        e.description
                            .to_lowercase()
                            .contains("in combination with sleeve")
                    })
                }) {
                    text.push_str(&format!(
                        "\nStress plate: {via} - {} ({} page {}).",
                        plate.description,
                        short_source(&plate.source),
                        plate.page.unwrap_or_default()
                    ));
                }
                for variant in self.variants.iter().filter(|v| {
                    v.code.starts_with(via.as_str())
                        && concepts
                            .membranes
                            .iter()
                            .any(|m| v.code.to_lowercase().ends_with(&format!("-{m}")))
                }) {
                    text.push_str(&format!(
                        "\nVersion for {membrane} membranes: {}, material no. {}.",
                        variant.code, variant.material_no
                    ));
                }
                text.push_str(&format!(
                    "\nSleeve: {partner} (the stress plate is documented in combination with this sleeve)."
                ));
                text.push_str(&format!(
                    "\nFasteners for {substrate} documented for sleeve {partner} ({} page {}):",
                    short_source(&first.source),
                    first.page.unwrap_or_default()
                ));
                let mut seen = Vec::new();
                for (other, entry, _, _) in &companions {
                    if seen.contains(other) {
                        continue;
                    }
                    seen.push(*other);
                    text.push_str(&format!("\n- {other}: {}", entry.description));
                }
                text.push_str(
                    "\nThis is the documented answer: name the plate, sleeve and fasteners.",
                );
                return Some(fact_chunk("application", text, &first.source, first.page));
            }
        }
        if matched.is_empty() || matched.len() > 15 {
            return None;
        }
        matched.sort_by(|a, b| a.0.cmp(b.0));
        let mut text = format!(
            "SFS product data (computed from product-sheet tables): products documented for {}:",
            describe_concepts(concepts)
        );
        for (code, entry) in &matched {
            let material = self
                .material_no(code)
                .map(|m| format!(" Material no. {m}."))
                .unwrap_or_default();
            text.push_str(&format!(
                "\n- {code}: {}{material} ({} page {})",
                entry.description,
                short_source(&entry.source),
                entry.page.unwrap_or_default()
            ));
        }
        text.push_str("\nProducts documented only for other substrates or surfaces are excluded.");
        let first = matched[0].1;
        Some(fact_chunk("application", text, &first.source, first.page))
    }

    /// A product code with a length ("BS-6,1×320"): confirms the variant with
    /// its material number, or states that the product sheet lists no such
    /// length and which lengths exist, instead of letting a false premise stand.
    fn variant_check(&self, question: &str) -> Option<RetrievedChunk> {
        for word in question.split_whitespace() {
            let asked = normalize_variant(word.trim_matches(|c: char| !c.is_alphanumeric()));
            let Some((base, length)) = asked.split_once('×') else {
                continue;
            };
            if base.len() < 3 || length.is_empty() || !length.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let family: Vec<&Variant> = self
                .variants
                .iter()
                .filter(|v| normalize_variant(&v.code).starts_with(&format!("{base}×")))
                .collect();
            let Some(first) = family.first() else {
                continue;
            };
            if let Some(found) = family.iter().find(|v| normalize_variant(&v.code) == asked) {
                let text = format!(
                    "SFS product data (product range table, {} page {}): {} exists, material no. {}.",
                    short_source(&found.source),
                    found.page.unwrap_or_default(),
                    found.code,
                    found.material_no
                );
                return Some(fact_chunk("variant", text, &found.source, found.page));
            }
            let mut lengths: Vec<u32> = family.iter().filter_map(|v| v.length_mm).collect();
            lengths.sort_unstable();
            lengths.dedup();
            let listed: Vec<String> = family
                .iter()
                .map(|v| format!("{} (material no. {})", v.code, v.material_no))
                .collect();
            let text = format!(
                "SFS product data (product range table, {} page {}): {word} is not a documented variant; the product range lists no {length} mm length. Documented lengths: {} mm ({}). Do not give a material number for {word}; name the nearest documented lengths instead.",
                short_source(&first.source),
                first.page.unwrap_or_default(),
                lengths
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
                listed.join(", "),
                word = word.trim_matches(|c: char| !c.is_alphanumeric()),
            );
            return Some(fact_chunk("variant", text, &first.source, first.page));
        }
        None
    }

    fn material_no(&self, code: &str) -> Option<String> {
        self.variants
            .iter()
            .find(|variant| variant.code == code)
            .map(|variant| variant.material_no.clone())
    }
}

/// "BS-6.1x320" / "bs-6,1×320" → "bs-6,1×320".
fn normalize_variant(code: &str) -> String {
    let lower = code.to_lowercase().replace('.', ",");
    let chars: Vec<char> = lower.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let digit_before = i > 0 && chars[i - 1].is_ascii_digit();
            let digit_after = chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
            if *c == 'x' && digit_before && digit_after {
                '×'
            } else {
                *c
            }
        })
        .collect()
}

fn fact_chunk(kind: &str, text: String, source: &str, page: Option<u32>) -> RetrievedChunk {
    RetrievedChunk {
        id: format!("kb:{kind}"),
        text,
        source: source.to_string(),
        location: page.map(|p| format!("Page {p}")).unwrap_or_default(),
        language: "en".to_string(),
        title: "SFS product data".to_string(),
        score: 1.0,
        table_blocks: Vec::new(),
    }
}

fn concepts(lower: &str) -> Concepts {
    let has = |terms: &[&str]| terms.iter().any(|t| lower.contains(t));
    let mut c = Concepts::default();
    let aerated = has(&[
        "porenbeton",
        "gasbeton",
        "aerated",
        "cellulaire",
        "cellulare",
        "ytong",
    ]);
    let lightweight = has(&["bims", "leichtbeton", "lightweight", "pumice"]);
    if aerated {
        c.substrates.push("aerated_concrete");
    }
    if lightweight {
        c.substrates.push("lightweight_concrete");
    }
    if !aerated && !lightweight && has(&["beton", "concrete", "béton", "calcestruzzo"]) {
        c.substrates.push("structural_concrete");
    }
    if has(&["stahl", "steel", "acier", "acciaio", "trapezblech"]) {
        c.substrates.push("steel");
    }
    if has(&["holz", "timber", "wood", "bois", "legno"]) {
        c.substrates.push("timber");
    }
    if has(&[
        "hart",
        "hard ",
        "hard-",
        "rigid",
        "starr",
        "rigide",
        "aquapanel",
        "hardboard",
        "gipsfaser",
        "fermacell",
        "densdeck",
    ]) && !has(&["non-rigid", "weich"])
    {
        c.substrates.push("rigid_surface");
    }
    if has(&["non-rigid", "weich", "soft"]) {
        c.substrates.push("non_rigid_surface");
    }
    for (terms, concept) in [
        (&["tpo", "fpo"][..], "tpo"),
        (&["pvc"][..], "pvc"),
        (&["epdm"][..], "epdm"),
    ] {
        if has(terms) {
            c.membranes.push(concept);
        }
    }
    if has(&[
        "lastverteilteller",
        "teller",
        "stress plate",
        "plate",
        "plaque",
        "piastra",
        "rondelle",
    ]) {
        c.kinds.push("stress plate");
    }
    if has(&["tülle", "sleeve", "douille", "boccola"]) {
        c.kinds.push("sleeve");
    }
    if has(&[
        "befestiger",
        "schraube",
        "screw",
        "fastener",
        "anker",
        "anchor",
        "vis ",
        "viti",
        "dübel",
    ]) {
        c.kinds.push("fastener");
    }
    c
}

/// The product's own kind, read from the first sentence of its description
/// ("Carbon steel impact anchor ... To be combined with stress plates." is a
/// fastener, not a stress plate).
fn kind_of(description: &str) -> &'static str {
    let first = description
        .to_lowercase()
        .split(". ")
        .next()
        .unwrap_or_default()
        .to_string();
    let position = |terms: &[&str]| terms.iter().filter_map(|t| first.find(t)).min();
    let candidates = [
        ("fastener", position(&["fastener", "anchor", "screw"])),
        ("stress plate", position(&["stress plate"])),
        ("sleeve", position(&["sleeve"])),
    ];
    candidates
        .iter()
        .filter_map(|(kind, at)| at.map(|at| (at, *kind)))
        .min()
        .map(|(_, kind)| kind)
        .unwrap_or("other")
}

fn kind_matches(description: &str, kinds: &[&str]) -> bool {
    kinds.contains(&kind_of(description))
}

fn describe_concepts(c: &Concepts) -> String {
    let mut parts: Vec<String> = c.kinds.iter().map(|k| format!("{k}s")).collect();
    parts.extend(c.substrates.iter().map(|s| s.replace('_', " ")));
    parts.extend(
        c.membranes
            .iter()
            .map(|m| format!("{} membranes", m.to_uppercase())),
    );
    parts.join(", ")
}

/// Codes after "with sleeve", "with fastener(s)" in a description.
fn referenced_codes(description: &str) -> Vec<String> {
    let mut out = Vec::new();
    for marker in ["with sleeve ", "with sleeves "] {
        if let Some(index) = description.find(marker) {
            let code: String = description[index + marker.len()..]
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '.')
                .collect();
            if !code.is_empty() {
                out.push(code.trim_end_matches(',').to_string());
            }
        }
    }
    out
}

fn short_source(source: &str) -> &str {
    source.rsplit('/').next().unwrap_or(source)
}

/// "TIA-T25-6,3×90" → "tia"; "ASTL50/70-90" → "astl".
fn family_prefix(code: &str) -> String {
    code.chars()
        .take_while(char::is_ascii_alphabetic)
        .collect::<String>()
        .to_lowercase()
}

fn fastener_length(code: &str) -> u32 {
    code.split('×')
        .nth(1)
        .and_then(|rest| {
            rest.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .ok()
        })
        .unwrap_or(0)
}

/// First "<number> mm" in the text.
fn millimetres(lower: &str) -> Option<u32> {
    let words: Vec<&str> = lower.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        let number: String = word.chars().take_while(char::is_ascii_digit).collect();
        if number.is_empty() {
            continue;
        }
        let rest = &word[number.len()..];
        if rest.starts_with("mm") || words.get(i + 1).is_some_and(|next| next.starts_with("mm")) {
            return number.parse().ok();
        }
    }
    None
}

fn contains_word(text: &str, word: &str) -> bool {
    !word.is_empty()
        && text.match_indices(word).any(|(start, _)| {
            let before = text[..start].chars().next_back();
            !before.is_some_and(char::is_alphanumeric)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb() -> Knowledge {
        serde_json::from_value(serde_json::json!({
            "clamping": [
                {"fastener": "TIA-T25-6,3×70", "sleeves": ["RP50n", "RP75n"], "sleeve_length_mm": 210, "min_mm": 220, "max_mm": 235, "source": "PS/TIA.pdf", "page": 2},
                {"fastener": "TIA-T25-6,3×90", "sleeves": ["RP50n", "RP75n"], "sleeve_length_mm": 210, "min_mm": 220, "max_mm": 255, "source": "PS/TIA.pdf", "page": 2},
                {"fastener": "TIA-T25-6,3×120", "sleeves": ["RP50n", "RP75n"], "sleeve_length_mm": 210, "min_mm": 220, "max_mm": 285, "source": "PS/TIA.pdf", "page": 2},
                {"fastener": "TIA-T25-6,3×70", "sleeves": ["RP50n", "RP75n"], "sleeve_length_mm": 240, "min_mm": 250, "max_mm": 265, "source": "PS/TIA.pdf", "page": 2},
                {"fastener": "ASTL50/160-250", "sleeves": ["ASTL50/160-250"], "sleeve_length_mm": 150, "min_mm": 160, "max_mm": 250, "source": "PS/ASTL.pdf", "page": 2}
            ],
            "variants": [
                {"code": "TIA-T25-6,3×90", "material_no": "1748379"},
                {"code": "FI-P-16,0-TPO", "material_no": "1326162"},
                {"code": "BS-6,1×280", "material_no": "2156412", "length_mm": 280, "source": "PS/BS.pdf", "page": 2},
                {"code": "BS-6,1×300", "material_no": "2156413", "length_mm": 300, "source": "PS/BS.pdf", "page": 2}
            ],
            "products": {
                "DT-4,8": [{"description": "Carbon steel impact anchor for structural concrete substrates. To be combined with sleeves or stress plates.", "substrates": ["structural_concrete"], "membranes": [], "source": "PS/x.pdf", "page": 3, "listed_in": "FI-R-20n"}],
                "LBS-8,0": [{"description": "Self-threading fastener for aerated concrete substrates.", "substrates": ["aerated_concrete"], "membranes": [], "source": "PS/y.pdf", "page": 3, "listed_in": "R50-LN"}],
                "IF/IG-C-82×40": [{"description": "Convex, 82×40 mm metal stress plate for use on rigid surfaces.", "substrates": ["rigid_surface"], "membranes": [], "source": "PS/z.pdf", "page": 2, "listed_in": "DT-4.8"}],
                "IRD-82×40": [{"description": "82×40 mm metal stress plate for use on non-rigid surfaces.", "substrates": ["non_rigid_surface"], "membranes": [], "source": "PS/z.pdf", "page": 2, "listed_in": "DT-4.8"}],
                "FI-P-16,0": [{"description": "Ø 80 mm metal stress plate for TPO/FPO membranes in combination with sleeve FI-R-20n. For isoweld.", "substrates": [], "membranes": ["tpo"], "source": "PS/w.pdf", "page": 4, "listed_in": "FI-R-20n"}]
            }
        }))
        .unwrap()
    }

    #[test]
    fn lists_every_valid_clamping_combination() {
        let facts =
            kb().facts("Welche TIA und Tüllenlänge brauche ich für 250 mm Aufbau auf Beton?");
        assert_eq!(facts.len(), 1);
        let text = &facts[0].text;
        assert!(text.contains("TIA-T25-6,3×90 (material no. 1748379): sleeve RP50n or RP75n 210 mm -> clamping length 220-255 mm"), "{text}");
        assert!(
            text.contains("sleeve RP50n or RP75n 240 mm -> clamping length 250-265 mm"),
            "{text}"
        );
        assert!(!text.contains("clamping length 220-235"), "{text}");
        assert!(!text.contains("ASTL"), "asked for TIA: {text}");
        let any = kb().facts("Which sleeve for 250 mm build-up on concrete?");
        assert!(any[0].text.contains("ASTL50/160-250"), "{}", any[0].text);
    }

    #[test]
    fn lists_fasteners_for_the_exact_substrate() {
        let facts = kb().facts("Suche mir alle Befestiger für den Flachdach für Beton?");
        let text = &facts[0].text;
        assert!(
            text.contains("DT-4,8") && !text.contains("LBS-8,0"),
            "{text}"
        );
    }

    #[test]
    fn picks_rigid_surface_plates_only() {
        let facts = kb().facts("Welchen Lastverteilteller sollte ich auf harten Untergründen wie einem Aquapanel einsetzen?");
        let text = &facts[0].text;
        assert!(
            text.contains("IF/IG-C-82×40") && !text.contains("IRD-82×40"),
            "{text}"
        );
    }

    #[test]
    fn follows_membrane_plate_to_its_sleeve_fasteners() {
        let facts =
            kb().facts("Which screws and sleeve can I use to fix a TPO membrane to concrete?");
        let text = &facts[0].text;
        assert!(
            text.contains("DT-4,8") && text.contains("FI-R-20n") && text.contains("FI-P-16,0"),
            "{text}"
        );
    }

    #[test]
    fn rejects_undocumented_variants_and_confirms_documented_ones() {
        let missing = kb().facts("Bitte die Materialnummer für die BS-6,1×320.");
        assert!(
            missing[0]
                .text
                .contains("BS-6,1×320 is not a documented variant"),
            "{}",
            missing[0].text
        );
        assert!(
            missing[0].text.contains("280, 300 mm"),
            "{}",
            missing[0].text
        );
        let found = kb().facts("Material number of BS-6.1x300?");
        assert!(
            found[0]
                .text
                .contains("BS-6,1×300 exists, material no. 2156413"),
            "{}",
            found[0].text
        );
    }

    #[test]
    fn ignores_ordinary_questions() {
        assert!(kb().facts("Was ist das isoweld Magnetset?").is_empty());
        assert!(
            kb().facts("Bis zu welcher Länge gibt es die BS-6,1?")
                .is_empty()
        );
    }
}
