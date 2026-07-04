//! OpenPerps AUDIT — C1 FIX PoC (BACKED, wrapper-buffer level). Real deposited holder,
//! real vault/c_tot conservation. Run:
//!   cargo test -p openperps-program --test poc_c1_recovery_exit_backed -- --nocapture
//!
//! Proves end-to-end through the wrapper helpers that after the C1 engine fix, a market
//! stuck in Recovery (with its insolvency worked through, count==0) winds down to Resolved
//! and a genuinely-deposited holder gets their collateral back via CloseResolved — the exit
//! that Recovery-being-terminal used to freeze forever.

use openperps_program::state::{
    activate_market_buffer, close_resolved_buffer, deposit_buffer, init_market_buffer,
    init_portfolio_buffer, market_account_size, market_engine_split_mut, portfolio_account_size,
    resolve_market_buffer, risk_tier,
};

const CAP: u32 = 2;
const DUMMY_AUTHORITY: [u8; 32] = [0xAA; 32];
const DUMMY_QUOTE_MINT: [u8; 32] = [0xBB; 32];
const DUMMY_VAULT: [u8; 32] = [0xCC; 32];
const DUMMY_VAULT_BUMP: u8 = 254;
const DUMMY_BASE_MINT: [u8; 32] = [0xDD; 32];
const DUMMY_ORACLE_KIND: u8 = 1;
const DUMMY_ORACLE_FEED_ID: [u8; 32] = [0xEE; 32];
const DUMMY_ORACLE_POOL: [u8; 32] = [0xF0; 32];
const RECOVERY: u8 = 2;

fn setup_market(buf: &mut [u8], mid: [u8; 32]) {
    init_market_buffer(
        buf, mid, CAP, DUMMY_AUTHORITY, DUMMY_QUOTE_MINT, DUMMY_VAULT, DUMMY_VAULT_BUMP,
        DUMMY_BASE_MINT, DUMMY_ORACLE_KIND, DUMMY_ORACLE_FEED_ID, DUMMY_ORACLE_POOL,
        risk_tier::STABLE,
    )
    .unwrap();
}

fn set_mode_recovery(market_buf: &mut [u8]) {
    let (header, _markets) = market_engine_split_mut(market_buf).unwrap();
    header.mode = RECOVERY;
}

fn build(mid: [u8; 32]) -> (Vec<u8>, Vec<u8>) {
    let mut market_buf = vec![0u8; market_account_size(CAP as usize).unwrap()];
    let mut holder_buf = vec![0u8; portfolio_account_size(CAP as usize).unwrap()];
    setup_market(&mut market_buf, mid);
    activate_market_buffer(&mut market_buf, 0, 100_000_000, 1).unwrap();
    init_portfolio_buffer(&mut holder_buf, mid, [1; 32], [2; 32]).unwrap();
    // Real deposit: collateral now backed in vault + c_tot (proper conservation).
    deposit_buffer(&mut market_buf, &mut holder_buf, 1_000_000).unwrap();
    (market_buf, holder_buf)
}

#[test]
fn recovery_holder_gets_collateral_back_after_wind_down() {
    // A genuinely-deposited holder in a market whose insolvency is worked through (no trade
    // -> negative_pnl_account_count == 0), then STUCK in Recovery.
    let (mut market_buf, mut holder_buf) = build([0xC1; 32]);
    set_mode_recovery(&mut market_buf);

    // Before the fix this reverts LockActive forever (Recovery terminal). With the fix, the
    // worked-through market winds down Recovery -> Resolved.
    let wind_down = resolve_market_buffer(&mut market_buf, 2);
    println!("Recovery market resolve (wind-down) = {wind_down:?}");
    assert!(wind_down.is_ok(), "worked-through Recovery market must wind down to Resolved");
    {
        let (header, _) = market_engine_split_mut(&mut market_buf).unwrap();
        assert_eq!(header.mode, 1, "market is now Resolved (exited Recovery)");
    }

    // The holder exits: CloseResolved returns their backed collateral (real payout).
    let payout = close_resolved_buffer(&mut market_buf, &mut holder_buf).unwrap();
    println!("holder CloseResolved payout = {payout} (deposited 1_000_000)");
    assert!(
        payout > 0,
        "the holder must recover real collateral after the wind-down (was frozen forever under C1)"
    );

    println!(
        "\nC1 FIX PROVEN (backed): a real deposited holder in a stuck-Recovery market recovered {payout} of collateral\n            after the Recovery -> Resolved wind-down. The permanent freeze is broken with real value out."
    );
}
