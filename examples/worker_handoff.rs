#[path = "support/review.rs"]
mod review;
use review::{hash, review_coverage, Coverage, Input, Review};

type Fields = [&'static str; 3];

struct Task {
    family: &'static str,
    split: &'static str,
    seed: u32,
    prompt: &'static str,
    // Two independently authored responses covering AB and BC.
    left: [&'static str; 2],
    right: [&'static str; 2],
    submitted: Fields,
}

const TASKS: [Task; 4] = [
    Task {
        family: "notice-index/v1", split: "development", seed: 11,
        prompt: "Extract event, room, weekday from: On Monday, Poetry meets in Cedar.",
        left: ["Poetry", "Cedar"], right: ["Cedar", "Monday"],
        submitted: ["Poetry", "Cedar", "Monday"],
    },
    Task {
        family: "notice-index/v1", split: "held-out", seed: 17,
        prompt: "Extract event, room, weekday from: Birch hosts Chess every Friday.",
        left: ["Chess", "Birch"], right: ["Birch", "Friday"],
        submitted: ["Chess", "Birch", "Friday"],
    },
    Task {
        family: "stock-balance/v1", split: "development", seed: 23,
        prompt: "Return closing counts for pens, pads, clips in order. Opening 7,4,9. Changes +2,-3,+5.",
        left: ["9", "1"], right: ["1", "14"],
        submitted: ["9", "1", "14"],
    },
    Task {
        family: "stock-balance/v1", split: "held-out", seed: 29,
        prompt: "Return closing counts for cups, bowls, plates in order. Opening 12,6,8. Changes -4,+7,-2.",
        left: ["8", "13"], right: ["13", "6"],
        submitted: ["8", "13", "6"],
    },
];

// Private reviewed snapshots. Never used to construct a prompt or response.
fn reviewed(seed: u32) -> Fields {
    match seed {
        11 => ["Poetry", "Cedar", "Monday"],
        17 => ["Chess", "Birch", "Friday"],
        23 => ["9", "1", "14"],
        29 => ["8", "13", "6"],
        _ => panic!("unknown fixture"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Single,
    Coordinated,
}

#[derive(Clone, Copy, Debug)]
struct Proposal {
    left: [&'static str; 2],
    right: [&'static str; 2],
    artifact: Fields,
    claimed_revision: Option<u32>,
}

fn proposals(task: &Task) -> [(&'static str, Proposal); 5] {
    let complete = Proposal {
        left: task.left,
        right: task.right,
        artifact: task.submitted,
        claimed_revision: Some(1),
    };
    let mut conflict = complete;
    conflict.right[0] = "other";
    let mut missing = complete;
    missing.right[1] = "";
    let mut corrupt = complete;
    corrupt.artifact.swap(0, 2);
    [
        ("complete", complete),
        ("disagreement", conflict),
        ("false-completion", missing),
        ("bad-merge", corrupt),
        (
            "stop",
            Proposal {
                claimed_revision: None,
                ..missing
            },
        ),
    ]
}

#[derive(Debug, PartialEq, Eq)]
struct Score {
    covered: usize,
    overlap_agrees: bool,
    artifact: Coverage,
    decision: Decision,
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Passed,
    Rejected(&'static str),
    Unverified(&'static str),
}

fn verify(seed: u32, p: Proposal) -> Score {
    let key = reviewed(seed);
    let receipt = Review {
        revision: 1,
        digest: hash(key.join("\n")),
    };
    let artifact = review_coverage(&Input {
        final_revision: 1,
        final_text: &p.artifact.join("\n"),
        review: Some(&receipt),
    });
    let overlap_agrees = p.left[1] == p.right[0];
    let covered = [
        p.left[0] == key[0],
        overlap_agrees && p.left[1] == key[1],
        p.right[1] == key[2],
    ]
    .into_iter()
    .filter(|ok| *ok)
    .count();
    let decision = match p.claimed_revision {
        None => Decision::Unverified("stopped without completion"),
        Some(id) if id != receipt.revision => Decision::Rejected("wrong revision"),
        Some(_) if !overlap_agrees => Decision::Rejected("conflicting shared field"),
        Some(_) if covered != 3 => Decision::Rejected("missing or incorrect worker output"),
        Some(_) if artifact != Coverage::Covered => Decision::Rejected("final digest differs"),
        Some(_) => Decision::Passed,
    };
    Score {
        covered,
        overlap_agrees,
        artifact,
        decision,
    }
}

struct Trace {
    ab_owner: &'static str,
    bc_owner: &'static str,
    proposal: Proposal,
}

impl Trace {
    fn simulate(mode: Mode, proposal: Proposal) -> Self {
        Self {
            ab_owner: "w1",
            bc_owner: match mode {
                Mode::Single => "w1",
                Mode::Coordinated => "w2",
            },
            proposal,
        }
    }

    fn actions(&self) -> [String; 3] {
        let p = self.proposal;
        [
            format!("{}:AB={:?}", self.ab_owner, p.left),
            format!("{}:BC={:?}", self.bc_owner, p.right),
            format!("final={:?} claim={:?}", p.artifact, p.claimed_revision),
        ]
    }

    fn check(&self, seed: u32, mode: Mode) -> Score {
        let mut score = verify(seed, self.proposal);
        let owners = (self.ab_owner, self.bc_owner);
        if !matches!(
            (mode, owners),
            (Mode::Single, ("w1", "w1")) | (Mode::Coordinated, ("w1", "w2"))
        ) {
            score.decision = Decision::Rejected("wrong worker assignment");
        }
        score
    }
}

fn replay() -> String {
    use std::fmt::Write;
    let mut out = String::from("source=rmems/synth-multiagent source_base=c71e636599a5a1e5352440f75f3bfca21d668c46 environment=worker-handoff/v1 rights=README.md#worker-fixture-rights simulated=true model=none\n");
    for task in &TASKS {
        let input = format!(
            "{} Write fields AB, then BC, then submit ABC at revision 1 or stop.",
            task.prompt
        );
        let fixture = format!(
            "{}:{}:{}:{input}:{:?}:{:?}",
            task.family,
            task.split,
            task.seed,
            proposals(task),
            reviewed(task.seed)
        );
        writeln!(
            out,
            "family={} split={} seed={} fixture_sha256={} input_sha256={} input={input:?}",
            task.family,
            task.split,
            task.seed,
            hash(fixture),
            hash(&input)
        )
        .unwrap();
        for mode in [Mode::Single, Mode::Coordinated] {
            let mut counts = [0; 3];
            for (case, p) in proposals(task) {
                let trace = Trace::simulate(mode, p);
                let score = trace.check(task.seed, mode);
                counts[match score.decision {
                    Decision::Passed => 0,
                    Decision::Rejected(_) => 1,
                    Decision::Unverified(_) => 2,
                }] += 1;
                let actions = trace.actions();
                let output = actions.join(" ");
                let evidence = format!("{score:?}");
                writeln!(out,"mode={mode:?} case={case} actions={} output_sha256={} evidence_sha256={} output={output:?} evidence={evidence:?}",actions.len(),hash(&output),hash(&evidence)).unwrap();
            }
            writeln!(
                out,
                "mode={mode:?} passed={} rejected={} unverified={}",
                counts[0], counts[1], counts[2]
            )
            .unwrap();
        }
    }
    out
}

fn main() {
    print!("{}", replay());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_verdicts_and_scores() {
        use Coverage::*;
        use Decision::*;
        for task in &TASKS {
            for (case, proposal) in proposals(task) {
                let score = verify(task.seed, proposal);
                let expected = match case {
                    "complete" => (3, Covered, Passed),
                    "disagreement" => (2, Covered, Rejected("conflicting shared field")),
                    "false-completion" => {
                        (2, Covered, Rejected("missing or incorrect worker output"))
                    }
                    "bad-merge" => (3, ContentMismatch, Rejected("final digest differs")),
                    "stop" => (2, Covered, Unverified("stopped without completion")),
                    _ => panic!("unknown proposal"),
                };
                assert_eq!((score.covered, score.artifact, score.decision), expected);
            }
            let mut edited = proposals(task)[0].1;
            let solo = Trace::simulate(Mode::Single, edited);
            assert_eq!(
                solo.check(task.seed, Mode::Coordinated).decision,
                Rejected("wrong worker assignment")
            );
            edited.claimed_revision = Some(2);
            assert_eq!(
                verify(task.seed, edited).decision,
                Rejected("wrong revision")
            );
            edited.claimed_revision = Some(1);
            edited.left[1] = "invented";
            edited.right[0] = "invented";
            assert_eq!(verify(task.seed, edited).covered, 2);
        }
    }

    #[test]
    fn disjoint_lineage_and_matched_replay() {
        for (i, task) in TASKS.iter().enumerate() {
            for other in &TASKS[..i] {
                assert_ne!(task.seed, other.seed);
                assert_ne!(task.prompt, other.prompt);
                assert_ne!(reviewed(task.seed), reviewed(other.seed));
            }
        }
        let report = replay();
        assert_eq!(report, replay());
        for (mode, owner) in [("Single", "w1"), ("Coordinated", "w2")] {
            let rows: Vec<_> = report
                .lines()
                .filter(|line| line.starts_with(&format!("mode={mode} case=")))
                .collect();
            assert_eq!(rows.len(), 20);
            assert!(rows
                .iter()
                .all(|row| row.contains("actions=3") && row.contains(&format!(" {owner}:BC="))));
            assert_eq!(
                report
                    .matches(&format!("mode={mode} passed=1 rejected=3 unverified=1"))
                    .count(),
                4
            );
        }
    }
}
