use crate::track::{Direction, NoteKind, PaceNote, Track};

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
    Square => "square",
    DontCut => "dont_cut",
    Ditch => "ditch",
    Go => "go",
    Finish => "finish",
}

const CHAIN_LIMIT: usize = 3;
pub const TIERS: usize = 3;
const BRISK_SPEED: f32 = 20.0;
const SQUARE_ANGLE: (f32, f32) = (1.2, 1.9);
const SQUARE_LENGTH: usize = 12;
const DITCH_CUT: f32 = 0.3;
const DRIFT_BANK: f32 = 0.3;
const CUT_REACH: f32 = 3.0;
const CUT_SEVERITY: u8 = 3;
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

fn square(track: &Track, note: &PaceNote) -> bool {
    let turned = (track.sample(note.end).heading - track.sample(note.start).heading).abs();
    note.end - note.start <= SQUARE_LENGTH && (SQUARE_ANGLE.0..=SQUARE_ANGLE.1).contains(&turned)
}

fn hazard(track: &Track, note: &PaceNote, side: f32) -> Option<bool> {
    let mut found = None;
    for index in note.start..=note.end {
        let drift = track.snow_bank(index, side) > DRIFT_BANK;
        if track.ditch(index, side) > DITCH_CUT && !drift {
            return Some(true);
        }
        let solid = drift
            || track.obstacle(index, side).is_some_and(|obstacle| {
                !obstacle.barrier && obstacle.lateral.abs() < track.shoulder(index) + CUT_REACH
            });
        if solid {
            found = Some(false);
        }
    }
    found
}

pub fn countdown(number: i32) -> Word {
    match number {
        3 => Word::Three,
        2 => Word::Two,
        1 => Word::One,
        _ => Word::Go,
    }
}

pub fn words(track: &Track, note: &PaceNote) -> Vec<Word> {
    let mut words = Vec::new();
    match note.kind {
        NoteKind::Turn {
            direction: turn,
            severity: 0,
        } => {
            words.extend([Word::Hairpin, direction(turn)]);
        }
        NoteKind::Turn {
            direction: turn,
            severity,
        } => {
            if severity == 1 && square(track, note) {
                words.extend([Word::Square, direction(turn)]);
            } else {
                if note.caution() {
                    words.push(Word::Caution);
                }
                words.extend([direction(turn), NUMBERS[(severity as usize - 1).min(5)]]);
            }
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
    if let NoteKind::Turn {
        direction: turn,
        severity: 0..=CUT_SEVERITY,
    } = note.kind
    {
        match hazard(track, note, turn.sign()) {
            Some(true) => words.extend([Word::DontCut, Word::Ditch]),
            Some(false) => words.push(Word::DontCut),
            None => {}
        }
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

pub fn chained(track: &Track, first: usize, limit: usize) -> (Vec<Word>, usize) {
    let mut words = Vec::new();
    let mut used = 0;
    while let Some(note) = track
        .notes
        .get(first + used)
        .filter(|note| note.start < limit)
    {
        let call = self::words(track, note);
        let repeated =
            used > 0 && words.contains(&Word::Caution) && call.first() == Some(&Word::Caution);
        words.extend(call.into_iter().skip(usize::from(repeated)));
        used += 1;
        let next = track
            .notes
            .get(first + used)
            .filter(|next| next.start < limit);
        if !note.into || used >= CHAIN_LIMIT || next.is_none() {
            break;
        }
    }
    if words.last() == Some(&Word::Into) {
        words.pop();
    }
    (words, used.max(1))
}

pub fn speed_tier(speed: f32) -> usize {
    if speed < BRISK_SPEED {
        0
    } else if speed < URGENT_SPEED {
        1
    } else {
        2
    }
}

pub fn tier(speed: f32, note: &PaceNote) -> usize {
    (speed_tier(speed) + usize::from(note.caution())).min(TIERS - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chained_calls_never_end_on_into() {
        let mut linked = 0;
        for seed in 1..6u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for first in 0..track.notes.len() {
                let (words, used) = chained(&track, first, usize::MAX);
                assert_ne!(words.last(), Some(&Word::Into), "seed {seed} note {first}");
                assert!(used >= 1);
                if used > 1 {
                    linked += 1;
                    assert!(words.contains(&Word::Into));
                }
                let cautions = words.iter().filter(|word| **word == Word::Caution).count();
                assert!(cautions <= 1, "seed {seed} note {first}: {words:?}");
            }
            let limit = track.notes[track.notes.len() / 2].start;
            let (_, used) = chained(&track, 0, limit);
            assert!(track.notes[..used].iter().all(|note| note.start < limit));
        }
        assert!(linked > 0);
    }
    use crate::track::Track;

    #[test]
    fn every_note_has_a_call() {
        let mut kinds = std::collections::HashSet::new();
        for seed in 0..6u64 {
            let mut track = Track::new(seed);
            track.ensure(3000);
            for note in &track.notes {
                let words = words(&track, note);
                assert!(!words.is_empty(), "{note:?}");
                if let NoteKind::Turn { severity, .. } = note.kind {
                    if severity > 0 {
                        assert!(
                            words.contains(&NUMBERS[severity as usize - 1])
                                || words.contains(&Word::Square),
                            "{note:?}"
                        );
                    } else {
                        assert!(words.contains(&Word::Hairpin), "{note:?}");
                    }
                }
                if words.contains(&Word::DontCut) {
                    assert!(matches!(
                        note.kind,
                        NoteKind::Turn {
                            severity: 0..=CUT_SEVERITY,
                            ..
                        }
                    ));
                }
                if let (
                    true,
                    NoteKind::Turn {
                        direction: turn, ..
                    },
                ) = (words.contains(&Word::Ditch), note.kind)
                {
                    assert!((note.start..=note.end).any(|index| {
                        track.ditch(index, turn.sign()) > DITCH_CUT
                            && track.snow_bank(index, turn.sign()) <= DRIFT_BANK
                    }));
                }
                kinds.insert(std::mem::discriminant(&note.kind));
                assert!(tier(0.0, note) < TIERS && tier(60.0, note) < TIERS);
            }
        }
        assert!(kinds.len() >= 8, "{}", kinds.len());
        assert_eq!(CLIPS.len(), Word::Finish as usize + 1);
    }
}
