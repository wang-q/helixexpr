// Compare dynamic date formats and values at UTF-8 boundaries.
use helixexpr::{Program, Value, parse};
use std::{
    fs::File,
    io::{BufWriter, Write},
};

fn compare(
    out: &mut impl Write,
    p: &Program,
    opt: &Program,
    input: &[Value],
    span: std::ops::Range<usize>,
) -> usize {
    let result = p.eval(input);
    let optimized = opt.eval(input);
    assert_eq!(result, optimized, "{input:?}");
    if let Err(error) = &result {
        assert_eq!(error.span, span, "{input:?}");
    }
    let show = |result: &Result<Option<Value>, helixexpr::Error>| match result {
        Ok(value) => format!("{value:?}"),
        Err(error) => format!("{:?}", error.kind),
    };
    writeln!(out, "{}\n{}", show(&result), show(&optimized)).unwrap();
    usize::from(result.is_ok())
}
fn main() {
    let base = [
        "%+",
        "%D %T %z",
        "%F %T",
        "%Y-%m-%d",
        "%Y%m%d%H%M%S%.f",
        "%s%.9f",
        "%n%%%0s%_s",
        "%-s/%_s",
        "%F %T%:z %s",
        "%s %F %T",
        "%s %s",
        "%s %S %z",
        "%s Z",
        "%s %Z",
        "%s/%",
        "%s",
        "%0s",
        "%F %T%Z",
        "%F %T%:::z",
        "%s%.f%z",
        "前%-s中%0s尾",
        "%Y-%j %T",
        "%G-W%V-%u %T",
        "%a %b %e %T %Y",
        "%P%I:%M:%S",
        "%s%%s",
        "%s%t%z",
        "%c",
        "%Q",
        "%",
        "",
        "%t",
    ];
    let data = [
        "2024-02-29T23:59:59.999Z",
        "1969-12-31T23:59:59Z",
        "2024-02-29T23:59:60.001+01:00",
        "2024-02-29 23:59:59 +0000",
        "2024-02-29 23:59:59 UTC",
        "2024-02-29",
        "1969-12-31",
        "1969-365 23:59:59",
        "2024-31-01 23:59:59",
        "2024-060 23:59:59",
        "2024-W09-4 23:59:59",
        "Sun Feb 29 23:59:59 2024",
        "Thu Feb 29 23:59:59 2024",
        "11:22:33",
        "pm11:22:33",
        "20240229235959.999999999",
        "02/29/24 23:59:59 +0000",
        "2024-02-29 23:59:59 +0059",
        "2024-01-01 00:00:00+00:00 1704067200",
        "-1 1969-12-31 23:59:59",
        "+1",
        "1",
        " 1",
        "1/",
        "1 1",
        " -1 -1",
        "-1 -2",
        "-1.999999999+00:00",
        "\t-0001",
        "-9223372036854775808",
        "9223372036854775807",
        "-9223372036854775809",
        "9223372036854775808",
        "",
        "前-1中-00000001尾",
        "-1.000000000",
        "-1.999999999",
        "0.000000000",
        "-1 0",
        "\t%-00000001-1",
        "-　1",
        "😀",
    ];
    // Independently mutate the data and format at each UTF-8 boundary.
    let mutate = |text: &str| {
        let mut result = vec![text.to_owned()];
        for i in text.char_indices().map(|(i, _)| i).chain([text.len()]) {
            result.push(text[..i].to_owned());
            result.push(format!("{}x{}", &text[..i], &text[i..]));
        }
        result
    };
    let call = if helixexpr::builtin_arity("date:parse").is_some() {
        "date:parse"
    } else {
        "strptime"
    };
    let source = format!("'前🦊'; {call}(@data,@fmt)");
    let span = 11..source.find('(').unwrap();
    let e = parse(&source).unwrap();
    let p = e.bind(&["data", "fmt"]).unwrap();
    let opt = p.optimized();
    let mut out = BufWriter::new(std::io::stdout().lock());
    let paths = std::env::var_os("HELIXEXPR_PROBE_INPUTS").unwrap();
    let mut inputs = BufWriter::new(File::create(paths).unwrap());
    let mut count = 0;
    let mut successes = 0;
    for (expand_format, expand_data) in [(true, false), (false, true)] {
        let formats: Vec<_> = base
            .into_iter()
            .flat_map(|s| {
                if expand_format {
                    mutate(s)
                } else {
                    vec![s.to_owned()]
                }
            })
            .map(|s| Value::Text(s.into()))
            .collect();
        let samples: Vec<_> = data
            .into_iter()
            .flat_map(|s| {
                if expand_data {
                    mutate(s)
                } else {
                    vec![s.to_owned()]
                }
            })
            .map(|s| Value::Text(s.into()))
            .collect();
        for f in &formats {
            for d in &samples {
                let input = [d.clone(), f.clone()];
                writeln!(inputs, "{input:?}").unwrap();
                successes += compare(&mut out, &p, &opt, &input, span.clone());
                count += 1;
            }
        }
    }
    inputs.flush().unwrap();
    out.flush().unwrap();
    eprintln!(
        "{count} inputs, {successes} successes, {} failures",
        count - successes
    );
}
