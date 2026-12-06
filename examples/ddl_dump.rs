//! Dump every ddl emitter's output for one fixture: `ddl_dump <fixture.ttl> <out-dir>`.
//! Tooling for reconciling the `ggen/ddl-planning` pack against the Rust emitters byte-for-byte.
//! A file whose emitter refuses is not written; the refusal goes to stderr.

use graphlaw::ddl::{
    arrow_schema, extract::extract, hddl, pddl, powl, rddl, storage_duckdb, storage_sql,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (fixture, out) = match (args.get(1), args.get(2)) {
        (Some(f), Some(o)) => (f, o),
        _ => {
            eprintln!("usage: ddl_dump <fixture.ttl> <out-dir>");
            std::process::exit(2);
        }
    };
    let ttl = std::fs::read_to_string(fixture).unwrap_or_else(|e| {
        eprintln!("read {fixture}: {e}");
        std::process::exit(2);
    });
    let model = extract(&ttl).unwrap_or_else(|e| {
        eprintln!("extract refused: {e}");
        std::process::exit(1);
    });
    std::fs::create_dir_all(out).unwrap_or_else(|e| {
        eprintln!("mkdir {out}: {e}");
        std::process::exit(2);
    });
    let outputs = [
        ("domain.pddl", pddl::emit_domain(&model)),
        ("problem.pddl", pddl::emit_problem(&model)),
        ("domain.hddl", hddl::emit_domain(&model)),
        ("domain.rddl", rddl::emit(&model)),
        ("net.powl", powl::emit(&model)),
        ("schema.postgres.sql", storage_sql::emit(&model)),
        ("schema.duckdb.ddl", storage_duckdb::emit(&model)),
        ("schema.arrow.json", arrow_schema::emit(&model)),
    ];
    for (name, res) in outputs {
        match res {
            Ok(text) => {
                if let Err(e) = std::fs::write(format!("{out}/{name}"), text) {
                    eprintln!("write {name}: {e}");
                    std::process::exit(2);
                }
            }
            Err(e) => eprintln!("REFUSED {name}: {e}"),
        }
    }
}
