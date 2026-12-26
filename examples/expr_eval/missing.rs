//! Check results and evaluator work. No wall-clock measurements.
use helixexpr::{Value, Value::*, WorkBudget, parse};

fn measure(
    label: &str,
    source: &str,
    names: &[&str],
    columns: &[Value],
    expected: &Value,
) {
    let program = parse(source).unwrap().bind(names).unwrap();
    check_work(label, &program, columns, expected);
}

fn check_work(
    label: &str,
    program: &helixexpr::Program<'_>,
    columns: &[Value],
    expected: &Value,
) {
    let costs = [program, &program.optimized()].map(|p| {
        let mut work = WorkBudget::default();
        let before = work.remaining();
        let answer = p
            .eval_detailed_in(columns, &mut |_, _| unreachable!(), &mut work)
            .unwrap_or_else(|err| panic!("{label}: {err:?}"))
            .unwrap();
        assert!(answer == *expected, "{label}: wrong result");
        before - work.remaining()
    });
    assert_eq!(costs[0], costs[1]);
    println!("{label}: {} work units", costs[0]);
}

pub(super) fn compare() {
    flight_columns();
    field_history();
    nested_fields();
    path_lengths();
}

fn flight_columns() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs/data/nyc-flights-2013-01.tsv");
    let data = std::fs::read_to_string(file).unwrap();
    let mut lines = data.lines();
    let header = lines.next().unwrap();
    let column = |name| {
        let i = header.split('\t').position(|s| s == name).unwrap();
        lines
            .clone()
            .map(|line| match line.split('\t').nth(i).unwrap() {
                "" => None,
                n => Some(n.parse::<i64>().unwrap()),
            })
            .collect::<Vec<_>>()
    };
    let dep = column("dep_delay");
    let arr = column("arr_delay");
    let values = |xs: &[Option<i64>]| {
        List(
            xs.iter()
                .map(|x| x.map_or(Null, Int))
                .collect::<Vec<_>>()
                .into(),
        )
    };
    let inputs = [values(&dep), values(&arr)];
    sample_windows(&arr, &inputs[1]);
    let rows: Vec<_> = dep.iter().zip(&arr).map(|(&d, &a)| Some(a? - d?)).collect();
    let present = |xs: &[Option<i64>]| {
        xs.iter()
            .enumerate()
            .filter_map(|(i, &x)| Some((i, x?)))
            .collect::<Vec<_>>()
    };
    let complete = present(&rows);
    let departures = present(&dep);
    let arrivals = present(&arr);
    assert_eq!(
        (rows.len(), departures.len(), arrivals.len()),
        (27_004, 26_483, 26_398)
    );
    let pairs = departures.iter().zip(&arrivals);
    let wrong: Vec<_> = pairs.clone().map(|((_, d), (_, a))| Some(a - d)).collect();
    let changes: Vec<_> = complete.iter().map(|&(_, v)| Some(v)).collect();
    // Compare values only when the reference output has the same arrival IDs.
    assert!(
        complete
            .iter()
            .map(|x| x.0)
            .eq(arrivals.iter().map(|x| x.0))
    );
    assert_eq!(wrong.len(), changes.len());
    println!(
        "rows {}, departure {}, arrival {}, complete {}",
        rows.len(),
        departures.len(),
        arrivals.len(),
        complete.len()
    );
    println!(
        "different IDs {}, different values {}",
        pairs.filter(|(d, a)| d.0 != a.0).count(),
        wrong.iter().zip(&changes).filter(|(x, y)| x != y).count()
    );
    for (label, xs) in [("paired", &changes), ("separate", &wrong)] {
        println!(
            "{label}: sum {}, positive {}",
            xs.iter().flatten().sum::<i64>(),
            xs.iter().flatten().filter(|&&n| n > 0).count()
        );
    }
    let run = |label: &str, source: &str, expected: &Value| {
        measure(label, source, &["dep", "arr"], &inputs, expected)
    };
    let aligned =
        "zip(@dep,@arr) | map([d,a]=>if(is_null(@d) or is_null(@a),null,@a-@d))";
    run("keep positions", aligned, &values(&rows));
    let observed = values(&changes);
    run(
        "direct both",
        &format!("{aligned} as @s; [@s,filter(@s,x=>not is_null(@x))]"),
        &List([values(&rows), observed.clone()].into()),
    );
    let slots = List(
        rows.iter()
            .map(|d| List(d.iter().copied().map(Int).collect::<Vec<_>>().into()))
            .collect::<Vec<_>>()
            .into(),
    );
    let unchanged = changes.iter().filter(|d| **d == Some(0)).count();
    println!("unchanged delays: {unchanged}");
    let nonzero = values(
        &changes
            .iter()
            .map(|x| x.filter(|d| *d != 0))
            .collect::<Vec<_>>(),
    );
    for (label, body, expected) in [
        ("paired slots", "@lib(@dep,@arr,(d,a)=>@a-@d)", &slots),
        (
            "paired both",
            "@lib(@dep,@arr,(d,a)=>@a-@d) as @s; [map(@s,x=>first(@x)),flatten(@s)]",
            &List([values(&rows), observed.clone()].into()),
        ),
        (
            "paired aligned",
            "@lib(@dep,@arr,(d,a)=>@a-@d) | map(x=>first(@x))",
            &values(&rows),
        ),
        (
            "paired observed",
            "@lib(@dep,@arr,(d,a)=>@a-@d) | flatten()",
            &observed,
        ),
        (
            "paired nullable",
            "@lib(@dep,@arr,(d,a)=>if(@a==@d,null,@a-@d)) | flatten()",
            &nonzero,
        ),
    ] {
        measure_import(
            label,
            &[("paired.hxe", include_str!("../library/paired.hxe"))],
            body,
            &["dep", "arr"],
            &inputs,
            expected,
        );
    }
    let sum = changes.iter().flatten().sum::<i64>() as f64;
    run(
        "map then filter",
        &format!("{aligned} | filter(x=>not is_null(@x))"),
        &observed,
    );
    run(
        "flat_map wrapped",
        "zip(@dep,@arr) | flat_map([d,a]=>if(is_null(@d) or is_null(@a),[],[@a-@d]))",
        &observed,
    );
    run(
        "filter pairs then map",
        "zip(@dep,@arr) | filter([d,a]=>not (is_null(@d) or is_null(@a))) | map([d,a]=>@a-@d)",
        &observed,
    );
    run(
        "flat_map scalar",
        "zip(@dep,@arr) | flat_map([d,a]=>if(is_null(@d) or is_null(@a),[],@a-@d))",
        &observed,
    );
    run(
        "mean after filling gaps with zero",
        &format!("mean({aligned} | map(x=>default(@x,0)))"),
        &Float(sum / rows.len() as f64),
    );
    run(
        "mean with positions",
        &format!("mean({aligned})"),
        &Float(sum / changes.len() as f64),
    );
    run(
        "expand columns independently",
        "zip(flat_map(@dep,x=>list(@x)),flat_map(@arr,x=>list(@x))) | map([d,a]=>@a-@d)",
        &values(&wrong),
    );
    run(
        "filter columns independently",
        "zip(filter(@dep,x=>not is_null(@x)),filter(@arr,x=>not is_null(@x))) | map([d,a]=>@a-@d)",
        &values(&wrong),
    );
}

// Use the same sample statistic in all five versions. Keep the recorded
// order, including missing delays, and compute expectations outside the VM.
fn sample_windows(arrivals: &[Option<i64>], column: &Value) {
    const WIDTH: usize = 10;
    const STATS: (&str, &str) = (
        "sample_stats.hxe",
        include_str!("../library/sample_stats.hxe"),
    );
    let positional =
        "((xs,size,step)=>window(@xs,@size,step=@step) | map(@lib:summary)) as @roll;";
    let options = "((xs,size,opts)=>{
        assoc(@opts,'step') as @pair;
        if(count(@opts)==if(is_null(@pair),0,1),
            @roll(@xs,@size,if(is_null(@pair),1,last(@pair))),null)
    }) as @configured;";
    let wrapped = format!("{positional} @roll(@arr,@size,@step)");
    let configured =
        format!("{positional} {options} @configured(@arr,@size,[['step',@step]])");
    let variants = [
        (
            "window",
            "window(@arr,@size,step=@step) | map(@lib:summary)",
        ),
        ("positional adapter", &wrapped),
        ("named option",
         "((xs,size,step=1)=>window(@xs,@size,step=@step) | map(@lib:summary)) as @roll;
          @arr | @roll(@size,step=@step)"),
        ("options adapter", &configured),
        (
            "range and slice",
            "@lib:summary as @summarize;
             range(0,count(@arr)-@size+1,step=@step)
             | map(i=>@summarize(slice(@arr,@i,end=@i+@size)))",
        ),
    ];
    for step in [5, 10, 20] {
        let mut all_missing = 0;
        let expected = arrivals
            .windows(WIDTH)
            .step_by(step)
            .map(|sample| {
                let n = sample.iter().flatten().count();
                let mean = if n == 0 {
                    all_missing += 1;
                    Null
                } else {
                    Float(sample.iter().flatten().sum::<i64>() as f64 / n as f64)
                };
                List([Int(n as i64), mean].into())
            })
            .collect::<Vec<_>>();
        println!(
            "arrivals, width {WIDTH}, step {step}: {} samples, {all_missing} all missing",
            expected.len()
        );
        let expected = List(expected.into());
        let inputs = [column.clone(), Int(WIDTH as i64), Int(step as i64)];
        for (name, body) in variants {
            measure_import(
                name,
                &[STATS],
                body,
                &["arr", "size", "step"],
                &inputs,
                &expected,
            );
        }
    }
}

// Repeat the same mix to isolate the cost of preserving field presence.
fn nested_fields() {
    let field = |k: &str, v| List([List([Text(k.into()), v].into())].into());
    let empty = List([].into());
    let point = List([Int(1), Int(2)].into());
    let cases = [
        (empty.clone(), empty.clone()),
        (field("a", Null), empty.clone()),
        (field("a", empty.clone()), empty.clone()),
        (field("a", field("b", Null)), List([Null].into())),
        (field("a", field("b", point.clone())), List([point].into())),
    ];
    let (rows, expected): (Vec<_>, Vec<_>) =
        cases.into_iter().cycle().take(5000).unzip();
    let inputs = [
        List(rows.into()),
        List([Text("a".into()), Text("b".into())].into()),
    ];
    let answers = List(expected.into());
    imported_path(&inputs, &answers);
    for (label, source) in [
        (
            "fixed keys, branch",
            "map(@rows,r=>assoc(default(@r:a,[]),'b') | if(is_null(_),[],[last(_)]))",
        ),
        (
            "fixed keys, drop",
            "map(@rows,r=>assoc(default(@r:a,[]),'b') | list() | drop(1))",
        ),
        (
            "two dynamic keys",
            "@path as [@outer,@inner]; map(@rows,r=>assoc(default(lookup(@r,@outer),[]),@inner) | list() | drop(1))",
        ),
        (
            "path, carry pair",
            "map(@rows,r=>reduce(@path,['',@r],(hit,k)=>if(is_null(@hit),null,assoc(default(last(@hit),[]),@k))) | list() | drop(1))",
        ),
        (
            "path, fold",
            "map(@rows,r=>reduce(@path,[@r],(xs,k)=>flat_map(@xs,x=>assoc(default(@x,[]),@k) | list() | drop(1))))",
        ),
    ] {
        measure(label, source, &["rows", "path"], &inputs, &answers);
    }
}

fn imported_path(inputs: &[Value], expected: &Value) {
    const FOLD: &str = "path => if(is_list(@path) and all(@path,key=>is_string(@key)),
        row => reduce(@path,[@row],(hits,key)=>flat_map(@hits,record=>
            assoc(default(@record,[]),@key) | list() | drop(1))), null)";
    for (label, library) in [
        ("imported fold", FOLD),
        ("imported scan", include_str!("../library/field_path.hxe")),
    ] {
        measure_import(
            label,
            &[("field_path.hxe", library)],
            "map(@rows,@lib(@path))",
            &["rows", "path"],
            inputs,
            expected,
        );
    }
}

fn measure_import(
    label: &str,
    files: &[(&str, &str)],
    body: &str,
    names: &[&str],
    inputs: &[Value],
    expected: &Value,
) {
    use helixexpr::imports::{Graph, Limits};
    // The first library supplies @lib. It may import the remaining files.
    let entry = format!("import('{}') as @lib; {body}", files[0].0);
    let graph = Graph::load(
        "main",
        &entry,
        Limits::default(),
        |_, path| Ok(path.to_owned()),
        |id| {
            files
                .iter()
                .find(|(name, _)| *name == id)
                .map(|(_, source)| source.to_string())
                .ok_or_else(|| format!("missing {id}"))
        },
    )
    .unwrap();
    let mut work = WorkBudget::default();
    let mut values = graph
        .check(|_| None, |_| None)
        .unwrap()
        .initialize(&mut |_, _| unreachable!(), &mut work)
        .unwrap();
    let (expr, _) = graph.entry_program(|_| None, |_| None).unwrap();
    let mut bindings = vec!["lib"];
    bindings.extend_from_slice(names);
    let p = expr.bind(&bindings).unwrap();
    values.extend_from_slice(inputs);
    check_work(label, &p, &values, expected);
}

fn path_lengths() {
    for depth in [2, 8, 32] {
        let key = Text("x".into());
        let path = List(vec![key.clone(); depth].into());
        for hits in [0, depth / 2, depth] {
            let mut row = if hits < depth {
                List([].into())
            } else {
                Int(0)
            };
            for _ in 0..hits {
                row = List([List([key.clone(), row].into())].into());
            }
            let result = if hits < depth {
                List([].into())
            } else {
                List([Int(0)].into())
            };
            let inputs = [List(vec![row; 500].into()), path.clone()];
            let expected = List(vec![result; 500].into());
            println!("500 rows, depth {depth}, matched {hits}");
            imported_path(&inputs, &expected);
        }
    }
}

fn field_history() {
    const PATH: (&str, &str) =
        ("field_path.hxe", include_str!("../library/field_path.hxe"));
    const HISTORY: (&str, &str) = (
        "field_history.hxe",
        include_str!("../library/field_history.hxe"),
    );
    const N: usize = 5000;
    let empty = List([].into());
    let clear = List([List([Text("point".into()), Null].into())].into());
    for index in [Some(N - 1), Some(N / 2), Some(0), None] {
        let mut rows = vec![empty.clone(); N];
        let expected = if let Some(i) = index {
            rows[i] = clear.clone();
            List([Null].into())
        } else {
            empty.clone()
        };
        let newest = [List(rows.iter().rev().cloned().collect::<Vec<_>>().into())];
        let inputs = [List(rows.into())];
        println!("history length {N}, update at {index:?}");
        for (label, body, columns) in [
            (
                "newest first",
                "@rows | flat_map(@get) | take_until(x=>true)",
                &newest,
            ),
            (
                "forward",
                "reduce(@rows,[],(old,row)=>{ @get(@row) as @hit; if(is_empty(@hit),@old,@hit) })",
                &inputs,
            ),
            (
                "reverse",
                "reverse(@rows) | flat_map(@get) | take_until(x=>true)",
                &inputs,
            ),
            (
                "indexed",
                "range(0,count(@rows)) | flat_map(i=>@get(item(@rows,-1-@i))) | take_until(x=>true)",
                &inputs,
            ),
        ] {
            measure_import(
                label,
                &[PATH],
                &format!("@lib(['point']) as @get; {body}"),
                &["rows"],
                columns,
                &expected,
            );
        }
        for (label, body, columns) in [
            ("latest in library", "@rows | @point:latest()", &inputs),
            (
                "stop in library",
                "@rows | @point:through(x=>true)",
                &newest,
            ),
            (
                "stop after return",
                "@rows | @point:values() | take_until(x=>true)",
                &newest,
            ),
        ] {
            measure_import(
                label,
                &[HISTORY, PATH],
                &format!("@lib(['point']) as @point; {body}"),
                &["rows"],
                columns,
                &expected,
            );
        }
    }
}
