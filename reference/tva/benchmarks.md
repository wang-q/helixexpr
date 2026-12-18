## 7. expr 对比 专用命令

使用 `docs/data/diamonds.tsv`

### filter

```bash
hyperfine \
    --warmup 3 \
    --min-runs 50 \
    --export-markdown tva_filter.tmp.md \
    -n "tsv-filter" "tsv-filter -H --gt carat:1 --str-eq cut:Premium --lt price:3000 docs/data/diamonds.tsv > /dev/null" \
    -n "xan filter" "xan filter 'carat > 1 and cut eq \"Premium\" and price < 3000' docs/data/diamonds.tsv > /dev/null" \
    -n "tva expr -m skip-null" "tva expr -H -m skip-null -E 'if(@carat > 1 and @cut eq q(Premium) and @price < 3000, @0, null)' docs/data/diamonds.tsv > /dev/null" \
    -n "tva expr -m filter" "tva expr -H -m filter -E '@carat > 1 and @cut eq q(Premium) and @price < 3000' docs/data/diamonds.tsv > /dev/null" \
    -n "tva filter" "tva filter -H --gt carat:1 --str-eq cut:Premium --lt price:3000 docs/data/diamonds.tsv > /dev/null"
```

| Command                 |  Mean [ms] | Min [ms] | Max [ms] |    Relative |
| :---------------------- | ---------: | -------: | -------: | ----------: |
| `tsv-filter`            | 21.0 ± 1.2 |     18.8 |     24.0 |        1.00 |
| `xan filter`            | 63.3 ± 2.2 |     59.9 |     73.8 | 3.01 ± 0.20 |
| `tva expr -m skip-null` | 54.5 ± 3.0 |     50.7 |     68.6 | 2.59 ± 0.21 |
| `tva expr -m filter`    | 42.3 ± 2.2 |     39.5 |     53.9 | 2.01 ± 0.16 |
| `tva filter`            | 21.0 ± 1.6 |     18.8 |     31.2 | 1.00 ± 0.10 |

### select

```bash
hyperfine \
    --warmup 3 \
    --min-runs 50 \
    --export-markdown tva_select.tmp.md \
    -n "tsv-select" "tsv-select -H -f carat,cut,price docs/data/diamonds.tsv > /dev/null" \
    -n "xan select" "xan select 'carat,cut,price' docs/data/diamonds.tsv > /dev/null" \
    -n "xan select -e" "xan select -e '[carat, cut, price]' docs/data/diamonds.tsv > /dev/null" \
    -n "tva expr -m eval" "tva expr -H -m eval -E '[@carat, @cut, @price]' docs/data/diamonds.tsv > /dev/null" \
    -n "tva select" "tva select -H -f carat,cut,price docs/data/diamonds.tsv > /dev/null"
```

| Command            |  Mean [ms] | Min [ms] | Max [ms] |    Relative |
| :----------------- | ---------: | -------: | -------: | ----------: |
| `tsv-select`       | 21.0 ± 1.2 |     18.6 |     24.6 | 1.03 ± 0.09 |
| `xan select`       | 58.8 ± 2.7 |     54.4 |     72.5 | 2.87 ± 0.23 |
| `xan select -e`    | 69.2 ± 1.8 |     65.8 |     73.2 | 3.38 ± 0.24 |
| `tva expr -m eval` | 57.3 ± 2.7 |     53.8 |     68.3 | 2.80 ± 0.22 |
| `tva select`       | 20.5 ± 1.3 |     17.6 |     24.5 |        1.00 |
