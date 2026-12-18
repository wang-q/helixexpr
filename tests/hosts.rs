use helix_expr::{Value::*, parse};

#[test]
fn drawing_inputs() {
    let p = parse("@x+3 as @偏移; [@偏移*2,@cm,@宽]")
        .unwrap()
        .bind(&["x", "cm", "宽"])
        .unwrap();
    for (x, y) in [(2, 10), (5, 16)] {
        assert_eq!(
            p.eval(&[Int(x), Int(60), Float(12.5)]),
            Ok(List(vec![Int(y), Int(60), Float(12.5)]))
        );
    }
}

#[test]
fn row_bindings() {
    let expr = parse(
        "@price*2 as @price; [@price, @total+@price, @index, @file, map([1],x=>@x+@price)]",
    )
    .unwrap();
    for _ in 0..2 {
        let mut total = 0;
        for (i, (names, row)) in [
            (["price", "id"], [100, 7]),
            (["id", "price"], [8, 110]),
            (["price", "id"], [120, 9]),
        ]
        .into_iter()
        .enumerate()
        {
            let p = expr
                .bind(&[names[0], names[1], "total", "index", "file"])
                .unwrap();
            let file = Text(format!("file{i}"));
            let inputs = [
                Int(row[0]),
                Int(row[1]),
                Int(total),
                Int(i as i64 + 1),
                file.clone(),
            ];
            let price = 200 + i as i64 * 20;
            total += price;
            let result = List(vec![
                Int(price),
                Int(total),
                Int(i as i64 + 1),
                file,
                List(vec![Int(price + 1)]),
            ]);
            assert_eq!(p.eval(&inputs), Ok(result.clone()));
            assert_eq!(p.optimized().eval(&inputs), Ok(result));
        }
    }
}
