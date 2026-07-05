//! Minimal restoration of the `v16_kani_api` module referenced by `src/v16.rs`
//! (`#[cfg(any(kani, feature = "fuzz"))] mod v16_kani_api; pub use v16_kani_api::*;`).
//!
//! CONTEXT: the referenced file `src/v16_kani_api.rs` — and its companion
//! `src/v16_proofs.rs` — are absent from the tree (see issue #25). Because
//! `feature = "fuzz"` turns on the `mod v16_kani_api;` gate, their absence makes
//! `cargo test --features "fuzz"` (and every `cfg(kani)` build) fail to compile,
//! which silently disables the entire engine assurance suite.
//!
//! SCOPE OF THIS FILE — deliberately minimal and faithful. The `#[cfg]`-gated
//! `test`/`fuzz` suites (`tests/v16_spec_tests.rs`, `tests/v16_fuzzing.rs`,
//! `tests/resolved_insolvent_fuzz.rs`) reference exactly three `kani_*` symbols:
//! `kani_try_empty`, `kani_permissionless_crank`, `kani_charge_account_fee`.
//! This file restores only those three, each a zero-risk wrapper:
//!   * `kani_try_empty`          — verbatim body of the `#[cfg(kani)]`-gated
//!                                 `PortfolioAccountV16Account::try_empty`.
//!   * `kani_permissionless_crank` / `kani_charge_account_fee`
//!                               — pure forwarders to the `pub(crate)`/private
//!                                 `permissionless_crank_not_atomic` /
//!                                 `charge_account_fee_not_atomic`, exactly as the
//!                                 crank doc comment prescribes.
//! No engine logic is fabricated or altered; `v16.rs` is untouched.
//!
//! NOT RESTORED HERE — intentionally. The `#![cfg(kani)]` proof harnesses
//! (`tests/proofs_v16.rs`, `tests/proofs_v16_arithmetic.rs`) consume a much larger
//! `kani_*` surface (`kani_add_open_interest_for_new_position`,
//! `kani_source_domain_slot_or_insert`, `kani_validate_source_credit_shape_with_market`,
//! `kani_trade_signed_size_deltas`, `kani_scaled_adl_delta_fast`, … dozens more),
//! plus the separate `src/v16_proofs.rs`. Those should be restored from git history
//! rather than reconstructed here — guessing each proof shim risks it silently
//! diverging from the internal function it is meant to mirror. This file makes the
//! `cargo test --features "fuzz"` suites build and run again; the Kani layer still
//! needs the original files.

// This module is a child of `crate::v16`, so `super::*` names the engine module
// and `pub(crate)` / ancestor-private items are all reachable from here.

/// Verbatim stand-in for the `#[cfg(kani)]`-gated
/// `PortfolioAccountV16Account::try_empty` (body copied unchanged).
pub fn kani_try_empty(
    header: super::ProvenanceHeaderV16Account,
) -> super::V16Result<super::PortfolioAccountV16Account> {
    let mut out = super::PortfolioAccountV16Account::default();
    out.init_empty_in_place(header)?;
    Ok(out)
}

impl<'a, T> super::MarketGroupV16ViewMut<'a, T> {
    /// Pure forwarder to the `pub(crate)` `permissionless_crank_not_atomic`,
    /// the documented integration-access path for the proof/fuzz suites.
    pub fn kani_permissionless_crank(
        &mut self,
        account: &mut super::PortfolioV16ViewMut<'_>,
        request: super::PermissionlessCrankRequestV16,
    ) -> super::V16Result<super::PermissionlessProgressOutcomeV16> {
        self.permissionless_crank_not_atomic(account, request)
    }

    /// Pure forwarder to the private `charge_account_fee_not_atomic`.
    pub fn kani_charge_account_fee(
        &mut self,
        account: &mut super::PortfolioV16ViewMut<'_>,
        requested_fee: u128,
    ) -> super::V16Result<u128> {
        self.charge_account_fee_not_atomic(account, requested_fee)
    }
}
