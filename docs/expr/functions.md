# 函数索引

[文档目录](../README.md) · [语言入门](../LANGUAGE.md) · [按用途查函数](#按用途查函数) · [内置函数 A–Z](#内置函数) · [标准环境](#标准环境) · [函数调用与管道](syntax.md#函数调用)

已知函数名时，在本页搜索 `名字(`，点击签名可跳到用法和示例。找不到 `print`、`env` 或 `now` 时，先核对宿主是否启用了[标准环境](#标准环境)。

## 按用途查函数

| 要做什么 | 从这里查 |
| --- | --- |
| 判断类型、处理空值、选择分支 | [类型判断](literals.md#类型判断)、[空值和空字段](literals.md#空值和空字段)、[if 和 default](operators.md#逻辑和控制) |
| 转换数字、取整、求和、检查精度 | [数值转换与统计](numbers.md)、[非有限浮点数](operators.md#非有限浮点数) |
| 计算长度、查找、切分、拼接 | [文本和数组共用的函数](collections.md#通用函数)、[用分隔符拼接](collections.md#用分隔符拼接) |
| 清理文本、匹配模式、生成标签 | [文本处理](text.md#文本处理)、[正则表达式](text.md#正则表达式)、[格式化](fmt.md) |
| 编解码、计算摘要 | [编码和摘要](text.md#编码和摘要) |
| 解析和比较时间、按日期分组 | [日期时间与 UTC](datetime.md)、[读取时钟](datetime.md#读取当前时间) |
| 生成序列、按下标或键取值 | [范围生成](collections.md#范围生成)、[数组操作](collections.md#数组操作)、[关联列表](collections.md#关联列表) |
| 映射、筛选、排序和归约 | [选用高阶函数](higher-order.md#高阶函数)、[编写回调](lambda.md#lambda-参数) |

## 内置函数

核心提供以下 86 个函数。`?` 标记可选参数，`...` 表示列出的必需参数之后还可继续传参。
例如 `substr(s, start, length?)` 接受两个或三个参数，`zip(xs, ys, ...)` 至少需要两个。
本页两张签名表属于[函数规范](../spec/07-functions.md#调用约定)。返回列给出常规类型，空值和错误等特殊情况见各项链接。

| 调用 | 返回 | 说明 |
| --- | --- | --- |
| [`abs(x)`](numbers.md#absceilfloorround-和-sqrt) | 数值 | 绝对值，最小整数的绝对值越界 |
| [`assoc(xs, key)`](collections.md#关联列表) | 数组或空值 | 第一对匹配的 `[键,值]`，缺键返回 `null` |
| [`base64(s)`](text.md#编码和摘要) | 文本 | 将 UTF-8 编码成 Base64 |
| [`ceil(x)`](numbers.md#absceilfloorround-和-sqrt) | 整数 | 向上取整 |
| [`char_len(s)`](text.md#char_len-和-wordcount) | 整数 | 文本的 Unicode 标量数 |
| [`concat(x, ...)`](collections.md#concat) | 文本或数组 | 按首参选择文本拼接或数组连接 |
| [`contains(x, part)`](collections.md#lenis_empty-和-contains) | 布尔 | 检查子串或数组成员 |
| [`cos(x)`](numbers.md#三角函数) | 浮点 | 余弦，输入弧度 |
| [`count(xs)`](collections.md#取值和组合) | 整数 | 元素总数，`null` 元素也计入 |
| [`default(value, fallback)`](operators.md#逻辑和控制) | 值 | 按真假选择原值或备用值，两个实参都求值 |
| [`drop(x, n)`](collections.md#take-和-drop) | 文本或数组 | 取切分点及其后的部分 |
| [`ends_with(s, suffix)`](text.md#starts_withends_with-和-replace) | 布尔 | 检查后缀 |
| [`exp(x)`](numbers.md#幂和对数) | 浮点 | 自然指数 |
| [`filter(xs, predicate)`](higher-order.md#filter-和-filter_index) | 数组 | 保留满足条件的原元素 |
| [`filter_index(xs, predicate)`](higher-order.md#filter-和-filter_index) | 数组 | 返回这些元素从 0 开始的下标 |
| [`first(xs)`](collections.md#取值和组合) | 值 | 第一项，空数组返回 `null` |
| [`flat_map(xs, f)`](higher-order.md#flat_map) | 数组 | 映射后展开一层 |
| [`flatten(xs)`](collections.md#修改和组合数组) | 数组 | 展开一层嵌套数组 |
| [`float(x)`](numbers.md#int-和-float) | 浮点 | 转为双精度数 |
| [`floor(x)`](numbers.md#absceilfloorround-和-sqrt) | 整数 | 向下取整 |
| [`fmt(template, ...)`](fmt.md#格式化) | 文本 | 把参数或绑定值填入模板 |
| [`grouped(xs, size)`](collections.md#修改和组合数组) | 数组 | 按组长切分，保留最后不足一组的部分 |
| [`if(condition, yes, no)`](operators.md#逻辑和控制) | 值 | 只求选中一支，三个实参都要写 |
| [`int(x)`](numbers.md#int-和-float) | 整数 | 向零截断，整数文本保留全部有效位 |
| [`is_bool(x)`](literals.md#类型判断) | 布尔 | 是否为布尔值 |
| [`is_empty(x)`](collections.md#lenis_empty-和-contains) | 布尔 | 检查空值、空文本或空数组 |
| [`is_finite(x)`](operators.md#非有限浮点数) | 布尔 | 是否为有限数值 |
| [`is_float(x)`](literals.md#类型判断) | 布尔 | 是否为浮点数 |
| [`is_inf(x)`](operators.md#非有限浮点数) | 布尔 | 是否为正无穷或负无穷 |
| [`is_int(x)`](literals.md#类型判断) | 布尔 | 是否为整数 |
| [`is_list(x)`](literals.md#类型判断) | 布尔 | 是否为数组 |
| [`is_nan(x)`](operators.md#非有限浮点数) | 布尔 | 是否为浮点 NaN |
| [`is_null(x)`](literals.md#类型判断) | 布尔 | 是否为空值 |
| [`is_numeric(x)`](literals.md#类型判断) | 布尔 | 是否为整数或浮点数 |
| [`is_string(x)`](literals.md#类型判断) | 布尔 | 是否为文本 |
| [`item(xs, index)`](collections.md#取值和组合) | 值 | 取一项，越界报 `Bounds` |
| [`join(xs, separator)`](collections.md#用分隔符拼接) | 文本 | 在相邻项之间插入分隔符 |
| [`last(xs)`](collections.md#取值和组合) | 值 | 最后一项，空数组返回 `null` |
| [`len(x)`](collections.md#lenis_empty-和-contains) | 整数 | 文本的 Unicode 标量数或数组的元素数 |
| [`ln(x)`](numbers.md#幂和对数) | 浮点 | 自然对数 |
| [`log10(x)`](numbers.md#幂和对数) | 浮点 | 以 10 为底的对数 |
| [`lookup(xs, key)`](collections.md#关联列表) | 值 | 第一对匹配的值，缺键返回 `null` |
| [`lower(s)`](text.md#trimupper-和-lower) | 文本 | 转小写 |
| [`map(xs, f)`](higher-order.md#map) | 数组 | 每项映射到一个结果 |
| [`max(x, ...)`](numbers.md#min-和-max) | 数值或空值 | 选择最大值，允许一维数组 |
| [`md5(s)`](text.md#编码和摘要) | 文本 | MD5 摘要 |
| [`mean(xs)`](numbers.md#sum-和-mean) | 浮点或空值 | 算术平均数，空数组得 `null` |
| [`min(x, ...)`](numbers.md#min-和-max) | 数值或空值 | 选择最小值，允许一维数组 |
| [`nth(xs, index)`](collections.md#取值和组合) | 值 | 取一项，越界返回 `null` |
| [`partition(xs, predicate)`](higher-order.md#take_while-和-partition) | 数组 | 按是否返回布尔值 `true` 分为两组 |
| [`pow(x, y)`](numbers.md#幂和对数) | 浮点 | 计算 `x` 的 `y` 次方 |
| [`range(start_or_end, end?, step?)`](collections.md#范围生成) | 数组 | 单参为终点，双参为起点和终点，第三参为步长 |
| [`reduce(xs, initial, f)`](higher-order.md#reduce) | 值 | 从左向右归约，每次传入累计值和当前项 |
| [`regex_extract(s, pattern, group?)`](text.md#正则表达式) | 文本或空值 | 首次匹配的全文或指定捕获组 |
| [`regex_match(s, pattern)`](text.md#正则表达式) | 布尔 | 字符串中是否有匹配 |
| [`regex_replace(s, pattern, replacement)`](text.md#替换模板) | 文本 | 替换全部匹配，替换文本可引用捕获组 |
| [`replace(s, from, to)`](text.md#starts_withends_with-和-replace) | 文本 | 替换全部不重叠的匹配 |
| [`replace_nth(xs, index, value)`](collections.md#修改和组合数组) | 数组 | 生成替换一项后的新数组 |
| [`reverse(xs)`](collections.md#修改和组合数组) | 数组 | 翻转最外层顺序 |
| [`round(x)`](numbers.md#absceilfloorround-和-sqrt) | 整数 | 舍入到最近整数，正好居中时远离零 |
| [`sha256(s)`](text.md#编码和摘要) | 文本 | SHA-256 摘要 |
| [`sin(x)`](numbers.md#三角函数) | 浮点 | 正弦，输入弧度 |
| [`sin_deg(x)`](numbers.md#三角函数) | 浮点 | 正弦，输入度数 |
| [`sin_rad(x)`](numbers.md#三角函数) | 浮点 | 与 `sin` 相同 |
| [`slice(xs, start, end?)`](collections.md#取值和组合) | 数组 | 从起点取到终点之前 |
| [`sort(xs)`](higher-order.md#稳定排序) | 数组 | 按元素值稳定排序 |
| [`sort_by(xs, key)`](higher-order.md#稳定排序) | 数组 | 按计算出的键稳定排序 |
| [`split(s, separator)`](text.md#split) | 数组 | 按字面分隔符拆分 |
| [`sqrt(x)`](numbers.md#absceilfloorround-和-sqrt) | 浮点 | 平方根，负数得 `NaN` |
| [`starts_with(s, prefix)`](text.md#starts_withends_with-和-replace) | 布尔 | 检查前缀 |
| [`str(x)`](text.md#把值转成文本) | 文本 | 标量转文本，集合转紧凑表示，函数显示为 `<lambda>` |
| [`strftime(time, format)`](datetime.md#按指定格式输出) | 文本 | 将时间或 RFC 3339 文本格式化为 UTC 文本 |
| [`strptime(s, format)`](datetime.md#从文本读出时刻) | 日期时间 | 按格式解析时间，换算到 UTC |
| [`substr(s, start, length?)`](text.md#substr) | 文本 | 从起点取指定长度，省略长度时取到末尾 |
| [`sum(xs)`](numbers.md#sum-和-mean) | 数值 | 数组求和，空数组得整数 0 |
| [`take(x, n)`](collections.md#take-和-drop) | 文本或数组 | 取切分点以前的部分 |
| [`take_while(xs, predicate)`](higher-order.md#take_while-和-partition) | 数组 | 取满足条件的最长前缀 |
| [`tan(x)`](numbers.md#三角函数) | 浮点 | 正切，输入弧度 |
| [`trim(s)`](text.md#trimupper-和-lower) | 文本 | 去掉两端空白 |
| [`truncate(s, length, suffix?)`](text.md#truncate) | 文本 | 超长时截短，默认后缀 `...` |
| [`type(x)`](literals.md#类型判断) | 文本 | 返回类型名 |
| [`unbase64(s)`](text.md#编码和摘要) | 文本 | 将 Base64 还原为 UTF-8 文本 |
| [`unique(xs)`](collections.md#去重和查找) | 数组 | 去重，保留最先出现的一项 |
| [`upper(s)`](text.md#trimupper-和-lower) | 文本 | 转大写 |
| [`wordcount(s)`](text.md#char_len-和-wordcount) | 整数 | 按空白分词并计数 |
| [`zip(xs, ys, ...)`](collections.md#修改和组合数组) | 数组 | 按位置组成多个数组，长度取最短 |

## 标准环境

以下七个函数由宿主选择注册。hxe、在线演示和原生演示都启用它们，普通 Rust `parse` 不启用。
只有执行到调用处才读取环境或写出内容，未选中的分支和常量折叠都不会提前调用这些函数。

| 调用 | 返回 | 说明 |
| --- | --- | --- |
| [`cwd()`](#时钟版本和进程信息) | 文本或空值 | 当前工作目录，读取失败返回 `null` |
| [`env(name)`](#时钟版本和进程信息) | 文本或空值 | 读取环境变量，未设置或无法读取时返回 `null` |
| [`eprint(value, ...)`](#输出和返回值) | 最后一个实参 | 向标准错误写一行 |
| [`now()`](#时钟版本和进程信息) | 日期时间 | 当前 UTC 时间，浏览器使用用户设备的时钟 |
| [`platform()`](#时钟版本和进程信息) | 文本 | 编译目标系统名，浏览器为 `wasm` |
| [`print(value, ...)`](#输出和返回值) | 最后一个实参 | 向标准输出写一行 |
| [`version()`](#时钟版本和进程信息) | 文本 | 宿主提供的程序版本 |

### 时钟、版本和进程信息

`now()` 读取当前 UTC 时间，浏览器使用设备时钟。`version()` 由宿主提供。`platform()` 在本机返回 `linux`、`macos`、`windows` 等编译目标系统名。
原生环境下 `env` 要求变量名为文本，已设置的空串仍为空串。`cwd()` 读取工作目录。
在 WebAssembly 目标上，包括浏览器和 WASI，`platform()` 返回 `"wasm"`，`env` 和 `cwd` 返回 `null`。

下面只检查类型和版本是否为空。同一段表达式也能在原生环境运行。[试算](https://wang-q.github.io/helixexpr/#environment)

```helixexpr
[type(now()),type(platform()),len(version())>0,is_null(env("")),is_null(cwd()) or is_string(cwd())]
```

原生环境可读取进程变量，只应向可信表达式开放。Rust 接入见[注册标准环境](../host/functions.md#注册标准环境)。

### 输出和返回值

浏览器按调用顺序显示两个输出通道，表达式结果单独显示为 `["out", "err"]`。[试算](https://wang-q.github.io/helixexpr/#output-channels)

```helixexpr
[print("out"),eprint("err")]
```

`print` 和 `eprint` 至少接受一个参数，各参数按 `str` 的规则[转成文本](text.md#把值转成文本)，用一个空格分隔，末尾加换行。
返回最后一个参数的原值。例如 `[1,2,3] | map(x=>print(@x*2)) | sum()` 依次写出 2、4、6，结果为 12。
`print(x=>@x+1)(4)` 先写出 `<lambda>`，再调用返回的函数，得到 5。hxe 会对返回值另行[分列输出](../cli/output.md#输出文本和各模式)。
输出失败报 `Io`，同一个标准环境实例的输出累计超过 1,000,000 字节报 `Limit`，先前写出的内容保留。

hxe 在每行求值前重置输出预算。下面先输出一行，再写出返回的整数 42。如何单独保存结果见[输出通道](../cli/output.md#标准环境与输出通道)。

```console
$ hxe -E 'print("x",42)'
x 42
42
```
