use super::super::super::errors::username::UsernameError;
use kernel::ValueObject;

/// A username as it was written (trimmed). Two usernames are the same
/// username when their `key()` matches (D13 b, D33): `==` and `Hash` compare
/// the written form, so neither decides uniqueness or lookup.
///
/// Only Latin letters are allowed (D33): `A`–`Z`, `a`–`z`, the letters of
/// Latin-1 (U+00C0–U+00FF without `×` and `÷`), the digits and `.`, `_` and
/// `-`. A letter may come decomposed (a base letter and its combining
/// accent); it is composed first, and its length counts as one character.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Username(String);

impl ValueObject for Username {}

impl Username {
    pub fn new(value: String) -> Result<Self, UsernameError> {
        let trimmed = value.trim();
        let composed = compose(trimmed);

        if !composed.chars().all(is_allowed) {
            return Err(UsernameError::Invalid);
        }

        let length = composed.chars().count();
        if !(3..=32).contains(&length) {
            return Err(UsernameError::Invalid);
        }

        Ok(Self(trimmed.to_string()))
    }

    pub fn value(&self) -> &String {
        &self.0
    }

    /// Canonical key for uniqueness and lookup (D13 b, D33): the written
    /// value composed, in lowercase, and with «ß» folded into «ss». For the
    /// usernames `new` accepts it equals NFKC_Casefold, with std only.
    /// `value` keeps the username as it was written.
    pub fn key(&self) -> String {
        compose(&self.0).to_lowercase().replace('ß', "ss")
    }

    /// The key a lookup by `raw` compares: the `key()` of the username, or,
    /// if `raw` is not a valid username (it names no account), the trimmed
    /// text in lowercase. Two ways of writing the same username share it.
    pub fn lookup_key(raw: &str) -> String {
        match Self::new(raw.to_string()) {
            Ok(username) => username.key(),
            Err(UsernameError::Invalid) => raw.trim().to_lowercase(),
        }
    }
}

/// The Latin-1 letters that decompose into a base letter and one combining
/// accent: grave (U+0300), acute (U+0301), circumflex (U+0302), tilde
/// (U+0303), diaeresis (U+0308), ring (U+030A) and cedilla (U+0327).
const COMPOSITIONS: &[(char, char, char)] = &[
    ('A', '\u{300}', 'À'),
    ('A', '\u{301}', 'Á'),
    ('A', '\u{302}', 'Â'),
    ('A', '\u{303}', 'Ã'),
    ('A', '\u{308}', 'Ä'),
    ('A', '\u{30a}', 'Å'),
    ('C', '\u{327}', 'Ç'),
    ('E', '\u{300}', 'È'),
    ('E', '\u{301}', 'É'),
    ('E', '\u{302}', 'Ê'),
    ('E', '\u{308}', 'Ë'),
    ('I', '\u{300}', 'Ì'),
    ('I', '\u{301}', 'Í'),
    ('I', '\u{302}', 'Î'),
    ('I', '\u{308}', 'Ï'),
    ('N', '\u{303}', 'Ñ'),
    ('O', '\u{300}', 'Ò'),
    ('O', '\u{301}', 'Ó'),
    ('O', '\u{302}', 'Ô'),
    ('O', '\u{303}', 'Õ'),
    ('O', '\u{308}', 'Ö'),
    ('U', '\u{300}', 'Ù'),
    ('U', '\u{301}', 'Ú'),
    ('U', '\u{302}', 'Û'),
    ('U', '\u{308}', 'Ü'),
    ('Y', '\u{301}', 'Ý'),
    ('a', '\u{300}', 'à'),
    ('a', '\u{301}', 'á'),
    ('a', '\u{302}', 'â'),
    ('a', '\u{303}', 'ã'),
    ('a', '\u{308}', 'ä'),
    ('a', '\u{30a}', 'å'),
    ('c', '\u{327}', 'ç'),
    ('e', '\u{300}', 'è'),
    ('e', '\u{301}', 'é'),
    ('e', '\u{302}', 'ê'),
    ('e', '\u{308}', 'ë'),
    ('i', '\u{300}', 'ì'),
    ('i', '\u{301}', 'í'),
    ('i', '\u{302}', 'î'),
    ('i', '\u{308}', 'ï'),
    ('n', '\u{303}', 'ñ'),
    ('o', '\u{300}', 'ò'),
    ('o', '\u{301}', 'ó'),
    ('o', '\u{302}', 'ô'),
    ('o', '\u{303}', 'õ'),
    ('o', '\u{308}', 'ö'),
    ('u', '\u{300}', 'ù'),
    ('u', '\u{301}', 'ú'),
    ('u', '\u{302}', 'û'),
    ('u', '\u{308}', 'ü'),
    ('y', '\u{301}', 'ý'),
    ('y', '\u{308}', 'ÿ'),
];

/// Replaces each base letter followed by an accent it composes with
/// (`COMPOSITIONS`) by the composed letter. An accent that does not compose
/// (another base, another accent, or a second accent) stays loose.
fn compose(value: &str) -> String {
    let mut composed = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(base) = chars.next() {
        let letter = chars.peek().and_then(|&accent| {
            COMPOSITIONS
                .iter()
                .find(|&&(b, a, _)| b == base && a == accent)
                .map(|&(_, _, letter)| letter)
        });
        match letter {
            Some(letter) => {
                chars.next();
                composed.push(letter);
            }
            None => composed.push(base),
        }
    }
    composed
}

/// The allowed set of D33, by Unicode ranges.
fn is_allowed(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '.' | '_' | '-')
        || (matches!(c, '\u{C0}'..='\u{FF}') && c != '×' && c != '÷')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lookup_key_of_a_valid_username_is_its_key() {
        let username = Username::new("  Ana_Doe ".to_string()).unwrap();

        assert_eq!(Username::lookup_key("  Ana_Doe "), username.key());
        assert_eq!(
            Username::lookup_key("ANA_DOE"),
            Username::lookup_key("ana_doe")
        );
        assert_eq!(
            Username::lookup_key("A\u{301}na"),
            Username::lookup_key("\u{c1}na")
        );
        assert_eq!(
            Username::lookup_key("STRASSE"),
            Username::lookup_key("Straße")
        );
    }

    #[test]
    fn the_lookup_key_of_an_invalid_username_is_the_trimmed_text_in_lowercase() {
        assert_eq!(Username::lookup_key("  AB "), "ab");
        assert_eq!(Username::lookup_key(" Ana Doe "), "ana doe");
    }

    #[test]
    fn creates_valid_username() {
        let username = Username::new("john_doe".to_string());

        assert!(username.is_ok());
        assert_eq!(username.unwrap().value(), "john_doe");
    }

    #[test]
    fn trims_whitespace() {
        let username = Username::new("  alice  ".to_string()).unwrap();

        assert_eq!(username.value(), "alice");
    }

    #[test]
    fn rejects_empty_username() {
        let result = Username::new("   ".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn rejects_too_short_username() {
        let result = Username::new("ab".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn rejects_too_long_username() {
        let value = "a".repeat(33);
        let result = Username::new(value);

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn rejects_username_of_2_multibyte_characters() {
        // 2 characters, 3 bytes: the minimum counts characters.
        let result = Username::new("ñu".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn accepts_username_of_32_accented_characters() {
        // 32 characters, 64 bytes: the limit counts characters.
        let value = "é".repeat(32);

        let username = Username::new(value.clone());

        assert_eq!(username.map(|u| u.value().clone()), Ok(value));
    }

    #[test]
    fn rejects_username_with_spaces() {
        let result = Username::new("john doe".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn usernames_that_differ_only_in_casing_have_the_same_key() {
        let written = Username::new("Ana".to_string()).unwrap();
        let shouted = Username::new(" ANA ".to_string()).unwrap();

        assert_eq!(written.key(), "ana");
        assert_eq!(shouted.key(), written.key());
    }

    #[test]
    fn username_keeps_its_registered_casing() {
        let username = Username::new(" Ana ".to_string()).unwrap();

        assert_eq!(username.value(), "Ana");
    }

    fn rejects_each(values: &[&str]) {
        for value in values {
            assert_eq!(
                Username::new(value.to_string()),
                Err(UsernameError::Invalid),
                "{value:?}"
            );
        }
    }

    fn key_of(value: &str) -> String {
        Username::new(value.to_string())
            .unwrap_or_else(|_| panic!("{value:?} should be valid"))
            .key()
    }

    #[test]
    fn accepts_latin_letters_with_accents_digits_and_separators() {
        for value in ["José.Peña_2-b", "Straße"] {
            let username = Username::new(value.to_string());

            assert_eq!(username.map(|u| u.value().clone()), Ok(value.to_string()));
        }
    }

    #[test]
    fn rejects_fullwidth_letters() {
        rejects_each(&["Ａｎａ"]);
    }

    #[test]
    fn rejects_ligatures_and_superscripts() {
        rejects_each(&["ﬁna", "ĳsel", "ana²", "ana.ª"]);
    }

    #[test]
    fn rejects_username_in_another_script() {
        rejects_each(&["Анна"]);
    }

    #[test]
    fn rejects_username_that_mixes_scripts() {
        // The first letter is the Cyrillic «А» (U+0410).
        rejects_each(&["\u{410}na"]);
    }

    #[test]
    fn rejects_symbols_outside_dot_underscore_and_hyphen() {
        rejects_each(&["ana!", "ana+b", "ana@b", "a×b", "ana÷b", "ana😀"]);
    }

    #[test]
    fn composed_and_decomposed_e_have_the_same_key() {
        let composed = "Jos\u{e9}";
        let decomposed = "Jose\u{301}";

        assert_eq!(key_of(composed), "josé");
        assert_eq!(key_of(decomposed), key_of(composed));
    }

    #[test]
    fn the_decomposed_form_keeps_its_written_value() {
        let username = Username::new("Jose\u{301}".to_string()).unwrap();

        assert_eq!(username.value(), "Jose\u{301}");
    }

    #[test]
    fn eszett_and_double_s_have_the_same_key() {
        assert_eq!(key_of("Straße"), "strasse");
        assert_eq!(key_of("STRASSE"), key_of("Straße"));
    }

    #[test]
    fn counts_length_on_the_composed_form() {
        // 32 characters once composed, 64 as written.
        let value = "e\u{301}".repeat(32);

        let username = Username::new(value.clone());

        assert_eq!(username.map(|u| u.value().clone()), Ok(value));
        rejects_each(&[&"e\u{301}".repeat(33)]);
    }

    #[test]
    fn rejects_a_combining_accent_that_does_not_compose() {
        // Another base letter, another accent (macron), and a second accent.
        rejects_each(&[
            "anx\u{301}",
            "ane\u{304}",
            "an\u{e9}\u{300}",
            "ane\u{301}\u{300}",
        ]);
    }

    /// Every character of the allowed set (D33), in upper and lower case
    /// when both are in the set, and composed and decomposed when it has an
    /// accent, with the key NFKC_Casefold gives it. The keys are literal,
    /// taken from Unicode 16 outside this code. Every other character is
    /// rejected.
    #[test]
    fn every_allowed_character_has_the_expected_key() {
        let allowed: &[(&[&str], &str)] = &[
            (&["A", "a"], "a"),
            (&["B", "b"], "b"),
            (&["C", "c"], "c"),
            (&["D", "d"], "d"),
            (&["E", "e"], "e"),
            (&["F", "f"], "f"),
            (&["G", "g"], "g"),
            (&["H", "h"], "h"),
            (&["I", "i"], "i"),
            (&["J", "j"], "j"),
            (&["K", "k"], "k"),
            (&["L", "l"], "l"),
            (&["M", "m"], "m"),
            (&["N", "n"], "n"),
            (&["O", "o"], "o"),
            (&["P", "p"], "p"),
            (&["Q", "q"], "q"),
            (&["R", "r"], "r"),
            (&["S", "s"], "s"),
            (&["T", "t"], "t"),
            (&["U", "u"], "u"),
            (&["V", "v"], "v"),
            (&["W", "w"], "w"),
            (&["X", "x"], "x"),
            (&["Y", "y"], "y"),
            (&["Z", "z"], "z"),
            (&["ß"], "ss"),
            (&["À", "à", "A\u{300}", "a\u{300}"], "à"),
            (&["Á", "á", "A\u{301}", "a\u{301}"], "á"),
            (&["Â", "â", "A\u{302}", "a\u{302}"], "â"),
            (&["Ã", "ã", "A\u{303}", "a\u{303}"], "ã"),
            (&["Ä", "ä", "A\u{308}", "a\u{308}"], "ä"),
            (&["Å", "å", "A\u{30a}", "a\u{30a}"], "å"),
            (&["Æ", "æ"], "æ"),
            (&["Ç", "ç", "C\u{327}", "c\u{327}"], "ç"),
            (&["È", "è", "E\u{300}", "e\u{300}"], "è"),
            (&["É", "é", "E\u{301}", "e\u{301}"], "é"),
            (&["Ê", "ê", "E\u{302}", "e\u{302}"], "ê"),
            (&["Ë", "ë", "E\u{308}", "e\u{308}"], "ë"),
            (&["Ì", "ì", "I\u{300}", "i\u{300}"], "ì"),
            (&["Í", "í", "I\u{301}", "i\u{301}"], "í"),
            (&["Î", "î", "I\u{302}", "i\u{302}"], "î"),
            (&["Ï", "ï", "I\u{308}", "i\u{308}"], "ï"),
            (&["Ð", "ð"], "ð"),
            (&["Ñ", "ñ", "N\u{303}", "n\u{303}"], "ñ"),
            (&["Ò", "ò", "O\u{300}", "o\u{300}"], "ò"),
            (&["Ó", "ó", "O\u{301}", "o\u{301}"], "ó"),
            (&["Ô", "ô", "O\u{302}", "o\u{302}"], "ô"),
            (&["Õ", "õ", "O\u{303}", "o\u{303}"], "õ"),
            (&["Ö", "ö", "O\u{308}", "o\u{308}"], "ö"),
            (&["Ø", "ø"], "ø"),
            (&["Ù", "ù", "U\u{300}", "u\u{300}"], "ù"),
            (&["Ú", "ú", "U\u{301}", "u\u{301}"], "ú"),
            (&["Û", "û", "U\u{302}", "u\u{302}"], "û"),
            (&["Ü", "ü", "U\u{308}", "u\u{308}"], "ü"),
            (&["Ý", "ý", "Y\u{301}", "y\u{301}"], "ý"),
            (&["Þ", "þ"], "þ"),
            (&["ÿ", "y\u{308}"], "ÿ"),
            (&["0"], "0"),
            (&["1"], "1"),
            (&["2"], "2"),
            (&["3"], "3"),
            (&["4"], "4"),
            (&["5"], "5"),
            (&["6"], "6"),
            (&["7"], "7"),
            (&["8"], "8"),
            (&["9"], "9"),
            (&["."], "."),
            (&["_"], "_"),
            (&["-"], "-"),
        ];

        for (forms, key) in allowed {
            for form in *forms {
                assert_eq!(key_of(&form.repeat(3)), key.repeat(3), "{form:?}");
            }
        }

        let composed: Vec<char> = allowed
            .iter()
            .flat_map(|(forms, _)| forms.iter())
            .filter(|form| form.chars().count() == 1)
            .flat_map(|form| form.chars())
            .collect();
        assert_eq!(composed.len(), 127);
        let decomposed: Vec<&str> = allowed
            .iter()
            .flat_map(|(forms, _)| forms.iter().copied())
            .filter(|form| form.chars().count() == 2)
            .collect();
        let bases = ('A'..='Z').chain('a'..='z');
        for (base, accent) in bases.flat_map(|b| ('\u{300}'..='\u{36F}').map(move |a| (b, a))) {
            let pair = format!("{base}{accent}");
            let username = Username::new(format!("{pair}xy"));
            assert_eq!(
                username.is_ok(),
                decomposed.contains(&pair.as_str()),
                "{base} + U+{:04X}",
                accent as u32
            );
        }

        for c in (char::MIN..=char::MAX).filter(|c| !composed.contains(c)) {
            assert_eq!(
                Username::new(format!("ab{c}cd")),
                Err(UsernameError::Invalid),
                "U+{:04X}",
                c as u32
            );
        }
    }

    #[test]
    fn usernames_with_same_value_are_equal() {
        let u1 = Username::new("bob".to_string()).unwrap();
        let u2 = Username::new("bob".to_string()).unwrap();

        assert_eq!(u1, u2);
    }
}
