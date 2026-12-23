# Each call logs one row ID to stderr.
def score: (.[0] | debug) as $id | .[1] | tonumber;
[["B","05"],["A","5"],["C","2"],["D","2"]]
| [(sort_by(score) | map(.[0]) | join("")),
   min_by(score)[0], max_by(score)[0],
   (unique_by(score) | map(.[0]) | join(""))]
| if . == ["CDBA","C","A","CB"] then . else error("unexpected order") end
