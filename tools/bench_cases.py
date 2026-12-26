"""Generate the extended CLI benchmarks and whole-process heap inputs."""

import csv
import json
from dataclasses import dataclass
from pathlib import Path
from typing import Optional


@dataclass(frozen=True)
class Case:
    name: str
    source: str
    flags: tuple[str, ...] = ("-E",)
    group: Optional[bytes] = None
    repeats: int = 1
    expected: Optional[bytes] = None
    table: Optional[str] = None
    stdin: bool = False


GROUPS = (
    "common", "aggregate", "expand", "split", "quote", "pattern", "query",
    "cut", "text", "date", "field", "numbers", "replace",
)


def matrix_cases(*, historical=False):
    for group in GROUPS:
        yield from matrix_group(group, historical=historical)
    if not historical:
        yield from flight_cases()


def flight_cases():
    for name, flags, source in [
        ("width", ("-H", "-E"), "len(str:split(@0,'\\t')) as @width"),
        ("project", ("-H", "-E"), "[@origin,@dest,@carrier,@flight,@dep_delay,@arr_delay]"),
        ("filter", ("-H", "-fE"), 'str:eq(@origin,"JFK") and is_numeric(@arr_delay) and @arr_delay >= 60'),
        ("extend", ("-H", "-aE"),
         "if(is_null(@dep_delay) or is_null(@arr_delay),null,@arr_delay - @dep_delay) as @delay_change"),
        ("date", ("-H", "-E"), "date:format(date:from_rfc3339(@time_hour),'%F %T %z') as @utc"),
        ("state", ("-H", "-E"), "default(@__total,0)+default(@arr_delay,0) as @__total; @__total"),
    ]:
        yield Case(f"flights/{name}", source, flags, table="flights")


def matrix_group(group, *, historical=False):
    def rows(name, n, source, row="alpha12\tabc123\n", flags=("-E",)):
        return Case(f"{group}/{name}", source, flags, row.encode("utf-8"), n)

    def single(name, source, flags=("-E",)):
        return Case(f"{group}/{name}", source, flags)

    def table(name, source, flags=("-H", "-E")):
        return Case(f"{group}/{name}", source, flags, table="diamonds")

    if group == "common":
        yield table("filter", '@price>16000 and str:eq(@color,"D")', ("-H", "-fE"))
        yield table("output", "[@cut,@color,@clarity,@price,@price/@carat]")
        yield table("members", 'contains(["Ideal","Premium","Fair"],@cut)', ("-H", "-fE"))
        yield table("fields", "@price/@carat")
        yield rows("callback", 5100, "len(map(range(0,100),x=>@x+1))")
        yield rows("saved", 3400, "if(@1,x=>@x+1,x=>@x) as @f; len(map(range(0,100),@f))")
        yield rows("state", 82_000, "default(@__s,0)+1 as @__s; @__s")
        yield rows("short", 160_000, "@1>0", "42\tabc\n", ("-fE",))
        yield rows("regex", 520, "len(filter(str:split(@1,','),x=>str:regex_match(@x,@2)))",
                   "a1,b2," * 12 + "\ta1\n")
        yield rows("pass", 160_000, "@1")
        yield single("literal", "1+2")
    elif group == "aggregate":
        for op in ["sum", "mean", "min", "max"]:
            for n, steps in [(62_000, 4), (2600, 1000), (16, 240_000)]:
                yield rows(f"{op}-{steps}", n, f"{op}(range(0,{steps}))")
        yield rows("float", 3000, "sum(range(1,1000,step=1.5))")
        yield rows("descending", 5700, "mean(range(@2,@1,step=-3))", "32\t1500\n")
        yield rows("bound", 4200, "range(0,500) as @x; mean(@x)")
        yield rows("max-two", 3500, "max(range(0,400),30)")
        yield rows("plain-array", 75_000, "sum([1,null,20.0])")
        if not historical:
            yield rows("mapped-int", 48, "sum(map(range(0,32768),i=>@i))")
            yield rows("mapped-float", 48, "mean(map(range(0,32768),i=>@i+0.5))")
            yield rows("mapped-float-tail", 48, "sum(map(range(0,32768),i=>if(@i<32760,@i,@i+0.5)))")
            yield rows("mapped-product", 48, "zip(range(0,32768),range(32768,0,step=-1)) | map([a,b]=>@a*@b) | sum()")
        yield table("diamonds", "sum(range(0,@price,step=100)) as @total")
    elif group == "expand":
        for name, n, source in [
            ("small", 30_000, "concat([1,2],[3,4])"),
            ("two", 3500, "len(concat(range(0,128),range(0,128)))"),
            ("last", 1600, "len(concat(range(0,512),[4]))"),
            ("shared", 3700, "map(range(0,64),x=>@2) as @a;len(concat(@a,@a,@a))"),
            ("flat-new", 3200, "len(flat_map(range(0,100),x=>[@x,@x+1]))"),
            ("flat-stored", 2300, "map(range(0,40),i=>@2) as @a; len(flat_map(range(0,8),i=>@a))"),
            ("reduce-int", 520, "len(reduce(range(0,100),[],(a,i)=>concat(@a,[@i])))"),
            ("reduce-text", 270, "len(reduce(range(0,80),[],(a,i)=>concat(@a,[@2])))"),
            ("scan", 490, "len(scan(range(0,90),[],(a,i)=>concat(@a,[@i])))"),
        ]:
            yield rows(name, n, source)
    elif group == "split":
        for n, words in [(70_000, 1), (24_000, 8), (4000, 128), (220, 4096)]:
            row = ",".join(["abc1"] * words) + "\n"
            for method in ["len", "first", "last"]:
                yield rows(f"{method}-{words}", n, f"{method}(str:split(@1,','))", row)
        yield rows("empty-sep", 1800, "len(str:split(@1,''))", "Aé中🦊" * 150 + "\n")
        yield rows("trailing", 26_000, "last(str:split(@1,','))", "a,,b,,c,\n")
        yield rows("overlap", 21_000, "last(str:split(@1,'aa'))", "a" * 101 + "\n")
        yield rows("dynamic", 32_000, "is_empty(str:split(@1,@2))", "a,b,c,d,e,f\t,\n")
        yield rows("bound", 18_000, "str:split(@1,',') as @v; len(@v)", "a,b,c,d,e,f\n")
        yield rows("preserve", 14_000, "str:split(@1,',')", "a,b,c,d,e,f\n")
        yield table("row-diamonds", "len(str:split(@0,'\\t')) as @width")
        yield table("cut-diamonds", "first(str:split(@cut,' ')) as @first_word")
    elif group == "quote":
        for name, value in [
            ("asc", "AGCT" * 2500), ("uni", "µä中😃" * 1200), ("tiny", "alpha1"),
            ("esc", 'abc"' + r"\ABC"), ("c1", "µ\u0081à"), ("quotes", '"\\' * 3000),
        ]:
            yield rows(name, 320 if len(value) > 80 else 48_000, "str:len(str([@1]))", value + "\n")
        yield rows("many-small", 2300, "str:len(str(map(range(0,60),i=>@1)))")
        yield rows("nested", 15_000, "[@1,[@1,@2],@1]")
        yield table("diamonds", "[[@cut,@color,@clarity],@price]")
    elif group == "pattern":
        pattern = "[A-Za-z]*[[:digit:]]{2,5}(xyz|abc)?"
        for n in [1, 8, 64]:
            for name in ["repeated", "distinct", "skip", "inspect"]:
                patterns = (pattern + (f"(a{i})?" if name == "distinct" else "") for i in range(n))
                matches = ",".join(f"str:regex_match('abc123','{p}')" for p in patterns)
                source = f"if(false,[{matches}],1)" if name == "skip" else f"[{matches}]"
                flags = ("--inspect", "-E") if name == "inspect" else ("-E",)
                yield single(f"{name}-{n}", source, flags)
        yield rows("single-hot", 80_000, f"str:regex_match(@1,'{pattern}')")
        yield rows("two-hot", 50_000, f"[str:regex_match(@1,'{pattern}'),str:regex_extract(@2,'{pattern}')]")
        yield single("two-invalid", "[str:regex_match('a','('),str:regex_match('b','(')]", ("--inspect", "-E"))
        matches = [
            f"str:regex_extract('a77','{pattern}')", f"str:regex_replace('abc123','{pattern}','a')",
            f"str:regex_match('b11','{pattern}')",
        ]
        yield single("live-mixed", "[" + ",".join(matches * 18) + "]")
    elif group == "query":
        for name, n, source in [
            ("map", 3800, "len(map(range(0,128),x=>@x+1))"),
            ("map-identity", 1500, "count(map(range(0,1000),x=>@x))"),
            ("map-const", 3100, "len(map(range(0,300),x=>@1))"),
            ("map-first", 3900, "first(map(range(0,128),x=>@x-1))"),
            ("map-last", 2300, "last(map(range(0,160),x=>@1))"),
            ("map-stored", 2400, "if(@1,x=>@x+1,x=>@x-1) as @f; len(map(range(0,128),@f))"),
            ("filter-0", 3300, "len(filter(range(0,150),x=>@x<0))"),
            ("filter-half", 2700, "count(filter(range(0,128),x=>@x%2==0))"),
            ("filter-100", 3100, "len(filter(range(0,150),x=>@x>=0))"),
            ("filter-all", 3000, "last(filter(range(0,200),x=>true))"),
            ("filter-empty", 3200, "is_empty(filter(range(0,128),x=>@x>1))"),
            ("take", 70_000, "first(take_while(range(0,12),x=>@x<1))"),
            ("short", 75_000, "last(filter([1,2,3],i=>@i>1))"),
            ("bound", 2600, "map(range(0,144),x=>@x+1) as @v; len(@v)"),
            ("full", 1200, "map(range(0,144),x=>@x+1)"),
            ("full-filter", 1200, "filter(range(0,144),x=>@x>0)"),
            ("calc", 5000, "100 as @limit; range(2,@limit+1) as @xs; "
             "filter(@xs,p=>@p*@p<=@limit) | count()"),
            ("gcd", 9000, "48 as @a;18 as @b;range(1,min(@a,@b)+1) | "
             "filter(d=>@a%@d==0 and @b%@d==0) | last()"),
            ("large", 3, "len(map(range(0,150000),x=>@x+1))"),
        ]:
            yield rows(name, n, source)
    elif group == "cut":
        for name, value in [("asc", "ACGT" * 4000), ("uni", "中😄Ωa" * 2000), ("tiny", "alpha1234")]:
            for op, source in [
                ("subleft", "str:substr(@1,2,length=3)"), ("subright", "str:substr(@1,-5,length=3)"),
                ("end", "str:drop(@1,-5)"), ("take", "str:len(str:take(@1,-6))"),
                ("full", "str:len(str:substr(@1,0))"), ("truncate", "str:truncate(@1,7)"),
            ]:
                yield rows(f"{name}-{op}", 70_000 if name == "tiny" else 280, source, value + "\n")
        yield rows("middle", 480, "str:len(str:substr(@1,1000,length=4700))", "中😄Ωa" * 2000 + "\n")
        yield table("diamonds", "[str:substr(@cut,-2) as @ending,str:take(@clarity,1) as @initial,str:drop(@clarity,1) as @rest]")
    elif group == "text":
        yield table("one", "@cut")
        yield table("three", "[@cut,@color,@clarity]")
        yield table("number", "@price/@carat")
        yield table("mix", "[@cut,@color,@clarity,@price,@price/@carat]")
        yield table("members", 'contains(["Ideal","Premium","Fair"],@cut)', ("-H", "-fE"))
        yield table("compare", '@price>16000 and str:eq(@color,"D")', ("-H", "-fE"))
        yield table("nested", "[[@cut,@color,@clarity],@price]")
        for name, value in [
            ("word", "abcd"), ("uni", "中文ß"), ("long", "rna" * 1000),
            ("mid", "medium-sized-phrase-32-chars-000"),
        ]:
            yield rows(name, 55_000 if len(value) < 40 else 1450, "[str:len(@1),@1,@1]", value + "\n")
        row = ",".join(["abc"] * 100) + "\n"
        yield rows("segments", 2200, "str:split(@1,',')", row)
        yield rows("split-count", 2200, "len(str:split(@1,','))", row)
        yield rows("array", 1900, "len(map(range(0,200),i=>@i+1))")
        row = "AA,B,AB,X,BB,C," * 12 + "\n"
        yield rows("sort", 2300, "len(sort(str:split(@1,',')))", row)
        yield rows("by", 2400, "len(group_by(str:split(@1,','),x=>@x))", row)
        yield rows("concat", 38_000, "str:concat(@1,@2,@1,@2)")
        yield rows("upper", 52_000, "str:upper(@1)")
    elif group == "date":
        for name, source in [
            ("parse", "date:parse(@1,'%Y-%m-%dT%H:%M:%S%:z')"),
            ("output", "date:format(date:from_rfc3339(@1),'%F %T %z')"),
            ("dynamic", "date:parse(@1,@2)"),
            ("unix", "date:parse(str(@3),'%s')"),
            ("negative", "date:parse(str:concat('-',str(@3)),'%s')"),
            ("chain", "date:format(date:parse(@1,'%Y-%m-%dT%H:%M:%S%:z'),'%Y/%m/%d %H:%M:%S')"),
            ("utc", "date:format(date:from_rfc3339(@1),'%s')"),
            ("format-tag", "date:format(date:from_rfc3339(@1),'Year %Y Month %m Day %d')"),
        ]:
            yield rows(name, 26_000, source, "2026-03-12T09:21:43+07:00\t%Y-%m-%dT%H:%M:%S%:z\t86400\n")
    elif group == "field":
        for n, repeats in [(2, 20_000), (32, 1500), (256, 200)]:
            entries = ",".join(f"['k{i:03}',{i}]" for i in range(n))
            end = f"k{n - 1:03}"
            prefix = f"[{entries}] as @r; "
            yield rows(f"once-{n}", repeats, prefix + "@r:k001")
            yield rows(f"two-{n}", repeats, prefix + "[@r:k000,@r:k001]")
            for name, source in [
                ("last", f"sum(map(range(0,100),x=>@r:{end}))"),
                ("pair", f"sum(map(range(0,100),x=>@r:k000+@r:{end}))"),
                ("var", "sum(map(range(0,100),x=>lookup(@r,if(@x%2,'k000','k001'))))"),
                ("miss", "len(map(range(0,100),x=>@r:k997))"),
            ]:
                yield rows(f"{name}-{n}", max(90, repeats // 10), prefix + source)
        yield rows("orders", 28_000, "[[['price',100],['qty',2]],[['price',50],['qty',3]]] as @orders; "
                   "map(@orders,r=>@r:price * @r:qty) as @amounts; [@amounts,sum(@amounts)]")
        yield rows("renew", 180, "sum(map(range(0,500),x=>concat([['x',@x]],map(range(0,32),i=>['x',1])):x))")
    elif group == "numbers":
        slots = ",".join(["%(1)"] * 20)
        for name, n, source in [
            ("short", 75_000, "str:concat('a',str(@1),str(@2))"),
            ("mixed", 48_000, "join([@1,true,null,@2],'~')"),
            ("ints", 1600, "str:len(join(range(0,500),','))"),
            ("float", 1300, "str:len(join(map(range(0,100),i=>@i/3.0),','))"),
            ("20fields", 24_000, f"fmt('{slots}',@1)"),
            ("20words", 32_000, f"fmt('{slots}',@3)"),
            ("plain", 70_000, "str:concat(@3,@3,@3,@3)"),
            ("pad", 41_000, "fmt('%(1:06) %(@1:06)',@1)"),
        ]:
            yield rows(name, n, source, "42\t-123.5\tword\n")
        yield table("diamonds", "fmt('%(@cut) %(@price) %(@carat) %(@table)')")
    elif group == "replace":
        for name, pattern, value in [
            ("miss", "zzz", "abc"), ("same", "GA", "GA"), ("lengthen", "GA", "CATAT"),
            ("shorten", "GAT", "A"), ("once", "GG", "A"), ("needle", "T", "C"), ("empty", "", "2"),
        ]:
            yield rows(name, 850, f"str:len(str:replace(@1,'{pattern}','{value}'))", "GATC" * 1700 + "GG\n")
        yield table("diamonds", "str:replace(@cut,'Very ','') as @trimmed")
    else:
        raise ValueError(f"Unknown matrix group {group!r}")


def route_cases():
    # A route's total distance cannot expose a change in member order.
    path = Path(__file__).resolve().parents[1] / "docs/data/nyc-flights-2013-01.tsv"
    with path.open(encoding="utf-8", newline="") as stream:
        week = [r for r in csv.DictReader(stream, delimiter="\t") if int(r["day"]) <= 7]
    routes = {}
    for index, row in enumerate(week):
        key = (row["origin"], row["dest"])
        group = routes.setdefault(key, [key, 0, []])
        group[1] += int(row["distance"])
        group[2].append(index)
    fields = (json.dumps(g, separators=(",", ":")) for g in routes.values())
    expected = ("\t".join(fields) + "\n").encode()
    columns = [",".join(r[k] for r in week) for k in ("origin", "dest", "distance")]
    data = ("\t".join(columns) + "\n").encode()
    prefix = ("str:split(@1,',') as @origins; "
              "zip(@origins,str:split(@2,','),str:split(@3,','),range(0,count(@origins)))")
    for name, operation in [
        ("text", "group_by(r=>str(take(@r,2))) "
         "| map(g=>[take(first(last(@g)),2),map(last(@g),r=>int(item(@r,2))) | sum(),"
         "map(last(@g),r=>last(@r))])"),
        ("restore", "sort_by(r=>take(@r,2)) | chunk_by(r=>take(@r,2)) | sort_by(g=>last(first(@g))) "
         "| map(g=>[take(first(@g),2),map(@g,r=>int(item(@r,2))) | sum(),map(@g,r=>last(@r))])"),
        ("precompute", "map(r=>[take(@r,2),@r]) | sort_by(p=>first(@p)) | chunk_by(p=>first(@p)) "
         "| sort_by(g=>last(last(first(@g)))) | map(g=>[first(first(@g)),"
         "map(@g,p=>int(item(last(@p),2))) | sum(),map(@g,p=>last(last(@p)))])"),
        ("collect", "collect_by(r=>take(@r,2)) "
         "| map(g=>[first(@g),map(last(@g),r=>int(item(@r,2))) | sum(),map(last(@g),r=>last(@r))])"),
    ]:
        yield Case(f"route/{name}", f"{prefix} | {operation}",
                   group=data, expected=expected, stdin=True)


def farthest_flight_cases():
    # Include the original index so returning a different tied row is observable.
    path = Path(__file__).resolve().parents[1] / "docs/data/nyc-flights-2013-01.tsv"
    with path.open(encoding="utf-8", newline="") as stream:
        miles = [int(r["distance"]) for r in csv.DictReader(stream, delimiter="\t")]
    farthest = max(miles)
    expected = f"{miles.index(farthest)}\t{farthest}\n".encode()
    data = (",".join(map(str, miles)) + "\n").encode()
    prefix = "str:split(@1,',') | map(x=>int(@x)) as @miles; "
    pairs = "zip(range(0,count(@miles)),@miles)"
    for name, operation in [
        ("sort", pairs + " | sort_by(r=>-last(@r)) | first()"),
        ("sort-pattern", pairs + " | sort_by([i,d]=>-@d) | first()"),
        ("reduce", pairs + " | reduce(null,(best,r)=>"
         "if(is_null(@best) or last(@r)>last(@best),@r,@best))"),
        ("reduce-pattern", pairs + " | reduce(null,(best,[i,d])=>"
         "if(is_null(@best) or @d>last(@best), [@i,@d], @best))"),
        ("max", "max(@miles) as @d; [first(filter_index(@miles,x=>@x==@d)),@d]"),
    ]:
        yield Case(f"farthest/{name}", prefix + operation,
                   group=data, expected=expected, stdin=True)


def heap_cases():
    for name, source, expected in [
        ("comments", "// x\n" * 200_000 + "42", b"42\n"),
        ("groups", "(" * 100_000 + "42" + ")" * 100_000, b"42\n"),
        ("assign", "1 as @x; " * 8200 + "@x", b"1\n"),
        ("list", "len([" + ",".join(["2"] * 40_000) + "])", b"40000\n"),
        ("short", "2+3*4", b"14\n"),
    ]:
        yield Case(f"parse/{name}", source, ("-F",), expected=expected)
    yield Case("split/separated", "len(str:split(@1,','))", group=b"x," * 120_000 + b"x\n",
               expected=b"120001\n", stdin=True)
    yield Case("split/scalars", "last(str:split(@1,''))", group=("Aé" * 70_000 + "\n").encode("utf-8"),
               expected="é\n".encode("utf-8"), stdin=True)
    yield Case("concat/reduce", "len(reduce(range(0,900),[],(a,i)=>concat(@a,[@i])))", expected=b"900\n")
    yield Case("concat/scan", "len(scan(range(0,650),[],(a,i)=>concat(@a,[@i])))", expected=b"650\n")
    yield from route_cases()
    yield from farthest_flight_cases()
    # Descending keys make first-seen order observable even with equal counts.
    for distinct in (8, 1200, 12000):
        words = [f"w{i:05d}" for i in range(distinct, 0, -1)]
        repeats = 12000 // distinct
        data = (",".join(words * repeats) + "\n").encode()
        expected = ("\t".join(f'["{word}",{repeats}]' for word in words) + "\n").encode()
        for name, operation in [
            ("group", "group_by(w=>@w) | map(g=>[first(@g),count(last(@g))])"),
            ("count", "frequency()"),
        ]:
            yield Case(f"frequency/{name}-{distinct}", f"str:split(@1,',') | {operation}",
                       group=data, expected=expected)
    for name, pairs in [("zip", "zip(@xs,drop(@xs,1))"), ("window", "window(@xs,2)")]:
        for suffix, callback in [("", "p=>last(@p)-first(@p)"), ("-pattern", "[x,y]=>@y-@x")]:
            source = f"range(0,8192) as @xs; {pairs} | map({callback})"
            yield Case(f"delta/{name}{suffix}", source, expected=b"1\t" * 8190 + b"1\n")
    # Each version multiplies the same disjoint pairs (0, 1), (2, 3), ...
    for count in (8192, 32768):
        end = count * 2
        zipped = f"zip(range(0,{end},step=2),range(1,{end},step=2))"
        total = sum(i * (i + 1) for i in range(0, end, 2))
        for name, pairs in [
            ("zip", zipped),
            ("saved", f"{zipped} as @pairs; @pairs"),
            ("window", f"window(range(0,{end}),2,step=2)"),
        ]:
            source = f"{pairs} | map(p=>first(@p)*last(@p)) | sum()"
            yield Case(f"dot/{name}-{count}", source, expected=f"{total}\n".encode())
    # Keep both vectors live for the length check used in the Rosetta example.
    count = 32768
    bindings = f"range(0,{count}) as @a; range({count},0,step=-1) as @b;"
    total = sum(i * (count - i) for i in range(count))
    for name, products in [
        ("bound", "zip(@a,@b) | map(pair=>first(@pair)*last(@pair))"),
        ("pattern", "zip(@a,@b) | map([x,y]=>@x*@y)"),
        ("index", "range(0,count(@a)) | map(i=>item(@a,@i)*item(@b,@i))"),
    ]:
        source = f"{bindings} if(count(@a)==count(@b), {products} | sum(), null)"
        yield Case(f"dot/{name}-{count}", source, expected=f"{total}\n".encode())
    for name, callback, result in [
        ("all-floats", "i=>@i+0.5", "536870912"),
        ("floating-tail", "i=>if(@i<32760,@i,@i+0.5)", "536854532"),
    ]:
        source = f"range(0,32768) | map({callback}) | sum()"
        yield Case(f"mapped/{name}", source, expected=f"{result}\n".encode())
    yield Case("zip/last", "last(zip(range(0,32768),range(1,32769)))", expected=b"32767\t32768\n")
    yield Case("zip/any", "zip(range(0,32768),range(1,32769)) | any(p=>last(@p)==1)", expected=b"true\n")
    # The unused tail should be released before the callback allocates its own array.
    yield Case("zip/short", "zip(range(0,200000),[1]) | map(p=>count(reverse(range(0,200000))))",
               expected=b"200000\n")
    for width in (3, 49):
        count = 8192 - width + 1
        expected = ("\t".join(str(i + width // 2) for i in range(count)) + "\n").encode()
        for name, operation in [
            ("slice", f"range(0,{count}) | map(i=>mean(slice(@xs,@i,end=@i+{width})))"),
            ("saved", f"window(@xs,{width}) as @ws; @ws | map(w=>mean(@w))"),
            ("window", f"window(@xs,{width}) | map(w=>mean(@w))"),
        ]:
            yield Case(f"moving-mean/{name}-{width}", f"range(0,8192) as @xs; {operation}", expected=expected)
    yield Case("frame/arithmetic", "@1+2", group=b"3\n", repeats=4000, expected=b"5\n")
    yield Case("frame/column", "@1", group=b"3\n", repeats=4000, expected=b"3\n")
    for name, source, data, expected in [
        ("ascii", "str:len(str([@1]))", b"ACGT" * 80_000, 320004),
        ("unicode", "str:len(str([@1]))", "é中".encode("utf-8") * 90_000, 180004),
        ("control-at-tail", "str:len(str([@1]))", b"ACGT" * 80_000 + b"\rrest", 320010),
        ("one-long-at-depth", "str:len(str(" + "[" * 20 + "@1" + "]" * 20 + "))", b"ACGT" * 70_000, 280042),
        ("two-long", "str:len(str([@1,@1]))", b"ACGT" * 26_000, 208007),
        ("dense", "str:len(str([@1]))", b'a"b' * 67_000, 268004),
    ]:
        yield Case(f"quote/{name}", source, group=data + b"\n", expected=f"{expected}\n".encode())
