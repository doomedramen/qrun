# Prints the notices in source files, for scripts/licences: each comment that has one of the words below, once,
# after the name of the first file with it. In a file of text it is the paragraph, and in code the line.
# Writes the lines with those words to the file `lines`, as LINE<tab>FILE, without the signs of a comment.

function plain(s) {
    gsub(/[ \t\r]+/, " ", s)
    sub(/^[ \/*#;%@!<-]+/, "", s)
    sub(/[ *\/>-]+$/, "", s)
    return s
}

function end_of_block(   i, key) {
    if (found) {
        for (i = 1; i <= n; i++) key = key plain(block[i]) " "
        if (!(key in seen)) {
            seen[key] = 1
            print "\n---- " from "\n"
            for (i = 1; i <= n; i++) print block[i]
        }
    }
    n = 0
    found = 0
}

FNR == 1 {
    end_of_block()
    from = FILENAME
    inside = 0
    text = from ~ /\.(md|mkd|txt|rst|adoc)$/
}

{
    low = tolower($0)
    # What a README asks of contributions. It points to the licence named above it.
    sub(/licen[sc]ed as (above|mentioned)/, "", low)
    hit = low ~ /copyright|\(c\) *[12][0-9][0-9][0-9]|© *[12][0-9]|all rights reserved|public domain|spdx-license/ ||
        low ~ /(licen[sc]ed|released|distributed) under|available under the|general public licen[sc]e|freely granted/ ||
        low ~ /permission (is hereby|to use)|redistribution and use|provided .?.?as.is/ ||
        low ~ /licen[sc]e:|@licen[sc]e|licen[sc]ed (as|to)|(mit|bsd|isc|apache)[- ]licen[sc]ed/ ||
        low ~ /(^|[^a-z_])[al]?gpl(v|[^a-z]|$)/ ||
        $0 ~ /(^|[ \t*\/#])\([cC]\) +[A-Z][a-z]/
    if (hit) print plain($0) "\t" from >>lines

    if (text) comment = $0 !~ /^[ \t\r]*$/
    else {
        if ($0 ~ /^[ \t]*\/\*/) inside = 1
        comment = inside || $0 ~ /^[ \t]*(\/\/|\*|#|;|%|@|--|<!--)/
        if ($0 ~ /\*\//) inside = 0
    }
    if (!comment) end_of_block()
    if (comment || hit) block[++n] = $0
    if (hit) found = 1
    if (!comment) end_of_block()
}

END { end_of_block() }
