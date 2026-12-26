//! Boundary inputs from CEL string_ext, CEL-Rust strings, Perl split_unicode
//! and JSONata function-substring and function-split.
use crate::support::check;
use helixexpr::{Value::*, parse};
use test_case::test_case;

#[test_case("", 0, 0; "empty text")]
#[test_case("a\0b", 3, 3; "embedded NUL")]
#[test_case("é", 1, 2; "precomposed accent")]
#[test_case("e\u{301}", 2, 3; "combining accent")]
#[test_case("A中😀", 3, 8; "mixed UTF-8 widths")]
#[test_case("👩\u{200d}💻", 3, 11; "joined emoji")]
fn text_lengths_preserve_the_original_encoding(s: &str, scalars: i64, bytes: i64) {
    let p = parse("[len(@s),str:len(@s),str:byte_len(@s)]")
        .unwrap()
        .bind(&["s"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        assert_eq!(
            program.eval(&[Text(s.into())]),
            Ok(Some(List([Int(1), Int(scalars), Int(bytes)].into())))
        );
    }
}

#[test_case("\t\n\u{b}\u{c}\r ", true; "ASCII white space")]
#[test_case("\u{85}\u{a0}\u{1680}", true; "next line nonbreaking space and ogham")]
#[test_case("\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}", true; "typographic spaces")]
#[test_case("\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}", true; "line paragraph and wide separators")]
#[test_case("\u{180e}\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}", false; "invisible format characters")]
#[test_case("\0\u{1c}\u{1d}\u{1e}\u{1f}\u{7f}", false; "other ASCII controls")]
fn whitespace_agrees_at_the_edges_and_between_words(chars: &str, whitespace: bool) {
    let p = parse("[str:trim(@s),str:wordcount(@s),str:len(str:trim(@s))]")
        .unwrap()
        .bind(&["s"])
        .unwrap();
    for program in [&p, &p.optimized()] {
        for c in chars.chars() {
            let middle = format!("甲{c}{c}乙");
            let raw = format!("{c}{middle}{c}");
            let (trimmed, count, size) = if whitespace {
                (middle, 2, 4)
            } else {
                (raw.clone(), 1, 6)
            };
            assert_eq!(
                program.eval(&[Text(raw.into())]),
                Ok(Some(List(
                    [Text(trimmed.into()), Int(count), Int(size)].into()
                ))),
                "U+{:04X}",
                c as u32
            );
        }
    }
}

#[test_case(""; "empty")]
#[test_case("a"; "single scalar")]
#[test_case("aBC019"; "ASCII indices are byte offsets")]
#[test_case("a中😀e\u{301}\0"; "one to four bytes with combining mark and NUL")]
#[test_case("👩\u{200d}💻\r\n🇨🇳"; "joined emoji CRLF and regional indicators")]
fn cuts_and_substrings_select_original_scalars(s: &str) {
    let source = "str:split(@s,'') as @xs; [str:substr(@s,@i,length=@n),str:take(@s,@i),str:drop(@s,@i),\
        join(take(@xs,@i),''),join(drop(@xs,@i),''),join(slice(@xs,@i,end=@n),'')]";
    let p = parse(source).unwrap().bind(&["s", "i", "n"]).unwrap();
    let optimized = p.optimized();
    let size = s.chars().count() as i64;
    let positions = (-(size + 1)..=size + 1).chain([i64::MIN, i64::MAX]);
    // Test each original position against the mathematical interval before
    // clipping. A wide endpoint also covers i64::MAX + i64::MAX.
    let absolute = |i: i64| i as i128 + if i < 0 { size as i128 } else { 0 };
    let select = |from: i128, to: i128| {
        let part: String = s
            .chars()
            .enumerate()
            .filter_map(|(i, c)| (from..to).contains(&(i as i128)).then_some(c))
            .collect();
        Text(part.into())
    };
    for start in positions.clone() {
        for length in positions.clone() {
            let from = absolute(start);
            let to = if length < 0 {
                absolute(length)
            } else {
                from + length as i128
            };
            let left = select(0, from);
            let right = select(from, size as i128);
            let expected = Ok(Some(List(
                [
                    select(from, to),
                    left.clone(),
                    right.clone(),
                    left,
                    right,
                    select(from, absolute(length)),
                ]
                .into(),
            )));
            let input = [Text(s.into()), Int(start), Int(length)];
            for program in [&p, &optimized] {
                assert_eq!(program.eval(&input), expected, "{input:?}");
            }
        }
    }
}

#[test_case("str:split('😀a😀😀b😀','😀')", &["","a","","b",""]; "astral delimiter and empty fields")]
#[test_case("str:split('a中中中中b中','中中')", &["a","","b中"]; "adjacent multiscalar delimiters")]
#[test_case("str:split('e\u{301}éé','é')", &["e\u{301}","",""]; "no canonical normalization")]
#[test_case("str:split('a\0b\0\0','\0')", &["a","b","",""]; "embedded NUL delimiter")]
#[test_case("str:split('a.*b.c*','.*')", &["a","b.c*"]; "regex metacharacters are literal")]
fn split_literal_delimiters(source: &str, parts: &[&str]) {
    check(
        source,
        List(parts.iter().map(|s| Text((*s).into())).collect()),
    );
}

#[test_case("", "", &[]; "empty scalar sequence")]
#[test_case("", ",", &[""]; "empty field")]
#[test_case("aaa", "aa", &["", "a"]; "leftmost overlapping separator")]
#[test_case("中🦊e\u{301}", "", &["中","🦊","e","\u{301}"]; "one field per scalar")]
#[test_case("a😀😀b😀", "😀", &["a","","b",""]; "consecutive and trailing separators")]
#[test_case("a", "ab", &["a"]; "separator longer than text")]
fn split_queries_across_call_forms(s: &str, d: &str, parts: &[&str]) {
    let inputs = [Text(s.into()), Text(d.into())];
    let field = |p: &&str| Text((*p).into());
    let n = Int(parts.len() as i64);
    for (query, expected) in [
        ("len", n.clone()),
        ("count", n),
        ("is_empty", Bool(parts.is_empty())),
        ("first", parts.first().map_or(Null, field)),
        ("last", parts.last().map_or(Null, field)),
    ] {
        for source in [
            format!("{query}(str:split(@s,@d))"),
            format!("str:split(@s,@d) | {query}()"),
            format!("str:split(@s,@d) | {query}(_)"),
            format!("str:split(@s,@d) as @a; {query}(@a)"),
            format!("(a=>{query}(@a))(str:split(@s,@d))"),
            format!("(x=>{query}(str:split(@x,@d)))(@s)"),
        ] {
            let p = parse(&source).unwrap().bind(&["s", "d"]).unwrap();
            for program in [&p, &p.optimized()] {
                assert_eq!(
                    program.eval(&inputs),
                    Ok(Some(expected.clone())),
                    "{source}"
                );
            }
        }
    }
}

#[test_case("last(split('a,b',','))", "split", 2; "short name supplied by host")]
#[test_case("last(str:split('a,b',','))", "last", 1; "consumer overridden")]
fn split_queries_respect_the_resolved_host(source: &str, name: &str, arity: usize) {
    let expr = helixexpr::parse_with_functions(source, &[(name, arity)]).unwrap();
    let p = expr.bind(&[]).unwrap();
    for program in [&p, &p.optimized()] {
        let mut calls = 0;
        let result = program.eval_with(&[], &mut |called, args| {
            calls += 1;
            assert_eq!(called, name);
            if name == "split" {
                assert_eq!(args, [Text("a,b".into()), Text(",".into())]);
                Ok(List([Int(1), Int(42)].into()))
            } else {
                assert_eq!(args, [List([Text("a".into()), Text("b".into())].into())]);
                Ok(Int(42))
            }
        });
        assert_eq!(calls, 1);
        assert_eq!(result, Ok(Some(Int(42))));
    }
}
