//! User-facing system messages in the languages of the SFS question set.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
    Fr,
    It,
}

#[derive(Clone, Copy, Debug)]
pub enum Message {
    EmptyQuestion,
    QuestionTooLong,
    NoSources,
    MissingCitations,
    UnknownSource,
    VerifierWarning,
    InternalError,
}

/// Resolves the reply language: an explicit request wins, otherwise the
/// question's language is guessed from common function words.
pub fn reply_language(requested: &str, question: &str) -> Lang {
    match requested.trim().to_ascii_lowercase().as_str() {
        "en" => return Lang::En,
        "de" => return Lang::De,
        "fr" => return Lang::Fr,
        "it" => return Lang::It,
        _ => {}
    }
    detect_language(question)
}

pub fn detect_language(text: &str) -> Lang {
    const DE: &[&str] = &[
        "der", "die", "das", "und", "ist", "ich", "mit", "für", "welche", "welcher", "welchen",
        "was", "wie", "muss", "gibt", "bei", "auf", "sind", "ein", "eine", "auch", "nicht", "kann",
        "zum", "den", "dem", "mir", "unsere", "kostet", "wieviel", "passt", "brauche", "suche",
        "bitte",
    ];
    const FR: &[&str] = &[
        "le", "la", "les", "des", "est", "une", "pour", "avec", "quel", "quelle", "quelles",
        "quels", "sur", "dans", "je", "peut", "faut", "du", "et", "pas",
    ];
    const IT: &[&str] = &[
        "il", "lo", "gli", "della", "delle", "qual", "quale", "quali", "è", "con", "per", "su",
        "posso", "sono", "una", "di", "che", "valore", "non",
    ];
    const EN: &[&str] = &[
        "the", "is", "what", "which", "how", "can", "for", "with", "does", "do", "are", "and",
        "to", "of", "where", "i", "my",
    ];
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'' && c != 'è')
        .flat_map(|word| word.split('\''))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    let score = |list: &[&str]| words.iter().filter(|w| list.contains(&w.as_str())).count();
    let mut best = (Lang::En, score(EN));
    for (lang, list) in [(Lang::De, DE), (Lang::Fr, FR), (Lang::It, IT)] {
        let value = score(list);
        if value > best.1 {
            best = (lang, value);
        }
    }
    if best.1 == 0 && text.chars().any(|c| matches!(c, 'ä' | 'ö' | 'ü' | 'ß')) {
        return Lang::De;
    }
    best.0
}

pub fn text(lang: Lang, message: Message) -> &'static str {
    use Lang::*;
    use Message::*;
    match (message, lang) {
        (EmptyQuestion, En) => "Please enter a question.",
        (EmptyQuestion, De) => "Bitte geben Sie eine Frage ein.",
        (EmptyQuestion, Fr) => "Veuillez saisir une question.",
        (EmptyQuestion, It) => "Inserisci una domanda.",
        (QuestionTooLong, En) => "The question is too long (maximum 1200 characters).",
        (QuestionTooLong, De) => "Die Frage ist zu lang (maximal 1200 Zeichen).",
        (QuestionTooLong, Fr) => "La question est trop longue (1200 caractères au maximum).",
        (QuestionTooLong, It) => "La domanda è troppo lunga (massimo 1200 caratteri).",
        (NoSources, En) => {
            "The indexed SFS documentation contains no supporting information. Please specify the product name, material or application."
        }
        (NoSources, De) => {
            "In der indexierten SFS-Dokumentation wurden keine belegenden Informationen gefunden. Bitte nennen Sie Produktbezeichnung, Material oder Anwendung."
        }
        (NoSources, Fr) => {
            "La documentation SFS indexée ne contient aucune information à l'appui. Veuillez préciser le produit, le matériau ou l'application."
        }
        (NoSources, It) => {
            "La documentazione SFS indicizzata non contiene informazioni a supporto. Specifica il prodotto, il materiale o l'applicazione."
        }
        (MissingCitations, En) => {
            "The generated answer did not contain verifiable references to the retrieved sources, so it was withheld. Please check the documents manually."
        }
        (MissingCitations, De) => {
            "Die erzeugte Antwort enthielt keine überprüfbaren Verweise auf die gefundenen Quellen und wurde daher zurückgehalten. Bitte prüfen Sie die Dokumente manuell."
        }
        (MissingCitations, Fr) => {
            "La réponse générée ne contenait aucune référence vérifiable aux sources trouvées ; elle a donc été retenue. Veuillez vérifier les documents manuellement."
        }
        (MissingCitations, It) => {
            "La risposta generata non conteneva riferimenti verificabili alle fonti trovate ed è stata trattenuta. Verifica manualmente i documenti."
        }
        (UnknownSource, En) => {
            "The generated answer cited a source that was not retrieved, so it was withheld. Please check the documents manually."
        }
        (UnknownSource, De) => {
            "Die erzeugte Antwort verwies auf eine nicht gefundene Quelle und wurde daher zurückgehalten. Bitte prüfen Sie die Dokumente manuell."
        }
        (UnknownSource, Fr) => {
            "La réponse générée citait une source non retrouvée ; elle a donc été retenue. Veuillez vérifier les documents manuellement."
        }
        (UnknownSource, It) => {
            "La risposta generata citava una fonte non trovata ed è stata trattenuta. Verifica manualmente i documenti."
        }
        (VerifierWarning, En) => {
            "Not fully confirmed: the automatic evidence check could not confirm every statement. Please verify against the cited sources before use."
        }
        (VerifierWarning, De) => {
            "Nicht vollständig bestätigt: Die automatische Quellenprüfung konnte nicht jede Aussage bestätigen. Bitte vor Verwendung mit den zitierten Quellen abgleichen."
        }
        (VerifierWarning, Fr) => {
            "Non entièrement confirmé : la vérification automatique n'a pas pu confirmer chaque affirmation. Veuillez vérifier avec les sources citées avant utilisation."
        }
        (VerifierWarning, It) => {
            "Non del tutto confermato: il controllo automatico non ha potuto confermare ogni affermazione. Verifica con le fonti citate prima dell'uso."
        }
        (InternalError, En) => {
            "The request could not be processed. Check the API settings and the index."
        }
        (InternalError, De) => {
            "Die Anfrage konnte nicht verarbeitet werden. Prüfen Sie die API-Einstellungen und den Index."
        }
        (InternalError, Fr) => {
            "La demande n'a pas pu être traitée. Vérifiez les paramètres de l'API et l'index."
        }
        (InternalError, It) => {
            "La richiesta non è stata elaborata. Controlla le impostazioni dell'API e l'indice."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Lang, detect_language, reply_language};

    #[test]
    fn detects_practice_set_languages() {
        assert_eq!(
            detect_language("Bis zu welcher Länge gibt es die BS-6,1?"),
            Lang::De
        );
        assert_eq!(
            detect_language("Where can I download the current price list?"),
            Lang::En
        );
        assert_eq!(
            detect_language("Qual è il valore di estrazione della BS-6,1 su calcestruzzo?"),
            Lang::It
        );
        assert_eq!(
            detect_language("Quelle vis faut-il pour une membrane sur le béton ?"),
            Lang::Fr
        );
        assert_eq!(
            detect_language("Passt die Tülle auf unsere Schraube?"),
            Lang::De
        );
    }

    #[test]
    fn explicit_language_wins() {
        assert_eq!(reply_language("fr", "What is isofast?"), Lang::Fr);
        assert_eq!(reply_language("auto", "Was ist isofast?"), Lang::De);
    }

    #[test]
    fn short_mixed_questions_keep_their_language() {
        assert_eq!(detect_language("Was kostet Panel A?"), Lang::De);
        assert_eq!(detect_language("Compare Board A and Board B."), Lang::En);
    }
}
