# The page the browser shows after a sign-in to an online service.
sign-in-done = Connexion faite. Tu peux fermer cette page.
sign-in-refused = Connexion refusée. Tu peux fermer cette page.
# The permission cards of Google's changes (ADR-0145, ADR-0146, ADR-0148).
replacement =
    Remplacer : { $find }
    Par : { $replace }
replacement-empty =
    Remplacer : { $find }
    Par : (vide)
doc-append = Ajouter du texte à la fin de « { $name } » (premier onglet)
doc-replace = Remplacer toutes les occurrences dans « { $name } »
slide-replace = Remplacer toutes les occurrences dans « { $name } », en respectant la casse
slide-add = Ajouter une diapo à la fin de « { $name } »
slide-added-text =
    Titre : { $title }
    Texte : { $text }
role-view = lire
role-comment = commenter
role-edit = modifier
file-create = Créer un fichier
file-create-named = Créer le fichier « { $title } »
file-type = Type : { $mime }
file-copy-as = Copier « { $file } » en « { $title } »
file-copy = Copier « { $file } »
file-rename = Renommer « { $file } » en « { $title } »
file-update = Modifier « { $file } »
file-new-name = Nouveau nom : { $title }
file-description-cleared = Description : (effacée)
file-description = Description : { $description }
file-starred = Favori : oui
file-unstarred = Favori : non
file-share = Partager « { $file } » avec { $email } ({ $role })
file-share-detail =
    Fichier : { $file }
    Avec : { $email }
    Droit : { $role }
file-trash = Mettre « { $file } » à la corbeille
cells-clear =
    { $count ->
        [1] Vider des cellules de « { $name } » (plage { $ranges })
       *[other] Vider des cellules de « { $name } » (plages { $ranges })
    }
rows-append =
    { $count ->
        [1] Ajouter une ligne à « { $name } » (plage { $range })
       *[other] Ajouter { $count } lignes à « { $name } » (plage { $range })
    }
cells-write = Écrire des cellules de « { $name } » (plage { $range })
formulas-write =
    { $count ->
        [1] Écrire une formule dans « { $name } » (plage { $range })
       *[other] Écrire des formules dans « { $name } » (plage { $range })
    }
cell-unchanged = (inchangée)
cell-empty = (vide)
