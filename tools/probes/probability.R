# Optional differential test. Only base R and the supplied hxe are needed.
args <- commandArgs(trailingOnly = TRUE)
if (length(args) != 1L) {
  stop("Usage: Rscript --vanilla tools/probes/probability.R path/to/hxe")
}
hxe <- normalizePath(args[[1]], mustWork = TRUE)
cat(R.version.string, "\n")

# Preserve binary64 inputs through TSV, especially near 0 and 1.
check_rows <- function(label, expr, input, expected, relative, bracket = NULL) {
  fields <- lapply(input, function(x) if (is.numeric(x)) sprintf("%.17g", x) else x)
  rows <- do.call(paste, c(fields, sep = "\t"))
  text <- system2(hxe, c("-E", shQuote(expr), "stdin"), input = rows, stdout = TRUE)
  stopifnot(is.null(attr(text, "status")), length(text) == length(rows))
  actual <- as.matrix(read.table(text = text, sep = "\t", colClasses = "numeric"))
  stopifnot(identical(dim(actual), dim(expected)), !anyNA(expected))
  scale <- abs(expected)
  scale[, -relative] <- pmax(1, scale[, -relative])
  # Compare infinite endpoints exactly and tiny tail probabilities relatively.
  ok <- actual == expected | (is.finite(actual) & is.finite(expected) &
                             abs(actual - expected) <= 1e-10 * scale)
  if (!is.null(bracket)) {
    # qgamma and qchisq can lose digits in the far upper tail. Test
    # every inverse against the independent forward CDF on both sides.
    ok[, 4] <- bracket(actual[, 4], TRUE)
    ok[, 5] <- bracket(actual[, 5], FALSE)
  }
  mismatch <- which(!ok | is.na(ok), arr.ind = TRUE)
  if (nrow(mismatch)) {
    i <- mismatch[1, 1]
    j <- mismatch[1, 2]
    stop(sprintf("%s field %d, row %s: expected %.17g, got %.17g",
                 label, j, rows[i], expected[i, j], actual[i, j]))
  }
  cat(label, nrow(expected), "rows,", ncol(expected), "fields\n")
}

# Use R to choose positions, then evaluate both tails at the same binary64
# position in each implementation. Test upper quantiles with p directly.
n <- 500L
set.seed(42001)
p <- c(10^runif(n/2, -20, -2), runif(n/2, 0.01, 0.99))
a <- 10^runif(n, 0.3, 3)
b <- 10^runif(n, 0.3, 3)
law <- function(name, stem, params, suffix, discrete = FALSE) {
  dist <- function(op, x, ...) {
    do.call(paste0(op, stem), c(list(x), params, list(...)))
  }
  x <- dist("q", runif(n, 0.001, 0.999))
  expected <- cbind(dist("d", x), dist("p", x), dist("p", x, lower.tail = FALSE),
                    dist("q", p), dist("q", p, lower.tail = FALSE))
  call <- function(op, arg, tail = "") {
    paste0("dist:", name, "_", op, "(", arg, suffix, tail, ")")
  }
  bracket <- function(q, lower) {
    tail <- function(q) dist("p", q, lower.tail = lower)
    if (discrete) {
      return(q == floor(q) & if (lower) tail(q-1) < p & p <= tail(q)
                             else tail(q-1) > p & p >= tail(q))
    }
    delta <- 1e-10 * pmax(1, abs(q))
    before <- tail(q - delta)
    after <- tail(q + delta)
    if (lower) before <= p & p <= after else before >= p & p >= after
  }
  upper <- ",upper_tail=true"
  expressions <- c(call(if (discrete) "pmf" else "pdf", "@1"),
                   call("cdf", "@1"), call("cdf", "@1", upper),
                   call("quantile", "@2"), call("quantile", "@2", upper))
  check_rows(name, paste0("[", paste(expressions, collapse = ","), "]"),
             c(list(x, p), unname(params)), expected, 1:3, bracket)
}
law("uniform", "unif", list(min = -a, max = b), ",min=@3,max=@4")
law("normal", "norm", list(mean = a, sd = b), ",mean=@3,sd=@4")
law("t", "t", list(df = a), ",@3")
law("binomial", "binom", list(size = ceiling(a), prob = b/(b+1)), ",@3,@4", TRUE)
law("poisson", "pois", list(lambda = a), ",@3", TRUE)
law("exponential", "exp", list(rate = a), ",@3")
law("gamma", "gamma", list(shape = a, scale = b), ",@3,@4")
law("beta", "beta", list(shape1 = a, shape2 = b), ",@3,@4")
law("chi_square", "chisq", list(df = a), ",@3")
law("f", "f", list(df1 = a, df2 = b), ",@3,@4")

# Vary the direction and confidence level independently of the observations.
set.seed(20261228)
fields <- function(z) c(z$statistic, z$parameter, z$p.value, z$conf.int[1:2])
trial <- function(i) {
  x <- rnorm(5, mean = runif(1, -3, 3), sd = runif(1, 0.1, 5))
  y <- rnorm(5, mean = runif(1, -3, 3), sd = runif(1, 0.1, 5))
  alt <- c("two.sided", "greater", "less")[i %% 3 + 1]
  level <- runif(1, 0.1, 0.99999)
  t <- function(...) t.test(..., mu = 0.2, conf.level = level, alternative = alt)
  tests <- c(fields(t(x)), fields(t(x, y, paired = TRUE)), fields(t(x, y)),
             fields(cor.test(x, y, conf.level = level, alternative = alt)))
  size <- sample(1:1000, 1)
  k <- sample(0:size, 1)
  prob <- runif(1)
  z <- binom.test(k, size, p = prob, alternative = alt, conf.level = level)
  cells <- sample(50:449, 4)
  chi <- chisq.test(matrix(cells, nrow = 2, byrow = TRUE), correct = i %% 2 == 0)
  c(x, y, level, k, size, prob, cells, tests, z$p.value, z$conf.int[1:2],
    chi$statistic, chi$p.value)
}
values <- t(vapply(seq_len(n), trial, numeric(43)))
inputs <- c(unname(as.list(as.data.frame(values[, 1:18]))),
            list(c("two_sided", "greater", "less")[seq_len(n) %% 3 + 1], seq_len(n) %% 2))
expr <- "
  [@1,@2,@3,@4,@5] as @x; [@6,@7,@8,@9,@10] as @y;
  (z=>[@z:statistic,@z:df,@z:p_value,first(@z:confidence_interval),last(@z:confidence_interval)]) as @fields;
  stat:exact_binomial_test(@12,@13,@14,alternative=@19,confidence=@11) as @bin;
  stat:chi_square_independence_test([[@15,@16],[@17,@18]],correct=@20==0) as @chi;
  concat(@fields(stat:one_sample_t_test(@x,mu=0.2,alternative=@19,confidence=@11)),
         @fields(stat:paired_t_test(@x,@y,mu=0.2,alternative=@19,confidence=@11)),
         @fields(stat:welch_t_test(@x,@y,mu=0.2,alternative=@19,confidence=@11)),
         @fields(stat:pearson_cor_test(@x,@y,alternative=@19,confidence=@11)),
         [@bin:p_value,first(@bin:confidence_interval),last(@bin:confidence_interval),
          @chi:statistic,@chi:p_value])"
check_rows("inference", expr, inputs, values[, 19:43], c(3, 8, 13, 18, 21, 25))

# Repeat the first observation and p-value to exercise ties. A null
# observation between the first two pairs is excluded at its position.
summaries <- function(row) {
  x <- row[c(1:4, 1)]
  y <- row[6:10]
  ps <- row[c(11, 14, 11)]
  c(median(x), quantile(x, 0.3, type = 7), mad(x, constant = 1),
    var(x), sd(x), cov(x, y), cor(x, y), rank(x),
    p.adjust(ps, "holm"), p.adjust(ps, "bonferroni"), p.adjust(ps, "BH"))
}
expr <- "
  [@1,@2,@3,@4,@1] as @x; [@1,null,@2,@3,@4,@1] as @pairs;
  [@6,1000,@7,@8,@9,@10] as @y; [@11,@14,@11] as @ps;
  concat([stat:median(@x),stat:quantile(@x,0.3),stat:median_abs_dev(@x),
          stat:var(@x),stat:sd(@x),stat:cov(@pairs,@y),stat:cor(@pairs,@y)],
         stat:rank(@x),stat:adjust_p(@ps),stat:adjust_p(@ps,method='bonferroni'),
         stat:adjust_p(@ps,method='BH'))"
check_rows("summaries and adjustments", expr, inputs[1:14],
           t(apply(values, 1, summaries)), 13:21)
