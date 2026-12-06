//! Budget boundary courts for `graphlaw::hooks`: each reachable cap is hit at
//! its maximum (admitted) and at maximum + 1 (refused with the exact kind and
//! limit name read from `src/hooks.rs`).
//!
//! Unreachable-by-construction caps (derived from the code, not tested here):
//! - `MAX_FIRINGS` (10_000): the `hook_work_quads` budget (200_000) is charged
//!   before the firing is built and each firing adds >= 2 marker quads, so
//!   cumulative work exceeds 200_000 near firing ~450, long before 10_000.
//! - `MAX_STATE_QUADS` (1_000_000): a firing may add <= MAX_ADDED_QUADS, so
//!   reaching it needs an input state > 997k quads, which already exceeds
//!   `MAX_WORK_QUADS` on the first firing.
//! - `MAX_STATE_QUOTAS` does not exist in `src/hooks.rs`.

use std::sync::mpsc;
use std::time::Duration;

use graphlaw::dialect::{Dialect, RefusalKind};
use graphlaw::hooks::{HookPack, MAX_ADDED_QUADS, MAX_ROUNDS, MAX_WORK_QUADS};
use graphlaw::law::LawState;

const KH: &str = "http://seanchatmangpt.github.io/graphlaw/kh#";
const HANDLER: &str = "http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct";

type Outcome = Result<(usize, usize, String), (RefusalKind, String)>;

/// Run on a worker thread with a 20s recv_timeout; summarize to Send data.
fn run_bounded(pack_ttl: String, state_bytes: Vec<u8>, dialect: Dialect) -> Outcome {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let out: Outcome = (|| {
            let pack_state = LawState::parse(pack_ttl.as_bytes(), Dialect::Turtle, None)
                .map_err(|r| (r.kind, r.to_string()))?;
            let pack = HookPack::load(&pack_state).map_err(|r| (r.kind, r.to_string()))?;
            let state = LawState::parse(&state_bytes, dialect, None)
                .map_err(|r| (r.kind, r.to_string()))?;
            let m = pack
                .materialize(&state)
                .map_err(|r| (r.kind, r.message.to_string()))?;
            Ok((m.firings.len(), m.rounds, m.state.id().to_string()))
        })();
        let _ = tx.send(out);
    });
    rx.recv_timeout(Duration::from_secs(20))
        .expect("hook materialize exceeded 20s")
}

fn pack(trigger: &str, construct: &str) -> String {
    format!(
        "@prefix kh: <{KH}> .\n\
         <https://e/h> a kh:Hook ; kh:name \"h\" ; kh:kind \"sparql\" ; kh:effect \"emit-delta\" ;\n\
           kh:query \"\"\"{trigger}\"\"\" ; kh:action <https://e/a> .\n\
         <https://e/a> a kh:Action ; kh:handler <{HANDLER}> ; kh:query \"\"\"{construct}\"\"\" .\n"
    )
}

const ONE_ROW_STATE: &[u8] = b"<https://e/x> <https://e/t> <https://e/v> .\n";
const ONE_ROW_TRIGGER: &str = "SELECT ?x WHERE { ?x <https://e/t> <https://e/v> }";

// ---------- MAX_ROUNDS ----------

/// Chain of `edges` next-links; each round extends reachability by one hop.
fn chain_outcome(edges: usize) -> Outcome {
    let mut nt = String::from("<https://e/n0> <https://e/reach> <https://e/n0> .\n");
    for i in 0..edges {
        nt.push_str(&format!(
            "<https://e/n{i}> <https://e/next> <https://e/n{}> .\n",
            i + 1
        ));
    }
    let p = pack(
        "SELECT ?o WHERE { <https://e/n0> <https://e/reach> ?m . ?m <https://e/next> ?o }",
        "CONSTRUCT { <https://e/n0> <https://e/reach> ?o } WHERE { ?m <https://e/next> ?o }",
    );
    run_bounded(p, nt.into_bytes(), Dialect::NTriples)
}

#[test]
fn rounds_at_max_reaches_fixpoint() {
    // MAX_ROUNDS-1 progressing rounds + 1 quiescent round == MAX_ROUNDS.
    let (firings, rounds, _) = chain_outcome(MAX_ROUNDS - 1).expect("admitted at max");
    assert_eq!(firings, MAX_ROUNDS - 1);
    assert_eq!(rounds, MAX_ROUNDS);
}

#[test]
fn rounds_at_max_plus_one_refused_non_fixpoint() {
    let (kind, msg) = chain_outcome(MAX_ROUNDS).expect_err("refused at max+1");
    assert_eq!(kind, RefusalKind::Unsupported);
    assert!(
        msg.contains(&format!("did not reach a fixpoint in {MAX_ROUNDS} rounds")),
        "{msg}"
    );
}

// ---------- MAX_ADDED_QUADS ----------

/// One firing whose CONSTRUCT emits `n` distinct triples (+2 marker quads).
fn added_outcome(n: usize) -> Outcome {
    let template: String = (0..n)
        .map(|i| format!("<https://e/a> <https://e/p{i}> <https://e/b> . "))
        .collect();
    let p = pack(
        ONE_ROW_TRIGGER,
        &format!("CONSTRUCT {{ {template} }} WHERE {{ ?x <https://e/t> <https://e/v> }}"),
    );
    run_bounded(p, ONE_ROW_STATE.to_vec(), Dialect::NTriples)
}

#[test]
fn added_quads_at_max_admitted() {
    // added = n + 2 marker quads == MAX_ADDED_QUADS.
    let (firings, _, _) = added_outcome(MAX_ADDED_QUADS - 2).expect("admitted at max");
    assert_eq!(firings, 1);
}

#[test]
fn added_quads_at_max_plus_one_refused() {
    let (kind, msg) = added_outcome(MAX_ADDED_QUADS - 1).expect_err("refused at max+1");
    assert_eq!(kind, RefusalKind::ResourceLimit);
    assert!(msg.contains("hook_added_quads"), "{msg}");
    assert!(
        msg.contains(&format!("{} > {MAX_ADDED_QUADS}", MAX_ADDED_QUADS + 1)),
        "{msg}"
    );
}

// ---------- MAX_WORK_QUADS ----------

/// State of exactly `total` quads; one trigger row; CONSTRUCT matches nothing,
/// so the single firing charges `total` to the work budget and adds only markers.
fn work_outcome(total: usize) -> Outcome {
    let mut nt = String::with_capacity(total * 48);
    nt.push_str("<https://e/x> <https://e/t> <https://e/v> .\n");
    for i in 0..total - 1 {
        nt.push_str(&format!("<https://e/s{i}> <https://e/f> <https://e/o> .\n"));
    }
    let p = pack(
        ONE_ROW_TRIGGER,
        "CONSTRUCT { ?x <https://e/q> <https://e/z> } WHERE { ?x <https://e/none> <https://e/z> }",
    );
    run_bounded(p, nt.into_bytes(), Dialect::NTriples)
}

// Each firing charges the trigger SELECT scan and the action scan, i.e. 3 x state quads + 2 marker
// quads (measured: a 100_000-quad state reports 300_002), so the boundary state is MAX/3.
#[test]
fn work_quads_at_max_admitted() {
    let (firings, _, _) = work_outcome(MAX_WORK_QUADS / 3).expect("admitted at max");
    assert_eq!(firings, 1);
}

#[test]
fn work_quads_at_max_plus_one_refused() {
    let (kind, msg) = work_outcome(MAX_WORK_QUADS / 3 + 1).expect_err("refused at max+1");
    assert_eq!(kind, RefusalKind::ResourceLimit);
    assert!(msg.contains("hook_work_quads"), "{msg}");
    assert!(
        msg.contains(&format!("{} > {MAX_WORK_QUADS}", MAX_WORK_QUADS + 3)),
        "{msg}"
    );
}

// ---------- seen-marker skip ----------

#[test]
fn seen_marker_skips_refiring_on_saturated_state() {
    // Fresh run fires once; feeding its saturated output state back in fires
    // nothing and leaves the state identity unchanged.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let p = pack(
            ONE_ROW_TRIGGER,
            "CONSTRUCT { ?x <https://e/q> <https://e/z> } WHERE { ?x <https://e/t> <https://e/v> }",
        );
        let out: Result<(usize, usize, String, String), String> = (|| {
            let pack_state =
                LawState::parse(p.as_bytes(), Dialect::Turtle, None).map_err(|r| r.to_string())?;
            let hooks = HookPack::load(&pack_state).map_err(|r| r.to_string())?;
            let s0 = LawState::parse(ONE_ROW_STATE, Dialect::NTriples, None)
                .map_err(|r| r.to_string())?;
            let first = hooks.materialize(&s0).map_err(|r| r.to_string())?;
            let second = hooks.materialize(&first.state).map_err(|r| r.to_string())?;
            Ok((
                first.firings.len(),
                second.firings.len(),
                first.state.id().to_string(),
                second.state.id().to_string(),
            ))
        })();
        let _ = tx.send(out);
    });
    let (f1, f2, id1, id2) = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("exceeded 20s")
        .expect("materialize");
    assert_eq!(f1, 1);
    assert_eq!(f2, 0, "seen marker must suppress re-firing");
    assert_eq!(id1, id2);
}
