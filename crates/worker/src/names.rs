use regex::Regex;
use std::sync::LazyLock;

static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:[oa] nome (?:dele|dela|do (?:pet|cão|cachorro|gato|animal)|da (?:gata|cachorra|paciente)) é|se chama|chama-se)\s+(?-i:(\p{Lu}[\p{L}\p{M}'’-]{0,40}(?:[ \t]+\p{Lu}[\p{L}\p{M}'’-]{1,40})?))")
        .expect("valid mention pattern")
});

static PET_SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(?:ele|ela|o (?:pet|cão|cachorro|gato|animal)|a (?:gata|cachorra|paciente))\s+$")
        .expect("valid pet subject pattern")
});

pub fn suggest(text: &str) -> Option<String> {
    let mut name: Option<String> = None;
    let mut identified = false;
    for sentence in text.split(['.', '!', '?', '\n', ';']) {
        let lower = sentence.to_lowercase();
        let mut mentions = MENTION.captures_iter(sentence).peekable();
        if mentions.peek().is_none() {
            continue;
        }
        if [
            " ou ",
            " e ",
            "talvez",
            "acho ",
            "não sei",
            "não lembro",
            "não é",
            "não se chama",
            "não chama-se",
            "parece ",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
        {
            return None;
        }
        for capture in mentions {
            let mention = capture.get(0)?;
            let candidate = capture.get(1)?;
            let phrase = sentence[mention.start()..candidate.start()].to_lowercase();
            identified |= phrase.contains(" nome ")
                || PET_SUBJECT.is_match(&sentence[..mention.start()]);
            let candidate = candidate.as_str().to_owned();
            if [
                "sim",
                "não",
                "ele",
                "ela",
                "um",
                "uma",
                "confirmar",
                "desconhecido",
                "desconhecida",
            ]
            .contains(&candidate.to_lowercase().as_str())
                || name
                    .as_ref()
                    .is_some_and(|prior| prior.to_lowercase() != candidate.to_lowercase())
            {
                return None;
            }
            name = Some(candidate);
        }
    }
    name.filter(|_| identified)
}

#[cfg(test)]
mod tests {
    use super::suggest;

    #[test]
    fn suggests_only_unambiguous_explicit_mentions() {
        assert_eq!(
            suggest("O nome dela é Luna. Ela ficou quieta.").as_deref(),
            Some("Luna")
        );
        assert_eq!(
            suggest("Ele se chama Senhor Bigodes.").as_deref(),
            Some("Senhor Bigodes")
        );
        assert_eq!(suggest("O nome dela é Luna ou Nina."), None);
        assert_eq!(suggest("O nome dela é Luna. A outra se chama Nina."), None);
        assert_eq!(suggest("Acho que se chama Luna."), None);
        assert_eq!(suggest("Vamos revisar o atendimento do pet."), None);
    }

    #[test]
    fn ignores_tutor_names_and_negated_pet_names() {
        assert_eq!(suggest("O tutor se chama João."), None);
        assert_eq!(suggest("O tutor dela se chama João."), None);
        assert_eq!(suggest("O pet não se chama Luna."), None);
        assert_eq!(
            suggest("A cachorra se chama Luna.").as_deref(),
            Some("Luna")
        );
    }
}
