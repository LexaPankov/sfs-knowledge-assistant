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
    }
}
