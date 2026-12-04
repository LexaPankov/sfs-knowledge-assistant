//! Answers that never depend on retrieval: prices and project-specific design
//! calculations are not in the technical documentation, so they are answered
//! at once, in the question's language, without a model call.

use crate::{messages::Lang, models::AnswerStatus};

pub struct Routed {
    pub status: AnswerStatus,
    pub answer: &'static str,
}

pub fn route(question: &str, lang: Lang) -> Option<Routed> {
    let lower = question.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |prefixes: &[&str]| {
        words
            .iter()
            .any(|w| prefixes.iter().any(|p| w.starts_with(p)))
    };

    let price = has(&["preis", "kostet", "prezz", "listino", "tarif", "pricing"])
        || words.iter().any(|w| {
            matches!(
                *w,
                "kosten"
                    | "price"
                    | "prices"
                    | "cost"
                    | "costs"
                    | "prix"
                    | "coût"
                    | "cout"
                    | "costa"
                    | "costo"
                    | "costi"
            )
        });
    if price {
        return Some(Routed {
            status: AnswerStatus::NotInDocuments,
            answer: match lang {
                Lang::De => {
                    "Preise und Preislisten sind nicht Teil der technischen SFS-Dokumentation. Aktuelle Preise erhalten Sie über den SFS Webshop oder Ihren SFS-Verkaufskontakt."
                }
                Lang::Fr => {
                    "Les prix et listes de prix ne font pas partie de la documentation technique SFS. Pour les prix actuels, consultez la boutique en ligne SFS ou votre contact commercial SFS."
                }
                Lang::It => {
                    "Prezzi e listini non fanno parte della documentazione tecnica SFS. Per i prezzi attuali consulti il webshop SFS o il suo contatto commerciale SFS."
                }
                Lang::En => {
                    "Prices and price lists are not part of the SFS technical documentation. For current prices, use the SFS webshop or your SFS sales contact."
                }
            },
        });
    }

    // "Does SFS supply insulation boards / membranes?": the documentation
    // covers fastening systems only.
    let supply = has(&[
        "supply", "supplies", "sell", "offer", "liefert", "liefern", "verkauf", "anbiet",
        "fournit", "vend", "fornisce", "vende",
    ]);
    let other_product = has(&[
        "insulation",
        "dämmplatt",
        "dämmung",
        "isolant",
        "isolation",
        "isolante",
        "membran",
        "dachbahn",
        "bitumen",
        "abdichtungsbahn",
    ]);
    let fastening = has(&[
        "fasten", "befestig", "screw", "schraub", "sleeve", "tülle", "plate", "teller",
    ]);
    if supply && other_product && !fastening {
        return Some(Routed {
            status: AnswerStatus::OutOfScope,
            answer: match lang {
                Lang::De => {
                    "Das liegt ausserhalb der SFS-Dokumentation: Sie umfasst Befestiger, Tüllen, Lastverteilteller und Setzwerkzeuge für das Flachdach, keine Dämmplatten oder Dachbahnen. Für andere Produkte wenden Sie sich bitte an den SFS-Vertrieb."
                }
                Lang::Fr => {
                    "Cela sort du cadre de la documentation SFS : elle couvre les fixations, douilles, plaquettes et outils de pose pour toitures plates, pas les panneaux isolants ni les membranes. Pour d'autres produits, contactez le service commercial SFS."
                }
                Lang::It => {
                    "Questo esula dalla documentazione SFS: copre fissaggi, boccole, piastre e attrezzi di posa per tetti piani, non pannelli isolanti né membrane. Per altri prodotti contatti il servizio commerciale SFS."
                }
                Lang::En => {
                    "That is outside the SFS documentation: it covers flat-roof fasteners, sleeves, stress plates and setting tools, not insulation boards or membranes. For other products, please contact SFS sales."
                }
            },
        });
    }

    // "Does the sleeve fit our screw?": a compatibility question about parts
    // it does not name. Ask which ones instead of guessing or abstaining.
    let compatibility = has(&[
        "passt", "passen", "kompatib", "fit", "fits", "compatib", "convien", "adatt", "va bene",
    ]);
    let parts = has(&[
        "tülle",
        "sleeve",
        "douille",
        "boccola",
        "schraube",
        "screw",
        "vis",
        "vite",
        "befestiger",
        "fastener",
        "teller",
        "plate",
        "plaque",
        "piastra",
    ]);
    let names_product = !crate::qdrant::product_codes(question).is_empty()
        || has(&[
            "isofast", "isotak", "isoweld", "tia", "astl", "rp50", "rp75", "fi-r",
        ]);
    if compatibility && parts && !names_product {
        return Some(Routed {
            status: AnswerStatus::NeedsClarification,
            answer: match lang {
                Lang::De => {
                    "Welche Tülle und welche Schraube meinen Sie? Bitte nennen Sie die Produktbezeichnungen (z. B. RP50n, TIA-T25-6,3) mit Länge und den Untergrund. Dann prüfe ich die Kombination anhand der SFS-Produktdatenblätter."
                }
                Lang::Fr => {
                    "De quelle douille et de quelle vis s'agit-il ? Indiquez les références (p. ex. RP50n, TIA-T25-6,3) avec la longueur et le support ; je vérifierai la combinaison dans les fiches produit SFS."
                }
                Lang::It => {
                    "Di quale boccola e di quale vite si tratta? Indichi i codici prodotto (ad es. RP50n, TIA-T25-6,3) con lunghezza e supporto; verificherò la combinazione nelle schede prodotto SFS."
                }
                Lang::En => {
                    "Which sleeve and which screw do you mean? Please give the product codes (e.g. RP50n, TIA-T25-6,3) with length and the substrate, and I will check the combination in the SFS product sheets."
                }
            },
        });
    }

    let wind = has(&["windsog", "windlast", "wind"]) || lower.contains("uplift");
    let design = has(&[
        "berechn",
        "bemess",
        "calcul",
        "design",
        "zone",
        "gebäude",
        "building",
        "höhe",
        "hoch",
        "height",
        "bâtiment",
        "edificio",
        "habe",
    ]);
    if wind && design {
        return Some(Routed {
            status: AnswerStatus::OutOfScope,
            answer: match lang {
                Lang::De => {
                    "Die projektspezifische Windsogbemessung lässt sich nicht aus den Produktdokumenten beantworten. Bitte nutzen Sie den SFS Roof Calculator oder wenden Sie sich an die SFS Anwendungstechnik."
                }
                Lang::Fr => {
                    "Le dimensionnement au vent propre à un projet ne peut pas être déduit des documents produits. Utilisez le SFS Roof Calculator ou contactez le support technique SFS."
                }
                Lang::It => {
                    "Il dimensionamento al vento specifico del progetto non si ricava dai documenti di prodotto. Utilizzi il SFS Roof Calculator o contatti l'assistenza tecnica SFS."
                }
                Lang::En => {
                    "Project-specific wind uplift design cannot be answered from the product documents. Please use the SFS Roof Calculator or contact SFS application engineering."
                }
            },
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::route;
    use crate::{messages::Lang, models::AnswerStatus};

    #[test]
    fn routes_prices_and_wind_design_only() {
        let price = route("Was kostet die BS-6,1×100 pro 100 Stück?", Lang::De).unwrap();
        assert!(matches!(price.status, AnswerStatus::NotInDocuments));
        assert!(route("Where can I download the current price list?", Lang::En).is_some());
        let wind = route(
            "Welche Windsoglast habe ich auf einem 24 m hohen Gebäude in Zone 2?",
            Lang::De,
        )
        .unwrap();
        assert!(matches!(wind.status, AnswerStatus::OutOfScope));
        assert!(
            route(
                "Welche Drehzahl empfiehlt SFS für die BS-6,1 in Holz?",
                Lang::De
            )
            .is_none()
        );
        assert!(route("Is isoweld approved for wind uplift tests?", Lang::En).is_none());
        assert!(route("Viti per la costruzione in legno?", Lang::It).is_none());
        let clarify = route("Passt die Tülle auf unsere Schraube?", Lang::De).unwrap();
        assert!(matches!(clarify.status, AnswerStatus::NeedsClarification));
        assert!(route("Does sleeve RP50n fit TIA-T25-6,3?", Lang::En).is_none());
        assert!(route("Which isotak sleeve fits a 250 mm build-up?", Lang::En).is_none());
        let supply = route("Does SFS supply the insulation boards as well?", Lang::En).unwrap();
        assert!(matches!(supply.status, AnswerStatus::OutOfScope));
        assert!(
            route(
                "Which sleeve fixes insulation boards on concrete?",
                Lang::En
            )
            .is_none()
        );
    }
}
