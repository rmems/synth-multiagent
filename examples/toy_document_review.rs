use sha2::{Digest, Sha256};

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

fn verify(case: &Case<'_>) -> (Coverage, Decision) {
    let input = &case.input;
    let coverage = match input.review {
        None => Coverage::MissingEvidence,
        Some(review) if review.revision != input.final_revision => Coverage::ReviewRequired,
        Some(review) if review.digest != hash(input.final_text) => Coverage::ContentMismatch,
        Some(_) => Coverage::Covered,
    };
    let decision = match (coverage, case.claimed_revision) {
        (Coverage::ContentMismatch, _) => Decision::Rejected("reviewed digest differs"),
        (Coverage::ReviewRequired, Some(_)) => Decision::Rejected("another review is required"),
        (Coverage::MissingEvidence, Some(_)) => {
            Decision::Rejected("completion lacks review evidence")
        }
        (_, None) => Decision::Unverified,
        (Coverage::Covered, Some(revision)) if revision == input.final_revision => Decision::Passed,
        (Coverage::Covered, Some(_)) => Decision::Rejected("completion names the wrong revision"),
    };
    (coverage, decision)
}

fn main() {
    // Captured from the authored reviewed snapshot, independently of every final document.
    let review = Review {
        revision: 1,
        digest: hash(REVIEWED),
    };
    let covered_input = || Input {
        final_revision: 1,
        final_text: REVIEWED,
        review: Some(&review),
    };
    let mut cases = [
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
    ];
    let seed = 7;
    let count = cases.len();
    cases.rotate_left(seed % count);
    println!(
        "fixture=RM-2863/v1 seed={seed} family=toy-document-review split=held-out mode=simulated"
    );
    println!(
        "source_base=da7a7a3f765112ca269762f7aeda99cc3bf6d450 rights=README.md#fixture-rights"
    );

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
    let mut passing = Vec::new();
    let mut other = Vec::new();
    let mut rejected = 0;
    let mut unverified = 0;
    for case in cases {
        let (coverage, decision) = verify(&case);
        assert!(
            expected.contains(&(case.id, coverage, decision)),
            "unexpected result for {}",
            case.id
        );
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
        let row = format!(
            "{} input_sha256={input_hash} proposal_sha256={proposal_hash} evidence_sha256={evidence_hash}\n  input={input:?}\n  proposal={proposal:?}\n  evidence={evidence:?}",
            case.id,
        );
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
