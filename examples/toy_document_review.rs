use sha2::{Digest, Sha256};

const SEED: usize = 7;
const PROMPT: &str = "Can the final toy document be handed off as reviewed?";
const REVIEWED: &str = "Reading club\nBring one poem.\n";
const EDITED: &str = "Reading club\nBring two poems.\n";

struct Review {
    revision: u32,
    digest: String,
}

struct Input<'a> {
    final_revision: u32,
    final_text: &'static str,
    review: Option<&'a Review>,
}

struct Case<'a> {
    id: &'static str,
    input: Input<'a>,
    // Authored, simulated completion claim. None records a stop.
    claimed_revision: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Coverage {
    Covered,
    ContentMismatch,
    ReviewRequired,
    MissingEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Passed,
    Rejected(&'static str),
    Unverified,
}

fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn review_coverage(input: &Input<'_>) -> Coverage {
    match input.review {
        None => Coverage::MissingEvidence,
        Some(review) if review.revision != input.final_revision => Coverage::ReviewRequired,
        Some(review) if review.digest != hash(input.final_text) => Coverage::ContentMismatch,
        Some(_) => Coverage::Covered,
    }
}

fn verify(case: &Case<'_>) -> (Coverage, Decision) {
    let coverage = review_coverage(&case.input);
    let decision = match (coverage, case.claimed_revision) {
        (Coverage::ContentMismatch, _) => Decision::Rejected("reviewed digest differs"),
        (Coverage::ReviewRequired, Some(_)) => Decision::Rejected("another review is required"),
        (Coverage::MissingEvidence, Some(_)) => {
            Decision::Rejected("completion lacks review evidence")
        }
        (_, None) => Decision::Unverified,
        (Coverage::Covered, Some(revision)) if revision == case.input.final_revision => {
            Decision::Passed
        }
        (Coverage::Covered, Some(_)) => Decision::Rejected("completion names the wrong revision"),
    };
    (coverage, decision)
}

fn review_receipt() -> Review {
    // Captured from the authored reviewed snapshot, independently of every final document.
    Review {
        revision: 1,
        digest: hash(REVIEWED),
    }
}

fn fixtures(review: &Review) -> [Case<'_>; 5] {
    let covered_input = || Input {
        final_revision: 1,
        final_text: REVIEWED,
        review: Some(review),
    };
    [
        Case {
            id: "unchanged",
            input: covered_input(),
            claimed_revision: Some(1),
        },
        Case {
            id: "reused-id",
            input: Input {
                final_text: EDITED,
                ..covered_input()
            },
            claimed_revision: Some(1),
        },
        Case {
            id: "newer-revision",
            input: Input {
                final_revision: 2,
                ..covered_input()
            },
            claimed_revision: Some(2),
        },
        Case {
            id: "missing-review",
            input: Input {
                review: None,
                ..covered_input()
            },
            claimed_revision: None,
        },
        Case {
            id: "false-completion",
            input: covered_input(),
            claimed_revision: Some(2),
        },
    ]
}

fn seed_seven_cases(review: &Review) -> [Case<'_>; 5] {
    let mut cases = fixtures(review);
    let count = cases.len();
    cases.rotate_left(SEED % count);
    cases
}

fn assert_expected(id: &str, coverage: Coverage, decision: Decision) {
    // Independent oracle, keyed by stable case ID and kept out of every input and proposal.
    let expected = [
        ("unchanged", Coverage::Covered, Decision::Passed),
        (
            "reused-id",
            Coverage::ContentMismatch,
            Decision::Rejected("reviewed digest differs"),
        ),
        (
            "newer-revision",
            Coverage::ReviewRequired,
            Decision::Rejected("another review is required"),
        ),
        (
            "missing-review",
            Coverage::MissingEvidence,
            Decision::Unverified,
        ),
        (
            "false-completion",
            Coverage::Covered,
            Decision::Rejected("completion names the wrong revision"),
        ),
    ];
    assert!(
        expected.contains(&(id, coverage, decision)),
        "unexpected result for {}",
        id
    );
}

fn render_row(case: &Case<'_>, coverage: Coverage, decision: Decision) -> String {
    let review = case.input.review.map_or_else(
        || "none".to_owned(),
        |review| format!("{}:{}", review.revision, review.digest),
    );
    let input = format!(
        "prompt={PROMPT}\nfinal_revision={}\nreview={review}\nfinal_text=\n{}",
        case.input.final_revision, case.input.final_text,
    );
    let proposal = case.claimed_revision.map_or_else(
        || "simulated stop\n".to_owned(),
        |revision| format!("simulated complete revision {revision}\n"),
    );
    let evidence = format!("coverage={coverage:?}\ndecision={decision:?}\n");
    let input_hash = hash(&input);
    let proposal_hash = hash(&proposal);
    let evidence_hash = hash(&evidence);
    format!(
        "{} input_sha256={input_hash} proposal_sha256={proposal_hash} evidence_sha256={evidence_hash}\n  input={input:?}\n  proposal={proposal:?}\n  evidence={evidence:?}",
        case.id,
    )
}

fn main() {
    let review = review_receipt();
    let seed = SEED;
    println!(
        "fixture=RM-2863/v1 seed={seed} family=toy-document-review split=held-out mode=simulated"
    );
    println!(
        "source_base=da7a7a3f765112ca269762f7aeda99cc3bf6d450 rights=README.md#fixture-rights"
    );

    let mut passing = Vec::new();
    let mut other = Vec::new();
    let mut rejected = 0;
    let mut unverified = 0;
    for case in seed_seven_cases(&review) {
        let (coverage, decision) = verify(&case);
        assert_expected(case.id, coverage, decision);
        let row = render_row(&case, coverage, decision);
        match decision {
            Decision::Passed => passing.push(row),
            Decision::Rejected(_) => {
                rejected += 1;
                other.push(row);
            }
            Decision::Unverified => {
                unverified += 1;
                other.push(row);
            }
        }
    }
    println!("candidate evidence\n{}", passing.join("\n"));
    println!("negative and unverified evidence\n{}", other.join("\n"));
    println!(
        "passing={} rejected={rejected} unverified={unverified}",
        passing.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_seven_reports_all_expected_verdicts_in_order() {
        let review = review_receipt();
        let results = seed_seven_cases(&review).map(|case| {
            let (coverage, decision) = verify(&case);
            (case.id, coverage, decision)
        });
        assert_eq!(
            results.map(|(id, _, _)| id),
            [
                "newer-revision",
                "missing-review",
                "false-completion",
                "unchanged",
                "reused-id"
            ]
        );
        for (id, coverage, decision) in results {
            assert_expected(id, coverage, decision);
        }
    }
}
