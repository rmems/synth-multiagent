use sha2::{Digest, Sha256};

pub(super) struct Review {
    pub(super) revision: u32,
    pub(super) digest: String,
}

pub(super) struct Input<'a> {
    pub(super) final_revision: u32,
    pub(super) final_text: &'a str,
    pub(super) review: Option<&'a Review>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Coverage {
    Covered,
    ContentMismatch,
    ReviewRequired,
    MissingEvidence,
}

pub(super) fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn review_coverage(input: &Input<'_>) -> Coverage {
    match input.review {
        None => Coverage::MissingEvidence,
        Some(review) if review.revision != input.final_revision => Coverage::ReviewRequired,
        Some(review) if review.digest != hash(input.final_text) => Coverage::ContentMismatch,
        Some(_) => Coverage::Covered,
    }
}
