export const docs = "https://github.com/wang-q/helixexpr/blob/main/docs/";
export const topicsFor = items => [...new Set(Array.from(items, item => item.topic))];

// Inside a link label, consume a whole code span before looking for the closing ].
export const inlineMarkup = /`([^`]+)`|\[((?:`[^`]+`|[^\]`])+)\]\(([^)]+)\)|\*\*(.+?)\*\*/g;

// Use the same headings for the reader, search results and fragment links.
// Some headings are themselves links, including task examples.
export function indexManual(reference) {
  const chapters = new Map();
  for (const [file, {topic, text}] of Object.entries(reference)) {
    const sections = text.split(/^(?=#{1,4} )/m).map(part => {
      const first = part.indexOf("\n");
      const level = part.indexOf(" ");
      const heading = part.slice(level + 1, first);
      const title = heading.replace(inlineMarkup, (match, code, label) => label ?? match);
      const slug = title.toLowerCase().replace(/[^\p{L}\p{N}_ -]/gu, "").replaceAll(" ", "-");
      const id = level === 1 ? file : file + "#" + slug;
      return {id, level, title, heading, body:part.slice(first + 1).trim()};
    });
    chapters.set(file, {topic, title:sections[0].title, sections});
  }
  return chapters;
}

export function manualLink(chapters, file, href) {
  const dest = new URL(href, docs + file);
  const path = dest.href.split("#")[0].slice(docs.length);
  if (dest.href.startsWith(docs) && chapters.has(path)) {
    return "#manual/" + path + decodeURIComponent(dest.hash);
  }
  const playground = "https://wang-q.github.io/helixexpr/";
  if (dest.href.startsWith(playground)) return "./" + dest.href.slice(playground.length);
  return dest.protocol === "https:" ? dest.href : "";
}

// Use the checked tables for both search results and signatures next to the rules.
export function indexFunctions(chapters) {
  const file = "functions/README.md";
  const entries = [];
  for (const {body, title} of chapters.get(file).sections) {
    const rows = body.matchAll(/^\| \[`(\w+(?::\w+)?\([^`]*\))`\]\(([^)]+)\) \| ([^|]+) \| .*$/gm);
    for (const [row, signature, href, result] of rows) {
      const section = manualLink(chapters, file, href).slice("#manual/".length);
      const qualified = title === "内置函数" && !signature.includes(":") ? "std:" + signature : null;
      entries.push({row, signature, qualified, result, section});
    }
  }
  return entries;
}

// Only look in the successors of the requested chapter. A heading such
// as 关联列表 also occurs in the quick reference.
const previous = new Map([
  ["MIGRATION.md", ["migration/README.md", "migration/expressions.md", "migration/helixexpr.md"]],
  ["LANGUAGE.md", ["language/README.md", "examples/tutorial.md", "cli/README.md", "cli/options.md", "examples/playground.md"]],
  ["CLI.md", ["cli/README.md", "cli/options.md", "cli/input.md", "cli/output.md"]],
  ["HOST.md", ["host/README.md", "host/rows.md", "host/functions.md", "host/programs.md"]],
  ["SPEC.md", ["spec/README.md"]],
  ["DESIGN.md", ["design/README.md", "design/hosts.md", "design/cli.md"]],
  ["design/probability-plan.md", ["functions/probability.md", "functions/statistics.md"]],
  ["design/date-namespace-plan.md", ["design/date-namespace.md"]],
  ["COMPARISON.md", ["design/comparison.md"]],
  ["EXAMPLES.md", ["examples/README.md", "examples/playground.md", "spec/quick.md"]],
  ["examples/README.md", ["examples/README.md", "spec/quick.md"]],
  ["examples/rosetta.md", [
    "examples/text-and-groups.md", "examples/records-and-statistics.md",
    "examples/sequences-and-matrices.md", "examples/stepwise-algorithms.md",
    "examples/combinatorics-and-functions.md", "examples/conditionals-and-output.md",
  ]],
  ["guide/README.md", ["examples/tutorial.md"]],
  ["language/README.md", ["examples/tutorial.md"]],
  ["TUTORIAL.md", ["examples/tutorial.md"]],
  ["guide/scripts.md", ["examples/tutorial.md", "spec/troubleshooting.md"]],
  ["QUICK.md", ["spec/quick.md"]],
  ["expr/rosetta.md", [
    "examples/text-and-groups.md", "examples/records-and-statistics.md",
    "examples/sequences-and-matrices.md", "examples/stepwise-algorithms.md",
    "examples/combinatorics-and-functions.md", "examples/conditionals-and-output.md",
  ]],
  ["expr/literals.md", ["language/values.md"]],
  ["expr/variables.md", ["language/variables.md"]],
  ["expr/operators.md", ["language/operators.md"]],
  ["expr/syntax.md", ["language/calls.md", "language/lambda.md", "TROUBLESHOOTING.md"]],
  ["expr/lambda.md", ["language/lambda.md"]],
  ["expr/functions.md", ["functions/README.md", "language/values.md", "language/operators.md",
    "functions/numbers.md", "functions/text.md", "functions/regex.md", "functions/datetime.md",
    "functions/collections.md", "functions/higher-order.md", "language/associations.md", "functions/environment.md"]],
  ["expr/numbers.md", ["functions/numbers.md"]],
  ["expr/text.md", ["functions/text.md", "functions/regex.md", "functions/datetime.md"]],
  ["expr/datetime.md", ["functions/datetime.md"]],
  ["expr/collections.md", ["functions/collections.md", "functions/higher-order.md", "language/associations.md"]],
  ["expr/higher-order.md", ["functions/higher-order.md", "language/associations.md"]],
  ["expr/fmt.md", ["functions/fmt.md", "cli/input.md"]],
  ["cli/recipes.md", ["examples/fields.md", "examples/totals.md", "cli/input.md"]],
]);

// Former specification chapters now start at a section. Their identically
// named case tables have separate destinations in the conformance appendix.
const oldSpec = new Map([
  ["spec/01-lexical.md", ["spec/syntax.md#源码与分词", "01-词法"]],
  ["spec/02-grammar.md", ["spec/syntax.md#程序", "02-文法"]],
  ["spec/03-values.md", ["spec/values.md#值的集合", "03-值与类型"]],
  ["spec/04-bindings.md", ["spec/evaluation.md#名字空间", "04-名称与绑定"]],
  ["spec/05-evaluation.md", ["spec/evaluation.md#一次求值", "05-求值"]],
  ["spec/06-operators.md", ["spec/operators.md#算术", "06-运算符"]],
  ["spec/07-functions.md", ["spec/functions.md#调用约定", "07-函数"]],
  ["spec/08-errors.md", ["spec/diagnostics.md#失败阶段", "08-错误"]],
  ["spec/09-limits.md", ["spec/diagnostics.md#资源限制", "09-资源限制"]],
  ["spec/10-extensions.md", ["spec/evaluation.md#核心和注册表", "10-宿主与扩展"]],
]);

// Renamed sections take priority over a whole-page move. Entries in
// previous and oldSpec can still refer to the former handbook paths.
const moved = new Map([
  ["design/probability-plan.md#函数命名", "design/README.md#分布和统计的名字"],
  ["design/probability-plan.md#首批签名", "functions/README.md#内置函数"],
  ["design/probability-plan.md#第五步实现可重放的抽样", "functions/probability.md#可复现抽样"],
  ["design/probability-plan.md#独立验收", "host/README.md#选择概率和统计函数"],
  ["design/probability-plan.md#十种分布的全名", "functions/README.md#内置函数"],
  ["design/probability-plan.md#与-r-和-helixlang-的对照", "design/README.md#分布和统计的名字"],
  ["design/probability-plan.md#需求和分工", "host/README.md#选择概率和统计函数"],
  ["design/probability-plan.md#算法和依赖选型", "design/README.md#分布和统计的名字"],
  ["design/probability-plan.md#第一步让内置函数接收多个命名选项", "spec/functions.md#声明命名选项"],
  ["design/probability-plan.md#两尾和求逆", "functions/probability.md#上尾和下尾"],
  ["design/probability-plan.md#第三步注册-dist-函数并实现均匀分布", "functions/probability.md#均匀分布"],
  ["design/probability-plan.md#第四步实现正态和中心-t-分布", "functions/probability.md#正态分布"],
  ["design/probability-plan.md#第六步更新发行配置和手册", "host/README.md#选择概率和统计函数"],
  ["design/probability-plan.md#数值对照", "functions/probability.md#从概率求分位数"],
  ["design/probability-plan.md#诊断用例", "spec/diagnostics.md#分布与统计的工作量"],
  ["design/probability-plan.md#后续七种分布", "functions/probability.md#离散观测和分位数"],
  ["design/probability-plan.md#复算统计示例", "functions/statistics.md#假设检验"],
  ["design/probability-plan.md#迭代和求值额度", "spec/diagnostics.md#分布与统计的工作量"],
  ["design/README.md#时间值表示一个确定的时刻", "spec/values.md#时间值与-utc"],
  ["design/date-namespace-plan.md#四宿主和名字解析", "host/functions.md#注册可传递的函数"],
  ["design/date-namespace-plan.md#七第二轮的日历函数", "functions/datetime.md#构造时刻"],
  ["design/date-namespace-plan.md#九第三轮提取-utc-字段", "functions/datetime.md#提取-utc-字段"],
  ["design/date-namespace-plan.md#其余日历字段怎样排期", "functions/datetime.md#常用日历计算"],
  ["design/date-namespace.md", "functions/datetime.md"],
  ["design/date-namespace.md#同一班飞机落在哪一周", "examples/flights.md#航班跨日和跨周"],
  ["design/date-namespace.md#为什么保留两个读取入口", "functions/datetime.md#读取-rfc-3339-文本"],
  ["design/date-namespace.md#时钟怎样启用", "host/functions.md#只启用时钟"],
  ["design/date-namespace.md#从-lubridate-借鉴了哪些函数", "functions/datetime.md#常用日历计算"],
  ["design/date-namespace.md#从月末倒推最后一个星期五", "examples/records-and-statistics.md#last-friday-of-each-month"],
  ["design/date-namespace.md#取字段时怎样保持签名一致", "functions/datetime.md#提取-utc-字段"],
  ["design/date-namespace.md#从计划整点还原出发时刻", "examples/flights.md#航班跨日和跨周"],
  ["design/date-namespace.md#为什么取整后仍返回时刻", "functions/datetime.md#按-utc-取整"],
  ["design/date-namespace.md#哪些需求用现有函数组合", "functions/datetime.md#常用日历计算"],
  ["design/date-namespace.md#怎样复跑日期对照", "functions/datetime.md#常用日历计算"],
  ["design/language-review.md", "spec/functions.md#提取函数时哪些行为会变化"],
  ["design/language-review.md#设计基线", "spec/README.md#规范目录"],
  ["design/language-review.md#调用模型的实测基线", "spec/functions.md#调用约定"],
  ["design/language-review.md#调用和检查顺序", "spec/functions.md#调用约定"],
  ["design/language-review.md#取出内置函数后还能检查什么", "spec/functions.md#调用约定"],
  ["design/language-review.md#传递函数和转发调用有何差别", "spec/functions.md#提取函数时哪些行为会变化"],
  ["design/language-review.md#闭包跨宿主时保留什么", "host/functions.md#把函数传给另一段程序"],
  ["design/language-review.md#提取函数时要核对的三件事", "spec/functions.md#提取函数时哪些行为会变化"],
  ["design/language-review.md#从一个库看调用模型", "spec/functions.md#调用字段中的函数"],
  ["design/language-review.md#注册函数能否直接作为值传递", "spec/functions.md#注册函数的全名"],
  ["design/language-review.md#调用写出括号", "spec/functions.md#注册函数的全名"],
  ["design/language-review.md#列表与字符串的名字空间", "spec/functions.md#注册函数的全名"],
  ["design/language-review.md#怎样调用和传递", "spec/functions.md#注册函数的全名"],
  ["design/language-review.md#旧脚本怎样迁移", "functions/sequences.md#lencount-和-strlen"],
  ["design/language-review.md#已核对的边界", "spec/functions.md#核心和注册表"],
  ["design/language-review.md#由函数名选择列表或文本操作", "functions/sequences.md"],
  ["design/language-review.md#字符串库的边界", "functions/text.md#文本参数的类型"],
  ["design/language-review.md#按哪种顺序取极值", "functions/text.md#strmin-和-strmax"],
  ["design/language-review.md#文本比较放在字符串库", "functions/text.md#文本比较"],
  ["design/language-review.md#备用值的求值时机", "spec/functions.md#提取函数时哪些行为会变化"],
  ["design/language-review.md#下游何时能停止上游", "spec/functions.md#逐项处理与截取"],
  ["design/language-review.md#截取放在库内还是调用处", "examples/grouping.md#把历史查询放进一个库"],
  ["design/language-review.md#静态检查能看见什么", "spec/functions.md#调用约定"],
  ["design/language-review.md#统一位置参数和命名选项", "spec/functions.md#声明命名选项"],
  ["design/language-review.md#何时确定选项", "spec/functions.md#声明命名选项"],
  ["design/language-review.md#同一签名能否换一种实现", "spec/functions.md#调用约定"],
  ["design/language-review.md#六个内置函数的迁移", "spec/functions.md#调用约定"],
  ["design/language-review.md#实施与核验", "spec/cases.md#14-命名选项"],
  ["design/language-review.md#普通库函数需要怎样的接口", "spec/libraries.md#库返回什么"],
  ["design/language-review.md#命名参数", "spec/functions.md#声明命名选项"],
  ["design/language-review.md#命名参数放在哪一层", "examples/flights.md#每个窗口有几条观测"],
  ["design/language-review.md#解构与多函数库", "examples/grouping.md#把历史查询放进一个库"],
  ["design/language-review.md#窗口应该由谁生成", "functions/collections.md#window"],
  ["design/language-review.md#新能力放在哪里", "host/README.md#核心与宿主的职责"],
  ["design/cli.md", "cli/README.md#从-perl-单行命令出发"],
  ["design/cli.md#为什么显式指定-stdin", "cli/input.md#为什么显式指定-stdin"],
  ["design/cli.md#错误诊断提供哪些信息", "spec/troubleshooting.md#读懂错误位置"],
  ["design/hosts.md", "host/README.md#核心与宿主的职责"],
  ["design/hosts.md#项目分工", "host/README.md#核心与宿主的职责"],
  ["design/hosts.md#公共核心与宿主各自负责什么", "host/README.md#核心与宿主的职责"],
  ["design/hosts.md#符号设计与宿主语言兼容性", "host/README.md#嵌入-hxs"],
  ["design/hosts.md#方括号与数组形参", "host/README.md#嵌入-hxs"],
  ["design/hosts.md#花括号与复合语句", "host/README.md#嵌入-hxs"],
  ["design/blocks.md", "spec/evaluation.md#复合语句"],
  ["design/blocks.md#哪些地方建立词法作用域", "spec/evaluation.md#引入绑定"],
  ["design/blocks.md#块里的占位符属于哪一层管道", "spec/functions.md#嵌套管道和回调"],
  ["design/blocks.md#if-的条件和分支", "spec/operators.md#条件选择与短路"],
  ["design/blocks.md#条件和分支怎样共用名字", "spec/evaluation.md#两个分支共用一个结果"],
  ["design/blocks.md#rust-宿主怎样取得函数", "host/functions.md#调用函数值"],
  ["design/blocks.md#公开语法树和表达式显示", "host/README.md#不执行脚本也能取得列名"],
  ["design/blocks.md#表头和替换目标", "cli/output.md#表头怎样生成"],
  ["design/blocks.md#gnu-parallel-会改写哪些花括号", "examples/files.md#与-gnu-parallel-一起使用"],
  ["design/collections.md", "spec/values.md#值的集合"],
  ["design/collections.md#订单缺了数量怎么办", "examples/grouping.md#只给缺少数量的订单补一件"],
  ["design/collections.md#定长数组解构", "spec/evaluation.md#定长数组解构"],
  ["design/collections.md#按数组键分组", "functions/higher-order.md#collect_by"],
  ["design/collections.md#按键操作和施瓦茨转换", "functions/higher-order.md#复用已经计算的键"],
  ["design/collections.md#一个值可以绑定几个名字", "spec/functions.md#数组形参"],
  ["design/collections.md#什么时候检查什么时候能读到新名字", "spec/evaluation.md#定长数组解构"],
  ["design/collections.md#会话与输出", "spec/rows.md#会话"],
  ["design/collections.md#原型验证", "spec/cases.md#11-定长数组解构"],
  ["design/collections.md#验收用例", "spec/cases.md#11-定长数组解构"],
  ["design/lisp.md", "design/README.md#用数组表示关联列表"],
  ["design/rosetta.md", "examples/README.md#按主题选示例"],
  ["design/rosetta.md#分组时哪些信息不能丢", "examples/text-and-groups.md"],
  ["design/rosetta.md#配对时两端怎样处理", "examples/sequences-and-matrices.md"],
  ["design/rosetta.md#递推时先问要返回多少项", "examples/stepwise-algorithms.md"],
  ["design/rosetta.md#输入约定和数值精度", "spec/operators.md#算术"],
  ["spec/syntax.md#分组规则", "spec/operators.md#分组规则"],
  ["spec/syntax.md#乘方和前缀", "spec/operators.md#乘方和前缀"],
  ["spec/values.md#算术", "spec/operators.md#算术"],
  ["spec/values.md#比较", "spec/operators.md#比较"],
  ["spec/values.md#集合比较", "spec/operators.md#集合比较"],
  ["spec/values.md#真假", "spec/operators.md#真假"],
  ["spec/evaluation.md#条件选择与短路", "spec/operators.md#条件选择与短路"],
  ["spec/evaluation.md#选择备用值", "spec/operators.md#选择备用值"],
  ["cli/input.md#与-gnu-parallel-一起使用", "examples/files.md#与-gnu-parallel-一起使用"],
  ["cli/input.md#位置脚本与静态检查", "cli/options.md#位置脚本与静态检查"],
  ["cli/input.md#源码和路径", "cli/options.md#源码和路径"],
  ["host/programs.md", "host/README.md#语法树和解析缓存"],
  ["host/README.md#选择输入方式", "host/rows.md#选择输入方式"],
  ["host/README.md#传入关联列表", "host/rows.md#传入关联列表"],
  ["examples/quick.md", "spec/quick.md"],
  ["examples/troubleshooting.md", "spec/troubleshooting.md"],
  ["examples/README.md#入门练习", "spec/README.md#读懂一条管道"],
  ["examples/README.md#表格与环境", "spec/rows.md#表格输入"],
  ["examples/tutorial.md", "spec/README.md#读懂一条管道"],
  ["examples/tutorial.md#在浏览器里算距离", "spec/README.md#读懂一条管道"],
  ["examples/tutorial.md#第一条表达式", "spec/syntax.md#多步计算和注释"],
  ["examples/tutorial.md#给起点取名", "spec/evaluation.md#绑定与分号"],
  ["examples/tutorial.md#对每个位置做同一件事", "spec/functions.md#lambda-参数"],
  ["examples/tutorial.md#只留下达标的距离", "spec/functions.md#管道"],
  ["examples/tutorial.md#组合成一段文本", "spec/README.md#读懂一条管道"],
  ["examples/tutorial.md#每次只读一个位置", "spec/rows.md#表格输入"],
  ["examples/tutorial.md#从网页试算到处理文件", "examples/positions.md#从网页试算到处理文件"],
  ["examples/tutorial.md#给缺失的位置留空", "examples/positions.md#给缺失的位置留空"],
  ["examples/tutorial.md#保存脚本并处理-tsv", "examples/positions.md#保存脚本并处理-tsv"],
  ["examples/tutorial.md#交换两列再试", "examples/positions.md#交换两列再试"],
  ["examples/tutorial.md#接下来做什么", "examples/positions.md#接下来做什么"],
  ["guide/scripts.md", "examples/positions.md#从网页试算到处理文件"],
  ["guide/troubleshooting.md", "spec/troubleshooting.md"],
  ["TROUBLESHOOTING.md", "spec/troubleshooting.md"],
  ["examples/playground.md", "spec/troubleshooting.md#在网页上重现终端命令"],
  ["examples/playground.md#快速示例", "spec/troubleshooting.md#在网页上重现终端命令"],
  ["maintenance/migration.md", "cli/README.md"],
  ["maintenance/migration.md#改写表达式", "spec/functions.md#调用约定"],
  ["maintenance/migration.md#核对计算结果", "spec/operators.md#分组规则"],
  ["maintenance/migration.md#条件和跨行累计", "examples/totals.md"],
  ["maintenance/migration.md#核对输出和错误", "spec/troubleshooting.md"],
  ["maintenance/migration.md#高阶函数的回调实参", "functions/higher-order.md#实参和回调何时执行"],
  ["migration/helixexpr.md#从早期记录改用关联列表", "spec/values.md#关联列表"],
  ["migration/expressions.md#高阶函数的回调实参", "functions/higher-order.md#实参和回调何时执行"],
  ["migration/README.md", "cli/README.md"],
  ["migration/README.md#tva-的迁移范围", "cli/README.md"],
  ["migration/README.md#先迁移一条命令", "spec/functions.md#调用约定"],
  ["migration/README.md#兼容性审核清单", "spec/troubleshooting.md#能运行但结果不对"],
  ["migration/README.md#核对错误类别和位置", "spec/diagnostics.md#位置"],
  ["migration/expressions.md", "spec/functions.md#调用约定"],
  ["migration/expressions.md#函数和数据", "functions/README.md"],
  ["migration/expressions.md#文本连接与连续加号", "spec/operators.md#分组规则"],
  ["migration/expressions.md#下标数量与范围", "functions/collections.md"],
  ["migration/expressions.md#数组与文本", "functions/collections.md"],
  ["migration/expressions.md#类型判断", "spec/values.md#类型判断"],
  ["migration/expressions.md#数值模板和文本处理", "functions/fmt.md"],
  ["migration/expressions.md#条件分支中的绑定和输出", "examples/totals.md"],
  ["migration/expressions.md#跨行变量的初值", "examples/totals.md"],
  ["migration/expressions.md#连续求值", "examples/totals.md"],
  ["migration/helixexpr.md", "spec/README.md"],
  ["migration/helixexpr.md#绑定和函数名", "spec/README.md"],
  ["migration/helixexpr.md#两处语法边界的决定", "spec/syntax.md#数字与正负号"],
  ["migration/helixexpr.md#最小整数和乘方", "spec/syntax.md#数字与正负号"],
  ["migration/helixexpr.md#q-文本和同名函数", "spec/syntax.md#文本"],
  ["MIGRATION.md#早期版本的语法和求值变化", "spec/README.md"],
  ["MIGRATION.md#第-32-项的诊断对照", "spec/diagnostics.md"],
  ["MIGRATION.md#已确认", "spec/troubleshooting.md#能运行但结果不对"],
  ["spec/evaluation.md#表格输入", "spec/rows.md#表格输入"],
  ["spec/evaluation.md#字段什么时候变成值", "spec/rows.md#字段什么时候变成值"],
  ["spec/evaluation.md#会话", "spec/rows.md#会话"],
  ["spec/evaluation.md#跨行变量", "spec/rows.md#跨行变量"],
  ["spec/evaluation.md#跨行保存闭包", "spec/rows.md#跨行保存闭包"],
  ["functions/higher-order.md#关联列表的映射与归约", "examples/grouping.md#关联列表的映射与归约"],
  ["functions/sequences.md#lencount-和-char_len", "functions/sequences.md#lencount-和-strlen"],
  ["functions/text.md#trimupper-和-lower", "functions/text.md#strtrimstrupper-和-strlower"],
  ["functions/text.md#wordcount", "functions/text.md#strwordcount"],
  ["functions/text.md#starts_withends_with-和-replace", "functions/text.md#strstarts_withstrends_with-和-strreplace"],
  ["functions/sequences.md#substr", "functions/sequences.md#strsubstr"],
  ["functions/sequences.md#split", "functions/sequences.md#strsplit"],
  ["functions/sequences.md#truncate", "functions/sequences.md#strtruncate"],
  ["functions/text.md#split", "functions/sequences.md#strsplit"],
  ["functions/text.md#substr", "functions/sequences.md#strsubstr"],
  ["functions/text.md#truncate", "functions/sequences.md#strtruncate"],
  ["functions/collections.md#take-和-drop", "functions/sequences.md#take-和-drop"],
  ["functions/collections.md#concat", "functions/sequences.md#concat"],
  ["functions/collections.md#位置与数量", "functions/sequences.md#位置与数量"],
  ["cli/recipes.md", "examples/README.md#按主题选示例"],
  ["functions/collections.md#用分隔符拼接", "functions/sequences.md#join"],
  ["functions/collections.md#通用函数", "functions/sequences.md"],
  ["functions/collections.md#lenis_empty-和-contains", "functions/sequences.md#长度和空值"],
  ["functions/collections.md#取值和组合", "functions/collections.md#数组操作"],
  ["functions/text.md#char_len-和-wordcount", "functions/text.md#strwordcount"],
  ["README.md#查写法", "README.md#查写法和规则"],
  ["README.md#查规则和设计理由", "README.md#设计与验证"],
  ["README.md#复核实现和历史记录", "README.md#设计与验证"],
  ["LANGUAGE.md#从-tva-迁移", "spec/functions.md#调用约定"],
  ["spec/04-bindings.md#模板与跨次求值", "functions/fmt.md#模板引用"],
  ["spec/07-functions.md#关联列表", "spec/values.md#关联列表"],
  ["spec/07-functions.md#集合比较", "spec/operators.md#集合比较"],
  ["spec/09-limits.md#可观察行为", "spec/diagnostics.md#资源限制"],
  ["spec/10-extensions.md#嵌入-hxs", "host/README.md#嵌入-hxs"],
  ["language/README.md", "spec/README.md#读懂一条管道"],
  ["language/README.md#按任务查阅", "examples/README.md#按任务选示例"],
  ["language/values.md", "spec/values.md"],
  ["language/values.md#字面量写法", "spec/values.md#类型判断"],
  ["language/values.md#布尔值与匿名函数", "spec/operators.md#真假"],
  ["language/values.md#空值和空字段", "spec/values.md#空值空文本和空数组"],
  ["language/values.md#类型转换", "spec/values.md#输入和数值转换"],
  ["language/values.md#值和字段", "cli/output.md#数组和输出字段"],
  ["language/values.md#文本和转义", "spec/syntax.md#文本"],
  ["language/variables.md", "spec/evaluation.md"],
  ["language/variables.md#列引用", "spec/rows.md#表格输入"],
  ["language/variables.md#名字和作用域", "spec/evaluation.md#引入绑定"],
  ["language/evaluation.md", "examples/totals.md#一次处理一个数组"],
  ["language/evaluation.md#字段什么时候变成值", "spec/rows.md#字段什么时候变成值"],
  ["language/evaluation.md#为什么没选中的分支也会报错", "spec/evaluation.md#为什么没选中的分支也会报错"],
  ["language/operators.md", "spec/operators.md#算术"],
  ["language/operators.md#运算符优先级", "spec/operators.md#分组规则"],
  ["language/operators.md#乘方与负号", "spec/operators.md#乘方和前缀"],
  ["language/operators.md#算术运算", "spec/operators.md#算术"],
  ["language/operators.md#取余", "spec/operators.md#算术"],
  ["language/operators.md#比较运算", "spec/operators.md#比较"],
  ["language/operators.md#非有限浮点数", "spec/values.md#非有限浮点数"],
  ["language/operators.md#逻辑运算", "spec/operators.md#条件选择与短路"],
  ["language/operators.md#逻辑和控制", "spec/operators.md#条件选择与短路"],
  ["language/operators.md#管道和分组", "spec/syntax.md#管道和绑定"],
  ["language/calls.md", "spec/functions.md"],
  ["language/calls.md#函数调用", "spec/functions.md#调用约定"],
  ["language/calls.md#管道调用", "spec/functions.md#管道"],
  ["language/calls.md#管道和分组", "spec/syntax.md#管道和绑定"],
  ["language/calls.md#多步计算和注释", "spec/syntax.md#多步计算和注释"],
  ["language/calls.md#表达式元素与求值", "examples/totals.md#一次处理一个数组"],
  ["language/lambda.md", "spec/functions.md#lambda-参数"],
  ["language/lambda.md#闭包捕获", "spec/functions.md#闭包"],
  ["language/lambda.md#跨行保存闭包", "spec/rows.md#跨行保存闭包"],
  ["language/associations.md", "spec/values.md#关联列表"],
  ["language/associations.md#按固定键读取字段", "spec/values.md#固定键和动态键"],
  ["language/associations.md#关联列表的映射与归约", "examples/grouping.md#关联列表的映射与归约"],
  ["spec/evaluation.md#核心和注册表", "spec/functions.md#核心和注册表"],
  ["spec/evaluation.md#管道", "spec/functions.md#管道"],
  ["spec/evaluation.md#闭包", "spec/functions.md#闭包"],
  ["spec/evaluation.md#模板引用", "functions/fmt.md#模板引用"],
  ["spec/values.md#逻辑和组合", "spec/operators.md#条件选择与短路"],
  ["spec/06-operators.md#逻辑和组合", "spec/operators.md#条件选择与短路"],
  ["spec/functions.md#数值函数", "functions/numbers.md"],
  ["spec/functions.md#文本与序列", "functions/text.md#文本参数的类型"],
  ["spec/functions.md#数组与空值", "functions/collections.md#数组与空值"],
  ["spec/functions.md#位置与数量", "functions/sequences.md#位置与数量"],
  ["spec/functions.md#范围", "functions/collections.md#范围生成"],
  ["spec/functions.md#高阶函数", "functions/higher-order.md#实参和回调何时执行"],
  ["spec/functions.md#格式模板", "functions/fmt.md#格式模板"],
  ["spec/functions.md#正则编码和日期", "functions/README.md#按用途查函数"],
  ["spec/functions.md#标准环境", "functions/environment.md"],
  ["functions/text.md#把值转成文本", "spec/values.md#文本表示"],
]);

export function resolveChapter(chapters, bookmark) {
  try {
    bookmark = decodeURIComponent(bookmark);
  } catch {
    // Keep the chapter readable even if a copied fragment ends mid-character.
    bookmark = bookmark.split("#")[0];
  }
  if (moved.has(bookmark)) return moved.get(bookmark);
  const [file, anchor] = bookmark.split("#");
  const [entry, group] = oldSpec.get(file) ?? [];
  if (group && anchor === "核验用例") return "spec/cases.md#" + group;
  const paths = previous.get(file) ?? [entry?.split("#")[0] ?? file];
  if (anchor) {
    for (const path of paths) {
      const redirect = moved.get(path + "#" + anchor);
      if (redirect) return redirect;
      const current = (moved.get(path) ?? path).split("#")[0];
      const dest = current + "#" + anchor;
      // The old page may have moved before this section was split off.
      if (moved.has(dest)) return moved.get(dest);
      if (chapters.get(current)?.sections.some(section => section.id === dest)) return dest;
    }
  }
  const home = entry ?? paths[0];
  return moved.get(home) ?? (chapters.has(paths[0]) ? home : "README.md");
}
