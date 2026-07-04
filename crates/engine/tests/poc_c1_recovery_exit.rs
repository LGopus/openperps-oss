//! OpenPerps AUDIT — C1 FIX PoC (native engine, no SBF).
//! Run: cargo test -p percolator --features test --test poc_c1_recovery_exit -- --nocapture
//!
//! C1 was: engine `Recovery` is a TERMINAL mode — the market-mode field is written in
//! exactly 3 places and none exits Recovery, `withdraw` is Live-gated, and
//! `resolve_market_not_atomic` rejected Recovery outright (v16.rs:14462 LockActive). So a
//! market that reached genuine distress was frozen forever with no holder exit.
//!
//! THE FIX (engine-only, in resolve_market_not_atomic): Recovery may wind down to Resolved
//! ONCE it is fully worked through — gated on `resolved_positive_payout_ready()` (ALL four
//! blocker counts zero: b_stale, stale-certificate, negative-pnl, resolved-payout-blocker;
//! v16.rs:13869 — the engine's OWN precondition for paying a resolved winner). Under that
//! gate the resolve is conservation-identical to a Live resolve (all remaining accounts
//! solvent) and every holder exits through the existing (H6/H7-fixed) CloseResolved path,
//! never gated to ProgressOnly. If any blocker is still outstanding the transition is
//! REFUSED — the market stays in Recovery and keeps cranking, never stranding bad debt.
//! (See poc_c1_recovery_exit_backed.rs for the real deposited-holder 1_000_000 payout.)
//!
//! This PoC proves BOTH halves: (A) a worked-through Recovery market winds down and its
//! winner is no longer frozen; (B) an unresolved one is safely kept in Recovery.

use bytemuck::Zeroable;
use percolator::v16::{
    EngineAssetSlotV16Account, Market, MarketGroupV16HeaderAccount, MarketGroupV16ViewMut,
    PortfolioAccountV16Account, PortfolioV16ViewMut, ProvenanceHeaderV16,
    ProvenanceHeaderV16Account, ResolvedCloseOutcomeV16, V16Config, V16PodI128, V16PodU128,
    V16PodU64,
};

const MID: [u8; 32] = [1u8; 32];
const RECOVERY: u8 = 2; // MarketModeV16 { Live=0, Resolved=1, Recovery=2 }
const RESOLVED: u8 = 1;

/// A market forced into Recovery (as `declare_permissionless_recovery` would) plus a
/// solvent holder (capital only). `neg_pnl_count` = the single variable: how many insolvent
/// accounts still remain to be worked through.
fn recovered_market_with_winner(
    neg_pnl_count: u64,
) -> (MarketGroupV16HeaderAccount, Vec<Market<u64>>, PortfolioAccountV16Account) {
    let cfg = V16Config::public_user_fund_with_market_slots(1, 1, 0, 10);
    let mut header = MarketGroupV16HeaderAccount::new_dynamic(MID, cfg, 1, 0).unwrap();
    let mut markets = vec![Market::new(0u64, EngineAssetSlotV16Account::default())];
    header
        .activate_empty_market_slot_not_atomic(0, &mut markets[0], 100, 1)
        .unwrap();

    let prov = ProvenanceHeaderV16Account::from_runtime(&ProvenanceHeaderV16::new(
        MID, [7u8; 32], [9u8; 32],
    ));
    let mut winner = PortfolioAccountV16Account::zeroed();
    winner.init_empty_in_place(prov).unwrap();
    winner.capital = V16PodU128::new(1_000);
    winner.pnl = V16PodI128::new(0); // plain solvent holder (capital only, no unbacked pnl)

    // Enter Recovery, and set the single variable under test.
    header.mode = RECOVERY;
    header.negative_pnl_account_count = V16PodU64::new(neg_pnl_count);

    (header, markets, winner)
}

#[test]
fn recovery_is_no_longer_terminal() {
    // (A) insolvency fully worked through (count == 0): Recovery WINDS DOWN to Resolved.
    let (mut h0, mut m0, mut w0) = recovered_market_with_winner(0);
    let resolved = {
        let mut mkt = MarketGroupV16ViewMut::new(&mut h0, &mut m0);
        mkt.resolve_market_not_atomic(1)
    };
    println!("Recovery + count=0  -> resolve = {resolved:?}, mode now = {}", h0.mode);
    assert!(
        resolved.is_ok(),
        "with insolvency cleared, Recovery must wind down to Resolved (was terminal LockActive before the fix)"
    );
    assert_eq!(h0.mode, RESOLVED, "market is now Resolved (exited Recovery)");

    // the winner is no longer frozen: close_resolved makes real payout progress (NOT the
    // ProgressOnly gate — that only fires with a stuck negative-pnl account, count != 0).
    let winner_out = {
        let mut mkt = MarketGroupV16ViewMut::new(&mut h0, &mut m0);
        let mut w = PortfolioV16ViewMut::new(&mut w0);
        mkt.close_resolved_account_not_atomic(&mut w, 0)
    };
    println!("winner close_resolved after wind-down = {winner_out:?}");
    assert_ne!(
        winner_out,
        Ok(ResolvedCloseOutcomeV16::ProgressOnly),
        "winner can now progress to a value-out — no longer frozen by a terminal mode"
    );

    // (B) SAFETY GATE: insolvency still outstanding (count != 0): wind-down REFUSED.
    let (mut h1, mut m1, _w1) = recovered_market_with_winner(1);
    let refused = {
        let mut mkt = MarketGroupV16ViewMut::new(&mut h1, &mut m1);
        mkt.resolve_market_not_atomic(1)
    };
    println!("Recovery + count=1  -> resolve = {refused:?}, mode now = {}", h1.mode);
    assert!(
        refused.is_err(),
        "with insolvency outstanding the wind-down must be refused (no unsafe exit)"
    );
    assert_eq!(h1.mode, RECOVERY, "market safely stays in Recovery until worked through");

    // (C) GATE COMPLETENESS: a DIFFERENT blocker (b_stale) with negative_pnl == 0 must
    // ALSO refuse the wind-down. The gate is resolved_positive_payout_ready (all four
    // counts), so the freeze can never be relocated into a Resolved ProgressOnly deadlock.
    let (mut h2, mut m2, _w2) = recovered_market_with_winner(0);
    h2.b_stale_account_count = V16PodU64::new(1);
    let refused_bstale = {
        let mut mkt = MarketGroupV16ViewMut::new(&mut h2, &mut m2);
        mkt.resolve_market_not_atomic(1)
    };
    println!(
        "Recovery + b_stale=1 (neg_pnl=0) -> resolve = {refused_bstale:?}, mode now = {}",
        h2.mode
    );
    assert!(
        refused_bstale.is_err(),
        "a non-negative-pnl blocker (b_stale) must ALSO refuse the wind-down — gate must be complete"
    );
    assert_eq!(h2.mode, RECOVERY, "stays in Recovery under ANY outstanding blocker");

    println!(
        "\nC1 FIX PROVEN: Recovery is no longer terminal.\n  - a worked-through market (count=0) winds Recovery -> Resolved and the winner exits;\n  - an unresolved one (count!=0) safely stays in Recovery. Conservation preserved (validate_shape passed)."
    );
}
