# Optional reference check for docs/design/date-namespace-plan.md.
args <- commandArgs(trailingOnly = TRUE)
if (length(args) != 1L) {
  stop("Usage: Rscript --vanilla tools/probes/lubridate.R path/to/hxe")
}
hxe <- normalizePath(args[[1]], mustWork = TRUE)
Sys.setenv(TZ = "UTC")
suppressPackageStartupMessages(library(lubridate))
cat(R.version.string, "lubridate", as.character(packageVersion("lubridate")),
    "timechange", as.character(packageVersion("timechange")), "\n")

check_rows <- function(expr, input, expected) {
  actual <- system2(hxe, c("-E", shQuote(expr), "stdin"), input = input, stdout = TRUE)
  stopifnot(is.null(attr(actual, "status")), !anyNA(expected),
            length(actual) == length(input), length(expected) == length(input))
  mismatch <- which(actual != expected)
  if (length(mismatch)) {
    i <- mismatch[1]
    stop(sprintf("%s: expected %s, got %s", input[i], expected[i], actual[i]))
  }
}

# Keep the first text and the order list fixed. Only the other row changes.
check_order <- function(other, fmt, first) {
  texts <- c("01/02/2024 00:00", other)
  expected <- c(first, "2024-12-31")
  guessed <- parse_date_time(texts, c("mdy HM", "dmy HM"))
  stopifnot(all(as_date(guessed) == as.Date(expected)))
  expr <- 'date:format(date:parse(@1,@2),"%F")'
  input <- paste(texts, fmt, sep = "\t")
  check_rows(expr, input, expected)
  check_rows(expr, rev(input), rev(expected))
}
check_order("12/31/2024 00:00", "%m/%d/%Y %R", "2024-01-02")
check_order("31/12/2024 00:00", "%d/%m/%Y %R", "2024-02-01")

# Compute the expected fields with accessors, independently of strftime.
iso_key <- function(x) sprintf("%04d-W%02d", isoyear(x), isoweek(x))
check_fields <- function(text, utc) {
  stopifnot(!anyNA(utc))
  expected <- sprintf(
    "%04d-%02d-%02d %03d %d %s", year(utc), month(utc), day(utc),
    yday(utc), wday(utc, week_start = 1), iso_key(utc)
  )
  check_rows('date:format(date:from_rfc3339(@1),"%F %j %u %G-W%V")', text, expected)
}

# One Gregorian cycle, including all ISO week-year boundaries.
dates <- seq(as.Date("2000-01-01"), as.Date("2399-12-31"), by = "day")
utc <- as.POSIXct(dates, tz = "UTC")
check_fields(paste0(dates, "T00:00:00Z"), utc)
different_year <- sum(year(utc) != isoyear(utc))
stopifnot(length(dates) == 146097L, different_year == 687L)
cat(length(dates), "days matched,", different_year, "with a different ISO year\n")

# Use the original calendar columns for the local key, not a fixed UTC offset.
flights <- read.delim("docs/data/nyc-flights-2013-01.tsv")
local_date <- make_date(flights$year, flights$month, flights$day)
utc <- ymd_hms(flights$time_hour, tz = "UTC")
check_fields(flights$time_hour, utc)
different_date <- sum(local_date != as_date(utc))
crossed <- iso_key(local_date) != iso_key(utc)
stopifnot(nrow(flights) == 27004L, different_date == 4031L, sum(crossed) == 541L,
          all(wday(local_date[crossed], week_start = 1) == 7L),
          all(wday(utc[crossed], week_start = 1) == 1L),
          all(local_date == as_date(with_tz(utc, "America/New_York"))))
cat(nrow(flights), "flights matched,", different_date, "changed date,",
    sum(crossed), "changed ISO week\n")
