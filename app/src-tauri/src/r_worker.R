# Scrift's helper inside R. Scrift starts R with this file and sends one
# line at a time on standard input:
#
#   run <folder>       runs <folder>/code.R and writes <folder>/result.json
#   install <folder>   installs the package named in <folder>/package
#
# It uses only what comes with R itself. All blocks of a document run in the
# same R, in the global environment, so what one block makes the next can
# use. When standard input closes (Scrift has gone), R stops too.

local({
  # ---- Writing the answer as JSON ----
  esc <- function(x) {
    x <- enc2utf8(as.character(x))
    x[is.na(x)] <- "NA"
    x <- iconv(x, "UTF-8", "UTF-8", sub = "?")
    x <- gsub("\\", "\\\\", x, fixed = TRUE)
    x <- gsub("\"", "\\\"", x, fixed = TRUE)
    x <- gsub("\n", "\\n", x, fixed = TRUE)
    x <- gsub("\r", "", x, fixed = TRUE)
    x <- gsub("\t", "\\t", x, fixed = TRUE)
    x <- gsub("[\001-\037]", "", x)
    paste0("\"", x, "\"")
  }
  arr <- function(x) paste0("[", paste(x, collapse = ","), "]")
  obj <- function(...) {
    v <- c(...)
    paste0("{", paste0("\"", names(v), "\":", v, collapse = ","), "}")
  }
  write_json <- function(text, file) {
    tmp <- paste0(file, ".tmp")
    con <- base::file(tmp, "wb")
    base::writeLines(enc2utf8(text), con, useBytes = TRUE)
    base::close(con)
    base::file.rename(tmp, file)
  }

  # ---- Tables ----
  max_rows <- 60L
  max_cols <- 30L
  max_lines <- 300L
  max_notes <- 20L

  # What becomes a real table in the report: data frames, matrices and
  # one- or two-way counts from table().
  as_table <- function(x) {
    if (inherits(x, "gtsummary")) {
      x <- tryCatch(as.data.frame(x), error = function(e) NULL)
      if (is.null(x)) return(NULL)
      names(x) <- gsub("**", "", names(x), fixed = TRUE)
      x[is.na(x)] <- ""
    }
    if (is.data.frame(x)) return(x)
    if (inherits(x, "table")) {
      if (length(dim(x)) == 1L) {
        out <- data.frame(names(x), as.vector(x), check.names = FALSE, stringsAsFactors = FALSE)
        head <- names(dimnames(x))
        names(out) <- c(if (is.null(head)) "" else head, "n")
        return(out)
      }
      if (length(dim(x)) == 2L) return(as.data.frame.matrix(x))
      return(NULL)
    }
    if (is.matrix(x) && (is.numeric(x) || is.character(x) || is.logical(x)) && is.null(attr(x, "class"))) {
      out <- as.data.frame(x, stringsAsFactors = FALSE)
      if (is.null(colnames(x))) names(out) <- paste0("[,", seq_len(ncol(x)), "]")
      return(out)
    }
    NULL
  }

  table_json <- function(x) {
    total <- nrow(x)
    all_cols <- ncol(x)
    named <- .row_names_info(x) > 0L
    if (all_cols > max_cols) x <- x[, seq_len(max_cols), drop = FALSE]
    if (total > max_rows) x <- utils::head(x, max_rows)
    rn <- if (named) row.names(x) else NULL
    heads <- names(x)
    x <- as.list(x)
    cols <- lapply(x, function(col) {
      if (is.data.frame(col) || is.matrix(col)) col <- do.call(paste, as.list(as.data.frame(col)))
      if (is.list(col)) return(vapply(col, function(v) paste(format(v), collapse = ", "), ""))
      if (is.numeric(col) || is.complex(col)) return(trimws(format(col)))
      out <- as.character(if (is.factor(col)) col else format(col, justify = "none"))
      if (is.character(col)) out <- as.character(col)
      out[is.na(col)] <- "NA"
      out
    })
    right <- vapply(x, function(col) is.numeric(col) || is.complex(col), NA)
    if (named) {
      cols <- c(list(rn), cols)
      heads <- c("", heads)
      right <- c(FALSE, right)
    }
    n <- min(total, max_rows)
    rows <- vapply(seq_len(n), function(i) arr(esc(vapply(cols, function(k) as.character(k[[i]]), ""))), "")
    obj(
      type = esc("table"),
      columns = arr(esc(heads)),
      right = arr(ifelse(right, "true", "false")),
      rows = arr(rows),
      total = as.character(total),
      columnsTotal = as.character(all_cols)
    )
  }

  # ---- Running a block ----
  run <- function(dir) {
    size <- as.numeric(strsplit(readLines(file.path(dir, "size"), warn = FALSE)[1], " ")[[1]])
    lines <- readLines(file.path(dir, "code.R"), encoding = "UTF-8", warn = FALSE)

    items <- character()
    notes <- character()
    failure <- NULL
    add <- function(x) items[[length(items) + 1L]] <<- x

    # Plots go to vector files, one per page, on a device opened when the
    # code first draws. SVG keeps every character and draws the letters as
    # shapes; PDF is for an R without the cairo library.
    devices <- 0L
    seen <- character()
    open_device <- function(...) {
      devices <<- devices + 1L
      name <- file.path(dir, sprintf("plot-%03d-%%03d", devices))
      ok <- isTRUE(capabilities("cairo")) && tryCatch({
        grDevices::svg(paste0(name, ".svg"), width = size[1], height = size[2])
        TRUE
      }, error = function(e) FALSE, warning = function(w) FALSE)
      if (!ok) grDevices::pdf(paste0(name, ".pdf"), width = size[1], height = size[2], onefile = FALSE)
      invisible()
    }
    options(device = open_device)
    plots <- function() {
      now <- sort(list.files(dir, pattern = "^plot-[0-9]+-[0-9]+[.](svg|pdf)$"))
      for (p in setdiff(now, seen)) add(obj(type = esc("plot"), file = esc(p)))
      seen <<- now
    }

    text_file <- file.path(dir, "text")
    base_sinks <- sink.number()
    show_text <- function() {
      while (sink.number() > base_sinks) sink()
      out <- if (file.exists(text_file)) readLines(text_file, n = max_lines + 1L, warn = FALSE) else character()
      unlink(text_file)
      if (length(out) > max_lines) {
        out <- c(out[seq_len(max_lines)], "[...]")
        note("message", sprintf("Only the first %d lines of printed text are kept.", max_lines))
      }
      if (any(nzchar(out))) add(obj(type = esc("text"), text = esc(paste(out, collapse = "\n"))))
    }
    note <- function(kind, text) {
      text <- sub("\n+$", "", text)
      if (nzchar(text) && length(notes) < max_notes) notes[[length(notes) + 1L]] <<- obj(kind = esc(kind), text = esc(text))
    }

    fail <- function(e, line) {
      call <- conditionCall(e)
      where <- if (is.null(call) || inherits(e, "scrift_parse")) "" else paste(deparse(call, nlines = 1L), collapse = " ")
      # Calls of this helper itself say nothing to the reader.
      if (grepl("^(eval|withVisible|withCallingHandlers)\\(", where)) where <- ""
      missing <- if (inherits(e, "packageNotFoundError") && !is.null(e$package)) e$package[1] else ""
      failure <<- obj(
        message = esc(conditionMessage(e)),
        call = esc(where),
        line = as.character(line),
        package = esc(missing)
      )
    }

    exprs <- tryCatch(
      parse(text = lines, keep.source = TRUE, encoding = "UTF-8"),
      error = function(e) {
        # "<text>:3:7: unexpected symbol": the line, then the message.
        m <- conditionMessage(e)
        line <- suppressWarnings(as.integer(sub("^<text>:([0-9]+):.*$", "\\1", strsplit(m, "\n")[[1]][1])))
        class(e) <- c("scrift_parse", class(e))
        e$message <- sub("^<text>:[0-9]+:[0-9]+: *", "", m)
        fail(e, if (is.na(line)) 0L else line)
        NULL
      }
    )
    refs <- attr(exprs, "srcref")
    for (i in seq_along(exprs)) {
      line <- if (is.null(refs)) 0L else as.integer(refs[[i]][1])
      sink(text_file)
      ok <- tryCatch(
        withCallingHandlers({
          value <- withVisible(eval(exprs[[i]], globalenv()))
          if (value$visible) {
            tab <- as_table(value$value)
            if (!is.null(tab) && ncol(tab) > 0L) {
              show_text()
              add(table_json(tab))
            } else if (isS4(value$value)) {
              methods::show(value$value)
            } else {
              print(value$value)
            }
          }
          TRUE
        },
        warning = function(w) {
          note("warning", conditionMessage(w))
          invokeRestart("muffleWarning")
        },
        message = function(m) {
          note("message", conditionMessage(m))
          invokeRestart("muffleMessage")
        }),
        error = function(e) {
          fail(e, line)
          FALSE
        },
        interrupt = function(e) FALSE
      )
      show_text()
      plots()
      if (!isTRUE(ok)) break
    }
    grDevices::graphics.off()
    plots()
    write_json(
      obj(items = arr(items), notes = arr(notes), error = if (is.null(failure)) "null" else failure),
      file.path(dir, "result.json")
    )
  }

  # ---- Installing a package ----
  install <- function(dir) {
    package <- readLines(file.path(dir, "package"), warn = FALSE)[1]
    problem <- tryCatch({
      # Packages go in the user's own library, made if it isn't there yet,
      # so this never needs an administrator.
      if (file.access(.libPaths()[1], 2L) != 0L) {
        own <- strsplit(Sys.getenv("R_LIBS_USER"), .Platform$path.sep, fixed = TRUE)[[1]][1]
        own <- path.expand(own)
        dir.create(own, recursive = TRUE, showWarnings = FALSE)
        .libPaths(c(own, .libPaths()))
      }
      options(timeout = max(600, getOption("timeout")))
      suppressWarnings(utils::install.packages(package, lib = .libPaths()[1], repos = "https://cloud.r-project.org", quiet = TRUE))
      if (nzchar(system.file(package = package))) "" else "R could not download or build it."
    }, error = conditionMessage)
    write_json(obj(problem = esc(problem)), file.path(dir, "result.json"))
  }

  options(
    width = 80L, warn = 1L, browser = function(...) invisible(), viewer = function(...) invisible(),
    crayon.enabled = FALSE, cli.num_colors = 1L, cli.unicode = TRUE, menu.graphics = FALSE,
    # Quiet progress bars: they are for a console.
    readr.show_progress = FALSE, dplyr.show_progress = FALSE, datatable.showProgress = FALSE
  )
  # Files attached to the document (R block → Data).
  data_dir <- Sys.getenv("SCRIFT_DATA")
  tools <- new.env()
  tools$attached_file <- function(name) {
    path <- file.path(data_dir, name)
    if (!file.exists(path)) stop("No file called \"", name, "\" is attached to this report", call. = FALSE)
    path
  }
  environment(tools$attached_file) <- list2env(list(data_dir = data_dir), parent = baseenv())
  attach(tools, name = "scrift")

  home <- Sys.getenv("SCRIFT_FOLDER")
  if (nzchar(home) && dir.exists(home)) setwd(home)

  input <- file("stdin", open = "r", encoding = "UTF-8")
  repeat {
    line <- readLines(input, n = 1L, warn = FALSE)
    if (!length(line)) break
    dir <- sub("^[a-z]+ ", "", line)
    if (startsWith(line, "run ")) run(dir)
    else if (startsWith(line, "install ")) install(dir)
  }
})
