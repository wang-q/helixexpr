use std::fmt::Write as _;
use std::fs;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use test_case::test_case;

const HEADER: &str = "year\tmonth\tday\tdep_time\tsched_dep_time\tdep_delay\tarr_time\tsched_arr_time\tarr_delay\tcarrier\tflight\ttailnum\torigin\tdest\tair_time\tdistance\thour\tminute\ttime_hour";
const ROWS: usize = 27_004;
const LATE: &str =
    r#"str:eq(@origin,"JFK") and is_numeric(@arr_delay) and @arr_delay >= 60"#;

fn input() -> (PathBuf, String) {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/data/nyc-flights-2013-01.tsv");
    let data = fs::read_to_string(&path).unwrap();
    assert_eq!(data.lines().next(), Some(HEADER));
    assert_eq!(data.lines().count(), ROWS + 1);
    assert!(data.lines().all(|row| row.split('\t').count() == 19));
    (path, data)
}

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("hxe-flights-{name}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}

fn run_flights(args: &[&str], paths: &[&Path]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_hxe"))
        .args(args)
        .args(paths)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{args:?}: {stderr}");
    assert!(stderr.is_empty(), "{args:?}: {stderr}");
    String::from_utf8(out.stdout).unwrap()
}

fn assert_tsv(actual: &str, expected: &str) {
    assert_eq!(actual.matches('\n').count(), expected.matches('\n').count());
    for (i, (left, right)) in actual.split('\n').zip(expected.split('\n')).enumerate() {
        assert_eq!(left, right, "TSV line {}", i + 1);
    }
}

fn is_late_jfk(row: &str) -> bool {
    let fields: Vec<_> = row.split('\t').collect();
    fields[12] == "JFK" && fields[8].parse::<i32>().is_ok_and(|delay| delay >= 60)
}

#[test]
fn daily_counts_changes_and_seven_day_means() {
    let (_, data) = input();
    // Supply one array in file order. Derive the reference from calendar days
    // independently of whether records for the same day are adjacent.
    let mut counts = [0_i64; 31];
    let mut days = Vec::with_capacity(ROWS);
    for row in data.lines().skip(1) {
        let day = row.split('\t').nth(2).unwrap();
        counts[day.parse::<usize>().unwrap() - 1] += 1;
        days.push(day);
    }
    let input = days.join(",") + "\n";
    let source = "str:split(@1,',') as @days; \
        frequency(@days) | map(p=>last(@p)) as @daily; \
        chunk_by(@days,d=>@d) | map(g=>count(@g)) as @runs; \
        concat([@daily==@runs], @daily, \
            window(@daily,2) | map(p=>last(@p)-first(@p)), \
            window(@daily,7) | map(w=>mean(@w)), \
            window(@daily,7,step=7) | map(w=>sum(@w)))";
    let out = super::piped(&["-E", source], input.as_bytes());
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");

    let mut expected = String::from("true");
    for n in counts {
        write!(expected, "\t{n}").unwrap();
    }
    for day in 1..31 {
        write!(expected, "\t{}", counts[day] - counts[day - 1]).unwrap();
    }
    for start in 0..25 {
        let total = counts[start..start + 7].iter().sum::<i64>();
        write!(expected, "\t{}", total as f64 / 7.).unwrap();
    }
    let (weeks, _) = counts.as_chunks::<7>();
    for week in weeks {
        write!(expected, "\t{}", week.iter().sum::<i64>()).unwrap();
    }
    expected.push('\n');
    assert_eq!(out.stdout, expected.as_bytes());
}

#[test_case("collect_by(r=>take(@r,2))", true; "composite keys in first appearance order")]
#[test_case("group_by(r=>str(take(@r,2))) | map(g=>@with_key(last(@g)))", true; "text route keys keep first appearance")]
#[test_case("sort_by(r=>take(@r,2)) | chunk_by(r=>take(@r,2)) \
    | map(@with_key)", false; "array keys sort by airport codes")]
#[test_case("sort_by(r=>take(@r,2)) | chunk_by(r=>take(@r,2)) \
    | sort_by(g=>last(first(@g))) | map(@with_key)", true; "reuse flight indices to restore first appearance")]
#[test_case("zip(range(0,count(_)),_) | sort_by(p=>take(last(@p),2)) \
    | chunk_by(p=>take(last(@p),2)) | sort_by(g=>first(first(@g))) \
    | map(g=>@with_key(map(@g,p=>last(@p))))", true; "original indices restore first appearance")]
fn first_week_route_totals(group: &str, first_seen: bool) {
    let (_, data) = input();
    // Keep every source index. Totals alone would miss reordered flights.
    let mut columns = [Vec::new(), Vec::new(), Vec::new()];
    let mut totals = std::collections::BTreeMap::new();
    for row in data.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        if fields[2].parse::<u32>().unwrap() > 7 {
            continue;
        }
        let (origin, dest, distance) = (fields[12], fields[13], fields[15]);
        let index = columns[0].len();
        columns[0].push(origin);
        columns[1].push(dest);
        columns[2].push(distance);
        let (indices, miles) = totals
            .entry((origin, dest))
            .or_insert_with(|| (Vec::new(), 0));
        indices.push(index);
        *miles += distance.parse::<u32>().unwrap();
    }
    assert_eq!(columns[0].len(), 6099);
    assert_eq!(totals.len(), 186);
    let input = columns.map(|items| items.join(",")).join("\t") + "\n";
    // Only the alternatives need to recover the airport pair from a member.
    let source = format!(
        "(rows=>[take(first(@rows),2),@rows]) as @with_key; \
         str:split(@1,',') as @origins; \
         zip(@origins,str:split(@2,','),str:split(@3,','),range(0,count(@origins))) | {group} \
         | map(g=>[first(@g),map(last(@g),r=>int(item(@r,2))) | sum(),map(last(@g),r=>last(@r))])"
    );
    let out = super::piped(&["-E", &source], input.as_bytes());
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    let mut routes: Vec<_> = totals.into_iter().collect();
    if first_seen {
        routes.sort_by_key(|(_, (indices, _))| indices[0]);
    }
    let output = std::str::from_utf8(&out.stdout).unwrap();
    let mut fields = output.strip_suffix('\n').unwrap().split('\t');
    for ((a, b), (indices, miles)) in routes {
        let indices = indices
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let expected = format!(r#"[["{a}","{b}"],{miles},[{indices}]]"#);
        assert_eq!(fields.next(), Some(expected.as_str()), "{a} to {b}");
    }
    assert_eq!(fields.next(), None);
}

#[test]
fn filters_late_arrivals_and_preserves_original_fields() {
    let (source, data) = input();
    let mut expected = format!("{HEADER}\n");
    for row in data.lines().skip(1).filter(|row| is_late_jfk(row)) {
        writeln!(expected, "{row}").unwrap();
    }
    assert_eq!(expected.lines().count(), 499);
    assert_tsv(&run_flights(&["-HfE", LATE], &[&source]), &expected);
}

#[test]
fn writes_delay_change_to_every_row_and_preserves_missing_values() {
    let (source, data) = input();
    let dir = scratch("extend");
    let target = dir.join("with-delay.tsv");
    let stdout = run_flights(
        &[
            "-HaE",
            "if(is_null(@dep_delay) or is_null(@arr_delay),null,@arr_delay - @dep_delay) as @delay_change",
            "-o",
        ],
        &[&target, &source],
    );
    assert!(stdout.is_empty());
    let mut expected = format!("{HEADER}\tdelay_change\n");
    let mut missing = 0;
    for row in data.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        match (fields[5].parse::<i32>(), fields[8].parse::<i32>()) {
            (Ok(departure), Ok(arrival)) => {
                writeln!(expected, "{row}\t{}", arrival - departure).unwrap();
            }
            _ => {
                writeln!(expected, "{row}\t").unwrap();
                missing += 1;
            }
        }
    }
    assert_eq!(missing, 606);
    assert_tsv(&fs::read_to_string(&target).unwrap(), &expected);
    assert_tsv(&fs::read_to_string(&source).unwrap(), &data);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rebinds_reordered_columns_without_resetting_the_row_index() {
    let (source, data) = input();
    let dir = scratch("reorder");
    let reversed = dir.join("reversed.tsv");
    let mut file = BufWriter::new(fs::File::create(&reversed).unwrap());
    for row in data.lines() {
        let mut fields: Vec<_> = row.split('\t').collect();
        fields.reverse();
        writeln!(file, "{}", fields.join("\t")).unwrap();
    }
    file.flush().unwrap();
    drop(file);

    let mut expected = format!("{HEADER}\n");
    for (i, row) in data.lines().skip(1).cycle().take(ROWS * 2).enumerate() {
        if (i + 1).is_multiple_of(7) && is_late_jfk(row) {
            writeln!(expected, "{row}").unwrap();
        }
    }
    assert!(expected.lines().count() > 100);
    let condition = format!("@__index % 7 == 0 and {LATE}");
    assert_tsv(
        &run_flights(&["-HfE", &condition], &[&source, &reversed]),
        &expected,
    );
    fs::remove_dir_all(dir).unwrap();
}
