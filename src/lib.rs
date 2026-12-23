//! Offline validation of simulated document handoffs.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handoff {
    pub document: &'static str,
    pub reviewed_revision: Option<u32>,
    pub final_revision: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Verified,
    Revised,
    Uncertain,
}

pub fn validate(handoff: &Handoff) -> Outcome {
    match (handoff.reviewed_revision, handoff.final_revision) {
        (Some(reviewed), Some(final_revision)) if reviewed == final_revision => Outcome::Verified,
        (Some(_), Some(_)) => Outcome::Revised,
        _ => Outcome::Uncertain,
    }
}

/// Fixed project-authored toy records; the seed selects the order deterministically.
pub fn fixtures(seed: u64) -> Vec<Handoff> {
    let mut records = vec![
        Handoff {
            document: "meeting notes",
            reviewed_revision: Some(1),
            final_revision: Some(1),
        },
        Handoff {
            document: "project brief",
            reviewed_revision: Some(1),
            final_revision: Some(2),
        },
        Handoff {
            document: "reading list",
            reviewed_revision: Some(1),
            final_revision: None,
        },
    ];
    let len = records.len();
    records.rotate_left((seed % len as u64) as usize);
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_seed_matches_independently_specified_outcomes_twice() {
        let expected = [
            ("project brief", Outcome::Revised),
            ("reading list", Outcome::Uncertain),
            ("meeting notes", Outcome::Verified),
        ];
        let run = || {
            fixtures(7)
                .iter()
                .map(|record| (record.document, validate(record)))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), expected);
        assert_eq!(run(), expected);
        assert_eq!(run(), run());
    }

    #[test]
    fn missing_either_revision_is_uncertain() {
        for (reviewed_revision, final_revision) in [(None, Some(1)), (None, None), (Some(1), None)]
        {
            assert_eq!(
                validate(&Handoff {
                    document: "draft",
                    reviewed_revision,
                    final_revision,
                }),
                Outcome::Uncertain
            );
        }
    }
}
