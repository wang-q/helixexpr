# Optional date reference check documented in docs/maintenance/test-sources.md.
args <- commandArgs(trailingOnly = TRUE)
if (!length(args) || length(args) > 2L) {
  stop("Usage: Rscript --vanilla tools/probes/lubridate.R path/to/hxe [builtin-hxe]")
}
hxe <- normalizePath(args[[1]], mustWork = TRUE)
builtin_hxe <- if (length(args) == 2L) normalizePath(args[[2]], mustWork = TRUE) else hxe
Sys.setenv(TZ = "UTC")
suppressPackageStartupMessages(library(lubridate))
cat(R.version.string, "lubridate", as.character(packageVersion("lubridate")),
    "timechange", as.character(packageVersion("timechange")), "\n")

check_rows <- function(expr, input, expected, bin = hxe, flags = character()) {
  actual <- system2(bin, c(flags, "-E", shQuote(expr), "stdin"), input = input, stdout = TRUE)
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
check_formatted <- function(text, utc) {
  stopifnot(!anyNA(utc))
  expected <- sprintf(
    "%04d-%02d-%02d %03d %d %s", year(utc), month(utc), day(utc),
    yday(utc), wday(utc, week_start = 1), iso_key(utc)
  )
  check_rows('date:format(date:from_rfc3339(@1),"%F %j %u %G-W%V")', text, expected)
}

fields <- paste(
  'date:from_rfc3339(@1) as @t;',
  '[date:year(@t),date:month(@t),date:day(@t),date:day_of_year(@t),',
  'date:hour(@t),date:minute(@t),date:second(@t)]'
)
check_fields <- function(text, utc) {
  stopifnot(!anyNA(utc))
  expected <- paste(year(utc), month(utc), day(utc), yday(utc),
                    hour(utc), minute(utc), as.integer(second(utc)), sep = "\t")
  check_rows(fields, text, expected, builtin_hxe)
}

# One Gregorian cycle, including all ISO week-year boundaries.
dates <- seq(as.Date("2000-01-01"), as.Date("2399-12-31"), by = "day")
utc <- as.POSIXct(dates, tz = "UTC")
midnights <- paste0(dates, "T00:00:00Z")
check_formatted(midnights, utc)
check_fields(midnights, utc)
check_rows(
  paste('date:make(@1,@2,@3) as @t;',
        '[date:format(@t,"%F"),date:weekday(@t),date:format(date:floor(@t,"week"),"%F")]'),
  paste(year(dates), month(dates), day(dates), sep = "\t"),
  paste(dates, wday(dates, week_start = 1), floor_date(dates, "week", week_start = 1),
        sep = "\t"),
  builtin_hxe
)
different_year <- sum(year(utc) != isoyear(utc))
stopifnot(length(dates) == 146097L, different_year == 687L)
cat(length(dates), "days matched,", different_year, "with a different ISO year\n")

# Every ordinary second, with a fractional-hour offset crossing back to leap day.
clock <- format(ymd("2024-03-01", tz = "UTC") + 0:86399, "%FT%T+05:45", tz = "UTC")
instants <- ymd_hms(clock, tz = "UTC")
stopifnot(length(unique(instants)) == 86400L, sum(day(instants) == 29L) == 20700L)
check_fields(clock, instants)
cat(length(clock), "distinct clock times matched across the UTC leap-day boundary\n")

# POSIXct rounds the last nanosecond up and cannot represent leap seconds.
check_rows(
  fields,
  c("2024-03-01T01:04:05.250+08:00", "2023-12-31T23:30:07-01:00",
    "2018-12-31T23:59:59.999999999Z", "1969-12-31T23:59:59.750Z",
    "2016-12-31T23:59:60.250Z"),
  c("2024\t2\t29\t60\t17\t4\t5", "2024\t1\t1\t1\t0\t30\t7",
    "2018\t12\t31\t365\t23\t59\t59", "1969\t12\t31\t365\t23\t59\t59",
    "2016\t12\t31\t366\t23\t59\t60"),
  builtin_hxe
)

# Use the original calendar columns for the local key, not a fixed UTC offset.
flights <- read.delim("docs/data/nyc-flights-2013-01.tsv")
local_date <- make_date(flights$year, flights$month, flights$day)
utc <- ymd_hms(flights$time_hour, tz = "UTC")
check_formatted(flights$time_hour, utc)
check_fields(flights$time_hour, utc)
different_date <- sum(local_date != as_date(utc))
crossed <- iso_key(local_date) != iso_key(utc)
stopifnot(nrow(flights) == 27004L, different_date == 4031L, sum(crossed) == 541L,
          all(wday(local_date[crossed], week_start = 1) == 7L),
          all(wday(utc[crossed], week_start = 1) == 1L),
          all(local_date == as_date(with_tz(utc, "America/New_York"))))
cat(nrow(flights), "flights matched,", different_date, "changed date,",
    sum(crossed), "changed ISO week\n")

# Always check the built-ins. An older first binary may run the prototypes.
check_calendar <- function(expr, input, expected) {
  check_rows(gsub("@date:", "date:", expr, fixed = TRUE), input, expected, builtin_hxe)
  script <- paste('import("date-candidates.hxe") as @date;', expr)
  check_rows(script, input, expected, flags = c("--imports", "tools/probes"))
}

# Valid integer-valued floats and the explicit pipe slot must work together.
check_calendar('2.0 | @date:make(@1,_,29) | date:format("%F")', "2000", "2000-02-29")

# Select the last Friday by enumerating all dates, independently of the
# calculation that works backwards from the end of each month.
fridays <- dates[wday(dates, week_start = 1) == 5L]
last <- fridays[!duplicated(format(fridays, "%Y-%m"), fromLast = TRUE)]
month_length <- as.integer(days_in_month(last))
month_end <- make_date(year(last), month(last), month_length)
stopifnot(length(last) == 4800L)
check_calendar(
  paste('@date:days_in_month(@1,@2) as @n;',
        '@date:make(@1,@2,@n) | @date:weekday() as @w;',
        '@date:make(@1,@2,@n - ((@w - 5 + 7) % 7)) as @friday;',
        '[@n,@w,date:format(@friday,"%F")]'),
  paste(year(last), month(last), sep = "\t"),
  paste(month_length, wday(month_end, week_start = 1), last, sep = "\t")
)
cat(length(last), "month lengths, final weekdays and last Fridays matched\n")

local_day <- wday(local_date, week_start = 1)
utc_day <- wday(utc, week_start = 1)
weekend_changed <- sum((local_day >= 6L) != (utc_day >= 6L))
stopifnot(sum(local_day >= 6L) == 6033L, sum(utc_day >= 6L) == 6052L,
          weekend_changed == 1101L)
check_calendar(
  '[@date:weekday(@date:make(@1,@2,@3)),@date:weekday(date:from_rfc3339(@4))]',
  paste(flights$year, flights$month, flights$day, flights$time_hour, sep = "\t"),
  paste(local_day, utc_day, sep = "\t")
)
cat(weekend_changed, "flights changed weekend status\n")

# time_hour is the scheduled hour in UTC. The other time columns use local HHMM.
scheduled <- utc + dminutes(flights$minute)
stopifnot(length(unique(minute(scheduled))) == 60L)
check_fields(format(scheduled, "%FT%TZ", tz = "UTC"), scheduled)
actual <- scheduled + dminutes(flights$dep_delay)
local_hhmm <- function(t) {
  ny <- with_tz(t, "America/New_York")
  hour(ny) * 100 + minute(ny)
}
known <- !is.na(actual)
changed <- sum(as_date(actual[known]) != as_date(scheduled[known]))
stopifnot(all(local_hhmm(scheduled) == flights$sched_dep_time),
          all(known == !is.na(flights$dep_time)),
          all(local_hhmm(actual[known]) == flights$dep_time[known]),
          sum(known) == 26483L, changed == 719L)
week_start <- as_date(floor_date(scheduled, "week", week_start = 1))
check_calendar(
  paste('date:from_rfc3339(@1) | @date:add_seconds(60 * @2) as @planned;',
        'if(is_null(@3),null,@date:add_seconds(@planned,60 * @3)) as @actual;',
        '[date:format(@planned,"%FT%TZ"),',
        'if(is_null(@actual),null,date:format(@actual,"%FT%TZ")),',
        'date:format(@date:floor(@planned,"week"),"%F")]'),
  paste(flights$time_hour, flights$minute, ifelse(known, flights$dep_delay, ""), sep = "\t"),
  paste(format(scheduled, "%FT%TZ"), ifelse(known, format(actual, "%FT%TZ"), ""),
        week_start, sep = "\t")
)
cat(sum(known), "departures matched,", changed, "changed UTC date\n")
print(table(week_start))

# Exercise every unit across a UTC month change, an ISO week-year boundary
# and an instant exactly on all five boundaries.
stamps <- c("2024-03-01T01:04:05+08:00", "2021-01-03T22:12:34Z", "2024-01-01T00:00:00Z")
instants <- ymd_hms(stamps, tz = "UTC")
for (unit in c("hour", "day", "week", "month", "year")) {
  check_calendar(
    'date:from_rfc3339(@1) | @date:floor(@2) | date:format("%FT%TZ")',
    paste(stamps, unit, sep = "\t"),
    format(floor_date(instants, unit, week_start = 1), "%FT%TZ", tz = "UTC")
  )
}

# POSIXct cannot distinguish a leap second. Check these HelixExpr cases
# against literal expectations, including nanoseconds across midnight.
check_calendar(
  'date:from_rfc3339(@1) | @date:add_seconds(@2) | date:format("%FT%T%.fZ")',
  c(paste("2016-12-31T23:59:60.250Z", -1:1, sep = "\t"),
    "1969-12-31T23:59:59.250Z\t1", "2024-03-01T00:00:01.123456789Z\t-2"),
  c("2016-12-31T23:59:59.250Z", "2016-12-31T23:59:60.250Z",
    "2017-01-01T00:00:00.250Z", "1970-01-01T00:00:00.250Z",
    "2024-02-29T23:59:59.123456789Z")
)
cat("Floor boundaries and subsecond arithmetic matched\n")
