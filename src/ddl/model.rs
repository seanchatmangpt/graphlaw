//! Emitter-neutral projection model. Every emitter is a pure function of `&Model`
//! (ARD-1): no clocks, no unordered iteration (all collections are `Vec`, sorted by
//! `extract`). Names are already identifier-safe after extraction.

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Model {
    pub name: String,
    pub types: Vec<TypeDecl>,
    pub objects: Vec<Obj>,
    pub predicates: Vec<Pred>,
    pub actions: Vec<Action>,
    pub tasks: Vec<Task>,
    pub methods: Vec<Method>,
    pub init: Vec<Lit>,
    pub goal: Vec<Lit>,
    pub shocks: Vec<Shock>,
    pub tables: Vec<Table>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeDecl {
    pub name: String,
    pub parent: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obj {
    pub name: String,
    pub ty: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pred {
    pub name: String,
    pub args: Vec<(String, String)>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lit {
    pub pred: String,
    pub args: Vec<String>,
    pub neg: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub pre: Vec<Lit>,
    pub eff: Vec<Lit>,
    pub duration: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    pub params: Vec<(String, String)>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Method {
    pub name: String,
    pub task: String,
    pub params: Vec<(String, String)>,
    pub pre: Vec<Lit>,
    /// (subtask-or-action name, argument variables), in declared order.
    pub subtasks: Vec<(String, Vec<String>)>,
    /// (before-index, after-index) ordering constraints over `subtasks`.
    pub order: Vec<(usize, usize)>,
}
/// Stochastic fluent for RDDL: Bernoulli probability in parts-per-million (integer, deterministic).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shock {
    pub pred: String,
    pub ppm: u32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub pred: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    /// XSD datatype local name (`string`, `integer`, `decimal`, `boolean`, `date`, `dateTime`, ...).
    pub xsd: String,
    pub not_null: bool,
    pub primary_key: bool,
    pub references: Option<(String, String)>,
}
