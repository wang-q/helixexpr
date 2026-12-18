// A deterministic transcript for comparing native and WASI builds.
#[path = "../tests/fixtures/tva_cases.rs"]
mod cases;
#[path = "../tests/fixtures/tva_rows.rs"]
mod rows;
use helix_expr::parse;

fn main() {
    cases::run(|source, _| {
        let result = parse(source)
            .and_then(|e| e.bind(&[]))
            .and_then(|p| p.eval(&[]));
        println!("pure\t{source:?}\t{result:?}");
    });
    rows::run(|headers, inputs, expressions| {
        let blanks = vec![""; inputs.len() - 1];
        let names = if headers.is_empty() { &blanks } else { headers };
        for (source, _) in expressions {
            let result = parse(source)
                .and_then(|e| e.bind_row(names, &[]))
                .and_then(|p| p.eval(inputs));
            println!("row\t{names:?}\t{inputs:?}\t{source:?}\t{result:?}");
        }
    });
}
