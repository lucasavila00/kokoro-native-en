//! The sounds of a sentence, from the symbols of the G2P of aula (`aula-voice-g2p`) to the numbers of the model.

/// The number of each symbol of the model that British English uses: a part of `vocab` of `config.json` of Kokoro-82M.
const SYMBOLS: &[(char, i32)] = &[
    (';', 1),
    (':', 2),
    (',', 3),
    ('.', 4),
    ('!', 5),
    ('?', 6),
    ('—', 9),
    ('…', 10),
    ('"', 11),
    ('(', 12),
    (')', 13),
    ('“', 14),
    ('”', 15),
    (' ', 16),
    ('\u{303}', 17),
    ('A', 24),
    ('I', 25),
    ('Q', 33),
    ('W', 39),
    ('Y', 41),
    ('a', 43),
    ('b', 44),
    ('d', 46),
    ('f', 48),
    ('h', 50),
    ('i', 51),
    ('j', 52),
    ('k', 53),
    ('l', 54),
    ('m', 55),
    ('n', 56),
    ('p', 58),
    ('s', 61),
    ('t', 62),
    ('u', 63),
    ('v', 64),
    ('w', 65),
    ('x', 66),
    ('z', 68),
    ('ɑ', 69),
    ('ɒ', 71),
    ('ɔ', 76),
    ('ð', 81),
    ('ʤ', 82),
    ('ə', 83),
    ('ɛ', 86),
    ('ɜ', 87),
    ('ɡ', 92),
    ('ɪ', 102),
    ('ŋ', 112),
    ('θ', 119),
    ('ɹ', 123),
    ('ʃ', 131),
    ('ʧ', 133),
    ('ʊ', 135),
    ('ʌ', 138),
    ('ʒ', 147),
    ('ˈ', 156),
    ('ˌ', 157),
    ('ː', 158),
];

/// The symbols of the G2P that the model writes in another way: one letter for each diphthong, and the letters of its
/// British voices for "air" and "ash". "air" is first: its "ə" is not the start of "əʊ".
const WRITTEN: &[(&str, &str)] = &[
    ("ɛə", "ɛː"),
    ("eɪ", "A"),
    ("aɪ", "I"),
    ("əʊ", "Q"),
    ("aʊ", "W"),
    ("ɔɪ", "Y"),
    ("æ", "a"),
    // Between the two parts of "well-known": the model reads them as one word.
    ("-", ""),
];

/// The numbers of the symbols of the model for `sounds`, in the symbols of the G2P. The error is the first symbol that the
/// model does not have.
pub fn numbers(sounds: &str) -> Result<Vec<i32>, char> {
    let written =
        WRITTEN.iter().fold(sounds.to_owned(), |sounds, (from, to)| sounds.replace(from, to));
    let number = |symbol: char| SYMBOLS.iter().find(|(known, _)| *known == symbol);
    written.chars().map(|symbol| number(symbol).map(|(_, id)| *id).ok_or(symbol)).collect()
}
