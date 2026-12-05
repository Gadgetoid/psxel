use crate::track::{Direction, NoteKind, PaceNote};

macro_rules! clip {
    ($tier:literal, $name:literal) => {
        include_bytes!(concat!(
            "../../../assets/sounds/codriver_",
            $tier,
            "_",
            $name,
            ".wav"
        ))
        .as_slice()
    };
}

macro_rules! words {
    ($($word:ident => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Word {
            $($word),+
        }

        pub const CLIPS: &[[&[u8]; 3]] = &[
            $([clip!("calm", $name), clip!("brisk", $name), clip!("urgent", $name)]),+
        ];
    };
}

words! {
    Left => "left",
    Right => "right",
    One => "one",
    Two => "two",
    Three => "three",
    Four => "four",
    Five => "five",
    Six => "six",
    Hairpin => "hairpin",
    Long => "long",
    Tightens => "tightens",
    Into => "into",
    Caution => "caution",
    Crest => "crest",
    Jump => "jump",
    Jumps => "jumps",
    Splash => "splash",
    Bridge => "bridge",
    Tunnel => "tunnel",
    Ice => "ice",
    Canyon => "canyon",
    Dam => "dam",
    Arch => "arch",
    Humpback => "humpback",
}

pub const TIERS: usize = 3;
const BRISK_SPEED: f32 = 20.0;
const URGENT_SPEED: f32 = 34.0;
const NUMBERS: [Word; 6] = [
    Word::One,
    Word::Two,
    Word::Three,
    Word::Four,
    Word::Five,
    Word::Six,
];

fn direction(direction: Direction) -> Word {
    match direction {
        Direction::Left => Word::Left,
        Direction::Right => Word::Right,
    }
}

pub fn words(note: &PaceNote) -> Vec<Word> {
    let mut words = Vec::new();
    match note.kind {
        NoteKind::Turn {
            direction: turn,
            severity: 0,
        } => {
            words.extend([Word::Caution, Word::Hairpin, direction(turn)]);
        }
        NoteKind::Turn {
            direction: turn,
            severity,
        } => {
            if note.caution() {
                words.push(Word::Caution);
            }
            words.extend([direction(turn), NUMBERS[(severity as usize - 1).min(5)]]);
        }
        NoteKind::Crest => words.push(Word::Crest),
        NoteKind::Jump => words.push(Word::Jump),
        NoteKind::Ford => words.push(Word::Splash),
        NoteKind::Bridge => words.push(Word::Bridge),
        NoteKind::Tunnel => words.push(Word::Tunnel),
        NoteKind::Ice => words.extend([Word::Caution, Word::Ice]),
        NoteKind::Gap => words.extend([Word::Caution, Word::Canyon]),
        NoteKind::Yumps(count) => {
            words.extend([NUMBERS[(count as usize).clamp(1, 6) - 1], Word::Jumps]);
        }
        NoteKind::Dam => words.push(Word::Dam),
        NoteKind::Arch => words.push(Word::Arch),
        NoteKind::Humpback => words.push(Word::Humpback),
    }
    if note.long {
        words.push(Word::Long);
    }
    if note.tightens {
        words.push(Word::Tightens);
    }
    if note.into {
        words.push(Word::Into);
    }
    words
}

pub fn tier(speed: f32, note: &PaceNote) -> usize {
    let base = if speed < BRISK_SPEED {
        0
    } else if speed < URGENT_SPEED {
        1
    } else {
        2
    };
    (base + usize::from(note.caution())).min(TIERS - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::Track;

    #[test]
    fn every_note_has_a_call() {
        let mut kinds = std::collections::HashSet::new();
        for seed in 0..6u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for note in &track.notes {
                let words = words(note);
                assert!(!words.is_empty(), "{note:?}");
                if let NoteKind::Turn { severity, .. } = note.kind {
                    if severity > 0 {
                        assert!(words.contains(&NUMBERS[severity as usize - 1]), "{note:?}");
                    } else {
                        assert!(words.contains(&Word::Hairpin), "{note:?}");
                    }
                }
                kinds.insert(std::mem::discriminant(&note.kind));
                assert!(tier(0.0, note) < TIERS && tier(60.0, note) < TIERS);
            }
        }
        assert!(kinds.len() >= 8, "{}", kinds.len());
        assert_eq!(CLIPS.len(), Word::Humpback as usize + 1);
    }
}
