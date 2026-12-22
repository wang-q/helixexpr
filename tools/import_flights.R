# Export January 2013 from the pinned nycflights13 flights.rda as TSV.
args <- commandArgs(trailingOnly = TRUE)
if (length(args) != 2L) {
  stop("Usage: Rscript tools/import_flights.R flights.rda output.tsv")
}

dataset <- new.env(parent = emptyenv())
stopifnot(identical(load(args[[1L]], envir = dataset), "flights"))
flights <- dataset$flights
stopifnot(is.data.frame(flights))
class(flights) <- "data.frame"
expected <- c(
  "year", "month", "day", "dep_time", "sched_dep_time", "dep_delay",
  "arr_time", "sched_arr_time", "arr_delay", "carrier", "flight",
  "tailnum", "origin", "dest", "air_time", "distance", "hour", "minute",
  "time_hour"
)
stopifnot(identical(names(flights), expected))
flights <- flights[flights$year == 2013L & flights$month == 1L, ]
stopifnot(nrow(flights) == 27004L)
flights$time_hour <- format(flights$time_hour, "%Y-%m-%dT%H:%M:%SZ", tz = "UTC")
text <- unlist(flights[vapply(flights, is.character, logical(1L))], use.names = FALSE)
stopifnot(!any(grepl("[\t\r\n]", text)))

output <- file(args[[2L]], open = "wb")
write.table(flights, output, sep = "\t", quote = FALSE, na = "", row.names = FALSE)
close(output)
