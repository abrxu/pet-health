use regex::Regex;
use std::sync::LazyLock;

static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:[oa] nome (?:dele|dela|do (?:pet|cão|cachorro|gato|animal)|da (?:gata|cachorra|paciente)) é|se chama|chama-se)\s+(?-i:(\p{Lu}[\p{L}\p{M}'’-]{0,40}(?:[ \t]+\p{Lu}[\p{L}\p{M}'’-]{1,40})?))")
        .expect("valid mention pattern")
});

pub fn suggest(text: &str) -> Option<String> {
    let mut name: Option<String> = None;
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
            "parece ",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
        {
            return None;
        }
        for capture in mentions {
            let candidate = capture.get(1)?.as_str().to_owned();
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
    name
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
}
