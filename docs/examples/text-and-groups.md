# 文本和分组

[示例索引](README.md#按主题选示例) · [全部示例](README.md#按主题选示例)


先比较前三题。[词频](text-and-groups.md#word-frequency)只保留次数，[变位词](text-and-groups.md#anagrams)还要保留原词，[游程编码](text-and-groups.md#run-length-encoding)连相同字符出现在哪一段都要保留。`AAABBA` 和 `AAAABB` 的字符频次相同，按相邻字符切段后，段长分别是 `[3,2,1]` 和 `[4,2]`。

### [Word frequency](https://wang-q.github.io/helixexpr/#words)

统计每个单词出现的次数。按频数降序排列，同频时按字母顺序排列。

```helixexpr
"The  quick brown fox jumps over the lazy dog the quick brown fox"
  | str:lower()
  | str:split(" ")
  | filter(word => not str:is_empty(@word))
  | frequency()
  | sort_by([word,n] => [-@n, @word])
```

`str:lower` 让开头的 `The` 和后面的 `the` 一起计数。`The` 后面有两个空格，`str:split(" ")` 会在这里产生一个空串，`filter` 将它去掉。

[frequency](../functions/collections.md#frequency) 按首次出现顺序返回每个词和它的频数。[数组形参](../spec/functions.md#数组形参) `[word,n]` 拆开每一对。排序键的第一项是频数的相反数，第二项是单词。结果为 `[["the",3],["brown",2],["fox",2],["quick",2],["dog",1],["jumps",1],["lazy",1],["over",1]]`。

只取前三项并逐行输出时，也可以给统计结果排两次序。先用 `sort` 按每对的首项排列单词，再利用 `sort_by` 的稳定性保留同频词的顺序。两次排序都只处理八个不同的词。

```console
$ hxe -E '"the quick brown fox jumps over the lazy dog the quick brown fox" | str:split(" ") | frequency() | sort() | sort_by(p=>-last(@p)) | take(3) | map(p => join(@p,": ")) | join("\n")'
the: 3
brown: 2
fox: 2
```

### [Anagrams](https://wang-q.github.io/helixexpr/#anagrams)

哪些单词可以通过重新排列字母互相转换？参考 [Python 的分组方法](https://rosettacode.org/wiki/Anagrams#Python)，把原题的词典缩成九个小写单词，找出所有并列最大的组。

```helixexpr
["eat", "stop", "tea", "tan", "pots", "ate", "ant", "post", "bat"]
  | collect_by(word => str:split(@word, "") | sort())
  | map(pair => last(@pair)) as @groups;
map(@groups, g => count(@g)) | max() as @size;
filter(@groups, g => count(@g) == @size)
```

`eat`、`tea` 和 `ate` 的字母排序后都是 `["a","e","t"]`。[collect_by](../functions/higher-order.md#collect_by) 直接用这个数组作键，`last` 取出每组的原词。最大组有三个单词，按分组键第一次出现的顺序返回两组。

```text
[["eat","tea","ate"],["stop","pots","post"]]
```

试着加上 `"tops"`，现在只有第二组达到四个单词。

### [Run-length encoding](https://wang-q.github.io/helixexpr/#run-length)

把连续相同的字符记成一对「字符、次数」，再还原原文。[Haskell 示例](https://rosettacode.org/wiki/Run-length_encoding#Haskell)用 `group` 找出连续段。这里用 [chunk_by](../functions/higher-order.md#chunk_by) 按字符切段。

```helixexpr
str:split("AAABBA", "")
  | chunk_by(c => @c)
  | map(group => [first(@group), count(@group)]) as @runs;
@runs
  | flat_map([ch,n] => map(range(0,@n), i => @ch))
  | join("") as @text;
[@runs, @text]
```

首尾的 `A` 被 `B` 隔开，分成长度为 3 和 1 的两段。若用 `group_by` 把四个 `A` 合并，就无法区分 `AAABBA` 和 `AAAABB`。解码时，`[ch,n]` 拆开每一对。内层回调记住这一段的 `@ch`，把它重复 `@n` 次，再用 `join` 拼回原文。空串产生零段，解码后仍是空串。

```text
[[["A",3],["B",2],["A",1]],"AAABBA"]
```

### [Palindrome detection](https://wang-q.github.io/helixexpr/#palindrome)

先转成小写，只保留 `a` 到 `z` 和 `0` 到 `9`，再判断正读和倒读是否相同。

```helixexpr
"A man, a plan, a canal: Panama"
  | str:lower()
  | str:regex_replace("[^a-z0-9]", "")
  | str:split("") as @chars;
@chars == reverse(@chars)
```

去掉空格和标点后得到 `amanaplanacanalpanama`。`str:split("")` 把它拆成字符数组，[`==`](../spec/operators.md#比较) 逐项比较原数组和反转后的数组，结果为 `true`。如果输入只有标点，两边都是空数组，结果也为 `true`。

也可以先拆开文本，再用 `filter` 保留字母和数字。下面的 `"A1, a2"` 变成 `a1a2`，首尾字符不同。

```console
$ hxe -E '"A1, a2" | str:lower() | str:split("") | filter(c => (str:ge(@c,"a") and str:le(@c,"z")) or (str:ge(@c,"0") and str:le(@c,"9"))) as @chars; @chars == reverse(@chars)'
false
```

### [Pangram checker](https://wang-q.github.io/helixexpr/#pangram)

一句话是否用到了全部 26 个英文字母？[Python 示例](https://rosettacode.org/wiki/Pangram_checker#Python)检查字母表是否为句中字母集合的子集。这里用 `all` 逐个检查字母。

```helixexpr
str:split("abcdefghijklmnopqrstuvwxyz", "") as @letters;
["The quick brown fox jumps over the lazy dog.",
 "The quick brown fox jumps over the lazy cat."]
  | map(line => str:lower(@line))
  | map(line => all(@letters, ch => str:contains(@line, @ch)))
```

结果是 `[true,false]`。把 `dog` 换成 `cat` 后，句子里少了哪些字母？把 `all` 换成 `filter`，再给 `contains` 加上前缀 `not`，就能列出缺少的字母 `d` 和 `g`。

### [Longest common substring](https://wang-q.github.io/helixexpr/#longest-common-substring)

找出两个文本共有的最长连续片段。[Rosetta Code 题目](https://rosettacode.org/wiki/Longest_common_substring)给出 `thisisatest` 和 `testing123testing`，结果为 `test`。按长度从大到小枚举第一个文本的非空子串，找到也出现在第二个文本中的一项就停。

```helixexpr
"thisisatest" as @a;
"testing123testing" as @b;
str:split(@a, "") as @chars;
range(len(@chars), 0, step=-1)
  | flat_map(n => range(0,len(@chars) - @n + 1)
      | map(i => join(slice(@chars, @i, end=@i + @n), "")))
  | filter(s => str:contains(@b, @s))
  | take_until(s => true)
  | first()
```

`filter` 只放过匹配的子串，所以 `take_until(s => true)` 会在收到首个匹配时截取。截取会停止相连的 `flat_map` 和 `filter`，后续长度不再生成。每次 `flat_map` 回调仍会先生成这一长度的整组候选。相同长度按第一个文本中的起点递增排列，所以并列时选起点较早的子串。没有公共子串时，`first` 从空数组取值，返回 `null`。

### [Luhn test of credit card numbers](https://wang-q.github.io/helixexpr/#luhn-test)

按 [Rosetta Code 的题目](https://rosettacode.org/wiki/Luhn_test_of_credit_card_numbers)给出的四个号码检查 Luhn 校验。先从右往左配上从 0 开始的下标，再将奇数下标上的数字翻倍。翻倍结果大于 9 时减 9，最后检查总和能否被 10 整除。

```helixexpr
((n) =>
  (zip(reverse(map(str:split(str(@n), ""), ch => int(@ch))),
       range(0,len(str:split(str(@n), ""))))
    | map([d,i] =>
        if(@i % 2 == 1,
          if(@d * 2 > 9, @d * 2 - 9, @d * 2),
          @d))
    | sum()) % 10 == 0) as @luhn;
[49927398716, 49927398717, 1234567812345678, 1234567812345670]
  | map(n => @luhn(@n))
```

结果为 `[true,false,false,true]`。下标从数字最右端开始计数，因此不必根据号码总长度分开处理。这里接受整数输入并用十进制文本拆位，适用于题目给出的号码；若号码可能有前导零，应改用文本输入以保留它们。

### [Caesar cipher](https://wang-q.github.io/helixexpr/#caesar-cipher)

把句子中的大写字母向后移动三位，空格和标点保持原样。[Rosetta Code 题目](https://rosettacode.org/wiki/Caesar_cipher)展示了不同字母表和偏移量下的替换。这里先用字母表查出原字符的位置，再加偏移并循环回到开头。

```helixexpr
"ABCDEFGHIJKLMNOPQRSTUVWXYZ" | str:split("") as @letters;
((text, shift) =>
  str:split(@text, "")
    | map(ch =>
        if(contains(@letters, @ch),
          item(@letters,
            (first(filter_index(@letters, x => @x == @ch)) + @shift) % 26),
          @ch))
    | join("")) as @caesar;
@caesar("THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG.", 3)
```

结果为 `WKH TXLFN EURZQ IRA MXPSV RYHU WKH ODCB GRJ.`。字符 `Z` 加三后回到 `C`。示例只处理大写英文字母，其他字符原样保留；按题目约定，偏移量为 1 到 25。

### [Word wrap](https://wang-q.github.io/helixexpr/#word-wrap)

按 20 和 30 个字符两种宽度换行。[Rosetta Code 题目](https://rosettacode.org/wiki/Word_wrap)要求对一段文字展示两种列宽下的结果。这里逐词处理，若下一个词会超出宽度，就结束当前行。

```helixexpr
((words,width) =>
  reduce(@words, ["",[]], ([line,lines],word) =>
    if(str:is_empty(@line), [@word,@lines],
      if(str:len(@line)+1+str:len(@word) <= @width,
        [join([@line,@word]," "),@lines],
        [@word,concat(@lines,[@line])]))) ) as @wrap;
[@wrap(str:split("Rosetta Code examples show how a small set of functions can express useful algorithms."," "),20),
 @wrap(str:split("Rosetta Code examples show how a small set of functions can express useful algorithms."," "),30)]
  | map(state => join(concat(last(@state),[first(@state)]),"\n"))
```

宽度为 20 时，`examples show how a` 占 19 个字符。再加一个空格和 `small` 就有 25 个字符，所以回调保存当前行，从 `small` 开始新的一行。宽度为 30 时，`Rosetta Code examples show how` 正好填满第一行。这个贪心方法不拆分超长单词，也不处理段落间的空行。
