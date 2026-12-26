// Generate expressions and truncations for each parser entry and the display round trip.
use helixexpr::{ast, parse_with_registry, parse_with_result_ast, standard};

struct Generator {
    seed: u64,
    forms: usize,
}
impl Generator {
    fn n(&mut self, m: usize) -> usize {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 32) as usize % m
    }
    fn choose<'a>(&mut self, it: &'a [&'a str]) -> &'a str {
        it[self.n(it.len())]
    }
    fn expr(&mut self, d: usize) -> String {
        if d == 0 || self.n(5) == 0 {
            return self
                .choose(&[
                    "@a",
                    "@a",
                    "@中",
                    "@__x",
                    "@__index",
                    "@'__x'",
                    "@\"中\"",
                    "@'1'",
                    "@0",
                    "@1",
                    "@\"\"",
                    "@\"a\\b\"",
                    "1",
                    "-9223372036854775808",
                    "1.3",
                    "-0.0",
                    "1e-7",
                    "NaN",
                    "Inf",
                    "-Inf",
                    "_",
                    "_",
                    "x=>@x",
                    "(a,x)=>@a",
                    "(x=>@x)",
                    "'a\\n'",
                    "\"😀\"",
                    "q(a'\"b)",
                    "q(\\\\\\(\\))",
                    "true",
                    "false",
                    "null",
                    "[]",
                    "(1 as @x)",
                    "- @a",
                    "@x",
                ])
                .into();
        }
        let a = self.expr(d - 1);
        let b = self.expr(d - 1);
        let op = self.choose(&[
            "+", "-", "**", "%", "*", "/", "and", "or", "le", "eq", "==", "!=", "<=",
            ">",
        ]);
        let prefix = self.choose(&["not ", "-", "+"]);
        let key = self.choose(&[
            "x", "q", "and", "'a\\n'", "\"中\"", "__x", "'2'", "''", "'a\"b'",
        ]);
        let name = self.choose(&["x", "x", "a", "__x", "q", "中", "z"]);
        match self.n(self.forms) {
            0 => format!("{a} {op} {b}"),
            1..=4 => format!("({a}) {op} ({b})"),
            5 => format!("{prefix}({a})"),
            6 => format!("{prefix}{a}"),
            7 => format!("({a})({b})"),
            8 => format!("@{name}({a})"),
            9 => format!("({a}):{key}"),
            10 => format!("({a}):{key}({b})"),
            11 => format!("({a}) | abs()"),
            12 => format!("({a}) | max(1,_,{b})"),
            13 => format!("({a}) | if({b},_)"),
            14 => format!("({a}) | if({b},_,@x)"),
            15 => format!("({a}) | map({name}=>{b})"),
            16 => format!("({a}) | @x({b},_)"),
            17 => format!("({a}) | max(({b} | max(_)),_)"),
            18 => format!("map([{a}],{name}=>{b})"),
            19 => format!("({name}) => {a}"),
            20 => format!("({name} => {a})({b})"),
            21 => format!("({a}) as @{name}"),
            22 => format!("({a}) as @a | abs()"),
            23 => format!("[{a} as @{name},{b},@{name}]"),
            24 => format!("if({a}, ({b}) as @{name}, @{name})"),
            25 => format!("if(true,{a},{b})"),
            26 => format!("q ({a})"),
            27 => format!("fmt('%(@{name})',({a}) as @{name})"),
            28 => format!("[{a},{b}]"),
            29 => format!("(({a}))"),
            30 => format!("({a}) // ! 中 => q( )\n {op} ({b})"),
            31 => format!("(({a}) as @{name}) as @x"),
            32 => format!("{{ {a} }}"),
            33 => format!("{{ {a}; {b}; }}"),
            34 => format!("{{ ({a}) as @{name}; {b} }}"),
            35 => format!("map([{a}], {name} => {{ {b}; @{name} }})"),
            36 => format!("({a}) | @{name}:{key}({b})"),
            37 => format!("({a}) | @'a b':{key}:_({b},_)"),
            38 => format!("({a}) | @中:x({b} | @{name}:f(_),_)"),
            39 => format!("(({a}) | @1:{key}(_,_))({b})"),
            40 => format!("({name},宽={a},高=@宽)=>{b}"),
            41 => format!("((x={a})=>@x)(x={b})"),
            42 => format!("(([x,y],v={a})=>{b})([1,2])"),
            43 => format!("({a})({name}={b})"),
            44 => format!("({a}) | @{name}:{key}(_,宽={b})"),
            45 => format!("({a}) | @f({b},宽=_)"),
            46 => format!("range(0,{a},step={b})"),
            47 => format!("map([{a}], (x,v={b})=>@v)"),
            48 => format!("missing({a},宽={b})"),
            49 => format!("({a}) | q ({b},{name}=_)"),
            50 => format!("abs({a},{name}={b})"),
            51 => format!("window({a},size={b})"),
            52 => format!("range(0,4,错={a},step={b})"),
            53 => format!("print({a},sep={b},end='')"),
            54 => format!("missing(宽={a},宽={b})"),
            _ => format!("if(false,abs({a},错=abs()),{b})"),
        }
    }
}
fn main() {
    let mut rng = Generator {
        seed: 19910605,
        forms: 32,
    };
    let (mut accepted, mut rejected, mut formatted) = (0, 0, 0);
    // Keep the previous seeded samples intact when extending the grammar.
    for i in 0..420_000 {
        rng.forms = match i {
            0..180_000 => 32,
            180_000..240_000 => 36,
            240_000..300_000 => 40,
            300_000..360_000 => 48,
            _ => 56,
        };
        let mut source = rng.expr(2 + i % 4);
        match rng.n(5) {
            0 => source = format!("1 as @x; {source}"),
            1 => source = format!("{source};"),
            2 => source = format!("x=>@x+1 as @f; {source}; @f(3)"),
            _ => (),
        }
        if i % 11 == 0 {
            let n = rng.n(source.chars().count() + 1);
            source = source.chars().take(n).collect();
        }
        let registry = |name: &str| {
            if name == "q" {
                Some(1..=1)
            } else {
                standard::arity(name)
            }
        };
        let normal = parse_with_registry(&source, registry);
        let combined = parse_with_result_ast(&source, registry);
        let raw = ast::parse(&source);
        for err in [
            normal.as_ref().err(),
            combined.as_ref().err(),
            raw.as_ref().err(),
        ]
        .into_iter()
        .flatten()
        {
            assert!(source.get(err.span.clone()).is_some(), "{source:?} {err:?}");
        }
        match (normal, combined) {
            (Err(a), Err(b)) => {
                assert_eq!(a, b, "{source:?}");
                rejected += 1;
            }
            (Ok(a), Ok((b, result))) => {
                let raw = raw
                    .as_ref()
                    .unwrap_or_else(|err| panic!("{source:?} {err:?}"));
                assert_eq!(a.references(), b.references(), "{source:?}");
                // Debug comparison also handles NaN and signed zero.
                assert_eq!(
                    format!("{:?}", raw.result_expr()),
                    format!("{:?}", result.as_ref()),
                    "{source:?}"
                );
                accepted += 1;
            }
            (a, b) => panic!("{source:?}: normal {:?}, combined {:?}", a.err(), b.err()),
        }
        if let Ok(full) = raw {
            let mut display = String::new();
            for stmt in full.statements() {
                display.push_str(&stmt.format());
                display.push(';');
            }
            if let Some(result) = full.result_expr() {
                display.push_str(&result.format());
            }
            let reparsed = ast::parse(&display)
                .unwrap_or_else(|err| panic!("{source:?} -> {display:?}: {err:?}"));
            assert_eq!(
                format!("{full:?}"),
                format!("{reparsed:?}"),
                "{source:?} -> {display:?}"
            );
            formatted += 1;
        }
    }
    println!(
        "parser entries: {accepted} accepted, {rejected} rejected; {formatted} reformatted"
    );
}
