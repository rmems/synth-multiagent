#[path = "support/review.rs"]
mod review;
use review::{hash, review_coverage, Coverage, Input, Review};

use std::fmt::Write;

type Fields = [&'static str; 3];

struct Task {
    family: &'static str,
    split: &'static str,
    seed: u32,
    prompt: &'static str,
    // Two independently authored responses covering AB and BC.
    left: [&'static str; 2],
    right: [&'static str; 2],
}

impl Task {
    const fn new(
        family: &'static str,
        split: &'static str,
        seed: u32,
        prompt: &'static str,
        left: [&'static str; 2],
        right: [&'static str; 2],
    ) -> Self {
        Self {
            family,
            split,
            seed,
            prompt,
            left,
            right,
        }
    }
}

const NOTICE: &str = "notice-index/v1";
const STOCK: &str = "stock-balance/v1";
const TASKS: [Task; 4] = [
    Task::new(
        NOTICE,
        "development",
        11,
        "Extract event, room, weekday from: On Monday, Poetry meets in Cedar.",
        ["Poetry", "Cedar"],
        ["Cedar", "Monday"],
    ),
    Task::new(
        NOTICE,
        "held-out",
        17,
        "Extract event, room, weekday from: Birch hosts Chess every Friday.",
        ["Chess", "Birch"],
        ["Birch", "Friday"],
    ),
    Task::new(
        STOCK,
        "development",
        23,
        "Return closing counts for pens, pads, clips in order. Opening 7,4,9. Changes +2,-3,+5.",
        ["9", "1"],
        ["1", "14"],
    ),
    Task::new(
        STOCK,
        "held-out",
        29,
        "Return closing counts for cups, bowls, plates in order. Opening 12,6,8. Changes -4,+7,-2.",
        ["8", "13"],
        ["13", "6"],
    ),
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
        // Merge before injecting worker faults so coverage can fail independently.
        artifact: [task.left[0], task.left[1], task.right[1]],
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
    let decision = decide(
        p.claimed_revision,
        receipt.revision,
        overlap_agrees,
        covered,
        artifact,
    );
    Score {
        covered,
        overlap_agrees,
        artifact,
        decision,
    }
}

fn decide(
    claim: Option<u32>,
    revision: u32,
    agrees: bool,
    covered: usize,
    artifact: Coverage,
) -> Decision {
    match (claim, agrees, covered, artifact) {
        (None, ..) => Decision::Unverified("stopped without completion"),
        (Some(id), ..) if id != revision => Decision::Rejected("wrong revision"),
        (_, false, ..) => Decision::Rejected("conflicting shared field"),
        (_, _, 3, Coverage::Covered) => Decision::Passed,
        (_, _, 3, _) => Decision::Rejected("final digest differs"),
        _ => Decision::Rejected("missing or incorrect worker output"),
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

impl Task {
    fn write_header(&self, out: &mut String) {
        let input = format!(
            "{} Write fields AB, then BC, then submit ABC at revision 1 or stop.",
            self.prompt
        );
        let fixture = format!(
            "{}:{}:{}:{input}:{:?}:{:?}",
            self.family,
            self.split,
            self.seed,
            proposals(self),
            reviewed(self.seed)
        );
        writeln!(
            out,
            "family={} split={} seed={} fixture_sha256={} input_sha256={} input={input:?}",
            self.family,
            self.split,
            self.seed,
            hash(fixture),
            hash(&input)
        )
        .unwrap();
    }

    fn replay_mode(&self, mode: Mode, out: &mut String) {
        let mut passed = 0;
        let mut rejected = 0;
        let mut unverified = 0;
        for (case, proposal) in proposals(self) {
            let trace = Trace::simulate(mode, proposal);
            let score = trace.check(self.seed, mode);
            match score.decision {
                Decision::Passed => passed += 1,
                Decision::Rejected(_) => rejected += 1,
                Decision::Unverified(_) => unverified += 1,
            }
            let actions = trace.actions();
            let output = actions.join(" ");
            let evidence = format!("{score:?}");
            writeln!(
                out,
                "mode={mode:?} case={case} actions={} output_sha256={} evidence_sha256={} output={output:?} evidence={evidence:?}",
                actions.len(), hash(&output), hash(&evidence)
            ).unwrap();
        }
        writeln!(
            out,
            "mode={mode:?} passed={passed} rejected={rejected} unverified={unverified}"
        )
        .unwrap();
    }
}

fn replay() -> String {
    let mut out = String::from("source=rmems/synth-multiagent source_base=c71e636599a5a1e5352440f75f3bfca21d668c46 environment=worker-handoff/v1 rights=README.md#worker-fixture-rights simulated=true model=none\n");
    for task in &TASKS {
        task.write_header(&mut out);
        task.replay_mode(Mode::Single, &mut out);
        task.replay_mode(Mode::Coordinated, &mut out);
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
