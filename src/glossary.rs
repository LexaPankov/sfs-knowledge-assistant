//! Flat-roof fastening terms across the corpus languages.
//!
//! Product sheets are mostly English, the catalogue German, questions arrive in
//! DE/EN/FR/IT. Adding the equivalents of a question's technical terms lets the
//! lexical index match "Drehzahl … Holz" against "rpm … timber".

/// (term as it appears in questions, equivalents to add). Keys are matched as
/// lower-case word prefixes, so German compounds ("Betondecke") match too.
const TERMS: &[(&str, &str)] = &[
    // German
    ("drehzahl", "rpm speed"),
    ("holz", "timber wood"),
    ("beton", "concrete"),
    ("porenbeton", "aerated concrete"),
    ("stahl", "steel"),
    ("edelstahl", "stainless steel"),
    ("trapezblech", "trapezoidal steel deck"),
    ("tülle", "sleeve"),
    ("tüllen", "sleeve"),
    ("lastverteilteller", "stress plate"),
    ("teller", "plate"),
    ("schraube", "screw fastener"),
    ("befestiger", "fastener"),
    ("vorbohr", "pre-drilling predrill"),
    ("dämmung", "insulation"),
    ("wärmedämm", "insulation"),
    ("dachbahn", "membrane"),
    ("abdichtung", "membrane waterproofing"),
    ("länge", "length"),
    ("materialnummer", "material no"),
    ("artikelnummer", "material no article"),
    ("verpackung", "packaging unit"),
    ("gerät", "tool screwdriver"),
    ("setzgerät", "setting tool"),
    ("schrauber", "screwdriver"),
    ("aufbau", "build-up thickness"),
    ("flachdach", "flat roof"),
    ("auszug", "pull-out"),
    ("windsog", "wind uplift"),
    ("schweiß", "welding"),
    ("schweiss", "welding"),
    ("induktion", "induction"),
    ("flamme", "flame torch"),
    ("lackiert", "coated painted colour"),
    ("farbe", "colour coated"),
    ("unterschied", "difference"),
    ("hartfaser", "hardboard"),
    ("deckplatte", "cover board"),
    // French
    ("vis", "screw fastener"),
    ("béton", "concrete Beton"),
    ("bois", "timber Holz"),
    ("acier", "steel Stahl"),
    ("douille", "sleeve Tülle"),
    ("plaquette", "stress plate"),
    ("arrachement", "pull-out"),
    ("isolant", "insulation"),
    ("isolation", "insulation"),
    ("longueur", "length"),
    ("perçage", "pre-drilling"),
    // Italian
    ("calcestruzzo", "concrete Beton"),
    ("legno", "timber Holz"),
    ("acciaio", "steel Stahl"),
    ("vite", "screw fastener"),
    ("boccola", "sleeve Tülle"),
    ("piastra", "stress plate"),
    ("estrazione", "pull-out"),
    ("lunghezza", "length"),
    ("isolante", "insulation"),
    // English, for the German catalogue
    ("concrete", "Beton"),
    ("sleeve", "Tülle"),
    ("stress plate", "Lastverteilteller"),
    ("timber", "Holz"),
    ("insulation", "Dämmung"),
    ("membrane", "Dachbahn"),
    ("pull-out", "Auszugswert"),
];

/// Equivalent terms for the technical words in `question`, deduplicated.
pub fn expansions(question: &str) -> Vec<&'static str> {
    let lower = question.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|w| !w.is_empty())
        .collect();
    let mut out: Vec<&'static str> = Vec::new();
    for (term, equivalents) in TERMS {
        let hit = if term.contains(' ') {
            lower.contains(term)
        } else if term.chars().count() <= 4 {
            words.iter().any(|w| w == term)
        } else {
            words.iter().any(|w| w.starts_with(term))
        };
        if hit && !out.contains(equivalents) {
            out.push(equivalents);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::expansions;

    #[test]
    fn expands_german_compounds_and_short_words_exactly() {
        let terms =
            expansions("Welche Drehzahl empfiehlt SFS für die BS-6,1 in Holz auf Betondecken?");
        assert!(terms.contains(&"rpm speed"));
        assert!(terms.contains(&"timber wood"));
        assert!(terms.contains(&"concrete"));
        assert!(expansions("Revisione delle visite").is_empty());
        assert!(expansions("Quelle vis pour le bois ?").contains(&"screw fastener"));
    }
}
