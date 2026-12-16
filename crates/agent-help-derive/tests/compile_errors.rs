//! What the compiler says of an enum `#[derive(Help)]` refuses, and where it
//! points. Here rather than beside agent-help's tests: trybuild builds the
//! crate's dependencies afresh for its cases, and agent-help's are many.

#[test]
fn compile_errors() {
    trybuild::TestCases::new().compile_fail("tests/compile_fail/*.rs");
}
