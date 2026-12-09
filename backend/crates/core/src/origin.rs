//! Where a save or an edit came from (PRD FR-7.94 to FR-7.96, plan 113 Section 17, Code Standards
//! Q2 and Q12). A screen saves with the origin `screen`, which is also what a command with no
//! origin means, so every existing call and test is unchanged. The question panel saves the entry
//! card the Owner pressed محفوظ کریں on with the origin `assistant` and the number of that draft.
//!
//! Every command that saves or edits an entry takes it as its optional `origin` argument, next to
//! `afterHours`. A command that cancels, undoes, makes inactive or active, moves to the dead amount,
//! closes or reopens a day or a month, or touches بکری refuses the origin `assistant` (the codes
//! `ERR_ASSISTANT_CANNOT_CANCEL` and `ERR_ASSISTANT_NO_BIKRI`).
//!
//! Example: the card of a وصولی has the draft `d-7`. The panel calls
//! `vouchers_save_receipt { input, origin: { kind: "assistant", draft_id: "d-7" } }`. The audit row
//! of the save reads `{ "origin": "assistant", "draft_id": "d-7", ... }`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{ErrorCode, FieldError};

/// The longest draft number.
pub const MAX_DRAFT_ID_CHARS: usize = 64;

/// The field name of an origin error, and of the command argument.
pub const ORIGIN_FIELD: &str = "origin";
/// The field name of a draft number error.
pub const DRAFT_ID_FIELD: &str = "origin.draft_id";

/// The audit key that says where a save came from.
pub const AUDIT_ORIGIN_KEY: &str = "origin";
/// The audit key of the draft number.
pub const AUDIT_DRAFT_KEY: &str = "draft_id";
/// The value of [`AUDIT_ORIGIN_KEY`] for a save from the question panel.
pub const AUDIT_ORIGIN_ASSISTANT: &str = "assistant";

/// Where a save or an edit came from. On the wire: `{ "kind": "screen" }` or
/// `{ "kind": "assistant", "draft_id": "...", "reason": "...", "sign": "...", "code": "..." }`.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// A normal screen. The default when no origin is sent.
    #[default]
    Screen,
    /// The entry card of the question panel, saved by the Owner's press. The draft number is
    /// kept in the audit row (FR-7.94).
    Assistant {
        /// The number of the draft that was saved: 1 to 64 of `a-z A-Z 0-9 _ -`.
        draft_id: String,
        /// Why the entry is edited, typed in the card. Needed, with the sign, when the draft is an
        /// edit, on any day (PRD FR-7.95, plan 113 rule W5). Never sent to the model.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        reason: Option<String>,
        /// The Owner's sign (دستخط), typed in the card's masked box. Needed with the reason when
        /// the draft is an edit. A secret: never logged, never stored (plan 113 rule W11).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        sign: Option<String>,
        /// The partner code, typed in the card's masked box. Needed with the reason and the sign
        /// when a سرمایہ entry is edited, even while the partner section is open (PRD FR-7.95).
        /// A secret like the sign.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        code: Option<String>,
    },
}

impl std::fmt::Debug for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Origin::Screen => f.write_str("Screen"),
            Origin::Assistant {
                draft_id, reason, ..
            } => f
                .debug_struct("Assistant")
                .field("draft_id", draft_id)
                .field("reason", reason)
                .field("sign", &"[hidden]")
                .finish(),
        }
    }
}

impl Origin {
    /// True for the question panel.
    #[must_use]
    pub fn is_assistant(&self) -> bool {
        matches!(self, Origin::Assistant { .. })
    }

    /// The draft number of an assistant origin, as it was sent. A `screen` origin has none.
    #[must_use]
    pub fn draft_id(&self) -> Option<&str> {
        match self {
            Origin::Assistant { draft_id, .. } => Some(draft_id),
            Origin::Screen => None,
        }
    }

    /// Checks the draft number: 1 to 64 characters of `a-z A-Z 0-9 _ -`, so the audit log only
    /// ever keeps a clean one.
    ///
    /// # Errors
    /// `ERR_REQUIRED` (an empty draft number) or `ERR_FORMAT_INVALID` (too long, or a character
    /// outside the list), on the field `origin.draft_id`.
    pub fn check(&self) -> Result<(), FieldError> {
        let Some(draft_id) = self.draft_id() else {
            return Ok(());
        };
        if draft_id.is_empty() {
            return Err(FieldError::new(ErrorCode::ErrRequired, DRAFT_ID_FIELD));
        }
        if !draft_id_is_valid(draft_id) {
            return Err(FieldError::new(ErrorCode::ErrFormatInvalid, DRAFT_ID_FIELD));
        }
        Ok(())
    }
}

/// True for a draft number the audit log may keep.
#[must_use]
pub fn draft_id_is_valid(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= MAX_DRAFT_ID_CHARS
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_shape() {
        let screen: Origin = serde_json::from_str(r#"{"kind":"screen"}"#).unwrap();
        assert_eq!(screen, Origin::Screen);
        let panel: Origin =
            serde_json::from_str(r#"{"kind":"assistant","draft_id":"d-7"}"#).unwrap();
        assert_eq!(
            panel,
            Origin::Assistant {
                draft_id: "d-7".into(),
                reason: None,
                sign: None,
                code: None,
            }
        );
        assert!(panel.is_assistant() && !screen.is_assistant());
        assert_eq!(
            serde_json::to_string(&panel).unwrap(),
            r#"{"kind":"assistant","draft_id":"d-7"}"#
        );
    }

    #[test]
    fn the_sign_never_shows_in_debug() {
        let panel = Origin::Assistant {
            draft_id: "d-7".into(),
            reason: Some("ریٹ غلط تھا".into()),
            sign: Some("adnan".into()),
            code: Some("4826".into()),
        };
        let text = format!("{panel:?}");
        assert!(!text.contains("adnan"), "{text}");
        assert!(!text.contains("4826"), "{text}");
        let wire: Origin = serde_json::from_str(
            r#"{"kind":"assistant","draft_id":"d-7","reason":"r","sign":"adnan"}"#,
        )
        .unwrap();
        assert!(matches!(wire, Origin::Assistant { sign: Some(_), .. }));
    }

    #[test]
    fn draft_ids() {
        assert!(draft_id_is_valid("d-7"));
        assert!(draft_id_is_valid(&"a".repeat(64)));
        assert!(!draft_id_is_valid(""));
        assert!(!draft_id_is_valid(&"a".repeat(65)));
        assert!(!draft_id_is_valid("a b"));
        assert!(!draft_id_is_valid("اکرم"));
        assert_eq!(Origin::Screen.draft_id(), None);
        assert!(Origin::Screen.check().is_ok());
        let bad = |id: &str| {
            Origin::Assistant {
                draft_id: id.into(),
                reason: None,
                sign: None,
                code: None,
            }
            .check()
        };
        assert!(bad("d-7").is_ok());
        assert_eq!(bad("").unwrap_err().code, ErrorCode::ErrRequired);
        assert_eq!(bad("a b").unwrap_err().code, ErrorCode::ErrFormatInvalid);
        assert_eq!(bad("a b").unwrap_err().field, DRAFT_ID_FIELD);
    }
}
