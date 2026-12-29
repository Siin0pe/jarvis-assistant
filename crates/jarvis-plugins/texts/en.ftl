# The page the browser shows after a sign-in to an online service.
sign-in-done = Signed in. You can close this page.
sign-in-refused = Sign-in refused. You can close this page.
# The permission cards of Google's changes (ADR-0145, ADR-0146, ADR-0148).
replacement =
    Replace: { $find }
    With: { $replace }
replacement-empty =
    Replace: { $find }
    With: (empty)
doc-append = Add text to the end of “{ $name }” (first tab)
doc-replace = Replace every occurrence in “{ $name }”
slide-replace = Replace every occurrence in “{ $name }”, matching case
slide-add = Add a slide at the end of “{ $name }”
slide-added-text =
    Title: { $title }
    Text: { $text }
role-view = view
role-comment = comment
role-edit = edit
file-create = Create a file
file-create-named = Create the file “{ $title }”
file-type = Type: { $mime }
file-copy-as = Copy “{ $file }” as “{ $title }”
file-copy = Copy “{ $file }”
file-rename = Rename “{ $file }” to “{ $title }”
file-update = Update “{ $file }”
file-new-name = New name: { $title }
file-description-cleared = Description: (cleared)
file-description = Description: { $description }
file-starred = Starred: yes
file-unstarred = Starred: no
file-share = Share “{ $file }” with { $email } ({ $role })
file-share-detail =
    File: { $file }
    With: { $email }
    Access: { $role }
file-trash = Move “{ $file }” to the trash
cells-clear =
    { $count ->
        [1] Clear cells of “{ $name }” (range { $ranges })
       *[other] Clear cells of “{ $name }” (ranges { $ranges })
    }
rows-append =
    { $count ->
        [1] Add a row to “{ $name }” (range { $range })
       *[other] Add { $count } rows to “{ $name }” (range { $range })
    }
cells-write = Write cells of “{ $name }” (range { $range })
formulas-write =
    { $count ->
        [1] Write a formula in “{ $name }” (range { $range })
       *[other] Write formulas in “{ $name }” (range { $range })
    }
cell-unchanged = (unchanged)
cell-empty = (empty)
