<#
.SYNOPSIS
Tests du dépôt modèle : rejoue init.ps1 sur une stack d'essai, dans un dossier jetable.

.DESCRIPTION
Ce fichier est celui du dépôt modèle. Dans une appli, init.ps1 le remplace par le tester.ps1 de la stack choisie.

Vingt-quatre scénarios, les six premiers, le neuvième et le onzième chacun dans sa propre copie du dépôt :
  1. init.ps1 réussit : marqueurs remplis, blocs de stack fusionnés, fichiers du modèle retirés ; la chaîne de
     release donne le zip, à plat si tools\zip-a-plat.txt le déclare, et les fichiers en plus que déclare
     tools\release-en-plus.txt ;
  2. un port déjà pris est refusé, sans rien modifier ;
  3. un arbre de travail modifié est refusé, sans rien modifier, et de même quand cargo ou npm manque ; un arrêt
     après le premier changement dit comment tout annuler ;
  4. une promesse qui casserait un tableau ou un script est refusée ; la plus longue permise passe, et le Rust des
     squelettes la garde sur une ligne, à l'abri de rustfmt ;
  5. un dossier qui contient une jonction est refusé ;
  6. verifier-release.ps1 refuse une version incomplète et accepte une version complète, dont la liste des crates
     Rust à jour de Cargo.lock et les versions citées pour l'interface et Rust, et une version d'essai
     (vX.Y.Z-essai.N) ; il ne renvoie jamais vers un outil de licences absent ; le version.ps1 de la stack rust-tauri
     lit une version d'essai ;
  7. les actions recopiées dans les _socle\outils*.txt gardent le SHA épinglé dans les workflows ; setup-node lit la
     version exacte de Node.js dans le .node-version de la stack ; une release ne restaure aucun cache, avec les mêmes
     outils que les tests ;
  8. chaque script PowerShell du dépôt se lit sans erreur de syntaxe ;
  9. le socle commun (tools\socle.txt) : une appli fraîchement créée est à jour, une appli modifiée ou sans un de ses
     workflows est signalée, et la référence est le tag qu'épingle l'appli ; ce que l'état de la flotte dit de chacune ;
  10. publier.ps1 : la touche Entrée ne confirme ni le tag ni la publication ; ce que le tag ferait sortir sans essai
      est dit, et -Commit refuse une branche qui a bougé ; une lecture coupée est refaite, jamais une écriture, et
      seule une réponse 404 vaut une absence ; un brouillon part en préversion ou en version courante, une préversion
      devient courante, et rien d'autre ne change ; verifier-socle.ps1 relit de même ;
  11. preparer-version.ps1 : dans le modèle et dans une appli, chaque numéro, verrou et fichier de version suit, rien
      n'est écrit avec -Montrer ni sur un dépôt modifié ; des licences qu'il ne sait pas régénérer se disent ;
      une appli neuve prépare la version qu'elle porte déjà ;
  12. publier.ps1 refuse un zip qui ne contient pas exactement ce que dit fichiers.txt, aux chemins que l'appli
      déclare en plus (tools\zip-en-plus.txt) près, un zip à plat que l'appli ne déclare pas (tools\zip-a-plat.txt),
      et un brouillon dont les fichiers joints ne sont pas ceux que déclare tools\release-en-plus.txt ;
  13. icone.ps1 écrit toute la promesse sur l'aperçu GitHub, et le dit quand elle ne tient pas ;
  14. icone.ps1 rend avec Edge, à défaut avec Google Chrome ou Brave ;
  15. proteger-depot.ps1 propose le droit d'Actions à ouvrir des PR, sans toucher au reste du réglage, et -Oui
      applique le plan sans question, sauf ce qui élargit un droit ;
  16. monter-socle.ps1 monte toutes les crates du workspace qui prennent le socle, d'une seule version, lit la
      version de Node.js de l'appli, et reprend les fichiers du socle commun au tag de la version ;
  17. debloquer-montees.ps1 juge une PR de montée bloquée, relancée, en cours ou libre, et ne fusionne jamais ;
  18. publier.ps1 -AttendreChecks : squelettes et analyses CodeQL du commit du tag, le passage le plus récent de
      chacun, absents, en cours ou en échec ;
  19. nettoyer.ps1 ne supprime que ce qui se reconstruit, et ne retire un arbre de travail que s'il est fini : tout
      autre est gardé, avec la raison ;
  20. fusionner.ps1 ne fusionne qu'une PR que ses checks prouvent, une seule fois et sur la tête lue, puis range le
      poste sans rien forcer ;
  23. essai-profil.ps1, appli déjà ouverte : l'essai n'est tenu pour une instance à part que si son journal dit un
      socle qui la sépare ;
  24. essayer-appli.ps1 : l'appli passe ses contrôles avec le socle d'ici, dans une copie, et son dossier ne change
      pas ; un contrôle qui échouait déjà avec le socle qu'elle épingle ne compte pas ;
  25. essai-bac.ps1 : un passage sans fin ou sans contrôle joué ne vaut pas un succès, le bac ne peut écrire que ses
      résultats, la file d'attente reste celle des autres applis, un dialogue qui ignore Échap compte un échec et se
      referme, et l'essai à blanc va au bout sans toucher au poste ;
  26. essai-sourdine.ps1 : une fenêtre ouverte par l'essai ne se voit pas d'ici, son code de retour et ses accents
      reviennent, et rien de ce qu'il a lancé ne lui survit, même arrêté faute de temps.

Tous les scénarios tournent ; le code de retour est non nul si un seul contrôle est manqué.
#>
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$racine = Split-Path -Parent $PSScriptRoot
if (-not (Test-Path -LiteralPath (Join-Path $racine 'stacks') -PathType Container)) {
    throw "Ce tester.ps1 est celui du dépôt modèle, et stacks\ n'existe plus : la stack choisie aurait dû fournir le sien."
}

$hote = (Get-Process -Id $PID).Path
$echecs = New-Object Collections.Generic.List[string]
$copies = New-Object Collections.Generic.List[string]

function Verifier([bool]$condition, [string]$message) {
    if ($condition) { Write-Host "  ok    $message" }
    else { Write-Host "  ÉCHEC $message" -ForegroundColor Red; $script:echecs.Add($message) }
}

# Les fichiers du dépôt : ceux que git suit, ou suivrait. Ni compilations (target, node_modules) ni arbres de travail
# des sessions : des gigaoctets, verrouillés pendant une compilation, qui n'ont rien à faire dans une copie d'essai.
function Lire-FichiersDuDepot {
    # Sous Windows PowerShell 5.1, un avertissement de git sur sa sortie d'erreur arrêterait le script.
    $ErrorActionPreference = 'Continue'
    $avant = [Console]::OutputEncoding
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    try { $lus = @(git -C $racine -c core.quotepath=false ls-files --cached --others --exclude-standard) }
    finally { [Console]::OutputEncoding = $avant }
    if ($LASTEXITCODE -ne 0) { throw 'git ls-files a échoué : les tests du modèle se lancent dans son dépôt git.' }
    # Un arbre de travail rangé dans le dépôt sort avec une barre finale ; un fichier supprimé sans commit n'existe plus.
    return @($lus | Where-Object { -not $_.EndsWith('/') -and (Test-Path -LiteralPath (Join-Path $racine $_) -PathType Leaf) })
}

$fichiersDuDepot = Lire-FichiersDuDepot

# Copie les fichiers du dépôt dans un dossier jetable, y pose la stack d'essai et en fait un dépôt git propre.
function Nouvelle-Copie {
    $copie = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $copie | Out-Null
    $script:copies.Add($copie)
    foreach ($relatif in $fichiersDuDepot) {
        $cible = Join-Path $copie $relatif
        $null = New-Item -ItemType Directory -Path (Split-Path -Parent $cible) -Force
        Copy-Item -LiteralPath (Join-Path $racine $relatif) -Destination $cible -Force
    }
    Copy-Item -LiteralPath (Join-Path $racine 'tools\essais\stack-essai') -Destination (Join-Path $copie 'stacks\essai') -Recurse -Force
    Push-Location -LiteralPath $copie
    try {
        # Sous PowerShell 5.1, un simple avertissement de git sur sa sortie d'erreur arrêterait le script.
        $ErrorActionPreference = 'Continue'
        git init --quiet 2>&1 | Out-Null
        git add -A 2>&1 | Out-Null
        # Dépôt jetable : identité factice et pas de signature, rien de tout cela ne touche le vrai dépôt.
        git -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false commit --quiet -m essai 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Impossible de préparer le dépôt d'essai dans $copie." }
    }
    finally { Pop-Location }
    return $copie
}

function Lancer-Init([string]$copie, [int]$port, [string]$promesse = 'Une appli pour essayer le modèle.') {
    & $hote -NoProfile -ExecutionPolicy Bypass -File (Join-Path $copie 'init.ps1') `
        -Nom Essai -Stack essai -Promesse $promesse -Symbole 'une clé' `
        -DemarrageAuto non -Port $port | Out-Host
    return $LASTEXITCODE
}

function Texte([string]$copie, [string]$relatif) {
    return [IO.File]::ReadAllText((Join-Path $copie $relatif), [Text.Encoding]::UTF8)
}

try {
    Write-Host "1. init.ps1 réussit"
    $c = Nouvelle-Copie
    # Un fichier écarté par .gitignore : init.ps1 ne doit pas y toucher.
    New-Item -ItemType Directory -Path (Join-Path $c '.work') | Out-Null
    [IO.File]::WriteAllText((Join-Path $c '.work\note.txt'), 'Aria-Modele {{NOM}}')
    $code = Lancer-Init $c 8123
    Verifier ($code -eq 0) "init.ps1 se termine sans erreur"
    Verifier ((Texte $c '.work\note.txt') -ceq 'Aria-Modele {{NOM}}') "un fichier ignoré par git n'est pas réécrit"
    Verifier (-not (Test-Path (Join-Path $c 'init.ps1'))) "init.ps1 s'est supprimé"
    Verifier (-not (Test-Path (Join-Path $c 'stacks'))) "stacks\ est supprimé"
    Verifier (-not (Test-Path (Join-Path $c 'tools\essais'))) "tools\essais\ est supprimé"
    Verifier (-not (Test-Path (Join-Path $c 'docs\PORTS.md'))) "le registre des ports n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'tools\tester-squelettes.ps1'))) "les tests des squelettes ne sont pas copiés dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c '.github\workflows\squelettes.yml'))) "le workflow des squelettes n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'docs\MODELE-JOURNAL.md'))) "le journal du modèle n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'tools\etat-flotte.ps1'))) "l'état de la flotte n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'tools\debloquer-montees.ps1'))) "le déblocage des montées n'est pas copié dans l'appli"
    Verifier (-not (Test-Path (Join-Path $c 'docs\APPLIS.md'))) "la liste des applis n'est pas copiée dans l'appli"
    foreach ($relatif in 'tools\essayer-appli.ps1', '.github\workflows\essai-applis.yml') {
        Verifier (-not (Test-Path (Join-Path $c $relatif))) "$relatif n'est pas copié dans l'appli"
    }
    Verifier (-not (Test-Path (Join-Path $c 'CLAUDE.md'))) "aucun CLAUDE.md dans l'appli"

    $restes = @(Get-ChildItem -LiteralPath $c -Recurse -File -Force |
        Where-Object { $_.FullName -notmatch '\\\.(git|work)\\' -and $_.Extension -notin '.png', '.ico' } |
        Where-Object { [IO.File]::ReadAllText($_.FullName) -match '\{\{[A-Z_]+\}\}|<<STACK:|MODELE:debut|<!-- (INSTALLATION|PORTABLE):|Aria-Modele' } |
        ForEach-Object { $_.FullName.Substring($c.Length + 1) })
    Verifier ($restes.Count -eq 0) "aucun marqueur ne reste ($($restes -join ', '))"

    Verifier ((Texte $c 'README.md').Contains('<h1 align="center">Aria Essai</h1>')) "le README porte le nom de l'appli"
    Verifier ((Texte $c 'README.md').Contains('Une appli pour essayer le modèle.')) "le README porte la promesse"
    Verifier ((Texte $c 'docs\FICHE.md').Contains("| Stack | Stack d'essai |")) "la fiche projet porte le nom de la stack"
    Verifier ((Texte $c 'docs\FICHE.md').Contains('| Port local (interface web) | 8123 |')) "la fiche projet porte le port"
    Verifier ((Texte $c 'docs\FICHE.md').Contains('| Installation | dans `%USERPROFILE%\.Aria-Essai\programme`')) "la fiche projet porte le dossier d'installation"
    Verifier ((Texte $c 'README.md').Contains('.Aria-Essai\programme')) "le README dit où l'appli s'installe"
    Verifier ((Texte $c '.github\release-notes.md').Contains('choisis « Installer »')) "les notes de version disent d'installer"
    Verifier ((Texte $c 'LICENSE').Contains("Copyright (c) $((Get-Date).Year) ZedjeK")) "la licence porte l'année en cours"
    Verifier ((Texte $c '.gitignore').Contains('essai-ignore/')) "le bloc de la stack est dans .gitignore"
    Verifier ((Texte $c '.gitattributes').Contains('*.essai text')) "le bloc de la stack est dans .gitattributes"
    Verifier ((Texte $c '.github\dependabot.yml').Contains('essai-ecosysteme')) "le bloc de la stack est dans dependabot.yml"
    Verifier (-not (Texte $c '.github\dependabot.yml').Contains('/stacks/')) "les blocs Dependabot des squelettes ne sont pas copiés dans l'appli"
    Verifier ((Texte $c '.github\workflows\tests.yml').Contains('Outils de la stack essai')) "les outils de la stack sont dans tests.yml"
    Verifier ((Texte $c '.github\workflows\tests.yml').Contains('runs-on: ubuntu-24.04')) "tests.yml tourne sur la machine demandée par la stack"
    Verifier ((Texte $c '.github\workflows\tests.yml').Contains('  tests: #')) "le job s'appelle toujours « tests »"
    Verifier ((Texte $c '.github\workflows\release.yml').Contains('Outils de release de la stack essai')) "les outils de release de la stack sont dans release.yml"
    Verifier (-not (Texte $c '.github\workflows\release.yml').Contains('Outils de la stack essai')) "release.yml ne prend pas les outils des tests, qui gardent leur cache"
    Verifier ((Texte $c '.github\workflows\release.yml').Contains('release/Aria-Essai-$version.zip')) "release.yml nomme le zip de l'appli"
    # Signature Authenticode (SignPath) : avant le zip, l'empreinte et l'attestation, et coupée sans SIGNPATH_ACTIF.
    $release = Texte $c '.github\workflows\release.yml'
    $iSignature = $release.IndexOf('signpath/github-action-submit-signing-request@')
    $iZip = $release.IndexOf('./tools/empaqueter.ps1')
    Verifier ($iSignature -gt 0 -and $iSignature -lt $iZip) "release.yml signe l'exe avant le zip, l'empreinte et l'attestation"
    Verifier ([regex]::Matches($release, "if: github\.event_name == 'push' && vars\.SIGNPATH_ACTIF == 'true'").Count -eq 2) "l'exe à signer et le job de signature : seulement sur un tag, et coupés sans SIGNPATH_ACTIF"
    Verifier ($release.Contains('.work/sortie/Aria-Essai.exe')) "release.yml signe l'exe de l'appli"
    # Le job « signature » n'exécute aucun code du dépôt, et c'est le seul qui reçoit le jeton SignPath (#67).
    $jobSignature = [regex]::Match($release, '(?ms)^  signature:\r?\n(.*?)(?=^  \w[\w-]*:\r?\n|\z)').Groups[1].Value
    Verifier ($jobSignature -and -not $jobSignature.Contains('actions/checkout') -and -not $jobSignature.Contains('./tools/') -and -not $jobSignature.Contains('./build.ps1')) "le job de signature n'exécute aucun code du dépôt"
    Verifier ($jobSignature.Contains('secrets.SIGNPATH_JETON_API') -and ([regex]::Matches($release, 'secrets\.SIGNPATH_JETON_API')).Count -eq 1) "le jeton SignPath ne va qu'au job de signature"
    Verifier ($jobSignature -match '(?m)^\s+environment: signature\r?$') "le jeton SignPath vit dans l'environnement « signature »"
    Verifier ($release -match "(?m)^\s+needs: empaquetage\r?$" -and $release -match "needs\.signature\.result == 'skipped'") "l'empaquetage attend la signature, ou son absence, avant la publication"
    Verifier ($release.Contains('.work/release/en-plus/*') -and $release -match '(?m)^\s+release/en-plus/\*\r?$' -and $release.Contains('@fichiers')) "release.yml garde, atteste et joint les fichiers en plus"
    # « publication » dépend d'un job qui peut être sauté (signature) : sans fonction d'état, GitHub la saute avec lui (#406).
    $jobPublication = [regex]::Match($release, '(?ms)^  publication:\r?\n(.*?)(?=^  \w[\w-]*:\r?\n|\z)').Groups[1].Value
    Verifier ($jobPublication -match '!cancelled\(\)' -and $jobPublication -match "needs\.empaquetage\.result == 'success'") "la publication tourne aussi quand la signature est coupée"
    Verifier ((Texte $c 'docs\POLITIQUE-SIGNATURE.md').Contains("L'exe d'Aria Essai est signé")) "la politique de signature porte le nom de l'appli"
    Verifier ((Texte $c '.github\workflows\codeql.yml').Contains('language: essai')) "le langage de la stack est dans codeql.yml"
    Verifier ((Texte $c 'LICENCES-TIERS.txt').Contains("Composant d'essai")) "les composants de la stack sont dans LICENCES-TIERS.txt"
    Verifier (Test-Path (Join-Path $c '.github\pull_request_template.md')) "le modèle de PR est copié dans l'appli"
    Verifier ((Texte $c '.github\release.yml').Contains('title: Nouveautés')) "les catégories des notes générées sont copiées dans l'appli"
    Verifier ((Texte $c '.github\ISSUE_TEMPLATE\bug.yml').Contains("Version d'Aria Essai")) "le formulaire de bug porte le nom de l'appli"
    Verifier ((Texte $c '.github\ISSUE_TEMPLATE\config.yml').Contains('ZedjeK/Aria-Essai/security/advisories/new')) "les issues renvoient au signalement privé de l'appli"
    Verifier (Test-Path (Join-Path $c 'Aria-Essai.txt')) "un fichier nommé Aria-Modele est renommé"
    Verifier ((Texte $c 'Aria-Essai.txt').Contains('Aria-Essai : Une appli pour essayer le modèle. Port 8123.')) "son contenu est rempli"
    $version = "$(& (Join-Path $c 'tools\version.ps1') | Select-Object -Last 1)".Trim()
    Verifier ($version -eq '1.2.3') "tools\version.ps1 est celui de la stack"

    # La chaîne de release, sans GitHub : build, puis zip et empreinte.
    & (Join-Path $c 'build.ps1') | Out-Null
    & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null
    $zip = Join-Path $c '.work\release\Aria-Essai-1.2.3.zip'
    Verifier (Test-Path $zip) "empaqueter.ps1 produit Aria-Essai-1.2.3.zip"
    if (Test-Path $zip) {
        $attendu = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant() + '  Aria-Essai-1.2.3.zip'
        Verifier ((Texte $c '.work\release\Aria-Essai-1.2.3.zip.sha256').Trim() -eq $attendu) "le fichier .sha256 porte l'empreinte du zip"
        $extrait = Join-Path $c '.work\extrait'
        Expand-Archive -LiteralPath $zip -DestinationPath $extrait
        $contenu = @(Get-ChildItem -LiteralPath (Join-Path $extrait 'Aria-Essai-1.2.3') -Name | Sort-Object)
        Verifier (($contenu -join ',') -eq 'Aria-Essai.txt,BUILDINFO.txt,fichiers.txt,LICENCES-TIERS.txt') "le zip contient l'exe, BUILDINFO.txt, fichiers.txt et LICENCES-TIERS.txt ($($contenu -join ','))"
        $liste = @(Get-Content -LiteralPath (Join-Path $extrait 'Aria-Essai-1.2.3\fichiers.txt') -Encoding UTF8)
        Verifier (($liste -join ',') -eq 'Aria-Essai.txt,BUILDINFO.txt,LICENCES-TIERS.txt') "fichiers.txt liste tout le zip, sauf lui-même ($($liste -join ','))"
    }

    # Une version d'essai (décision 0014) s'empaquette aussi ; un autre suffixe est refusé.
    $versionAppli = Join-Path $c 'tools\version.ps1'
    [IO.File]::WriteAllText($versionAppli, "'1.2.3-essai.1'`n")
    & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null
    Verifier (Test-Path (Join-Path $c '.work\release\Aria-Essai-1.2.3-essai.1.zip')) "empaqueter.ps1 produit Aria-Essai-1.2.3-essai.1.zip"
    [IO.File]::WriteAllText($versionAppli, "'1.2.3-beta.1'`n")
    $refuse = $false
    try { & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null } catch { $refuse = $true }
    Verifier $refuse "empaqueter.ps1 refuse la version 1.2.3-beta.1"

    # Les fichiers en plus (tools\release-en-plus.txt) : chacun pris dans .work\en-plus\, avec son .sha256.
    [IO.File]::WriteAllText($versionAppli, "'1.2.3'`n")
    $listeEnPlus = Join-Path $c 'tools\release-en-plus.txt'
    $sourceEnPlus = Join-Path $c '.work\en-plus'
    New-Item -ItemType Directory -Path $sourceEnPlus -Force | Out-Null
    [IO.File]::WriteAllLines($listeEnPlus, [string[]]@('# le moteur', '', 'moteur-{VERSION}.zip', 'extension.crx'))
    [IO.File]::WriteAllText((Join-Path $sourceEnPlus 'moteur-1.2.3.zip'), 'moteur')
    $refus = ''
    try { & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null } catch { $refus = $_.Exception.Message }
    Verifier ($refus -like '*extension.crx*') "empaqueter.ps1 refuse une release à laquelle il manque un fichier déclaré"
    [IO.File]::WriteAllText((Join-Path $sourceEnPlus 'extension.crx'), 'extension')
    [IO.File]::WriteAllText((Join-Path $sourceEnPlus 'brouillon.txt'), 'pas déclaré')
    & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null
    $joints = Join-Path $c '.work\release\en-plus'
    $noms = @(Get-ChildItem -LiteralPath $joints -Name -ErrorAction SilentlyContinue | Sort-Object)
    Verifier (($noms -join ',') -eq 'extension.crx,extension.crx.sha256,moteur-1.2.3.zip,moteur-1.2.3.zip.sha256') "les fichiers déclarés sont joints avec leur .sha256, et eux seuls ($($noms -join ','))"
    if ($noms -contains 'moteur-1.2.3.zip.sha256') {
        $attendu = (Get-FileHash -LiteralPath (Join-Path $joints 'moteur-1.2.3.zip') -Algorithm SHA256).Hash.ToLowerInvariant() + '  moteur-1.2.3.zip'
        Verifier ((Texte $c '.work\release\en-plus\moteur-1.2.3.zip.sha256').Trim() -eq $attendu) "le .sha256 d'un fichier en plus porte son empreinte"
    }
    foreach ($mauvais in '..\hors.txt', 'dossier/x.zip', 'deux mots.zip', '.cache', '-o', 'x.zip.sha256', 'a#b.zip', '*.zip') {
        [IO.File]::WriteAllLines($listeEnPlus, [string[]]@($mauvais))
        $refuse = $false
        try { $null = & (Join-Path $c 'tools\release-en-plus.ps1') -Version 1.2.3 } catch { $refuse = $true }
        Verifier $refuse "release-en-plus.txt : « $mauvais » est refusé"
    }
    [IO.File]::WriteAllLines($listeEnPlus, [string[]]@('moteur.zip', 'Moteur.ZIP'))
    $refuse = $false
    try { $null = & (Join-Path $c 'tools\release-en-plus.ps1') -Version 1.2.3 } catch { $refuse = $true }
    Verifier $refuse "release-en-plus.txt : le même nom deux fois est refusé"
    [IO.File]::WriteAllLines($listeEnPlus, [string[]]@('Aria-Essai-{VERSION}.zip'))
    $refuse = $false
    try { & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null } catch { $refuse = $true }
    Verifier $refuse "release-en-plus.txt : le zip de l'appli ne se déclare pas"
    Remove-Item -LiteralPath $listeEnPlus -Force
    & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null
    Verifier (-not (Test-Path -LiteralPath $joints)) "sans release-en-plus.txt, rien n'est joint"

    # Un zip à plat (tools\zip-a-plat.txt) : les mêmes fichiers, à la racine du zip.
    $declarationAPlat = Join-Path $c 'tools\zip-a-plat.txt'
    [IO.File]::WriteAllText($declarationAPlat, "L'ancienne version ne lit que la racine du zip.`n")
    & (Join-Path $c 'tools\empaqueter.ps1') | Out-Null
    $extrait = Join-Path $c '.work\extrait-a-plat'
    Expand-Archive -LiteralPath $zip -DestinationPath $extrait
    $contenu = @(Get-ChildItem -LiteralPath $extrait -Name | Sort-Object)
    Verifier (($contenu -join ',') -eq 'Aria-Essai.txt,BUILDINFO.txt,fichiers.txt,LICENCES-TIERS.txt') "zip-a-plat.txt : les mêmes fichiers, sans dossier ($($contenu -join ','))"
    Remove-Item -LiteralPath $declarationAPlat -Force

    # La vitrine voulue se lit dans la fiche, sans GitHub : description = promesse, site = dernière version, sujets du
    # socle puis ceux de la fiche. Un sujet invalide arrête le script.
    $vitrine = Join-Path $c 'tools\vitrine.ps1'
    $voulue = & $vitrine -Voulu -Depot 'ZedjeK/Aria-Essai'
    Verifier ($voulue.Description -eq 'Une appli pour essayer le modèle.') "vitrine.ps1 prend la promesse de la fiche pour description"
    Verifier ($voulue.Site -eq 'https://github.com/ZedjeK/Aria-Essai/releases/latest') "vitrine.ps1 vise la page de la dernière version"
    Verifier ((@($voulue.Sujets) -join ',') -eq 'windows,windows-11,rust,tauri,svelte,desktop-app') "vitrine.ps1 pose les sujets du socle quand la fiche n'en ajoute pas ($(@($voulue.Sujets) -join ','))"
    $ficheEssai = Join-Path $c 'docs\FICHE.md'
    $ficheOrigine = Texte $c 'docs\FICHE.md'
    $ligneSujets = [regex]::Match($ficheOrigine, '(?m)^\| Topics GitHub \|.*$').Value
    Verifier ($ligneSujets -ne '') "la fiche de l'appli créée a la ligne « Topics GitHub »"
    [IO.File]::WriteAllText($ficheEssai, $ficheOrigine.Replace($ligneSujets, '| Topics GitHub | `markdown` `windows` `editeur` |'))
    $voulue = & $vitrine -Voulu -Depot 'ZedjeK/Aria-Essai'
    Verifier ((@($voulue.Sujets) -join ',') -eq 'windows,windows-11,rust,tauri,svelte,desktop-app,markdown,editeur') "vitrine.ps1 ajoute les sujets de la fiche, sans doublon ($(@($voulue.Sujets) -join ','))"
    [IO.File]::WriteAllText($ficheEssai, $ficheOrigine.Replace($ligneSujets, '| Topics GitHub | `Mark Down` |'))
    $refuse = $false
    try { $null = & $vitrine -Voulu -Depot 'ZedjeK/Aria-Essai' } catch { $refuse = $true }
    Verifier $refuse "vitrine.ps1 refuse un sujet invalide"
    [IO.File]::WriteAllText($ficheEssai, $ficheOrigine)

    # Les accents de GitHub se lisent justes, même dans une console en page de codes 850 (issue #209) : un faux gh, en
    # tête du PATH, répond en UTF-8 comme le vrai.
    $fauxGh = Join-Path $c '.work\faux-gh'
    New-Item -ItemType Directory -Path $fauxGh -Force | Out-Null
    $utf8 = New-Object Text.UTF8Encoding $false
    $corps = '{"description":"Une appli pour essayer le modèle.","homepage":"https://github.com/ZedjeK/Aria-Essai/releases/latest","topics":[]}'
    [IO.File]::WriteAllText((Join-Path $fauxGh 'depot.json'), $corps, $utf8)
    [IO.File]::WriteAllText((Join-Path $fauxGh 'image.json'), '{"data":{"repository":{"usesCustomOpenGraphImage":true}}}', $utf8)
    [IO.File]::WriteAllText((Join-Path $fauxGh 'gh.cmd'), "@if `"%2`"==`"graphql`" (type `"%~dp0image.json`") else (type `"%~dp0depot.json`")`r`n", $utf8)
    $essai = "`$avant = [Console]::OutputEncoding; [Console]::OutputEncoding = [Text.Encoding]::GetEncoding(850)
        try { & '$vitrine' -Montrer -Depot 'ZedjeK/Aria-Essai'; if ([Console]::OutputEncoding.CodePage -ne 850) { throw 'encodage changé' } }
        finally { [Console]::OutputEncoding = `$avant }"
    $cheminOrigine = $env:PATH
    $env:PATH = "$fauxGh;$cheminOrigine"
    try { & $hote -NoProfile -ExecutionPolicy Bypass -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($essai))) | Out-Null }
    finally { $env:PATH = $cheminOrigine }
    Verifier ($LASTEXITCODE -eq 0) "vitrine.ps1 tourne dans une console en page de codes 850, et la lui rend"
    $avantEssai = @(Get-ChildItem -LiteralPath (Join-Path $c '.work') -Filter 'vitrine-avant-*.json')
    Verifier ($avantEssai.Count -eq 1) "vitrine.ps1 enregistre l'état d'avant"
    $descriptionLue = ([IO.File]::ReadAllText($avantEssai[0].FullName, $utf8) | ConvertFrom-Json).description
    Verifier ($descriptionLue -ceq 'Une appli pour essayer le modèle.') "vitrine.ps1 lit les accents de GitHub dans une console en page de codes 850 ($descriptionLue)"

    # Sans console, la question arrête le script sans rien écrire et cite -Oui ; -Oui applique le plan.
    $appels = Join-Path $fauxGh 'appels.txt'
    [IO.File]::WriteAllText((Join-Path $fauxGh 'gh.cmd'), "@echo %*>>`"%~dp0appels.txt`"`r`n" + [IO.File]::ReadAllText((Join-Path $fauxGh 'gh.cmd')), $utf8)
    $env:PATH = "$fauxGh;$cheminOrigine"
    try {
        $sortie = & { $ErrorActionPreference = 'Continue'; & $hote -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $vitrine -Depot 'ZedjeK/Aria-Essai' 2>&1 | Out-String }
        $codeSans = $LASTEXITCODE
        $ecritSans = @([IO.File]::ReadAllLines($appels) | Where-Object { $_ -match '-X ' }).Count
        & $hote -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $vitrine -Oui -Depot 'ZedjeK/Aria-Essai' | Out-Null
        $codeAvec = $LASTEXITCODE
        $ecritAvec = @([IO.File]::ReadAllLines($appels) | Where-Object { $_ -match '-X ' })
    }
    finally { $env:PATH = $cheminOrigine }
    Verifier ($codeSans -ne 0 -and $ecritSans -eq 0 -and $sortie -match '-Oui') "vitrine.ps1 sans console : rien n'est écrit, et l'arrêt cite -Oui"
    Verifier ($codeAvec -eq 0 -and $ecritAvec.Count -eq 1 -and $ecritAvec[0] -match '-X PUT repos/ZedjeK/Aria-Essai/topics') "vitrine.ps1 -Oui applique le plan sans question ($($ecritAvec -join ' ; '))"

    Write-Host "2. Un port déjà pris est refusé"
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8075
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    Verifier (Test-Path (Join-Path $c 'init.ps1')) "rien n'a été modifié : init.ps1 est toujours là"

    # Le port réservé dans le registre avant la création de l'appli : sa ligne la nomme, il est le sien.
    foreach ($cas in @(
            @{ Lignes = @('| 8123 | Aria Essai | interface web |'); Ok = $true; Nom = "un port inscrit pour l'appli créée est accepté" },
            @{ Lignes = @('| 8123 | Aria Essai | interface web |', '| 8123 | Aria Autre | service |'); Ok = $false; Nom = "un port aussi inscrit pour une autre appli est refusé" }
        )) {
        $c = Nouvelle-Copie
        Add-Content -LiteralPath (Join-Path $c 'docs\PORTS.md') -Value $cas.Lignes -Encoding UTF8
        git -C $c -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false commit --quiet -am ports
        $code = Lancer-Init $c 8123
        Verifier (($code -eq 0) -eq $cas.Ok) $cas.Nom
    }

    Write-Host "3. Un arbre de travail modifié est refusé, un outil absent aussi"
    $c = Nouvelle-Copie
    Add-Content -LiteralPath (Join-Path $c 'CHANGELOG.md') -Value 'modification non validée'
    $code = Lancer-Init $c 8123
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"

    # Les outils de la stack sont cherchés avant le premier changement, pas quand le dépôt est à moitié transformé.
    $c = Nouvelle-Copie
    foreach ($relatif in 'appli\Cargo.toml', 'interface\package.json') {
        $null = New-Item -ItemType Directory -Path (Split-Path -Parent (Join-Path $c "stacks\essai\$relatif")) -Force
        [IO.File]::WriteAllText((Join-Path $c "stacks\essai\$relatif"), "un manifeste qui ne prend pas le socle`n")
    }
    git -C $c add -A
    git -C $c -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false commit --quiet -m manifestes
    $outils = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-outils-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $outils | Out-Null
    $copies.Add($outils)
    # Le modèle lui-même tient lieu de socle : le tag publié n'est pas cherché, l'essai ne sort pas du poste.
    $lancer = {
        @(& $hote -NoProfile -ExecutionPolicy Bypass -File (Join-Path $c 'init.ps1') -Nom Essai -Stack essai `
                -Promesse 'Une appli.' -Symbole 'une clé' -DemarrageAuto non -Port 8123 -Socle $racine) -join ' '
    }
    $cheminOrigine = $env:PATH
    $env:PATH = "$outils;$(Split-Path -Parent (Get-Command git).Source);$env:SystemRoot\System32"
    try {
        foreach ($outil in 'cargo', 'npm') {
            $sortie = & $lancer
            Verifier ($LASTEXITCODE -ne 0 -and $sortie -match "$outil est introuvable") "$outil absent : init.ps1 s'arrête et le nomme"
            Verifier ((Test-Path (Join-Path $c 'stacks')) -and $sortie -notmatch 'git clean') "rien n'a été modifié : stacks\ est toujours là, rien à annuler"
            [IO.File]::WriteAllText((Join-Path $outils "$outil.cmd"), "@exit /b 0`r`n")
        }
        $sortie = & $lancer
        Verifier ($LASTEXITCODE -ne 0 -and $sortie -match 'ne prend pas le socle') "un arrêt après le premier changement dit sa cause"
        Verifier ($sortie -match 'git restore \.' -and $sortie -match 'git clean -fd') "un arrêt après le premier changement dit comment tout annuler"
        $sortie = & $lancer
        Verifier ($LASTEXITCODE -ne 0 -and $sortie -match 'git clean -fd') "relancé sur un dépôt à moitié transformé, init.ps1 dit comment tout annuler"
    }
    finally { $env:PATH = $cheminOrigine }

    Write-Host "4. Une promesse qui casserait un tableau ou un script est refusée, une promesse longue passe"
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8123 'Une promesse | avec une barre verticale'
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    # La copie n'a pas bougé : on la réutilise pour une promesse qui casserait un fichier XML.
    $code = Lancer-Init $c 8123 'Rapide & sans souci'
    Verifier ($code -ne 0) "une esperluette est refusée"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    # La plus longue promesse permise (200 caractères) : acceptée, et recopiée en entier.
    $longue = ('Une appli pour essayer le modèle. ' * 6).Substring(0, 199) + '.'
    $code = Lancer-Init $c 8123 $longue
    Verifier ($code -eq 0) "une promesse de $($longue.Length) caractères est acceptée"
    Verifier ((Texte $c 'README.md').Contains($longue)) "la promesse longue est recopiée en entier dans le README"
    # Dans le Rust des squelettes, la promesse dépasse vite la largeur que rustfmt accepte : la ligne qui la reçoit
    # doit suivre #[rustfmt::skip], sinon l'appli créée échoue à son premier contrôle de mise en forme (issue #57).
    Get-ChildItem -LiteralPath (Join-Path $racine 'stacks') -Recurse -File -Filter '*.rs' | ForEach-Object {
        $lignes = [IO.File]::ReadAllLines($_.FullName, [Text.Encoding]::UTF8)
        for ($i = 0; $i -lt $lignes.Count; $i++) {
            if ($lignes[$i].Contains('{{PROMESSE}}')) {
                $protegee = $i -gt 0 -and $lignes[$i - 1].Trim() -eq '#[rustfmt::skip]'
                Verifier $protegee "$($_.FullName.Substring($racine.Length + 1)):$($i + 1) : la promesse est sous #[rustfmt::skip]"
            }
        }
    }

    Write-Host "5. Un dossier qui contient une jonction est refusé"
    $c = Nouvelle-Copie
    $cible = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-cible-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $cible | Out-Null
    $copies.Add($cible)
    [IO.File]::WriteAllText((Join-Path $cible 'temoin.txt'), 'Aria-Modele')
    New-Item -ItemType Directory -Path (Join-Path $c '.work') | Out-Null
    New-Item -ItemType Junction -Path (Join-Path $c '.work\lien') -Target $cible | Out-Null
    $code = Lancer-Init $c 8123
    Verifier ($code -ne 0) "init.ps1 s'arrête en erreur"
    Verifier (Test-Path (Join-Path $c 'stacks')) "rien n'a été modifié : stacks\ est toujours là"
    Verifier ((Texte $cible 'temoin.txt') -ceq 'Aria-Modele') "la cible de la jonction est intacte"
    # La jonction est retirée avant le ménage, pour que la suppression de la copie ne la traverse pas.
    [IO.Directory]::Delete((Join-Path $c '.work\lien'))

    # Un verrou npm (sa première clé est vide) et des lignes « Version : », avant et après correction : un paquet cité
    # sans être installé, une version d'un sous-dossier et une ligne qui ne vient pas de l'interface ne bougent pas.
    $paquetsEssai = '{"packages":{"":{"name":"essai"},"node_modules/svelte":{"version":"5.61.0"},' +
        '"node_modules/@fontsource/ibm-plex-mono":{"version":"5.3.2"},"node_modules/autre/node_modules/svelte":{"version":"4.0.0"}}}'
    $citeesEssai = @('', '  Version      : paquet npm @fontsource/ibm-plex-mono 5.3.0 (interface\package.json)',
        '  Version      : Svelte 5.59.2 et autre 1.0.0 (interface\package-lock.json)', '  Version      : 1.99.0 (rust-toolchain.toml)',
        '  Version      : Svelte 3.0.0, sans rapport', '') -join "`r`n"
    $corrigeesEssai = $citeesEssai.Replace('5.3.0', '5.3.2').Replace('5.59.2', '5.61.0').Replace('1.99.0', '1.100.0')

    Write-Host "6. verifier-release.ps1 refuse une version incomplète"
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8123
    Verifier ($code -eq 0) "init.ps1 se termine sans erreur"
    $verif = Join-Path $c 'tools\verifier-release.ps1'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "sans notes, avec fiche et licences à renseigner : refusé"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -EssaiABlanc | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "l'essai à blanc liste les trous sans échouer"

    # On complète tout, comme avant une vraie version.
    $notes = (Texte $c '.github\release-notes.md').Replace('{VERSION}', '1.2.3').Replace('{REPO_URL}', 'https://github.com/ZedjeK/Aria-Essai')
    $notes = [regex]::Replace($notes, '(?s)<!--.*?-->\r?\n?', '')
    New-Item -ItemType Directory -Path (Join-Path $c 'docs\releases') -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3.md'), $notes)
    [IO.File]::WriteAllText((Join-Path $c 'docs\FICHE.md'), (Texte $c 'docs\FICHE.md').Replace(': à renseigner', ': renseigné').Replace('| à renseigner', '| renseigné'))
    $licences = [regex]::Replace((Texte $c 'LICENCES-TIERS.txt'), '(?m)^\(à compléter.*\r?\n?', '').Replace('à renseigner', 'renseigné')
    [IO.File]::WriteAllText((Join-Path $c 'LICENCES-TIERS.txt'), $licences)
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 2>&1 | Out-String
    Verifier ($LASTEXITCODE -eq 0) "notes, fiche et licences complètes : accepté"
    Verifier ($sortie -match 'capture\.png manque') "sans capture du README : signalé, sans bloquer"

    # La vitrine se signale sans bloquer : mention « à partir de la version qui suivra », ligne trop longue, section
    # du squelette retirée.
    $readmeEssai = Join-Path $c 'README.md'
    $readmeOrigine = Texte $c 'README.md'
    $readmeAbime = $readmeOrigine.Replace('## Premiers pas', "À partir de la version`nqui suivra la 1.2.2 : $('x' * 130)`n`n## Pas à pas")
    [IO.File]::WriteAllText($readmeEssai, $readmeAbime)
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 2>&1 | Out-String
    Verifier ($LASTEXITCODE -eq 0) "une vitrine à revoir ne bloque pas la version"
    Verifier ($sortie -match 'version qui suivra') "la mention « à partir de la version qui suivra », coupée par une fin de ligne, est signalée"
    Verifier ($sortie -match 'plus de 120 caractères') "une ligne de plus de 120 caractères est signalée"
    Verifier ($sortie -match "sections du squelette : Premiers pas") "une section du squelette retirée est signalée"
    [IO.File]::WriteAllText($readmeEssai, $readmeOrigine)

    # Le rappel de la capture lit la section de la version. « Non publié » ne vaut qu'à défaut : preparer-version.ps1 en
    # laisse un vide au-dessus de la version qu'il prépare.
    [IO.File]::WriteAllText((Join-Path $c 'docs\capture.png'), '')
    $changelogOrigine = Texte $c 'CHANGELOG.md'
    $ajoute = "### Ajouté`n`n- Un écran.`n`n"
    foreach ($cas in @(
            @("## Non publié`n`n## 1.2.3`n`n$ajoute", $true, 'un « Non publié » vide au-dessus de la version : la capture est rappelée'),
            @("## Non publié`n`n$ajoute", $true, 'sans section de la version : « Non publié » est lu'),
            @("## Non publié`n`n$($ajoute)## 11.2.3`n`n$($ajoute)## 1.2.3`n`n### Corrigé`n`n- Un défaut.`n", $false, 'une version qui ne fait que corriger : aucun rappel, quoi que disent les autres sections'))) {
        [IO.File]::WriteAllText((Join-Path $c 'CHANGELOG.md'), "# Journal`n`n$($cas[0])")
        $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-String
        Verifier ($LASTEXITCODE -eq 0 -and ($sortie -match 'ajoute ou modifie quelque chose') -eq $cas[1]) $cas[2]
    }
    [IO.File]::WriteAllText((Join-Path $c 'CHANGELOG.md'), $changelogOrigine)

    # Une version d'essai (vX.Y.Z-essai.N, décision 0014) a ses propres notes et le même contrôle ; un autre suffixe, ou
    # un numéro d'essai nul, n'est pas un tag de version.
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3-essai.1 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "une version d'essai sans notes : refusée"
    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3-essai.1.md'), $notes)
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3-essai.1 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "une version d'essai avec notes, fiche et licences complètes : acceptée"
    foreach ($tagRefuse in 'v1.2.3-essai.0', 'v1.2.3-essai.', 'v1.2.3-beta.1', 'v1.2-essai.1') {
        & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag $tagRefuse | Out-Host
        Verifier ($LASTEXITCODE -ne 0) "le tag $tagRefuse n'est pas un tag de version : refusé"
    }

    # Le version.ps1 de la stack rust-tauri lit une version d'essai, sur un Cargo.toml jetable (aucun build).
    $dossierVersion = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-version-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($dossierVersion)
    New-Item -ItemType Directory -Path (Join-Path $dossierVersion 'tools') -Force | Out-Null
    $scriptVersion = Join-Path $dossierVersion 'tools\version.ps1'
    Copy-Item -LiteralPath (Join-Path $racine 'stacks\rust-tauri\tools\version.ps1') -Destination $scriptVersion
    foreach ($cas in @(@('1.2.3', $true), @('1.2.3-essai.2', $true), @('1.2.3-essai.0', $false), @('1.2.3-beta.1', $false))) {
        [IO.File]::WriteAllText((Join-Path $dossierVersion 'Cargo.toml'), "[workspace.package]`nversion = `"$($cas[0])`"`n")
        if ($cas[1]) {
            $lue = "$(& $hote -NoProfile -ExecutionPolicy Bypass -File $scriptVersion | Select-Object -Last 1)".Trim()
            Verifier ($lue -eq $cas[0]) "version.ps1 de la stack rust-tauri lit $($cas[0])"
        }
        else {
            & $hote -NoProfile -ExecutionPolicy Bypass -File $scriptVersion | Out-Host
            Verifier ($LASTEXITCODE -ne 0) "version.ps1 de la stack rust-tauri refuse $($cas[0])"
        }
    }

    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3.md'), $notes.Replace("Décompresse d'abord", 'Décompresse'))
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "des notes sans « décompresse d'abord » : refusé"
    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3.md'), ($notes -replace "(?i)d[ée]compresse d'abord", "décompresse`n   d'abord"))
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "« décompresse d'abord » coupé par une fin de ligne : accepté"

    # Avec un Cargo.lock, la liste des crates Rust de LICENCES-TIERS.txt doit porter son empreinte (fins de ligne LF).
    [IO.File]::WriteAllText((Join-Path $c 'docs\releases\v1.2.3.md'), $notes)
    $verrou = Join-Path $c 'Cargo.lock'
    # Cette appli n'a pas tools\licences-rust.ps1, comme celles qui génèrent leur liste avec un autre outil (#292) : elle
    # est refusée de même, sans être renvoyée vers un script absent.
    [IO.File]::WriteAllText($verrou, "# essai`r`nversion = 4`r`n")
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-String
    Write-Host $sortie
    Verifier ($LASTEXITCODE -ne 0) "un Cargo.lock sans liste des crates Rust : refusé"
    Verifier ($sortie -match 'commande de licences' -and $sortie -notmatch 'licences-rust') "liste absente, sans tools\licences-rust.ps1 : le refus renvoie à la commande de licences du dépôt"
    $sha = [Security.Cryptography.SHA256]::Create()
    $empreinte = -join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes("# essai`nversion = 4`n")) | ForEach-Object { $_.ToString('x2') })
    $sha.Dispose()
    $licencesRust = Join-Path $c 'LICENCES-TIERS.txt'
    $avantRust = Texte $c 'LICENCES-TIERS.txt'
    [IO.File]::WriteAllText($licencesRust, $avantRust + "`r`nCargo.lock (SHA-256, fins de ligne LF) : $empreinte`r`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "une liste qui porte l'empreinte de Cargo.lock : accepté"
    [IO.File]::WriteAllText($verrou, "# essai`nversion = 4`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "la même empreinte avec des fins de ligne LF : accepté"
    [IO.File]::WriteAllText($verrou, "# essai`nversion = 4`n[[package]]`n")
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-String
    Write-Host $sortie
    Verifier ($LASTEXITCODE -ne 0) "un Cargo.lock modifié après la liste : refusé"
    Verifier ($sortie -match 'commande de licences' -and $sortie -notmatch 'licences-rust') "liste périmée, sans tools\licences-rust.ps1 : le refus renvoie à la commande de licences du dépôt"
    # Avec le script de la stack, le même refus le nomme.
    [IO.File]::WriteAllText((Join-Path $c 'tools\licences-rust.ps1'), '')
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-String
    Verifier ($LASTEXITCODE -ne 0 -and $sortie -match 'relance \.\\tools\\licences-rust\.ps1') "liste périmée, avec tools\licences-rust.ps1 : refusé, et le refus le nomme"

    # Une montée de dépendance ne touche pas LICENCES-TIERS.txt : les versions qu'il cite se comparent aux vraies.
    [IO.File]::WriteAllText($verrou, "# essai`nversion = 4`n")
    New-Item -ItemType Directory -Path (Join-Path $c 'interface') -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $c 'interface\package-lock.json'), $paquetsEssai)
    [IO.File]::WriteAllText((Join-Path $c 'rust-toolchain.toml'), "[toolchain]`nchannel = `"1.100.0`"`n")
    [IO.File]::WriteAllText($licencesRust, (Texte $c 'LICENCES-TIERS.txt') + $citeesEssai)
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-String
    Write-Host $sortie
    Verifier ($LASTEXITCODE -ne 0 -and $sortie -match 'ibm-plex-mono 5\.3\.0, .*5\.3\.2' -and $sortie -match 'Svelte 5\.59\.2, .*5\.61\.0' -and $sortie -match 'Rust 1\.99\.0, .*1\.100\.0') "des versions citées périmées (police, Svelte, Rust) : refusé, et chacune est nommée"
    $citees = Join-Path $c 'tools\licences-versions.ps1'
    Verifier (@(& $citees).Count -eq 3 -and (Texte $c 'LICENCES-TIERS.txt').Contains('Svelte 5.59.2')) "licences-versions.ps1 dit les trois, et n'écrit rien"
    $null = & $citees -Corriger
    Verifier ((Texte $c 'LICENCES-TIERS.txt').EndsWith($corrigeesEssai)) "-Corriger ne change que ces trois versions"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Tag v1.2.3 | Out-Host
    Verifier ($LASTEXITCODE -eq 0 -and @(& $citees).Count -eq 0) "une fois corrigées : accepté"

    Write-Host "7. Les actions des blocs de stack gardent le SHA des workflows"
    # Dependabot ne lit que .github\workflows : un SHA recopié dans un bloc d'outils resterait en arrière.
    $motif = 'uses:\s*([^\s@]+)@([0-9a-f]{40})'
    $epingles = @{}
    Get-ChildItem -LiteralPath (Join-Path $racine '.github\workflows') -Filter '*.yml' | ForEach-Object {
        foreach ($m in [regex]::Matches([IO.File]::ReadAllText($_.FullName), $motif)) {
            $action = $m.Groups[1].Value
            if (-not $epingles.ContainsKey($action)) { $epingles[$action] = New-Object Collections.Generic.List[string] }
            if (-not $epingles[$action].Contains($m.Groups[2].Value)) { $epingles[$action].Add($m.Groups[2].Value) }
        }
    }
    $doubles = @($epingles.Keys | Where-Object { $epingles[$_].Count -gt 1 })
    Verifier ($doubles.Count -eq 0) "chaque action a un seul SHA dans les workflows ($($doubles -join ', '))"
    $fragments = @(Get-ChildItem -LiteralPath (Join-Path $racine 'stacks') -Recurse -File -Filter 'outils*.txt' |
        Where-Object { $_.Directory.Name -eq '_socle' })
    foreach ($f in $fragments) {
        $relatif = $f.FullName.Substring($racine.Length + 1)
        foreach ($m in [regex]::Matches([IO.File]::ReadAllText($f.FullName), $motif)) {
            $action = $m.Groups[1].Value
            $sha = $m.Groups[2].Value
            Verifier ($epingles.ContainsKey($action) -and $epingles[$action].Contains($sha)) "${relatif} : $action garde le SHA des workflows"
        }
    }

    # Node.js : setup-node lit la version exacte dans le .node-version de la stack, jamais une version écrite en dur.
    $setupNode = @($fragments) + @(Get-ChildItem -LiteralPath (Join-Path $racine '.github\workflows') -Filter '*.yml')
    foreach ($f in $setupNode) {
        $texte = [IO.File]::ReadAllText($f.FullName)
        if ($texte -notmatch 'actions/setup-node@') { continue }
        $relatif = $f.FullName.Substring($racine.Length + 1)
        Verifier ($texte -notmatch '(?m)^\s*node-version\s*:') "${relatif} : setup-node lit un fichier de version, pas une version écrite en dur"
        Verifier ($texte -match '(?m)^\s*node-version-file\s*:') "${relatif} : setup-node a son node-version-file"
    }
    foreach ($f in $fragments) {
        $versionNode = Join-Path $f.Directory.Parent.FullName '.node-version'
        if ([IO.File]::ReadAllText($f.FullName) -notmatch 'actions/setup-node@') { continue }
        $ok = (Test-Path -LiteralPath $versionNode) -and ([IO.File]::ReadAllText($versionNode).Trim() -match '\A\d+\.\d+\.\d+\z')
        Verifier $ok "$($f.Directory.Parent.Name) : .node-version donne une version exacte (X.Y.Z)"
    }

    # Une release part d'un état propre : ni action de cache, ni cache que setup-node activerait de lui-même.
    $actionCache = 'uses:\s*(actions/cache|Swatinem/rust-cache)[@/]'
    $deRelease = @($fragments | Where-Object Name -eq 'outils-release.txt' | ForEach-Object FullName) +
        @('release.yml', 'socle-release.yml' | ForEach-Object { Join-Path $racine ".github\workflows\$_" })
    foreach ($chemin in $deRelease) {
        $texte = [IO.File]::ReadAllText($chemin)
        $relatif = $chemin.Substring($racine.Length + 1)
        Verifier ($texte -notmatch $actionCache -and $texte -notmatch '(?m)^\s*cache\s*:') "${relatif} : la release ne restaure aucun cache"
        $poses = [regex]::Matches($texte, 'uses:\s*actions/setup-node@').Count
        $coupes = [regex]::Matches($texte, '(?m)^\s*package-manager-cache\s*:\s*false\s*$').Count
        Verifier ($coupes -ge $poses) "${relatif} : setup-node a package-manager-cache: false"
    }
    $release = Texte $racine '.github\workflows\release.yml'
    Verifier ($release.Contains('# <<STACK:outils-release>>') -and -not $release.Contains('<<STACK:outils>>')) "release.yml prend les outils de release de la stack"
    # Les deux blocs d'une stack installent les mêmes outils aux mêmes versions : seul le cache les sépare.
    foreach ($f in @($fragments | Where-Object Name -eq 'outils.txt')) {
        $stack = $f.Directory.Parent.Name
        $blocRelease = Join-Path $f.Directory.FullName 'outils-release.txt'
        $existe = Test-Path -LiteralPath $blocRelease
        Verifier $existe "$stack : outils-release.txt donne ses outils à la release"
        if (-not $existe) { continue }
        $installe = @($f.FullName, $blocRelease | ForEach-Object {
                @([IO.File]::ReadAllLines($_) | Where-Object { $_ -match '^\s*(-\s+)?(uses|run|tool|node-version-file)\s*:' -and $_ -notmatch $actionCache } |
                    ForEach-Object { $_.Trim() }) -join "`n"
            })
        Verifier ($installe[0] -ceq $installe[1]) "$stack : outils.txt et outils-release.txt installent les mêmes outils"
    }

    Write-Host "8. Chaque script PowerShell du dépôt se lit sans erreur de syntaxe"
    # Certains scripts ne tournent pas en CI (proteger-depot.ps1 écrit sur GitHub) : leur syntaxe, au moins, est relue.
    $scripts = @(Get-ChildItem -LiteralPath $racine -Recurse -File -Filter '*.ps1' |
        Where-Object { $_.FullName -notmatch '[\\/]\.(git|work)[\\/]' })
    foreach ($s in $scripts) {
        $jetons = $null
        $erreurs = $null
        [Management.Automation.Language.Parser]::ParseFile($s.FullName, [ref]$jetons, [ref]$erreurs) | Out-Null
        $detail = ''
        if ($erreurs.Count -gt 0) { $detail = " (ligne $($erreurs[0].Extent.StartLineNumber) : $($erreurs[0].Message))" }
        Verifier ($erreurs.Count -eq 0) "$($s.FullName.Substring($racine.Length + 1)) se lit sans erreur de syntaxe$detail"
    }

    Write-Host "9. Le socle commun : une appli fraîchement créée est à jour, une appli modifiée ne l'est pas"
    $socle = @([IO.File]::ReadAllLines((Join-Path $racine 'tools\socle.txt'), [Text.Encoding]::UTF8) |
        ForEach-Object { $_.Trim() } | Where-Object { $_ -and -not $_.StartsWith('#') })
    Verifier ($socle.Count -gt 0) "tools\socle.txt liste des fichiers"
    foreach ($f in $socle) {
        $relatif = $f -replace '/', '\'
        $existe = Test-Path -LiteralPath (Join-Path $racine $relatif) -PathType Leaf
        Verifier $existe "$f existe dans le modèle"
        # Tout ce que init.ps1 réécrit : marqueur, bloc de stack, bloc retiré, ou le nom du modèle lui-même. Un
        # fichier qui en porte ne peut pas rester identique au modèle.
        if ($existe) {
            Verifier ((Texte $racine $relatif) -notmatch '\{\{[A-Z_]+\}\}|<<STACK:[a-z-]+>>|<!-- [A-Z]+:(debut|fin) -->|Aria-Modele') "$f ne porte rien que init.ps1 réécrit"
        }
    }
    # La montée ne porte que ce que la liste nomme : une page oubliée laisse un lien mort dans chaque appli.
    $oubliees = @(Get-ChildItem -LiteralPath (Join-Path $racine 'docs\decisions') -Filter '*.md' -File |
        ForEach-Object { "docs/decisions/$($_.Name)" } | Where-Object { $socle -notcontains $_ })
    Verifier ($oubliees.Count -eq 0) "chaque page de docs/decisions est dans tools\socle.txt$(if ($oubliees) { " (absente : $($oubliees -join ', '))" })"
    $c = Nouvelle-Copie
    $code = Lancer-Init $c 8123
    Verifier ($code -eq 0) "init.ps1 se termine sans erreur"
    $verif = Join-Path $c 'tools\verifier-socle.ps1'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Modele $racine | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "une appli fraîchement créée a tout le socle du modèle"
    # Les décisions propres à l'appli ont leur dossier, que la montée du socle ne remplace pas.
    Verifier (Test-Path -LiteralPath (Join-Path $c 'docs\decisions-appli\LISEZ-MOI.md') -PathType Leaf) "une appli fraîchement créée a docs\decisions-appli\LISEZ-MOI.md"
    Verifier (@($socle | Where-Object { $_ -like 'docs/decisions-appli/*' }).Count -eq 0) "docs/decisions-appli/ n'est pas dans le socle commun"
    [IO.File]::AppendAllText((Join-Path $c '.github\release.yml'), "`n# une ligne ajoutée dans l'appli`n")
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Modele $racine | Out-Host
    Verifier ($LASTEXITCODE -eq 1) "un fichier du socle modifié dans l'appli est signalé"
    Remove-Item -LiteralPath (Join-Path $c '.github\release.yml') -Force
    & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Modele $racine | Out-Host
    Verifier ($LASTEXITCODE -eq 1) "un fichier du socle absent de l'appli est signalé"
    Copy-Item -LiteralPath (Join-Path $racine '.github\release.yml') -Destination (Join-Path $c '.github')
    Remove-Item -LiteralPath (Join-Path $c '.github\workflows\monter-socle.yml') -Force
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $verif -Modele $racine | Out-String
    Verifier ($LASTEXITCODE -eq 1 -and $sortie -match 'ABSENT +\.github/workflows/monter-socle\.yml' -and $sortie -notmatch 'DIFF') "un workflow du socle absent de l'appli est signalé, même sans autre écart"

    # Sans -Ref, la référence est le tag qu'épingle l'appli, pas la pointe du modèle.
    $arbreVerif = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\verifier-socle.ps1'), [ref]$null, [ref]$null)
    $fonctionTag = $arbreVerif.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Lire-TagEpingle' }, $true)
    Verifier ($null -ne $fonctionTag) 'verifier-socle.ps1 lit le tag épinglé'
    if ($null -ne $fonctionTag) {
        . ([scriptblock]::Create($fonctionTag.Extent.Text))
        $lecteur = Join-Path $racine 'tools\monter-socle.ps1'
        $epingle = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-epingle-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
        $copies.Add($epingle)
        $null = New-Item -ItemType Directory -Path (Join-Path $epingle 'appli') -Force
        $manifeste = Join-Path $epingle 'appli\Cargo.toml'
        [IO.File]::WriteAllText($manifeste, "[dependencies]`naria-coeur = { git = `"https://example.invalid/modele`", tag = `"v2.17.0`", features = [`"fenetre`"] }`n")
        git -C $epingle init --quiet
        git -C $epingle -c core.autocrlf=false add -A
        Verifier ((Lire-TagEpingle $epingle $lecteur) -ceq 'v2.17.0') "le tag d'aria-coeur de l'appli est la référence"
        [IO.File]::WriteAllText($manifeste, "[dependencies]`nserde = `"1`"`n")
        Verifier ($null -eq (Lire-TagEpingle $epingle $lecteur 3>$null)) "une appli sans socle n'a pas de tag"
        $avis = @(Lire-TagEpingle $epingle $lecteur 3>&1 | Where-Object { $_ -is [Management.Automation.WarningRecord] })
        Verifier ($avis.Count -eq 1 -and "$($avis[0])" -like '*branche par défaut*') 'et le script dit à quoi il compare alors'
        Verifier ($null -eq (Lire-TagEpingle $epingle (Join-Path $epingle 'absent.ps1') 3>$null)) 'sans monter-socle.ps1, aucun tag, et pas d''arrêt'
        Verifier ([IO.File]::ReadAllText((Join-Path $racine 'tools\verifier-socle.ps1')).Contains('if (-not $Ref) { $Ref = Lire-TagEpingle')) 'une référence donnée par -Ref l''emporte'
    }

    # L'état de la flotte compare des empreintes git au tag de chaque appli.
    $arbreFlotte = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\etat-flotte.ps1'), [ref]$null, [ref]$null)
    $fonctionRetard = $arbreFlotte.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Compter-Retard' }, $true)
    Verifier ($null -ne $fonctionRetard) 'etat-flotte.ps1 compte les fichiers en retard'
    if ($null -ne $fonctionRetard) {
        . ([scriptblock]::Create($fonctionRetard.Extent.Text))
        $attendu = @{ 'a.ps1' = '1'; 'b.md' = '2'; 'c.txt' = '3' }
        Verifier ((Compter-Retard $attendu @{ 'a.ps1' = '1'; 'b.md' = '2'; 'c.txt' = '3'; 'autre' = '9' }) -eq 0) 'mêmes empreintes : aucun retard, un fichier de l''appli en plus ne compte pas'
        Verifier ((Compter-Retard $attendu @{ 'a.ps1' = '1'; 'b.md' = '8' }) -eq 2) 'un fichier différent et un fichier absent : deux en retard'
    }
    $fonctionsFlotte = @($arbreFlotte.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -match '\A(Dire-|Lire-(Module|VersionEpinglee)\z)' }, $true))
    & {
        . (Join-Path $racine 'tools\monter-socle.ps1')
        foreach ($f in $fonctionsFlotte) { . ([scriptblock]::Create($f.Extent.Text)) }
        $crates = @(
            "aria-coeur = { git = `"https://example.invalid/m`", tag = `"v2.17.0`", features = [`"fenetre`", `"droits`"] }`nserde = { version = `"1`", features = [`"derive`"] }",
            "aria-coeur = { git = `"https://example.invalid/m`", tag = `"v2.17.0`", features = [`n    `"moteur`",`n    `"fenetre`",`n] }")
        Verifier ((Lire-VersionEpinglee $crates) -ceq '2.17.0' -and (Lire-VersionEpinglee @('serde = "1"')) -ceq 'aucun' -and (Lire-VersionEpinglee $null) -ceq 'non lu') 'flotte : la version épinglée par toutes les crates d''une appli'
        Verifier (((Lire-Module $crates) -join ' ') -ceq 'droits fenetre moteur') 'flotte : les modules de toutes les crates, sans ceux des autres dépendances'
        Verifier ((Dire-Socle '2.19.0' 'v2.19.0') -ceq 'v2.19.0' -and (Dire-Socle '2.18.3' 'v2.19.0') -ceq 'v2.18.3 (dernière : v2.19.0)') 'flotte : une version mineure de retard se lit sans alerte'
        Verifier ((Dire-Socle '2.17.0' 'v2.19.0') -ceq 'v2.17.0, en retard (dernière : v2.19.0)' -and (Dire-Socle '1.9.0' 'v2.0.0') -match 'en retard') 'flotte : deux mineures ou une majeure de retard se signalent'
        $demandes = @('deps/socle-v2.13.1', 'deps/socle-v2.19.0', 'deps/cargo-abc' | ForEach-Object { [pscustomobject]@{ head = [pscustomobject]@{ ref = $_ } } })
        Verifier ((Dire-Montee $demandes 'v2.19.0') -ceq 'v2.13.1 périmée, v2.19.0' -and (Dire-Montee @($demandes[2]) 'v2.19.0') -ceq 'aucune') 'flotte : une PR de montée dépassée est dite périmée'
        $arbreAppli = @{}
        foreach ($nom in 'tests', 'codeql', 'monter-socle') { $arbreAppli[".github/workflows/$nom.yml"] = '1' }
        Verifier ((Dire-Workflow $arbreAppli) -ceq 'sans release' -and (Dire-Workflow $null) -ceq 'non lu') 'flotte : le workflow absent est nommé'
        $arbreAppli['.github/workflows/release.yml'] = '1'
        Verifier ((Dire-Workflow $arbreAppli) -ceq 'complets') 'flotte : une appli qui a les quatre workflows est complète'
        Verifier ((Dire-Droit @('fenetre') $null) -ceq 'sans' -and (Dire-Droit @('droits') $null) -ceq 'non lu') 'flotte : sans le module droits, rien à lire'
        Verifier ((Dire-Droit @('droits') "    Appli::new(X)`n        .elevee_en_permanence()`n") -ceq 'en permanence' -and (Dire-Droit @('droits') '// .elevee_en_permanence()') -ceq 'à la demande') 'flotte : le mode d''élévation'
    }

    Write-Host "`n10. publier.ps1 ne publie jamais sur une simple touche Entrée"
    $publier = Join-Path $racine 'tools\publier.ps1'
    $arbre = [Management.Automation.Language.Parser]::ParseFile($publier, [ref]$null, [ref]$null)
    $confirmer = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Confirmer-Version' }, $true)
    . ([scriptblock]::Create($confirmer.Extent.Text))
    $Version = '1.4.0'
    $saisies = @{ '' = $false; 'o' = $false; 'oui' = $false; '1.4.1' = $false; ' 1.4.0 ' = $true }
    foreach ($saisie in $saisies.Keys) {
        $ConfirmPreference = 'High'
        Set-Item -Path function:Read-Host -Value { return $saisie }
        Verifier ((Confirmer-Version 'Essai') -eq $saisies[$saisie]) "la saisie « $saisie » $(if ($saisies[$saisie]) { 'confirme' } else { 'annule' })"
    }
    Set-Item -Path function:Read-Host -Value { throw 'non interactif' }
    $refus = $false
    try { $null = Confirmer-Version 'Essai' } catch { $refus = $_.Exception.Message -like '*-Oui*' }
    Verifier $refus 'sans console, la confirmation échoue et cite -Oui'
    $ConfirmPreference = 'None'
    Verifier (Confirmer-Version 'Essai') '-Oui passe la question'
    $texte = [IO.File]::ReadAllText($publier)
    Verifier ($texte -notmatch "ConfirmImpact") 'aucune confirmation de PowerShell, dont le choix par défaut est « Oui »'
    Verifier (([regex]::Matches($texte, 'Confirmer-Version "')).Count -eq 2) 'le tag et la publication la demandent'
    # Un contrôle est nommé par ce qu'il attend : manqué, il doit le dire, et non afficher sa réussite.
    $fonctionVerifier = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Verifier' }, $true)
    $dit = & {
        . ([scriptblock]::Create($fonctionVerifier.Extent.Text))
        try { Verifier $false 'aucune modification en cours' } catch { $_.Exception.Message }
    }
    Verifier ($dit -match 'contrôle manqué.*aucune modification en cours') "un contrôle manqué se dit manqué ($dit)"

    # Un faux gh : il échoue avec les messages donnés, dans l'ordre, puis répond.
    $fonctionLancer = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Lancer' }, $true)
    . ([scriptblock]::Create($fonctionLancer.Extent.Text))
    $faux = @{ Echecs = @(); Appels = 0 }
    function Repondre-Faux {
        $faux.Appels++
        if ($faux.Appels -le $faux.Echecs.Count) {
            Write-Error $faux.Echecs[$faux.Appels - 1]
            $global:LASTEXITCODE = 1
            return
        }
        $global:LASTEXITCODE = 0
        'réponse'
    }
    # Une lecture jouée : « réponse », « absent » ou « erreur », et le nombre d'appels.
    function Jouer([string[]]$echecsVoulus, [hashtable]$options) {
        $faux.Echecs = $echecsVoulus
        $faux.Appels = 0
        try { $lu = Lancer Repondre-Faux @('api') @options 6>$null }
        catch { return "erreur $($faux.Appels)" }
        if ($null -eq $lu) { return "absent $($faux.Appels)" }
        return "$($lu[0]) $($faux.Appels)"
    }
    Set-Variable -Name delaisLecture -Value (0, 0, 0)
    $coupure = 'net/http: TLS handshake timeout'
    Verifier ((Jouer @($coupure, 'gh: Bad Gateway (HTTP 502)') @{ Lecture = $true }) -ceq 'réponse 3') 'une lecture coupée deux fois est refaite, puis aboutit'
    Verifier ((Jouer @(@($coupure) * 9) @{ Lecture = $true }) -ceq 'erreur 4') 'elle s''arrête après quatre essais'
    Verifier ((Jouer @($coupure) @{}) -ceq 'erreur 1') 'un geste qui écrit n''est jamais refait'
    Verifier ((Jouer @('gh: Forbidden (HTTP 403)') @{ Lecture = $true }) -ceq 'erreur 1') 'un refus de GitHub n''est pas refait'
    Verifier ((Jouer @('gh: Too Many Requests (HTTP 429)') @{ Lecture = $true }) -ceq 'réponse 2') 'trop de demandes (429) se refait'
    Verifier ((Jouer @('gh: Not Found (HTTP 404)') @{ Lecture = $true; SiAbsent = $true }) -ceq 'absent 1') 'une réponse 404 vaut une absence'
    Verifier ((Jouer @(@($coupure) * 9) @{ Lecture = $true; SiAbsent = $true }) -ceq 'erreur 4') 'une coupure ne vaut jamais une absence'
    # Chaque appel de Lancer qui écrit est nommé ici : aucun ne porte -Lecture.
    $appels = @($arbre.FindAll({ param($n) $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -eq 'Lancer' }, $true) | ForEach-Object { $_.Extent.Text })
    $ecritures = @($appels | Where-Object { $_ -match "'tag', '-a'|'push'" -or $_ -match 'gh \$options' })
    Verifier ($ecritures.Count -eq 3 -and @($ecritures | Where-Object { $_ -match '-Lecture' }).Count -eq 0) 'tag, push et publication partent une seule fois'
    Verifier (@($appels | Where-Object { $_ -match '^Lancer gh @' -and $_ -notmatch '-Lecture' }).Count -eq 0) 'toutes les lectures de GitHub se refont'
    # Sous Windows PowerShell 5.1, la sortie d'erreur redirigée d'un programme arrêterait les tests.
    & { $ErrorActionPreference = 'Continue'; & $hote -NoProfile -ExecutionPolicy Bypass -File $publier -Version 1.4.0 -Suivre -Publier 2>&1 | Out-Null }
    Verifier ($LASTEXITCODE -ne 0) '-Suivre et -Publier ensemble sont refusés'

    & { $ErrorActionPreference = 'Continue'; & $hote -NoProfile -ExecutionPolicy Bypass -File $publier -Version 1.4.0 -Commit abcdef1 -Publier 2>&1 | Out-Null }
    Verifier ($LASTEXITCODE -ne 0) '-Commit et -Publier ensemble sont refusés'

    # Avant le tag, avec de faux git et gh : ce qui est venu depuis le dernier essai se dit, et -Commit arrête tout quand
    # la branche a bougé. $c est l'appli d'essai de l'étape 6. Le jeu s'arrête à la lecture de la version.
    $tete = 'a' * 40
    function Jouer-AvantLeTag([string]$nom, [hashtable]$reglages) {
        foreach ($n in 'Verifier', 'Lire-EssaiDuSocle', 'Comparer-AvecLEssai', 'Poser-Tag') {
            $f = $arbre.Find({ param($noeud) $noeud -is [Management.Automation.Language.FunctionDefinitionAst] -and $noeud.Name -eq $n }, $true)
            if ($null -ne $f) { . ([scriptblock]::Create($f.Extent.Text)) }
        }
        function Lire-Version { throw 'suite' }
        function Lancer {
            $demande = $args[1] -join ' '
            if ($demande -match 'workflow_dispatch') { return , @($reglages['Blancs'] | Where-Object { $_ }) }
            if ($demande -match '^tag --list') { return , @($reglages['Essais'] | Where-Object { $_ }) }
            if ($demande -match '^rev-list -n 1 (.+)') { return , @("commit-de-$($Matches[1])") }
            if ($demande -match '^rev-list --count (.+)\.\.') { if ($reglages['Depuis'].ContainsKey($Matches[1])) { return , @("$($reglages['Depuis'][$Matches[1]])") } else { return $null } }
            if ($demande -match 'default_branch|--abbrev-ref') { return , @('main') }
            if ($demande -match 'essai-applis\.yml/runs') { return , @($reglages['Runs'] | Where-Object { $_ }) }
            if ($demande -match 'git/commits/(\S+)') { return , @($reglages['Contenus'][$Matches[1]]) }
            if ($demande -match '\^\{tree\}$') { return , @('ce-contenu') }
            if ($demande -match '^rev-parse') { return , @($tete) }
            return , @()
        }
        Set-Variable -Name racine -Value $(if ($reglages['Racine']) { $reglages['Racine'] } else { $c })
        Set-Variable -Name tag -Value 'v1.4.0'
        Set-Variable -Name essai -Value ([bool]$reglages['Essai'])
        Set-Variable -Name Commit -Value "$($reglages['Commit'])"
        try {
            if ($nom -eq 'essai') { return (Comparer-AvecLEssai 'essai/essai' 'main' $tete 3>&1 6>&1 | Out-String) -replace '\s+', ' ' }
            Poser-Tag 'essai/essai' 5 6>$null
        }
        catch { return $_.Exception.Message }
    }
    Verifier ((Jouer-AvantLeTag 'essai' @{ Blancs = @('b1'); Depuis = @{ b1 = 0 } }) -match 'ok ce commit est celui du dernier essai') 'le commit de l''essai à blanc se reconnaît'
    Verifier ((Jouer-AvantLeTag 'essai' @{ Blancs = @('b1'); Depuis = @{ b1 = 2 } }) -match '2 commit\(s\) depuis le dernier essai.*git log --oneline b1\.\.a+') 'deux commits venus depuis l''essai à blanc se disent'
    Verifier ((Jouer-AvantLeTag 'essai' @{ Blancs = @('b1'); Essais = @('v1.4.0-essai.1', 'v1.4.0-essai.2'); Depuis = @{ b1 = 9; 'commit-de-v1.4.0-essai.1' = 5; 'commit-de-v1.4.0-essai.2' = 1 } }) -match '1 commit\(s\).*commit-de-v1\.4\.0-essai\.2\.\.') 'l''essai le plus proche du tag compte, à blanc ou version d''essai'
    foreach ($sans in @{ Depuis = @{} }, @{ Blancs = @('inconnu'); Depuis = @{} }) {
        Verifier ((Jouer-AvantLeTag 'essai' $sans) -match 'Aucun essai trouvé pour v1\.4\.0') 'aucun essai connu : c''est dit'
    }
    Verifier ("$(Jouer-AvantLeTag 'essai' @{ Essai = $true; Depuis = @{} })".Trim() -eq '') 'une version d''essai ne se compare à rien'
    Verifier ((Jouer-AvantLeTag 'tag' @{ Commit = 'aaaaaaa' }) -ceq 'suite') '-Commit : la branche au commit contrôlé passe'
    Verifier ((Jouer-AvantLeTag 'tag' @{ Commit = 'bbbbbbb' }) -match 'contrôle manqué : main est encore au commit bbbbbbb') '-Commit : une branche qui a bougé arrête tout'
    Verifier ((Jouer-AvantLeTag 'tag' @{}) -ceq 'suite') 'sans -Commit, rien ne change'

    # La publication jouée avec un faux gh, dans un dépôt jetable qui a la forme du modèle (aucun zip d'appli à ouvrir).
    $depotPublie = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-publier-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($depotPublie)
    New-Item -ItemType Directory -Path (Join-Path $depotPublie 'socle\coeur') -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $depotPublie 'socle\coeur\Cargo.toml'), '')

    # Avant le tag du modèle : le dernier essai des applis sur ce même contenu, d'où qu'il vienne.
    Verifier ("$(Jouer-AvantLeTag 'essai' @{ Racine = $depotPublie; Depuis = @{} })".Trim() -eq '') 'sans workflow « Essai des applis », rien n''est dit'
    New-Item -ItemType Directory -Path (Join-Path $depotPublie '.github\workflows') -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $depotPublie '.github\workflows\essai-applis.yml'), '')
    function Juger-EssaiDuSocle([string[]]$runs) {
        $lignes = @($runs | Where-Object { $_ } | ForEach-Object { $_.Replace(' ', "`t") })
        Jouer-AvantLeTag 'essai' @{ Racine = $depotPublie; Depuis = @{}; Runs = $lignes; Contenus = @{ pr = 'ce-contenu'; main = 'ce-contenu'; vieux = 'autre' } }
    }
    Verifier ((Juger-EssaiDuSocle @('vieux completed failure u1', 'pr completed success u2')) -match 'ok les applis passent leurs contrôles avec ce socle : u2') 'l''essai de la PR de version vaut pour le commit fusionné'
    Verifier ((Juger-EssaiDuSocle @('main completed cancelled u1', 'pr completed success u2')) -match 'ok .* : u2') 'un essai annulé n''efface pas celui qui a réussi'
    Verifier ((Juger-EssaiDuSocle @('main completed failure u1')) -match 'a fini par « failure » : u1') 'des applis en échec se disent, sans arrêter le tag'
    Verifier ((Juger-EssaiDuSocle @('main in_progress  u1')) -match 'n''est pas fini : u1') 'un essai en cours se dit'
    foreach ($sans in @(), @('vieux completed success u1')) {
        Verifier ((Juger-EssaiDuSocle $sans) -match 'Aucun essai des applis avec ce socle.*gh workflow run "Essai des applis" --ref main') "$($sans.Count) essai sur un autre contenu : c'est comme aucun, et la commande est donnée"
    }

    # Renvoie les options de chaque écriture demandée à GitHub, puis le refus s'il y en a un.
    function Jouer-Publication([string]$numero, [bool]$brouillon, [bool]$preversion, [hashtable]$reglages = @{}) {
        $dits = New-Object Collections.Generic.List[string]
        foreach ($nom in 'Verifier', 'Juger-Release', 'Publier-Release') {
            $f = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $nom }, $true)
            if ($null -ne $f) { . ([scriptblock]::Create($f.Extent.Text)) }
        }
        function Lire-Release {
            $fichiers = @([pscustomobject]@{ name = 'paquet.tgz' }, [pscustomobject]@{ name = 'paquet.tgz.sha256' })
            [pscustomobject]@{ draft = $brouillon -and $dits.Count -eq 0; prerelease = $preversion; assets = $fichiers; html_url = '' }
        }
        function Confirmer-Version { return -not $reglages['Refuser'] }
        function Lancer {
            $demande = $args[1]
            if ($demande[1] -eq 'download') {
                $paquet = Join-Path $demande[[Array]::IndexOf($demande, '--dir') + 1] 'paquet.tgz'
                [IO.File]::WriteAllText($paquet, 'x')
                [IO.File]::WriteAllText("$paquet.sha256", (Get-FileHash -LiteralPath $paquet -Algorithm SHA256).Hash)
            }
            elseif ($demande[1] -eq 'edit') {
                $dits.Add(($demande | Select-Object -Skip 5) -join ' ')
                if ($reglages['Couper']) { throw 'connexion coupée' }
            }
            elseif ($demande[0] -eq 'api') { "v$numero" }
        }
        Set-Variable -Name racine -Value $depotPublie
        Set-Variable -Name tag -Value "v$numero"
        Set-Variable -Name essai -Value ($numero -match 'essai')
        Set-Variable -Name AttendreChecks -Value $false
        try { Publier-Release 'essai/essai' ([bool]$reglages['Prerelease']) $false 6>$null }
        catch { $dits.Add("refus : $($_.Exception.Message)") }
        return $dits -join ' | '
    }
    Verifier ((Jouer-Publication '1.4.0' $true $false @{ Prerelease = $true }) -ceq '--draft=false --prerelease') 'un brouillon part en préversion avec -Prerelease'
    Verifier ((Jouer-Publication '1.4.0' $true $false) -ceq '--draft=false') 'un brouillon part en version courante sans -Prerelease'
    Verifier ((Jouer-Publication '1.4.0' $false $true) -ceq '--prerelease=false --latest') 'une préversion publiée devient la version courante'
    Verifier ((Jouer-Publication '1.4.0' $false $true @{ Refuser = $true }) -ceq '') 'sans confirmation, elle reste en préversion'
    Verifier ((Jouer-Publication '1.4.0' $false $true @{ Couper = $true }) -ceq '--prerelease=false --latest | refus : connexion coupée') 'une écriture coupée n''est pas refaite'
    foreach ($cas in @(@('1.4.0', $false, @{}, 'une version déjà courante ne se republie pas'),
            @('1.4.0', $true, @{ Prerelease = $true }, 'une préversion publiée ne repart pas en préversion'),
            @('1.4.0-essai.1', $true, @{}, 'une version d''essai ne devient jamais la version courante'))) {
        Verifier ((Jouer-Publication $cas[0] $false $cas[1] $cas[2]) -match '\Arefus : .*contrôle manqué.*brouillon') $cas[3]
    }

    # verifier-socle.ps1 lit le modèle fichier par fichier : même règle, avec un faux gh.
    $arbreSocle = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\verifier-socle.ps1'), [ref]$null, [ref]$null)
    $fonctionModele = $arbreSocle.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Lire-Modele' }, $true)
    & {
        . ([scriptblock]::Create($fonctionModele.Extent.Text))
        Set-Variable -Name modeleLocal -Value $false
        Set-Variable -Name Modele -Value 'essai/essai'
        Set-Variable -Name Ref -Value ''
        Set-Item -Path function:Start-Sleep -Value { param([int]$Seconds) $faux.Pauses += $Seconds }
        function gh {
            $faux.Appels++
            if ($faux.Appels -le $faux.Echecs.Count) {
                Write-Error $faux.Echecs[$faux.Appels - 1]
                $global:LASTEXITCODE = 1
                return
            }
            $global:LASTEXITCODE = 0
            [Convert]::ToBase64String([byte[]](65, 66))
        }
        function Relire([string[]]$echecsVoulus) {
            $faux.Echecs = $echecsVoulus
            $faux.Appels = 0
            $faux.Pauses = 0
            try { $lu = Lire-Modele 'a.txt' 6>$null } catch { return "erreur $($faux.Appels)" }
            if ($null -eq $lu) { return "absent $($faux.Appels)" }
            return "$($lu -join ',') $($faux.Appels)"
        }
        Verifier ((Relire @($coupure)) -ceq '65,66 2' -and $faux.Pauses -eq 2) 'verifier-socle.ps1 : une lecture coupée est refaite après une pause'
        Verifier ((Relire @(@($coupure) * 9)) -ceq 'erreur 4') 'verifier-socle.ps1 : quatre essais, puis l''erreur'
        Verifier ((Relire @('gh: Not Found (HTTP 404)')) -ceq 'absent 1') 'verifier-socle.ps1 : 404 vaut une absence, sans nouvel essai'
        Verifier ((Relire @('gh: Forbidden (HTTP 403)')) -ceq 'erreur 1') 'verifier-socle.ps1 : un refus n''est pas refait'
    }

    Write-Host "`n11. preparer-version.ps1 prépare une version"
    $c = Nouvelle-Copie
    $preparer = Join-Path $c 'tools\preparer-version.ps1'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $preparer -Version 99.0.0 -Montrer | Out-Host
    Verifier ($LASTEXITCODE -eq 0 -and -not (git -C $c status --porcelain)) "-Montrer n'écrit rien"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $preparer -Version 99.0.0 | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "modèle : la préparation se termine sans erreur"
    $changes = @(git -C $c status --porcelain | ForEach-Object { $_.Substring(3) } | Sort-Object)
    $attendus = @('docs/MODELE-JOURNAL.md', 'socle/coeur/Cargo.lock', 'socle/coeur/Cargo.toml', 'socle/interface/package-lock.json',
        'socle/interface/package.json', 'stacks/rust-tauri/Cargo.lock', 'stacks/rust-tauri/interface/package-lock.json') | Sort-Object
    Verifier (($changes -join ' ') -eq ($attendus -join ' ')) "modèle : les fichiers de version, et eux seuls ($($changes -join ', '))"
    Verifier ((Texte $c 'docs\MODELE-JOURNAL.md') -match '(?m)^## v99\.0\.0\r?$') "modèle : le journal a sa section"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $preparer -Version 99.0.1 | Out-Host
    Verifier ($LASTEXITCODE -ne 0) "un dépôt aux modifications en cours est refusé"
    $refus = ''
    try { & $preparer -Version 99.0.0 -Montrer *>&1 | Out-Null } catch { $refus = $_.Exception.Message }
    Verifier ($refus -match 'déjà en version 99\.0\.0') "modèle : sa version actuelle est refusée"

    # Une appli réduite à ce que le script lit, avec la version.ps1 de la stack rust-tauri.
    $a = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-appli-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($a)
    foreach ($d in 'tools', '.github') { New-Item -ItemType Directory -Path (Join-Path $a $d) -Force | Out-Null }
    Copy-Item -LiteralPath (Join-Path $racine 'tools\preparer-version.ps1'), (Join-Path $racine 'tools\verifier-release.ps1'), (Join-Path $racine 'tools\licences-versions.ps1'), (Join-Path $racine 'stacks\rust-tauri\tools\version.ps1') -Destination (Join-Path $a 'tools')
    Copy-Item -LiteralPath (Join-Path $racine '.github\release-notes.md') -Destination (Join-Path $a '.github')
    [IO.File]::WriteAllText((Join-Path $a 'Cargo.toml'), "[workspace.package]`nedition = `"2024`"`nversion = `"0.1.0`"`n")
    [IO.File]::WriteAllText((Join-Path $a 'Cargo.lock'), "version = 4`n`n[[package]]`nname = `"aria-appli`"`nversion = `"0.1.0`"`n`n[[package]]`nname = `"autre`"`nversion = `"0.1.0`"`nsource = `"registry`"`n")
    [IO.File]::WriteAllText((Join-Path $a 'CHANGELOG.md'), "# Journal`n`n## Non publié`n`n### Ajouté`n`n- Une nouveauté accentuée.`n")
    git -C $a init --quiet
    git -C $a add -A
    git -C $a -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false commit --quiet -m essai
    # Cette appli a un Cargo.lock, mais pas tools\licences-rust.ps1 : la liste des crates reste à régénérer, et c'est dit
    # (#292). Un avertissement est coupé à la largeur de la console : les blancs sont ramenés à un seul.
    $preparerAppli = Join-Path $a 'tools\preparer-version.ps1'
    # Une appli neuve porte déjà le numéro de sa première release : il se prépare, tant qu'il n'a pas ses notes.
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $preparerAppli -Version 0.1.0 | Out-String
    Write-Host $sortie
    $relatif = 'docs\releases\v0.1.0.md'
    Verifier ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath (Join-Path $a $relatif)) -and (Texte $a $relatif).Contains('- Une nouveauté accentuée.')) "appli neuve : sa version actuelle se prépare, notes comprises"
    $changes = @(git -C $a status --porcelain --untracked-files=all | ForEach-Object { $_.Substring(3) } | Sort-Object)
    Verifier (($changes -join ' ') -ceq 'CHANGELOG.md docs/releases/v0.1.0.md' -and $sortie -notmatch '(?m)^  Cargo\.') "appli neuve : ni Cargo.toml ni Cargo.lock ne changent, et ils ne sont pas annoncés ($($changes -join ', '))"
    $refus = ''
    try { & $preparerAppli -Version 0.1.0 -Montrer *>&1 | Out-Null } catch { $refus = $_.Exception.Message }
    Verifier ($refus -match 'déjà en version 0\.1\.0.*v0\.1\.0\.md') "une version qui a ses notes est refusée, et le refus les nomme"
    git -C $a restore .
    git -C $a clean -fdq
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $preparerAppli -Version 0.2.0 -Montrer | Out-String
    Write-Host $sortie
    Verifier ($LASTEXITCODE -eq 0 -and -not (git -C $a status --porcelain)) "appli : -Montrer n'écrit rien"
    Verifier (($sortie -replace '\s+', ' ') -match 'LICENCES-TIERS\.txt .*commande de licences') "appli sans tools\licences-rust.ps1 : -Montrer dit que la liste des licences reste à régénérer"
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $preparerAppli -Version 0.2.0 | Out-String
    Write-Host $sortie
    Verifier ($LASTEXITCODE -eq 0) "appli : la préparation se termine sans erreur"
    Verifier (($sortie -replace '\s+', ' ') -match 'LICENCES-TIERS\.txt .*commande de licences') "appli sans tools\licences-rust.ps1 : la préparation le dit aussi"
    $verrou = Texte $a 'Cargo.lock'
    Verifier ((Texte $a 'Cargo.toml') -match 'version = "0\.2\.0"') "appli : Cargo.toml porte la version"
    Verifier ($verrou -match 'name = "aria-appli"\nversion = "0\.2\.0"' -and $verrou -match 'name = "autre"\nversion = "0\.1\.0"') "appli : seules les crates de l'appli changent dans Cargo.lock"
    Verifier ((Texte $a 'CHANGELOG.md') -match '(?s)## Non publié\s+## 0\.2\.0\s+### Ajouté') "appli : « Non publié » devient la version"
    $notes = Texte $a 'docs\releases\v0.2.0.md'
    Verifier ($notes.Contains('- Une nouveauté accentuée.') -and -not $notes.Contains('{VERSION}')) "appli : les notes reprennent le CHANGELOG"
    Verifier ($notes.Contains('<!--')) "appli : le commentaire du modèle reste, la relecture est exigée"
    # Avec le script de la stack, la liste des licences est parmi les fichiers qui changent.
    [IO.File]::WriteAllText((Join-Path $a 'tools\licences-rust.ps1'), '')
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $preparerAppli -Version 0.3.0-essai.1 -Montrer | Out-String
    Verifier ($LASTEXITCODE -eq 0 -and $sortie -match 'LICENCES-TIERS\.txt \(tools\\licences-rust\.ps1\)' -and $sortie -notmatch 'commande de licences') "appli avec tools\licences-rust.ps1 : la liste des licences est prévue, sans avertissement"
    # Les versions que LICENCES-TIERS.txt cite pour l'interface et Rust suivent aussi, annoncées avant d'être écrites.
    New-Item -ItemType Directory -Path (Join-Path $a 'interface') -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $a 'interface\package-lock.json'), $paquetsEssai)
    [IO.File]::WriteAllText((Join-Path $a 'rust-toolchain.toml'), "[toolchain]`nchannel = `"1.100.0`"`n")
    [IO.File]::WriteAllText((Join-Path $a 'LICENCES-TIERS.txt'), "Licences`r`n$citeesEssai")
    git -C $a add -A
    git -C $a -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false commit --quiet -m licences
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $preparerAppli -Version 0.3.0-essai.1 -Montrer | Out-String
    Verifier ($sortie -match 'LICENCES-TIERS\.txt \(Svelte 5\.59\.2 devient 5\.61\.0\)' -and -not (git -C $a status --porcelain)) "appli : -Montrer annonce les versions citées qui changeraient"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $preparerAppli -Version 0.3.0-essai.1 | Out-Host
    Verifier ($LASTEXITCODE -eq 0 -and (Texte $a 'LICENCES-TIERS.txt') -ceq "Licences`r`n$corrigeesEssai") "appli : la préparation met les versions citées à jour"

    Write-Host "`n12. publier.ps1 contrôle le contenu du zip"
    $fonction = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Verifier-Zip' }, $true)
    function Verifier-Publier([bool]$condition, [string]$quoi) { if (-not $condition) { throw "Arrêt : $quoi" } }
    $controle = $fonction.Extent.Text -replace '(?m)^(\s*)Verifier ', '$1Verifier-Publier '
    . ([scriptblock]::Create($controle))
    # Un cas : son nom, ce que dit fichiers.txt, s'il doit être accepté, les fichiers rangés en plus dans le dossier du
    # zip (chemins relatifs), et ce que l'appli en déclare. Au besoin : Racine, le zip est à plat ; Raison, l'appli le
    # déclare à plat ; Chemin, une entrée ajoutée telle quelle au zip ; Refus, le contrôle qui doit l'arrêter.
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $cas = @(
        @{ Nom = 'complet'; Liste = @('Aria-Essai.exe'); Ok = $true; EnPlus = @(); Declare = @() },
        @{ Nom = 'manquant'; Liste = @('Aria-Essai.exe', 'absent.dll'); Ok = $false; EnPlus = @(); Declare = @() },
        @{ Nom = 'en-trop'; Liste = @(); Ok = $false; EnPlus = @(); Declare = @() },
        @{ Nom = 'declare'; Liste = @('Aria-Essai.exe'); Ok = $true; EnPlus = @('app/__init__.py'); Declare = @('app/__init__.py') },
        @{ Nom = 'non-declare'; Liste = @('Aria-Essai.exe'); Ok = $false; EnPlus = @('app/__init__.py'); Declare = @() },
        @{ Nom = 'autre-chemin'; Liste = @('Aria-Essai.exe'); Ok = $false; EnPlus = @('app/__init__.py', 'app/autre.py'); Declare = @('app/__init__.py') },
        @{ Nom = 'a-plat'; Liste = @('Aria-Essai.exe'); Ok = $true; EnPlus = @(); Declare = @(); Racine = $true; Raison = 'essai' },
        @{ Nom = 'a-plat-non-declare'; Liste = @('Aria-Essai.exe'); Ok = $false; EnPlus = @(); Declare = @(); Racine = $true; Refus = 'un seul dossier' },
        @{ Nom = 'declare-a-plat-mais-range'; Liste = @('Aria-Essai.exe'); Ok = $false; EnPlus = @(); Declare = @(); Raison = 'essai'; Refus = 'à plat' },
        @{ Nom = 'a-plat-manquant'; Liste = @('Aria-Essai.exe', 'absent.dll'); Ok = $false; EnPlus = @(); Declare = @(); Racine = $true; Raison = 'essai'; Refus = 'rien ne manque' },
        @{ Nom = 'a-plat-en-trop'; Liste = @(); Ok = $false; EnPlus = @(); Declare = @(); Racine = $true; Raison = 'essai'; Refus = 'rien en plus' },
        @{ Nom = 'a-plat-declare'; Liste = @('Aria-Essai.exe'); Ok = $true; EnPlus = @('app/__init__.py'); Declare = @('app/__init__.py'); Racine = $true; Raison = 'essai' },
        @{ Nom = 'a-plat-sous-dossier'; Liste = @('Aria-Essai.exe'); Ok = $false; EnPlus = @('app/__init__.py'); Declare = @(); Racine = $true; Raison = 'essai'; Refus = 'à plat' },
        @{ Nom = 'qui-sort'; Liste = @('Aria-Essai.exe', 'dehors.txt'); Ok = $false; EnPlus = @(); Declare = @(); Chemin = '../dehors.txt'; Refus = 'un seul dossier' },
        @{ Nom = 'a-plat-qui-sort'; Liste = @('Aria-Essai.exe', 'dehors.txt'); Ok = $false; EnPlus = @(); Declare = @(); Racine = $true; Raison = 'essai'; Chemin = '../dehors.txt'; Refus = 'à plat' }
    )
    foreach ($c in $cas) {
        $dossierZip = Join-Path $a "zip-$($c.Nom)\Aria-Essai-1.0.0"
        New-Item -ItemType Directory -Path $dossierZip -Force | Out-Null
        [IO.File]::WriteAllText((Join-Path $dossierZip 'Aria-Essai.exe'), 'faux')
        [IO.File]::WriteAllLines((Join-Path $dossierZip 'fichiers.txt'), [string[]]$c.Liste)
        foreach ($relatif in $c.EnPlus) {
            $cible = Join-Path $dossierZip $relatif
            New-Item -ItemType Directory -Path (Split-Path -Parent $cible) -Force | Out-Null
            [IO.File]::WriteAllText($cible, 'en plus')
        }
        $zip = "$dossierZip.zip"
        if ($c['Racine']) { Compress-Archive -Path (Join-Path $dossierZip '*') -DestinationPath $zip }
        else { Compress-Archive -LiteralPath $dossierZip -DestinationPath $zip }
        if ($c['Chemin']) {
            $archive = [IO.Compression.ZipFile]::Open($zip, [IO.Compression.ZipArchiveMode]::Update)
            try { $null = $archive.CreateEntry($c['Chemin']) } finally { $archive.Dispose() }
        }
        $forme = @{}
        if ($c['Raison']) { $forme['aPlat'] = $c['Raison'] }
        $accepte = $true
        $dit = ''
        $extrait = ''
        # Comme sous « publier.ps1 -Publier -WhatIf », qui doit contrôler autant.
        $WhatIfPreference = $true
        try { $extrait = @(Verifier-Zip $zip (Join-Path $a "contenu-$($c.Nom)") ([string[]]$c.Declare) @forme)[-1] }
        catch { $accepte = $false; $dit = $_.Exception.Message; Write-Host "  $dit" }
        $WhatIfPreference = $false
        Verifier ($accepte -eq $c.Ok -and $dit -like "*$($c['Refus'])*") "zip $($c.Nom) : $(if ($c.Ok) { 'accepté' } else { 'refusé' })"
        if ($c.Ok) { Verifier ($extrait -and (Test-Path -LiteralPath $extrait -PathType Leaf)) "zip $($c.Nom) : son exe est extrait, à essayer" }
        if ($c.Nom -eq 'declare') {
            Verifier (-not (Test-Path -LiteralPath (Join-Path $a 'contenu-declare\__init__.py'))) 'zip declare : le fichier déclaré en plus n''est pas extrait'
        }
    }

    # Ce qui est joint au brouillon d'une appli : son zip, ce qu'elle déclare dans release-en-plus.txt, rien d'autre.
    $fonctionJoints = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Verifier-ListeJointe' }, $true)
    Verifier ($null -ne $fonctionJoints) 'publier.ps1 contrôle la liste des fichiers joints'
    if ($null -ne $fonctionJoints) {
        . ([scriptblock]::Create(($fonctionJoints.Extent.Text -replace '(?m)^(\s*)Verifier ', '$1Verifier-Publier ')))
        $casJoints = @(
            @{ Nom = 'le zip seul'; Livres = @('Aria-Essai-1.0.0.zip'); Declare = @(); Ok = $true },
            @{ Nom = 'un fichier déclaré'; Livres = @('Aria-Essai-1.0.0.zip', 'moteur.zip'); Declare = @('moteur.zip'); Ok = $true },
            @{ Nom = 'un fichier non déclaré'; Livres = @('Aria-Essai-1.0.0.zip', 'moteur.zip'); Declare = @(); Ok = $false },
            @{ Nom = 'un fichier déclaré absent'; Livres = @('Aria-Essai-1.0.0.zip'); Declare = @('moteur.zip'); Ok = $false },
            @{ Nom = "sans le zip de l'appli"; Livres = @('moteur.zip'); Declare = @('moteur.zip'); Ok = $false }
        )
        foreach ($c in $casJoints) {
            $accepte = $true
            try { Verifier-ListeJointe ([string[]]$c.Livres) 'Aria-Essai-1.0.0.zip' ([string[]]$c.Declare) } catch { $accepte = $false }
            Verifier ($accepte -eq $c.Ok) "brouillon, $($c.Nom) : $(if ($c.Ok) { 'accepté' } else { 'refusé' })"
        }
    }

    # Le fichier tools\zip-en-plus.txt : des chemins simples, des commentaires, rien d'autre.
    $lecture = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Lire-ZipEnPlus' }, $true)
    . ([scriptblock]::Create($lecture.Extent.Text))
    $fichierEnPlus = Join-Path $a 'zip-en-plus.txt'
    Verifier (@(Lire-ZipEnPlus (Join-Path $a 'absent.txt')).Count -eq 0) 'zip-en-plus.txt absent : aucun chemin déclaré'
    [IO.File]::WriteAllLines($fichierEnPlus, [string[]]@('# le témoin de la version précédente', '', 'app\__init__.py ', 'LISEZMOI.txt'))
    $lus = @(Lire-ZipEnPlus $fichierEnPlus)
    Verifier ($lus.Count -eq 2 -and $lus[0] -ceq 'app/__init__.py' -and $lus[1] -ceq 'LISEZMOI.txt') 'zip-en-plus.txt : commentaires et lignes vides ignorés, chemins écrits avec des /'
    foreach ($mauvais in '../hors.txt', 'C:/Windows/x.dll', '/racine.txt', 'app/./x.py', 'app/*.py', 'fichiers.txt') {
        [IO.File]::WriteAllLines($fichierEnPlus, [string[]]@($mauvais))
        $refuse = $false
        try { $null = Lire-ZipEnPlus $fichierEnPlus } catch { $refuse = $true }
        Verifier $refuse "zip-en-plus.txt : « $mauvais » est refusé"
    }

    # Le fichier tools\zip-a-plat.txt : il déclare un zip à plat, et dit pourquoi.
    $lecture = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Lire-ZipAPlat' }, $true)
    Verifier ($null -ne $lecture) 'publier.ps1 lit tools\zip-a-plat.txt'
    if ($null -ne $lecture) {
        . ([scriptblock]::Create($lecture.Extent.Text))
        $fichierAPlat = Join-Path $a 'zip-a-plat.txt'
        Verifier ((Lire-ZipAPlat $fichierAPlat) -ceq '') 'zip-a-plat.txt absent : le zip a un dossier'
        [IO.File]::WriteAllText($fichierAPlat, "# L'ancienne version`r`nne lit que la racine du zip.`r`n")
        Verifier ((Lire-ZipAPlat $fichierAPlat) -ceq "L'ancienne version ne lit que la racine du zip.") 'zip-a-plat.txt : la raison se lit sur une ligne'
        foreach ($vide in '', " `r`n#`r`n") {
            [IO.File]::WriteAllText($fichierAPlat, $vide)
            $refus = ''
            try { $null = Lire-ZipAPlat $fichierAPlat } catch { $refus = $_.Exception.Message }
            Verifier ($refus -like '*pourquoi*') 'zip-a-plat.txt sans raison : refusé, et le refus la demande'
        }
    }

    # La publication d'une appli, jouée avec un faux gh : ce que ses outils déclarent est bien lu. Renvoie l'exe essayé,
    # puis « publiée », ou le refus.
    function Jouer-PublicationAppli([string]$zipLivre, [string]$raison) {
        $dits = New-Object Collections.Generic.List[string]
        $appli = Join-Path $a ('publication-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
        $outils = Join-Path $appli 'tools'
        New-Item -ItemType Directory -Path $outils -Force | Out-Null
        if ($raison) { [IO.File]::WriteAllText((Join-Path $outils 'zip-a-plat.txt'), $raison) }
        foreach ($nom in 'Verifier', 'Juger-Release', 'Verifier-ListeJointe', 'Lire-ZipEnPlus', 'Lire-ZipAPlat', 'Verifier-Zip', 'Publier-Release') {
            $f = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $nom }, $true)
            if ($null -ne $f) { . ([scriptblock]::Create($f.Extent.Text.Replace('$PSScriptRoot', '$outils'))) }
        }
        function Lire-Release {
            $joints = @('Aria-Essai-1.0.0.zip', 'Aria-Essai-1.0.0.zip.sha256' | ForEach-Object { [pscustomobject]@{ name = $_ } })
            [pscustomobject]@{ draft = $dits -notcontains 'publiée'; prerelease = $false; assets = $joints; html_url = '' }
        }
        function Confirmer-Version { return $true }
        function Essayer-Exe { $dits.Add((Split-Path -Leaf $args[0])) }
        Set-Item -Path function:Start-Sleep -Value { }
        function Lancer {
            $demande = $args[1]
            if ($demande[1] -eq 'download') {
                $recu = Join-Path $demande[[Array]::IndexOf($demande, '--dir') + 1] 'Aria-Essai-1.0.0.zip'
                Copy-Item -LiteralPath $zipLivre -Destination $recu
                [IO.File]::WriteAllText("$recu.sha256", (Get-FileHash -LiteralPath $recu -Algorithm SHA256).Hash)
            }
            elseif ($demande[1] -eq 'edit') { $dits.Add('publiée') }
            elseif ($demande[0] -eq 'api') { 'v1.0.0' }
        }
        Set-Variable -Name Version -Value '1.0.0'
        Set-Variable -Name racine -Value $appli
        Set-Variable -Name tag -Value 'v1.0.0'
        Set-Variable -Name essai -Value $false
        Set-Variable -Name AttendreChecks -Value $false
        try { Publier-Release 'essai/Aria-Essai' $false $false 6>$null }
        catch { $dits.Add("refus : $($_.Exception.Message)") }
        return $dits -join ' | '
    }
    $zipRange = Join-Path $a 'zip-complet\Aria-Essai-1.0.0.zip'
    $zipAPlat = Join-Path $a 'zip-a-plat\Aria-Essai-1.0.0.zip'
    foreach ($joue in @(@($zipRange, '', '\AAria-Essai\.exe \| publiée\z', 'une appli publie son zip rangé dans un dossier'),
            @($zipAPlat, "L'ancienne version ne lit que la racine du zip.", '\AAria-Essai\.exe \| publiée\z', 'une appli publie le zip à plat que déclarent ses outils'),
            @($zipAPlat, '', '\Arefus : .*un seul dossier', 'sans déclaration, son zip à plat ne se publie pas'))) {
        $dit = Jouer-PublicationAppli $joue[0] $joue[1]
        Verifier ($dit -match $joue[2]) "$($joue[3]) ($dit)"
    }

    Write-Host "`n13. icone.ps1 écrit toute la promesse sur l'aperçu GitHub"
    # Sans rendu, donc sans navigateur : le SVG dit ce que l'image montrera.
    $dessin = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-icone-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($dessin)
    foreach ($d in 'tools', 'docs', 'appli') { New-Item -ItemType Directory -Path (Join-Path $dessin $d) -Force | Out-Null }
    $outil = Join-Path $dessin 'tools\icone.ps1'
    Copy-Item -LiteralPath (Join-Path $racine 'stacks\rust-tauri\tools\icone.ps1') -Destination $outil
    $trait = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160"><path d="M0 0h160v160z"/></svg>'
    [IO.File]::WriteAllText((Join-Path $dessin 'docs\logo.svg'), $trait)
    [IO.File]::WriteAllText((Join-Path $dessin 'docs\symbole.svg'), $trait)
    [IO.File]::WriteAllText((Join-Path $dessin 'appli\tauri.conf.json'), '{ "productName": "Aria Essai" }')
    $phrase = "L'appli d'essai range tes notes, tes images et tes fichiers sur ton PC, sans rien envoyer ailleurs. "
    $casPromesse = @(
        @{ Nom = 'courte'; Longueur = 60; Corps = '30'; Coupee = $false },
        @{ Nom = 'de 118 caractères'; Longueur = 118; Corps = ''; Coupee = $false },
        @{ Nom = 'la plus longue permise'; Longueur = 200; Corps = ''; Coupee = $false },
        @{ Nom = 'démesurée'; Longueur = 600; Corps = ''; Coupee = $true }
    )
    foreach ($c in $casPromesse) {
        $promesse = ($phrase * 7).Substring(0, $c.Longueur).Trim()
        [IO.File]::WriteAllText((Join-Path $dessin 'docs\FICHE.md'), "| Promesse | $promesse |`n", (New-Object Text.UTF8Encoding $false))
        $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $outil -SansRendu | Out-String
        Verifier ($LASTEXITCODE -eq 0) "promesse $($c.Nom) : icone.ps1 se termine sans erreur"
        $svg = [xml][IO.File]::ReadAllText((Join-Path $dessin 'docs\apercu-github.svg'), [Text.Encoding]::UTF8)
        $lignes = @($svg.DocumentElement.ChildNodes | Where-Object { $_.LocalName -eq 'text' -and $_.GetAttribute('fill') -eq '#93a8c8' })
        $ecrit = @($lignes | ForEach-Object { $_.InnerText }) -join ' '
        if ($c.Coupee) {
            Verifier ($ecrit.EndsWith('…') -and $promesse.StartsWith($ecrit.TrimEnd('…'))) "promesse $($c.Nom) : coupée avec des points de suspension"
            Verifier ($sortie -match 'ne tient pas') "promesse $($c.Nom) : la coupure est dite"
        }
        else {
            Verifier ($ecrit -ceq $promesse) "promesse $($c.Nom) : écrite en entier"
        }
        if ($c.Corps) { Verifier (@($lignes | Where-Object { $_.GetAttribute('font-size') -ne $c.Corps }).Count -eq 0) "promesse $($c.Nom) : au corps $($c.Corps), comme avant" }
        $basses = @($lignes | Where-Object { [int]$_.GetAttribute('y') -gt 600 })
        Verifier ($lignes.Count -gt 0 -and $basses.Count -eq 0) "promesse $($c.Nom) : $($lignes.Count) ligne(s), toutes dans l'image"
    }

    Write-Host "`n14. icone.ps1 trouve un navigateur de rendu sans Edge"
    $arbreIcone = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'stacks\rust-tauri\tools\icone.ps1'), [ref]$null, [ref]$null)
    $recherche = $arbreIcone.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Find-Navigateur' }, $true)
    Verifier ($null -ne $recherche) 'icone.ps1 cherche son navigateur'
    if ($null -ne $recherche) {
        . ([scriptblock]::Create($recherche.Extent.Text))
        $programmes = @((Join-Path $dessin 'x86'), (Join-Path $dessin 'x64'), (Join-Path $dessin 'profil'))
        $poser = {
            param([string]$chemin)
            New-Item -ItemType Directory -Path (Split-Path -Parent $chemin) -Force | Out-Null
            [IO.File]::WriteAllText($chemin, 'faux')
        }
        Verifier ($null -eq (Find-Navigateur $programmes)) 'aucun navigateur connu : rien'
        # Un dossier d'Edge sans son exe, comme sur un PC où Edge a été retiré.
        New-Item -ItemType Directory -Path (Join-Path $programmes[0] 'Microsoft\Edge\Application') -Force | Out-Null
        $brave = Join-Path $programmes[2] 'BraveSoftware\Brave-Browser\Application\brave.exe'
        & $poser $brave
        Verifier ((Find-Navigateur $programmes) -eq $brave) 'sans Edge ni Chrome : Brave'
        $chrome = Join-Path $programmes[1] 'Google\Chrome\Application\chrome.exe'
        & $poser $chrome
        Verifier ((Find-Navigateur $programmes) -eq $chrome) 'sans Edge : Google Chrome, avant Brave'
        # Edge installé sous EdgeCore\<version> (#384) : la version la plus haute qui a son exe, avant Chrome.
        & $poser (Join-Path $programmes[0] 'Microsoft\EdgeCore\157.0.4341.60\msedge.exe')
        New-Item -ItemType Directory -Path (Join-Path $programmes[0] 'Microsoft\EdgeCore\160.0.1.1') -Force | Out-Null
        New-Item -ItemType Directory -Path (Join-Path $programmes[0] 'Microsoft\EdgeCore\Temp') -Force | Out-Null
        $edgeCore = Join-Path $programmes[0] 'Microsoft\EdgeCore\159.0.4402.72\msedge.exe'
        & $poser $edgeCore
        Verifier ((Find-Navigateur $programmes) -eq $edgeCore) 'Edge sous EdgeCore : la plus haute version qui a son exe, avant Chrome'
        $edge = Join-Path $programmes[1] 'Microsoft\Edge\Application\msedge.exe'
        & $poser $edge
        Verifier ((Find-Navigateur $programmes) -eq $edge) 'Edge présent : Edge, avant les autres'
        # Une variable de dossier absente (ProgramFiles(x86) en 32 bits) ne doit rien casser.
        Verifier ((Find-Navigateur (@('') + $programmes)) -eq $edge) 'un dossier de programmes vide est ignoré'
    }

    # La planche des petites tailles (#296) : placements, fenêtre jamais minuscule, découpage au pixel près.
    $fonctionsPlanche = @('Get-Placement', 'Get-Decoupe' | ForEach-Object {
            $nomPlanche = $_
            $arbreIcone.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $nomPlanche }, $true)
        } | Where-Object { $_ })
    Verifier ($fonctionsPlanche.Count -eq 2) 'icone.ps1 rend les petites tailles sur une planche'
    if ($fonctionsPlanche.Count -eq 2) {
        foreach ($f in $fonctionsPlanche) { . ([scriptblock]::Create($f.Extent.Text)) }
        $plan = Get-Placement @(16, 24, 32, 48, 64) 8 256
        Verifier ((@($plan.Places | ForEach-Object { $_.X }) -join ',') -ceq '0,24,56,96,152') 'planche : les côtés se suivent, à 8 pixels d''écart'
        Verifier ($plan.Largeur -eq 256 -and $plan.Hauteur -eq 256) 'planche : jamais moins de 256 pixels de côté, même pour de petites tailles'
        $large = Get-Placement @(200, 100) 8 64
        Verifier ($large.Largeur -eq 308 -and $large.Hauteur -eq 200) 'planche : plus grande que le minimum quand les côtés le demandent'
        Add-Type -AssemblyName System.Drawing
        $source = New-Object Drawing.Bitmap 40, 20, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $source.SetPixel(26, 3, [Drawing.Color]::FromArgb(255, 200, 10, 30))
        $source.SetPixel(24, 0, [Drawing.Color]::FromArgb(40, 0, 255, 0))
        $source.SetPixel(23, 0, [Drawing.Color]::FromArgb(255, 255, 255, 255))
        $flux = New-Object IO.MemoryStream
        $source.Save($flux, [Drawing.Imaging.ImageFormat]::Png)
        $source.Dispose()
        $morceau = Get-Decoupe $flux.ToArray() 24 0 8 8
        $lu = New-Object Drawing.Bitmap (New-Object IO.MemoryStream (, $morceau))
        Verifier ($lu.Width -eq 8 -and $lu.Height -eq 8) 'découpe : le morceau a la taille demandée'
        Verifier ($lu.GetPixel(2, 3).ToArgb() -eq [Drawing.Color]::FromArgb(255, 200, 10, 30).ToArgb()) 'découpe : un pixel opaque est recopié tel quel, à sa place'
        Verifier ($lu.GetPixel(0, 0).A -eq 40 -and $lu.GetPixel(0, 0).G -eq 255) 'découpe : la transparence partielle est gardée'
        Verifier ($lu.GetPixel(7, 7).A -eq 0) 'découpe : le reste est transparent, rien de la colonne voisine n''y entre'
        $lu.Dispose()
    }

    Write-Host "`n15. proteger-depot.ps1 propose le droit d'Actions à ouvrir des PR"
    $arbreProtection = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\proteger-depot.ps1'), [ref]$null, [ref]$null)
    $fonctionPr = $arbreProtection.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Corps-OuverturePr' }, $true)
    Verifier ($null -ne $fonctionPr) 'proteger-depot.ps1 prévoit le corps du réglage'
    if ($null -ne $fonctionPr) {
        . ([scriptblock]::Create($fonctionPr.Extent.Text))
        $lu = { param([string]$defaut, [bool]$peut) [pscustomobject]@{ default_workflow_permissions = $defaut; can_approve_pull_request_reviews = $peut } }
        # Coupé : le corps rend le droit, et garde l'autre réglage tel qu'il était lu.
        $corps = Corps-OuverturePr (& $lu 'read' $false)
        Verifier ($null -ne $corps -and $corps.can_approve_pull_request_reviews -eq $true -and $corps.default_workflow_permissions -eq 'read') 'coupé : le droit est rendu, les droits par défaut restent en lecture'
        $corps = Corps-OuverturePr (& $lu 'write' $false)
        Verifier ($null -ne $corps -and $corps.default_workflow_permissions -eq 'write') 'coupé : des droits par défaut en écriture ne sont pas changés'
        # Déjà autorisé, ou réglage illisible : rien n'est envoyé.
        Verifier ($null -eq (Corps-OuverturePr (& $lu 'read' $true))) 'déjà autorisé : rien à envoyer'
        Verifier ($null -eq (Corps-OuverturePr $null)) 'réglage absent (404) : rien à envoyer'
        Verifier ($null -eq (Corps-OuverturePr $true)) 'réponse vide : rien à envoyer'
        Verifier ($null -eq (Corps-OuverturePr ([pscustomobject]@{ autre = 1 }))) 'réglage sans le champ : rien à envoyer'
    }
    # -Oui : le plan s'applique sans question, sauf l'étape qui élargit un droit (Actions qui ouvre des PR).
    $parametresProtection = @($arbreProtection.ParamBlock.Parameters | ForEach-Object { $_.Name.VariablePath.UserPath })
    Verifier ($parametresProtection -contains 'Oui') 'proteger-depot.ps1 a un switch -Oui'
    $fonctionPlan = $arbreProtection.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Selectionner-Plan' }, $true)
    Verifier ($null -ne $fonctionPlan) 'proteger-depot.ps1 choisit les étapes à appliquer'
    if ($null -ne $fonctionPlan) {
        . ([scriptblock]::Create($fonctionPlan.Extent.Text))
        $etapesEssai = @(
            [pscustomobject]@{ Titre = 'ruleset'; Elargit = $false },
            [pscustomobject]@{ Titre = 'ouverture de PR'; Elargit = $true },
            [pscustomobject]@{ Titre = 'labels'; Elargit = $false }
        )
        $choisies = @(Selectionner-Plan $etapesEssai $false)
        Verifier ($choisies.Count -eq 3) 'après la question : toutes les étapes du plan'
        $choisies = @(Selectionner-Plan $etapesEssai $true)
        Verifier (((@($choisies | ForEach-Object { $_.Titre })) -join ',') -ceq 'ruleset,labels') '-Oui : tout sauf ce qui élargit un droit, dans l''ordre du plan'
        Verifier (@(Selectionner-Plan @($etapesEssai[1]) $true).Count -eq 0) '-Oui : un plan qui ne fait qu''élargir un droit ne s''applique pas'
    }
    $texteProtection = [IO.File]::ReadAllText((Join-Path $racine 'tools\proteger-depot.ps1'), [Text.Encoding]::UTF8)
    Verifier ($texteProtection -match '\$corpsPr \$true') 'l''étape « Actions peut ouvrir des PR » est marquée comme élargissant un droit'

    Write-Host "`n16. monter-socle.ps1 monte toutes les crates du workspace qui prennent le socle"
    $scriptMonter = Join-Path $racine 'tools\monter-socle.ps1'
    Verifier (Test-Path -LiteralPath $scriptMonter) 'tools\monter-socle.ps1 existe'
    if (Test-Path -LiteralPath $scriptMonter) {
      & {
        # Chargé dans une portée fille : ni fonctions ni paramètres du script ne restent dans le tester.
        . $scriptMonter
        $depotMonter = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-monter-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
        $copies.Add($depotMonter)
        $ecrire = {
            param([string]$relatif, [string]$texte)
            $cible = Join-Path $depotMonter $relatif
            $null = New-Item -ItemType Directory -Path (Split-Path -Parent $cible) -Force
            [IO.File]::WriteAllText($cible, $texte, (New-Object Text.UTF8Encoding $false))
        }
        $lire = { param([string]$relatif) [IO.File]::ReadAllText((Join-Path $depotMonter $relatif), [Text.Encoding]::UTF8) }
        $socleDeux = 'aria-coeur = { git = "https://github.com/ZedjeK/Aria-Modele", tag = "v2.15.0", features = ["fenetre"] }'
        $socleMoteur = "aria-coeur = {`r`n    git = `"https://github.com/ZedjeK/Aria-Modele`",`r`n    tag = `"v2.15.0`",`r`n    features = [`"moteur`"],`r`n}"
        # Une autre dépendance git au même numéro de tag ne doit pas bouger.
        $autre = 'autre = { git = "https://example.invalid/autre", tag = "v2.15.0" }'
        $manifesteAppli = "[dependencies]`r`n$socleDeux`r`n$autre`r`n"
        $manifesteCoeur = "[dependencies]`r`n$socleMoteur`r`n"
        $manifesteSans = "[dependencies]`r`nserde = `"1`"`r`n"
        & $ecrire 'appli/Cargo.toml' $manifesteAppli
        & $ecrire 'coeur/Cargo.toml' $manifesteCoeur
        & $ecrire 'outil/Cargo.toml' $manifesteSans
        $chemins = @('appli/Cargo.toml', 'coeur/Cargo.toml', 'outil/Cargo.toml')

        $socles = @(Lire-Socle $depotMonter $chemins)
        Verifier ($socles.Count -eq 2) "deux manifestes prennent le socle, le troisième est ignoré (trouvés : $($socles.Count))"
        Verifier (@($socles | Where-Object { $_.Version -ne '2.15.0' }).Count -eq 0) 'ils sont lus à la même version, forme sur une ligne et forme sur plusieurs lignes'

        # Deux versions du socle dans un même dépôt : la montée s'arrête avant d'écrire quoi que ce soit.
        & $ecrire 'coeur/Cargo.toml' $manifesteCoeur.Replace('v2.15.0', 'v2.14.0')
        $message = ''
        try { $null = Lire-Socle $depotMonter $chemins } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'deux versions' -and $message -match 'coeur/Cargo.toml' -and $message -match 'appli/Cargo.toml') "deux versions différentes : refus qui nomme les deux manifestes ($message)"
        & $ecrire 'coeur/Cargo.toml' $manifesteCoeur

        $message = ''
        try { $null = Lire-Socle $depotMonter @('outil/Cargo.toml') } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'aria-coeur') 'aucun manifeste ne prend le socle par un tag : refus'

        $montes = @(Monter-Socle $depotMonter $socles '2.16.4')
        Verifier ($montes.Count -eq 2) 'la montée écrit les deux manifestes'
        $apres = & $lire 'appli/Cargo.toml'
        Verifier ($apres -ceq $manifesteAppli.Replace('tag = "v2.15.0", features', 'tag = "v2.16.4", features')) 'appli : seul le tag du socle change, l''autre dépendance et les fins de ligne restent'
        Verifier ((& $lire 'coeur/Cargo.toml') -ceq $manifesteCoeur.Replace('v2.15.0', 'v2.16.4')) 'coeur : le tag sur plusieurs lignes change, les fins de ligne restent'
        Verifier ((& $lire 'outil/Cargo.toml') -ceq $manifesteSans) 'le manifeste sans socle n''est pas touché'
        Verifier (@(Lire-Socle $depotMonter $chemins | Where-Object { $_.Version -ne '2.16.4' }).Count -eq 0) 'relus après la montée, tous sont à la nouvelle version'

        $message = ''
        try { $null = Monter-Socle $depotMonter $socles 'dernière' } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'X\.Y\.Z') 'un numéro de version qui n''en est pas un est refusé'

        # Version de Node : le .node-version de l'appli n'est jamais touché ; sans lui, un .node-version est posé d'après
        # la CI de l'appli (setup-node le lit), et sans CI lisible rien n'est posé.
        Verifier ((Poser-VersionNode $depotMonter) -ceq 'runner' -and -not (Test-Path -LiteralPath (Join-Path $depotMonter '.node-version'))) 'sans .node-version ni tests.yml : le Node du runner, rien n''est posé'
        & $ecrire '.github/workflows/tests.yml' "steps:`n  - uses: actions/setup-node@abc # v1`n    with:`n      node-version: `"lts/*`"`n"
        Verifier ((Poser-VersionNode $depotMonter) -ceq 'runner') 'une version qui n''est pas un numéro n''est pas reprise'
        & $ecrire '.github/workflows/tests.yml' "steps:`n  - uses: actions/setup-node@abc # v1`n    with:`n      node-version: `"24`"`n"
        Verifier ((Poser-VersionNode $depotMonter) -ceq 'tests.yml' -and (& $lire '.node-version') -ceq "24`n") 'sans .node-version : celui de tests.yml est posé'
        & $ecrire '.node-version' "v22.4.1`r`n"
        Verifier ((Poser-VersionNode $depotMonter) -ceq '.node-version' -and (& $lire '.node-version') -ceq "v22.4.1`r`n") 'un .node-version existant n''est pas touché'
        Remove-Item -LiteralPath (Join-Path $depotMonter '.node-version')

        # De bout en bout, comme le workflow : la liste vient de git, le script rend la version lue.
        $ErrorActionPreference = 'Continue'
        git -C $depotMonter init --quiet 2>&1 | Out-Null
        git -C $depotMonter add -A 2>&1 | Out-Null
        $ErrorActionPreference = 'Stop'
        $lue = @(& $scriptMonter -Action Lire -Depot $depotMonter)
        Verifier ($lue.Count -eq 1 -and $lue[0] -ceq '2.16.4') "Lire : une seule ligne, la version commune des deux manifestes ($($lue -join ' | '))"
        $ecrits = @(& $scriptMonter -Action Monter -Depot $depotMonter -Vers '2.17.0')
        Verifier ($ecrits.Count -eq 2 -and (& $lire 'coeur/Cargo.toml').Contains('v2.17.0') -and (& $lire 'appli/Cargo.toml').Contains('v2.17.0')) 'Monter : les deux manifestes passent à la nouvelle version'
        Verifier ((@(& $scriptMonter -Action Node -Depot $depotMonter) -join '') -ceq 'tests.yml') 'Node : dit d''où vient la version'

        # Fichiers du socle commun : la liste de tools/socle.txt est lue sans commentaire, et un chemin dangereux est refusé.
        $liste = @(Lire-ListeSocle "# Le socle commun`r`n`r`ndocs/CONTRAT.md`r`n  tools/socle.txt  `n")
        Verifier (($liste -join ',') -ceq 'docs/CONTRAT.md,tools/socle.txt') 'liste du socle : commentaires et lignes vides ignorés, espaces retirés'
        foreach ($mauvais in @('../dehors.txt', '/racine.txt', 'docs\CONTRAT.md', 'docs//double.md', 'docs/./ici.md', '.git/config', '.GIT/hooks/pre-commit', '.github/workflows/tests.yml', ':(glob)*', 'C:/x.txt')) {
            $message = ''
            try { $null = Lire-ListeSocle "docs/CONTRAT.md`n$mauvais" } catch { $message = $_.Exception.Message }
            Verifier ($message -match 'refusé') "liste du socle : « $mauvais » est refusé"
        }
        $message = ''
        try { $null = Lire-ListeSocle "# rien`n" } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'aucun fichier') 'liste du socle vide : refus'

        # De bout en bout, avec deux dépôts locaux : un modèle au tag v9.1.0 et une appli en retard.
        $git = {
            param([string]$dossier)
            $ErrorActionPreference = 'Continue'
            $sortieGit = @(& git -C $dossier -c user.name=essai -c user.email=essai@example.invalid -c commit.gpgsign=false -c tag.gpgsign=false @args 2>&1)
            if ($LASTEXITCODE -ne 0) { throw "git $($args -join ' ') : $($sortieGit -join ' ')" }
        }
        $modeleEssai = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-socle-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
        $appliEssai = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-appli-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
        $copies.Add($modeleEssai)
        $copies.Add($appliEssai)
        $poser = {
            param([string]$dossier, [string]$relatif, [string]$texte)
            $cible = Join-Path $dossier $relatif
            $null = New-Item -ItemType Directory -Path (Split-Path -Parent $cible) -Force
            [IO.File]::WriteAllText($cible, $texte, (New-Object Text.UTF8Encoding $false))
        }
        $null = New-Item -ItemType Directory -Path $modeleEssai, $appliEssai -Force
        & $git $modeleEssai init --quiet
        # Sans .gitattributes ici : git ne doit pas changer les fins de ligne, quel que soit le réglage du poste.
        & $git $modeleEssai config core.autocrlf false
        & $poser $modeleEssai 'tools/socle.txt' "# Le socle commun, accentué`ndocs/CONTRAT.md`ndocs/decisions/0099-neuve.md`ntools/socle.txt`n"
        & $poser $modeleEssai 'docs/CONTRAT.md' "Contrat v9.1.0, déjà à jour`n"
        & $poser $modeleEssai 'docs/decisions/0099-neuve.md' "Une décision neuve`n"
        & $poser $modeleEssai 'docs/propre-au-modele.md' "Hors du socle`n"
        & $git $modeleEssai add -A
        & $git $modeleEssai commit --quiet -m 'Modèle v9.1.0'
        & $git $modeleEssai tag -a v9.1.0 -m 'v9.1.0'
        & $git $appliEssai init --quiet
        & $git $appliEssai config core.autocrlf false
        & $poser $appliEssai 'tools/socle.txt' "docs/CONTRAT.md`ntools/socle.txt`n"
        & $poser $appliEssai 'docs/CONTRAT.md' "Contrat v9.1.0, déjà à jour`n"
        & $poser $appliEssai 'docs/ancienne.md' "Que la liste ne nomme plus`n"
        & $git $appliEssai add -A
        & $git $appliEssai commit --quiet -m 'Appli'

        $vus = @(& $scriptMonter -Action Fichiers -Depot $appliEssai -Vers '9.1.0' -Source $modeleEssai -Montrer)
        Verifier ((@($vus | Sort-Object) -join ',') -ceq 'docs/decisions/0099-neuve.md,tools/socle.txt') "Fichiers -Montrer : le fichier neuf et la liste changent, le contrat déjà à jour non ($($vus -join ', '))"
        Verifier (-not (Test-Path -LiteralPath (Join-Path $appliEssai 'docs/decisions/0099-neuve.md'))) 'Fichiers -Montrer : rien n''est posé'
        $lireAppli = { param([string]$relatif) [IO.File]::ReadAllText((Join-Path $appliEssai $relatif), [Text.Encoding]::UTF8) }

        # Une retouche que git n'a pas encore serait écrasée sans copie : la reprise s'arrête avant de rien poser.
        & $poser $appliEssai 'docs/CONTRAT.md' "Contrat retouché, pas encore commité`n"
        & $poser $appliEssai 'docs/decisions/0099-neuve.md' "Un brouillon que git ne suit pas`n"
        $message = ''
        try { $null = & $scriptMonter -Action Fichiers -Depot $appliEssai -Vers '9.1.0' -Source $modeleEssai } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'docs/CONTRAT\.md' -and $message -match '0099-neuve\.md' -and $message -notmatch 'socle\.txt') "Fichiers : des retouches non commitées arrêtent la reprise, qui les nomme ($message)"
        Verifier ((& $lireAppli 'docs/CONTRAT.md') -ceq "Contrat retouché, pas encore commité`n") 'Fichiers : la retouche d''un fichier suivi est intacte'
        Verifier ((& $lireAppli 'docs/decisions/0099-neuve.md') -ceq "Un brouillon que git ne suit pas`n") 'Fichiers : le brouillon que git ne suit pas est intact'
        Verifier (-not (& $lireAppli 'tools/socle.txt').Contains('0099-neuve.md')) 'Fichiers : arrêtée, la reprise n''a posé aucun autre fichier'
        $avertis = $null
        $vus = @(& $scriptMonter -Action Fichiers -Depot $appliEssai -Vers '9.1.0' -Source $modeleEssai -Montrer -WarningVariable avertis -WarningAction SilentlyContinue)
        Verifier ($vus.Count -eq 2 -and "$avertis" -match 'docs/CONTRAT\.md') 'Fichiers -Montrer : la liste reste la même, un avertissement nomme les retouches'
        & $git $appliEssai checkout --quiet -- docs/CONTRAT.md
        Remove-Item -LiteralPath (Join-Path $appliEssai 'docs/decisions/0099-neuve.md')

        $repris = @(& $scriptMonter -Action Fichiers -Depot $appliEssai -Vers '9.1.0' -Source $modeleEssai)
        Verifier ($repris.Count -eq 2) "Fichiers : deux chemins repris ($($repris -join ', '))"
        $encore = @(& $scriptMonter -Action Fichiers -Depot $appliEssai -Vers '9.1.0' -Source $modeleEssai)
        Verifier ($encore.Count -eq 2) 'Fichiers : rejouée avant le commit, la reprise passe, le contenu est déjà celui du tag'
        Verifier ((& $lireAppli 'docs/decisions/0099-neuve.md') -ceq "Une décision neuve`n") 'Fichiers : le fichier neuf est posé tel quel'
        Verifier ((& $lireAppli 'tools/socle.txt').Contains('0099-neuve.md')) 'Fichiers : la liste du socle est reprise elle aussi'
        Verifier (Test-Path -LiteralPath (Join-Path $appliEssai 'docs/ancienne.md')) 'Fichiers : un fichier que la liste ne nomme plus reste'
        Verifier (-not (Test-Path -LiteralPath (Join-Path $appliEssai 'docs/propre-au-modele.md'))) 'Fichiers : un fichier du modèle hors de la liste n''est pas posé'
        $ErrorActionPreference = 'Continue'
        $indexes = @(git -C $appliEssai -c core.quotepath=false diff --cached --name-only 2>$null)
        $partiel = "$(git -C $appliEssai rev-parse --is-shallow-repository 2>$null)".Trim()
        $ErrorActionPreference = 'Stop'
        Verifier ($partiel -ceq 'false') 'Fichiers : le clone de l''appli garde son historique entier, git ne le tient pas pour partiel'
        Verifier ((@($indexes | Sort-Object) -join ',') -ceq 'docs/decisions/0099-neuve.md,tools/socle.txt') 'Fichiers : les fichiers repris sont dans l''index, prêts pour le commit de la montée'

        # Un tag dont la liste nomme un fichier absent : refus, rien n'est posé. Une version absente : refus.
        & $poser $modeleEssai 'tools/socle.txt' "docs/CONTRAT.md`ndocs/introuvable.md`ntools/socle.txt`n"
        & $git $modeleEssai commit --quiet -am 'Modèle v9.2.0'
        & $git $modeleEssai tag -a v9.2.0 -m 'v9.2.0'
        $message = ''
        try { $null = Reprendre-FichiersSocle $appliEssai $modeleEssai '9.2.0' $false } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'introuvable\.md') "liste qui nomme un fichier absent du tag : refus qui le nomme ($message)"
        # Un lien symbolique nommé par la liste : refus, il pourrait viser hors du dépôt de l'appli.
        & $poser $modeleEssai 'tools/socle.txt' "docs/CONTRAT.md`ndocs/lien.md`ntools/socle.txt`n"
        $ErrorActionPreference = 'Continue'
        $cible = "$('../../dehors.txt' | git -C $modeleEssai hash-object -w --stdin 2>$null)".Trim()
        $ErrorActionPreference = 'Stop'
        & $git $modeleEssai update-index --add --cacheinfo "120000,$cible,docs/lien.md"
        & $git $modeleEssai add tools/socle.txt
        & $git $modeleEssai commit --quiet -m 'Modèle v9.3.0'
        & $git $modeleEssai tag -a v9.3.0 -m 'v9.3.0'
        $message = ''
        try { $null = Reprendre-FichiersSocle $appliEssai $modeleEssai '9.3.0' $false } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'autre chose qu''un fichier' -and $message -match 'lien\.md') "lien symbolique dans la liste : refus ($message)"
        Verifier (-not (Test-Path -LiteralPath (Join-Path $appliEssai 'docs/lien.md'))) 'lien symbolique : rien n''est posé'
        $message = ''
        try { $null = Reprendre-FichiersSocle $appliEssai $modeleEssai '9.9.9' $false } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'v9\.9\.9') 'tag absent du modèle : refus'
        $message = ''
        try { $null = Reprendre-FichiersSocle $appliEssai $modeleEssai 'main' $false } catch { $message = $_.Exception.Message }
        Verifier ($message -match 'X\.Y\.Z') 'Fichiers : une version qui n''en est pas une est refusée, avant tout accès au modèle'
      }
    }

    # Le workflow de montée : ce qui lance cargo, npm et les scripts du dépôt ne peut rien écrire, et ce qui écrit n'en
    # lance aucun.
    $montee = (Texte $racine '.github\workflows\monter-socle.yml').Replace("`r`n", "`n")
    $preparer = [regex]::Match($montee, '(?s)\n  preparer:\n.*?(?=\n  proposer:\n)').Value
    $proposer = [regex]::Match($montee, '(?s)\n  proposer:\n.*\z').Value
    Verifier ($preparer -and $preparer -notmatch '(?m)^\s+[a-z-]+: write\b') 'monter-socle.yml : le job qui prépare la montée n''a aucun droit d''écriture'
    Verifier ($proposer -and $proposer -notmatch '(?m)^\s*(run: )?(\./tools/|cargo |npm |rustup )') 'monter-socle.yml : le job qui pousse ne lance ni cargo, ni npm, ni script du dépôt'
    Verifier ($preparer -match 'run: \./tools/licences-rust\.ps1') 'monter-socle.yml : la montée régénère la liste des crates'
    $stackLicences = Texte $racine 'stacks\rust-tauri\tools\licences-rust.ps1'
    $aboutVoulu = [regex]::Match($stackLicences, "versionAttendue = '([\d.]+)'").Groups[1].Value
    Verifier ($aboutVoulu -and $preparer.Contains("tool: cargo-about@$aboutVoulu`n")) "monter-socle.yml : cargo-about est à la version que demande licences-rust.ps1 ($aboutVoulu)"

    Write-Host "`n17. debloquer-montees.ps1 reconnaît une PR de montée retenue par les runs du bot"
    $scriptDebloquer = Join-Path $racine 'tools\debloquer-montees.ps1'
    $arbreDebloquer = [Management.Automation.Language.Parser]::ParseFile($scriptDebloquer, [ref]$null, [ref]$null)
    $fonctionMontee = $arbreDebloquer.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Juger-Montee' }, $true)
    Verifier ($null -ne $fonctionMontee) 'debloquer-montees.ps1 a une fonction Juger-Montee'
    if ($null -ne $fonctionMontee) {
        $bot = 'github-actions[bot]'
        . ([scriptblock]::Create($fonctionMontee.Extent.Text))
        # Un run tel que le rend l'API actions/runs.
        function Nouveau-Run([string]$nom, [string]$evenement, [string]$par, [string]$etat, [string]$conclusion, [long]$id) {
            [pscustomobject]@{ name = $nom; event = $evenement; status = $etat; conclusion = $conclusion; id = $id
                triggering_actor = [pscustomobject]@{ login = $par } }
        }
        # Le cas d'Aria-Vault#76 : runs de PR du bot en action_required, runs du workflow verts.
        $vault = @(
            (Nouveau-Run 'Tests' 'pull_request' $bot 'completed' 'action_required' 1),
            (Nouveau-Run 'CodeQL' 'pull_request' $bot 'completed' 'action_required' 2),
            (Nouveau-Run 'Tests' 'workflow_dispatch' $bot 'completed' 'success' 3),
            (Nouveau-Run 'CodeQL' 'workflow_dispatch' $bot 'completed' 'success' 4))
        Verifier ((Juger-Montee $vault).Etat -ceq 'bloquée') 'runs de PR du bot en action_required : bloquée'
        $jdr = @((Nouveau-Run 'Tests' 'pull_request' $bot 'completed' 'failure' 1))
        Verifier ((Juger-Montee $jdr).Etat -ceq 'bloquée') 'run de PR du bot en failure sans job : bloquée'
        $relancee = @($vault) + @((Nouveau-Run 'Tests' 'pull_request' 'ZedjeK' 'completed' 'success' 9))
        Verifier ((Juger-Montee $relancee).Etat -ceq 'libre') 'relancée ensuite par un utilisateur : libre'
        $enCours = @((Nouveau-Run 'Tests' 'pull_request' 'ZedjeK' 'in_progress' '' 5))
        Verifier ((Juger-Montee $enCours).Etat -ceq 'en cours') 'checks de PR qui tournent : en cours'
        Verifier ((Juger-Montee @()).Etat -ceq 'libre') 'aucun run : libre, rien à relancer'
        $texteDebloquer = [IO.File]::ReadAllText($scriptDebloquer)
        Verifier ($texteDebloquer.Contains("Lancer-Gh @('pr', 'close'") -and -not $texteDebloquer.Contains("'merge'")) 'le script ferme et rouvre, sans jamais fusionner'
    }

    Write-Host "`n18. publier.ps1 -AttendreChecks juge les checks du commit du tag"
    $fonctionChecks = $arbre.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Juger-ChecksDuTag' }, $true)
    Verifier ($null -ne $fonctionChecks) 'publier.ps1 a une fonction Juger-ChecksDuTag'
    if ($null -ne $fonctionChecks) {
        . ([scriptblock]::Create($fonctionChecks.Extent.Text))
        # Un check tel que le rend l'API check-runs.
        function Nouveau-Check([string]$nom, [string]$etat, [string]$conclusion, [long]$id) {
            [pscustomobject]@{ name = $nom; status = $etat; conclusion = $conclusion; id = $id }
        }
        $tousVerts = @(
            (Nouveau-Check 'tests' 'completed' 'success' 1),
            (Nouveau-Check 'squelettes' 'completed' 'success' 2),
            (Nouveau-Check 'analyse (rust, none)' 'completed' 'success' 3),
            (Nouveau-Check 'analyse (actions, none)' 'completed' 'success' 4),
            (Nouveau-Check 'CodeQL' 'completed' 'neutral' 5))
        $j = Juger-ChecksDuTag $tousVerts $true $true
        Verifier ($j.Fini -and $j.Echecs.Count -eq 0 -and $j.Retenus.Count -eq 4) 'tout vert : fini, sans échec, « tests » mis à part'
        $j = Juger-ChecksDuTag @($tousVerts | Where-Object { $_.name -ne 'squelettes' }) $true $true
        Verifier (-not $j.Fini -and ($j.Manquants -join ',') -ceq 'squelettes') 'squelettes absent : pas fini, et nommé'
        $j = Juger-ChecksDuTag @($tousVerts | Where-Object { $_.name -notlike 'analyse*' }) $true $true
        Verifier (-not $j.Fini -and ($j.Manquants -join ',') -ceq 'analyse CodeQL') 'aucune analyse CodeQL : pas fini'
        $j = Juger-ChecksDuTag (@($tousVerts) + @(Nouveau-Check 'squelettes' 'in_progress' '' 9)) $true $true
        Verifier (-not $j.Fini -and $j.Echecs.Count -eq 0) 'squelettes relancé et en cours : on attend le plus récent'
        $j = Juger-ChecksDuTag (@($tousVerts) + @(Nouveau-Check 'analyse (rust, none)' 'completed' 'failure' 9)) $true $true
        Verifier ($j.Echecs.Count -eq 1 -and $j.Echecs[0] -like 'analyse (rust, none)*failure') 'une analyse en échec est un échec'
        $j = Juger-ChecksDuTag (@($tousVerts) + @(Nouveau-Check 'CodeQL' 'completed' 'failure' 9)) $true $true
        Verifier ($j.Echecs.Count -eq 1) 'des alertes CodeQL bloquantes sont un échec'
        $j = Juger-ChecksDuTag (@($tousVerts) + @(Nouveau-Check 'squelettes' 'completed' 'neutral' 9)) $true $true
        Verifier ($j.Echecs.Count -eq 1) 'squelettes « neutral » n''est pas une réussite'
        $j = Juger-ChecksDuTag @(Nouveau-Check 'tests' 'completed' 'success' 1) $false $false
        Verifier ($j.Fini -and $j.Retenus.Count -eq 0) 'sans squelettes.yml ni codeql.yml : rien à attendre'
        $texte = [IO.File]::ReadAllText($publier)
        Verifier ($texte.Contains('if ($AttendreChecks) { Attendre-ChecksDuTag')) 'la publication attend les checks avant tout téléchargement'
    }

    Write-Host "`n19. nettoyer.ps1 ne supprime que ce qui se reconstruit"
    # Un faux dépôt dans un dossier jetable : tout ce que le script doit supprimer, et tout ce qu'il doit garder.
    $jetable = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-nettoyer-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($jetable)
    $depot = Join-Path $jetable 'Aria-Essai'
    $creer = {
        param([string]$relatif, [string]$texte = 'x')
        $chemin = Join-Path $depot $relatif
        New-Item -ItemType Directory -Path (Split-Path -Parent $chemin) -Force | Out-Null
        [IO.File]::WriteAllText($chemin, $texte)
    }
    & $creer '.git\HEAD' 'ref: refs/heads/main'
    & $creer 'target\CACHEDIR.TAG' 'Signature: 8a477f597d28d172789f06886806bc55'
    & $creer 'target\release\gros.bin' ('x' * 4096)
    & $creer 'socle\coeur\target\CACHEDIR.TAG'
    & $creer '.work\sortie\Aria-Essai.exe'
    & $creer 'interface\dist\index.html'
    & $creer '.work\protection-avant-2026-12-10T08-00-00.json' '{}'
    & $creer 'autre\target\a-garder.txt'
    & $creer 'interface\node_modules\paquet\target\CACHEDIR.TAG'
    & $creer 'src\main.rs' 'fn main() {}'
    New-Item -ItemType Directory -Path (Join-Path $depot 'tools') -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $racine 'tools\nettoyer.ps1') -Destination (Join-Path $depot 'tools')
    # Une jonction à la place de .work\release, vers un dossier hors du dépôt : ni suivie ni supprimée.
    $dehors = Join-Path $jetable 'dehors'
    New-Item -ItemType Directory -Path $dehors -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $dehors 'precieux.txt'), 'à garder')
    $null = & cmd.exe /c mklink /J (Join-Path $depot '.work\release') $dehors 2>&1
    $nettoyer = Join-Path $depot 'tools\nettoyer.ps1'
    $sortie = & $hote -NoProfile -ExecutionPolicy Bypass -File $nettoyer -Montrer 2>&1 | Out-String
    Verifier ($LASTEXITCODE -eq 0 -and (Test-Path (Join-Path $depot 'target\release\gros.bin'))) "l'essai à blanc ne supprime rien"
    Verifier ($sortie -match 'Place gagnée') "l'essai à blanc dit la place gagnée"
    & $hote -NoProfile -ExecutionPolicy Bypass -File $nettoyer -SansDemander | Out-Host
    Verifier ($LASTEXITCODE -eq 0) "nettoyer.ps1 se termine sans erreur"
    foreach ($parti in 'target', 'socle\coeur\target', '.work\sortie', 'interface\dist') {
        Verifier (-not (Test-Path -LiteralPath (Join-Path $depot $parti))) "$parti est supprimé"
    }
    foreach ($reste in '.work\protection-avant-2026-12-10T08-00-00.json', 'autre\target\a-garder.txt', 'interface\node_modules\paquet\target\CACHEDIR.TAG', 'src\main.rs', '.git\HEAD') {
        Verifier (Test-Path -LiteralPath (Join-Path $depot $reste)) "$reste est gardé"
    }
    Verifier (Test-Path -LiteralPath (Join-Path $dehors 'precieux.txt')) "une jonction n'est ni suivie ni vidée"
    # -Dossier : chaque dépôt Aria-* du dossier.
    & $creer 'target\CACHEDIR.TAG'
    & $hote -NoProfile -ExecutionPolicy Bypass -File $nettoyer -Dossier $jetable -SansDemander | Out-Host
    Verifier (-not (Test-Path -LiteralPath (Join-Path $depot 'target'))) "-Dossier nettoie les dépôts Aria-* du dossier"
    # La jonction se retire avant le ménage du dossier jetable, pour que rien ne la suive.
    $jonction = Join-Path $depot '.work\release'
    if (Test-Path -LiteralPath $jonction) { [IO.Directory]::Delete($jonction) }

    # Les arbres de travail finis (-ArbresDeTravail) : un dépôt jetable et un arbre par cas. gh et la question sont
    # remplacés ; aucun arbre de ce dépôt n'est touché.
    $jetable = Join-Path ([IO.Path]::GetTempPath()) ('aria-modele-essai-arbres-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    $copies.Add($jetable)
    $depot = Join-Path $jetable 'Aria-Essai'
    $nettoyer = Join-Path $depot 'tools\nettoyer.ps1'
    & $creer '.gitignore' "target/`nnode_modules/`n.work/`n*.local`n"
    & $creer 'suivi.txt'
    & $creer 'tools\nettoyer.ps1'
    Copy-Item -LiteralPath (Join-Path $racine 'tools\nettoyer.ps1') -Destination $nettoyer -Force
    git init --quiet -b main $depot
    foreach ($reglage in 'user.name=essai', 'user.email=essai@example.invalid', 'commit.gpgsign=false', 'core.autocrlf=false') {
        $cle, $valeur = $reglage -split '='
        git -C $depot config $cle $valeur
    }
    git -C $depot add -A
    git -C $depot commit --quiet -m essai
    # Ce qu'un clone sait d'origin : la branche par défaut, et où elle en est.
    git -C $depot update-ref refs/remotes/origin/main HEAD
    git -C $depot symbolic-ref refs/remotes/origin/HEAD refs/remotes/origin/main

    $faux = @{ Pr = @{}; Muet = $false; Appels = 0; Pauses = @(); Reponse = 'n'; Questions = 0; Pendant = {} }
    Set-Item -Path function:Read-Host -Value { $faux.Questions++; $null = & $faux.Pendant; return $faux.Reponse }
    Set-Item -Path function:Start-Sleep -Value { param([int]$Seconds) $faux.Pauses += $Seconds }
    # Le faux gh ne connaît que les PR fusionnées, par le nom de leur branche.
    Set-Item -Path function:gh -Value {
        $faux.Appels++
        if ($faux.Muet) {
            Write-Error 'error connecting to api.github.com'
            $global:LASTEXITCODE = 1
            return
        }
        $global:LASTEXITCODE = 0
        $branche = $args[[Array]::IndexOf($args, '--head') + 1]
        if ($faux.Pr.ContainsKey($branche)) { $faux.Pr[$branche] }
    }
    # Git écrit ses chemins en UTF-8. Le réglage ne vaut que pour cette lecture : le script essayé doit s'en charger seul.
    function Lire-Git([string]$ou, [string[]]$arguments) {
        $encodage = [Console]::OutputEncoding
        [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
        try { git -C $ou @arguments }
        finally { [Console]::OutputEncoding = $encodage }
    }
    function Poser-Fichier([string]$arbreEssai, [string]$relatif, [string]$texte = 'x') {
        $chemin = Join-Path $arbreEssai $relatif
        New-Item -ItemType Directory -Path (Split-Path -Parent $chemin) -Force | Out-Null
        [IO.File]::WriteAllText($chemin, $texte)
    }
    # Un arbre sur sa branche, avec un commit que porte une PR fusionnée en squash : l'ascendance n'en dit rien.
    function Nouvel-ArbreFusionne([string]$nom, [string]$chemin = (Join-Path $jetable $nom)) {
        $branche = 'feat/' + ($nom -replace ' ', '-')
        git -C $depot worktree add --quiet -b $branche $chemin
        Poser-Fichier $chemin 'travail.txt' $nom
        git -C $chemin add travail.txt
        git -C $chemin commit --quiet -m essai
        $faux.Pr[$branche] = '{"number":7,"headRefOid":"' + (git -C $chemin rev-parse HEAD) + '","baseRefName":"main"}'
        return $chemin
    }
    # Dix jours sans servir : la date de ses fichiers, et de ceux que git tient pour lui.
    function Vieillir-Arbre([string]$chemin) {
        foreach ($dossier in $chemin, (Lire-Git $chemin @('rev-parse', '--absolute-git-dir'))) {
            foreach ($f in @(Get-ChildItem -LiteralPath $dossier -Recurse -File -Force)) { $f.LastWriteTimeUtc = [DateTime]::UtcNow.AddDays(-10) }
        }
    }
    # Joue le script dans ce processus, où les faux prennent la place de gh et de la question.
    function Jouer-Nettoyer([hashtable]$options) {
        return (@(& $nettoyer -ArbresDeTravail @options *>&1 | ForEach-Object { "$_" }) -join "`n")
    }

    $dehors = Join-Path $jetable 'dehors'
    Poser-Fichier $dehors 'precieux.txt'
    # Un défaut par arbre, et la raison attendue. Sans ce défaut, chacun partirait.
    $gardes = [ordered]@{
        'non suivi' = @{ Defaut = { Poser-Fichier $a 'neuf.txt' 'contenu-prive' }; Raison = 'en attente : neuf\.txt' }
        'modifié' = @{ Defaut = { Poser-Fichier $a 'suivi.txt' 'autre' }; Raison = 'en attente : suivi\.txt' }
        'ignoré à garder' = @{
            Defaut = { Poser-Fichier $a 'reglages.local' 'contenu-prive'; Poser-Fichier $a '.work\notes.md' 'contenu-prive' }
            Raison = 'ignor(?=.*reglages\.local)(?=.*\.work\\notes\.md)'
        }
        'faux target' = @{ Defaut = { Poser-Fichier $a 'target\resultats.csv' }; Raison = 'ignor.*target\\resultats\.csv' }
        'caché à git' = @{ Defaut = { git -C $a update-index --assume-unchanged suivi.txt; Poser-Fichier $a 'suivi.txt' 'autre' }; Raison = 'suivi\.txt' }
        'verrouillé' = @{ Defaut = { git -C $depot worktree lock --reason essai $a }; Raison = 'verrouill' }
        'rebasage' = @{ Defaut = { $null = New-Item -ItemType Directory -Path (Join-Path (Lire-Git $a @('rev-parse', '--absolute-git-dir')) 'rebase-merge') }; Raison = 'en cours' }
        'commit de plus' = @{ Defaut = { git -C $a commit --quiet --allow-empty -m 'jamais poussé' }; Raison = 'non vérifié.*aucune PR' }
        'autre base' = @{ Defaut = { $faux.Pr['feat/autre-base'] = $faux.Pr['feat/autre-base'].Replace('"main"', '"feat/x"') }; Raison = 'non vérifié.*aucune PR' }
        'sans PR' = @{ Defaut = { $faux.Pr.Remove('feat/sans-PR') }; Raison = 'non vérifié.*aucune PR' }
        'jonction' = @{ Defaut = { $null = & cmd.exe /c mklink /J (Join-Path $a 'node_modules') $dehors }; Raison = 'lien.*node_modules' }
        'servi hier' = @{ Apres = { (Get-Item -LiteralPath (Join-Path (Lire-Git $a @('rev-parse', '--absolute-git-dir')) 'logs\HEAD')).LastWriteTimeUtc = [DateTime]::UtcNow.AddDays(-1) }; Raison = 'moins de 2 jours' }
        'compilé hier' = @{ Apres = { (Get-Item -LiteralPath (Join-Path $a 'travail.txt')).LastWriteTimeUtc = [DateTime]::UtcNow.AddDays(-1) }; Raison = 'moins de 2 jours' }
    }
    foreach ($nom in $gardes.Keys) {
        $a = Nouvel-ArbreFusionne $nom
        if ($gardes[$nom].Contains('Defaut')) { & $gardes[$nom].Defaut }
        Vieillir-Arbre $a
        if ($gardes[$nom].Contains('Apres')) { & $gardes[$nom].Apres }
    }
    # Les arbres finis : l'un porte tout ce qui se refait, un autre est détaché sur la branche par défaut.
    $fini = Nouvel-ArbreFusionne 'fini é'
    foreach ($refait in 'target\CACHEDIR.TAG', 'target\debug\gros.bin', 'interface\node_modules\.package-lock.json', 'interface\node_modules\paquet\index.js',
        '.work\sortie\Aria-Essai.exe', '.work\outils.txt') { Poser-Fichier $fini $refait }
    $ancetre = Join-Path $jetable 'ancêtre'
    git -C $depot worktree add --quiet --detach $ancetre
    $occupe = Nouvel-ArbreFusionne 'occupé'
    $lance = Nouvel-ArbreFusionne 'lancé'
    Poser-Fichier $lance 'target\CACHEDIR.TAG'
    $exe = Join-Path $lance 'target\essai.exe'
    Copy-Item -LiteralPath $env:ComSpec -Destination $exe
    $repris = Nouvel-ArbreFusionne 'repris'
    # Rangé dans son dépôt, comme ceux des sessions : sans son fichier .git, c'est le dépôt qui répond à sa place.
    $perdu = Nouvel-ArbreFusionne 'perdu' (Join-Path $depot '.claude\worktrees\perdu')
    foreach ($a in $fini, $ancetre, $occupe, $lance, $repris, $perdu) { Vieillir-Arbre $a }
    [IO.File]::Delete((Join-Path $perdu '.git'))
    $disparu = Nouvel-ArbreFusionne 'disparu'
    [IO.Directory]::Move($disparu, (Join-Path $jetable 'ailleurs'))

    # Tout ce que contient le dossier jetable, dépôt compris : noms, tailles et dates.
    $releve = { @(Get-ChildItem -LiteralPath $jetable -Recurse -File -Force | ForEach-Object { "$($_.FullName)|$($_.Length)|$($_.LastWriteTimeUtc.Ticks)" }) -join "`n" }
    $avant = & $releve
    $sortie = Jouer-Nettoyer @{ Montrer = $true }
    Write-Host $sortie
    Verifier ($LASTEXITCODE -eq 0 -and $faux.Questions -eq 0 -and (& $releve) -ceq $avant) "-Montrer ne demande rien et ne change rien, pas même l'index d'un arbre"
    $aGarder, $aRetirer = $sortie -split 'À retirer', 2
    foreach ($nom in $gardes.Keys) {
        Verifier ($aGarder -match "gardé : .*\\$([regex]::Escape($nom)) .*$($gardes[$nom].Raison)" -and "$aRetirer" -notmatch "\\$([regex]::Escape($nom)) ") "arbre « $nom » : gardé, et la raison est dite"
    }
    Verifier ($aGarder -match 'gardé : .*\\Aria-Essai .*arbre principal') "l'arbre principal est gardé"
    Verifier ($aGarder -match 'gardé : .*\\disparu .*n''existe plus') 'un arbre dont le dossier a disparu est laissé à git'
    Verifier ($aGarder -match 'gardé : .*\\perdu .*ne le reconnaît pas') 'un arbre qui a perdu son fichier .git est gardé'
    foreach ($a in $fini, $ancetre, $occupe, $lance, $repris) { Verifier ("$aRetirer" -match "$([regex]::Escape($a)) ") "arbre « $(Split-Path -Leaf $a) » : à retirer" }
    Verifier ("$aRetirer" -match 'Place gagnée') 'la place gagnée est dite'
    Verifier ($sortie -notmatch 'contenu-prive') "un fichier gardé est nommé, jamais montré"

    Push-Location -LiteralPath $fini
    try { $sortie = Jouer-Nettoyer @{ Montrer = $true } }
    finally { Pop-Location }
    Verifier ($sortie -match 'gardé : .*\\fini é .*d''ici') "l'arbre d'où le script est lancé est gardé"

    $faux.Muet = $true
    $faux.Appels = 0
    $sortie = Jouer-Nettoyer @{ Montrer = $true }
    Verifier ($sortie -match 'gardé : .*\\fini é .*non vérifié : gh ' -and $sortie -match "À retirer[\s\S]*\\ancêtre ") 'gh muet : un arbre qui a besoin de sa PR est gardé, « non vérifié »'
    Verifier (($faux.Pauses -join ' ') -ceq '2 5 15') "GitHub est relu trois fois en tout, pas trois fois par arbre"
    $faux.Muet = $false

    $sortie = Jouer-Nettoyer @{}
    Verifier ($LASTEXITCODE -eq 0 -and $faux.Questions -eq 1 -and (& $releve) -ceq $avant) "l'accord est demandé une fois ; sans lui, rien n'est retiré"

    # Un fichier ouvert dans un arbre, un programme lancé d'un autre, un commit fait dans un troisième pendant la question :
    # les trois restent entiers, les autres partent.
    $faux.Reponse = 'o'
    $faux.Pendant = { git -C $repris commit --quiet --allow-empty -m 'pendant la question' }
    $ouvert = [IO.File]::Open((Join-Path $occupe 'travail.txt'), 'Open', 'Read', 'ReadWrite, Delete')
    $programme = Start-Process -FilePath $exe -ArgumentList '/k' -WorkingDirectory $env:SystemRoot -WindowStyle Hidden -PassThru
    try { $sortie = Jouer-Nettoyer @{} }
    finally {
        $ouvert.Dispose()
        Stop-Process -Id $programme.Id -Force
        $programme.WaitForExit()
    }
    Write-Host $sortie
    Verifier ($LASTEXITCODE -eq 1) 'un arbre annoncé puis gardé : code 1'
    Verifier (-not (Test-Path -LiteralPath $fini) -and -not (Test-Path -LiteralPath $ancetre)) 'les arbres finis sont retirés'
    $connus = @(Lire-Git $depot @('worktree', 'list', '--porcelain')) -join "`n"
    foreach ($a in $occupe, $lance, $repris) {
        $nom = Split-Path -Leaf $a
        Verifier ($sortie -match "Gardé : .*\\$nom " -and (Test-Path -LiteralPath (Join-Path $a 'travail.txt')) -and $connus.Contains("/$nom`n")) "arbre « $nom » : gardé entier, à sa place, et git le connaît toujours"
    }
    Verifier (Test-Path -LiteralPath $exe) "le programme lancé de l'arbre est toujours là"
    Verifier ($sortie -match 'Gardé : .*\\repris .*vient de changer') 'un arbre est relu après la question'
    $restants = @($gardes.Keys | Where-Object { Test-Path -LiteralPath (Join-Path $jetable "$_\travail.txt") })
    Verifier ($restants.Count -eq $gardes.Count -and (Test-Path -LiteralPath (Join-Path $perdu 'travail.txt'))) 'aucun arbre à garder n''a été touché'
    Verifier (Test-Path -LiteralPath (Join-Path $dehors 'precieux.txt')) 'ce que vise une jonction est intact'
    git -C $depot show-ref --verify --quiet 'refs/heads/feat/fini-é'
    Verifier ($LASTEXITCODE -eq 0) 'la branche locale reste'

    $sortie = Jouer-Nettoyer @{ SansDemander = $true; Dossier = $jetable }
    Verifier ($LASTEXITCODE -eq 0 -and $faux.Questions -eq 2 -and -not (Test-Path -LiteralPath $occupe) -and -not (Test-Path -LiteralPath $lance)) "une fois fermés, ils partent ; -SansDemander et -Dossier valent aussi ici"
    # Sans l'option, aucun arbre n'est regardé.
    $avant = & $releve
    & $nettoyer -SansDemander *>&1 | Out-Null
    Verifier ((& $releve) -ceq $avant) 'sans -ArbresDeTravail, aucun arbre de travail n''est touché'
    [IO.Directory]::Delete((Join-Path $jetable 'jonction\node_modules'))
    Write-Host "`n20. fusionner.ps1 ne fusionne qu'une PR prouvée, et ne force rien"
    $fusionner = Join-Path $racine 'tools\fusionner.ps1'
    $arbreFusion = [Management.Automation.Language.Parser]::ParseFile($fusionner, [ref]$null, [ref]$null)
    $tete = 'a' * 40
    # Une PR telle que gh la donne, prête à fusionner ; chaque cas change ce qu'il éprouve.
    function Nouvelle-Pr([hashtable]$change = @{}) {
        $valeurs = @{
            title = 'Essai é'; url = 'https://github.com/essai/Aria-Essai/pull/7'; state = 'OPEN'; isDraft = $false; mergeable = 'MERGEABLE'
            mergeStateStatus = 'CLEAN'; baseRefName = 'main'; headRefName = 'feat/x'; headRefOid = $tete; statusCheckRollup = @(Nouveau-Check 'tests')
        }
        foreach ($cle in $change.Keys) { $valeurs[$cle] = $change[$cle] }
        return [pscustomobject]$valeurs
    }
    function Nouveau-Check([string]$nom, [string]$conclusion = 'SUCCESS', [string]$debut = '2026-12-22T10:00:00Z') {
        # GitHub ne donne ni conclusion ni vraie date à un passage qui attend son tour.
        if (-not $conclusion) { return [pscustomobject]@{ name = $nom; workflowName = 'Tests'; status = 'QUEUED'; conclusion = ''; startedAt = '0001-01-01T00:00:00Z' } }
        return [pscustomobject]@{ name = $nom; workflowName = 'Tests'; status = 'COMPLETED'; conclusion = $conclusion; startedAt = $debut }
    }
    & {
        foreach ($f in $arbreFusion.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] }, $true)) { . ([scriptblock]::Create($f.Extent.Text)) }
        $statut = [pscustomobject]@{ context = 'externe'; state = 'PENDING'; startedAt = '2026-12-22T10:00:00Z' }
        foreach ($cas in @(
                @('prête', 'une PR verte est prête', @{}, ''),
                @('prête', 'un check relancé compte par son dernier passage', @{ statusCheckRollup = @((Nouveau-Check 'tests' 'SUCCESS' '2026-12-22T11:00:00Z'), (Nouveau-Check 'tests' 'FAILURE')) }, ''),
                @('prête', 'un check ignoré que rien n''exige ne retient pas la PR', @{ statusCheckRollup = @((Nouveau-Check 'tests'), (Nouveau-Check 'autre' 'SKIPPED')) }, ''),
                @('refus', 'une PR fermée est refusée', @{ state = 'CLOSED' }, 'fermée'),
                @('refus', 'une PR déjà fusionnée est refusée', @{ state = 'MERGED' }, 'déjà fusionnée'),
                @('refus', 'un brouillon est refusé', @{ isDraft = $true }, 'brouillon'),
                @('refus', 'une PR en conflit est refusée', @{ mergeable = 'CONFLICTING'; mergeStateStatus = 'DIRTY' }, 'conflit'),
                @('refus', 'un check en échec est refusé, même si rien ne l''exige', @{ statusCheckRollup = @((Nouveau-Check 'tests'), (Nouveau-Check 'autre' 'FAILURE')) }, 'en échec.*autre'),
                @('refus', 'un check annulé est un échec', @{ statusCheckRollup = @(Nouveau-Check 'tests' 'CANCELLED') }, 'en échec.*tests'),
                @('refus', 'un check exigé mais ignoré ne prouve rien', @{ statusCheckRollup = @(Nouveau-Check 'tests' 'SKIPPED') }, 'ignoré.*tests'),
                @('refus', 'une branche en retard, quand le dépôt l''exige à jour, est refusée', @{ mergeStateStatus = 'BEHIND' }, 'retard'),
                @('attente', 'un check en cours fait attendre', @{ statusCheckRollup = @((Nouveau-Check 'tests'), (Nouveau-Check 'autre' '')) }, 'autre'),
                @('attente', 'un check exigé et absent fait attendre', @{ statusCheckRollup = @() }, 'tests'),
                @('attente', 'un check relancé et pas encore fini fait attendre, malgré son passage vert', @{ statusCheckRollup = @((Nouveau-Check 'tests'), (Nouveau-Check 'tests' '')) }, 'tests'),
                @('attente', 'un statut de commit en attente fait attendre', @{ statusCheckRollup = @((Nouveau-Check 'tests'), $statut) }, 'externe'),
                @('attente', 'une fusion que GitHub calcule encore fait attendre', @{ mergeable = 'UNKNOWN'; mergeStateStatus = 'UNKNOWN' }, 'calcule'),
                @('bloquée', 'une règle du dépôt qui bloque est dite', @{ mergeStateStatus = 'BLOCKED' }, 'règle'))) {
            $avis = Juger-Pr (Nouvelle-Pr $cas[2]) @('tests')
            Verifier ($avis.Etat -ceq $cas[0] -and $avis.Raison -match $cas[3]) "$($cas[1])$(if ($avis.Raison) { " ($($avis.Raison))" })"
        }
        $avis = Juger-Pr (Nouvelle-Pr) @()
        Verifier ($avis.Etat -ceq 'refus' -and $avis.Raison -match 'aucun check') 'sans check exigé, rien ne prouve la PR : refusée'

        $regles = '[{"type":"deletion"},{"type":"required_status_checks","parameters":{"required_status_checks":[{"context":"tests"},{"context":"squelettes"}]}},{"type":"pull_request","parameters":{"allowed_merge_methods":["squash","rebase"]}}]' | ConvertFrom-Json
        Verifier (((Lister-Exige $regles @('tests', 'ancien')) -join ' ') -ceq 'ancien squelettes tests') 'les checks exigés viennent des règles et de la protection classique'
        $tout = [pscustomobject]@{ allow_squash_merge = $true; allow_merge_commit = $true; allow_rebase_merge = $true }
        $sansSquash = [pscustomobject]@{ allow_squash_merge = $false; allow_merge_commit = $true; allow_rebase_merge = $true }
        Verifier ((Choisir-Methode $tout @()) -ceq 'squash') 'le squash passe devant les autres méthodes'
        Verifier ((Choisir-Methode $sansSquash $regles) -ceq 'rebase') 'sans squash, la seule méthode que les règles laissent'
        Verifier ($null -eq (Choisir-Methode $sansSquash @())) 'sans squash et avec deux méthodes, le script ne choisit pas'

        # Le rangement du poste, d'après la branche ouverte ici, celles des autres arbres et la tête de la branche locale.
        foreach ($cas in @(
                @('depuis la branche de la PR : retour sur main, à jour, branche supprimée', 'feat/x', @{}, $tete, 'switch main|pull --ff-only|branch -D -- feat/x', '\A\z'),
                @('depuis main : à jour, branche supprimée', 'main', @{}, $tete, 'pull --ff-only|branch -D -- feat/x', '\A\z'),
                @('sans branche locale, main seule est mise à jour', 'main', @{}, '', 'pull --ff-only', '\A\z'),
                @('une branche locale qui n''a pas la tête fusionnée est gardée', 'feat/x', @{}, ('b' * 40), 'switch main|pull --ff-only', 'feat/x.*bbbbbbb'),
                @('main ouverte ailleurs : rien n''est forcé, le reste est dit', 'feat/x', @{ main = 'C:\depot' }, $tete, '', 'C:\\depot.*pull --ff-only[\s\S]*feat/x'),
                @('la branche ouverte dans un autre arbre est gardée', 'main', @{ 'feat/x' = 'C:\autre' }, $tete, 'pull --ff-only', 'C:\\autre'),
                @('une autre branche ouverte ici n''est pas quittée', 'feat/y', @{}, $tete, 'branch -D -- feat/x', 'feat/y.*git switch main'),
                @('une tête détachée ici non plus', '', @{}, '', '', 'tête détachée.*git switch main'))) {
            $plan = Choisir-Rangement ([pscustomobject]@{ Ici = $cas[1]; Ailleurs = $cas[2]; Tete = $cas[3] }) 'main' 'feat/x' $tete
            $gestes = @($plan.Gestes | ForEach-Object { $_ -join ' ' }) -join '|'
            Verifier ($gestes -ceq $cas[4] -and ($plan.Reste -join "`n") -match $cas[5]) $cas[0]
        }
        $plan = Choisir-Rangement ([pscustomobject]@{ Ici = 'feat/y'; Ailleurs = @{}; Tete = $tete }) 'main' 'main' $tete
        Verifier (@($plan.Gestes).Count -eq 0) 'une PR venue de la branche main d''un fork ne fait pas supprimer main'
    }

    # Le script entier, avec un faux gh et un faux git qui notent ce qui écrit. Attendre fait passer à l'état suivant.
    $faux = @{}
    Set-Item -Path function:Start-Sleep -Value { if ($faux.Suite.Count -gt 0) { $faux.Pr = $faux.Suite.Dequeue() } }
    Set-Item -Path function:Read-Host -Value { if ($faux.Reponse) { $faux.Reponse } else { throw 'console absente' } }
    Set-Item -Path function:gh -Value {
        $global:LASTEXITCODE = 0
        $demande = $args -join ' '
        if ($faux.Fusion -eq 'sans réseau' -and $faux.Ecrits.Count -gt 0) { Write-Error 'no such host'; $global:LASTEXITCODE = 1 }
        elseif ($demande -match '^repo view') { 'essai/Aria-Essai' }
        elseif ($demande -match '^pr view 7 --repo essai/Aria-Essai ') { ConvertTo-Json $faux.Pr -Compress -Depth 5 }
        elseif ($demande -match '^api \S+/rules/branches/main ') { '{"type":"required_status_checks","parameters":{"required_status_checks":[{"context":"tests"}]}}' }
        elseif ($demande -match '^api \S+/branches/main ') { }
        elseif ($demande -match '^api repos/essai/Aria-Essai ') { '{"default_branch":"main","allow_squash_merge":true,"allow_merge_commit":false,"allow_rebase_merge":false}' }
        else {
            $faux.Ecrits.Add("gh $demande")
            if ($faux.Fusion -ne 'refusée') { $faux.Pr = Nouvelle-Pr @{ state = 'MERGED' } }
            if ($faux.Fusion) { Write-Error 'connection reset'; $global:LASTEXITCODE = 1 }
        }
    }
    Set-Item -Path function:git -Value {
        $global:LASTEXITCODE = 0
        $demande = $args -join ' '
        if ($demande -match '^status') { $faux.EnAttente }
        elseif ($demande -match '^remote get-url') { $faux.Origine }
        elseif ($demande -match '^branch --show-current') { 'feat/x' }
        elseif ($demande -match '^worktree list') { 'worktree C:/depot'; "HEAD $tete"; 'branch refs/heads/feat/x' }
        elseif ($demande -match '^branch --list') { $tete }
        else { $faux.Ecrits.Add("git $demande") }
    }
    # Joue le script : ce qu'il a affiché, puis son refus s'il y en a un.
    function Jouer-Fusion([hashtable]$options, [hashtable]$etat = @{}) {
        $faux.Clear()
        $depart = @{ Pr = Nouvelle-Pr; Suite = @(); Ecrits = New-Object Collections.Generic.List[string]; EnAttente = @(); Origine = 'git@github.com:essai/Aria-Essai.git'; Fusion = ''; Reponse = '' }
        foreach ($valeurs in $depart, $etat) { foreach ($cle in $valeurs.Keys) { $faux[$cle] = $valeurs[$cle] } }
        $faux.Suite = New-Object Collections.Generic.Queue[object] (, [object[]]@($faux.Suite))
        $lignes = New-Object Collections.Generic.List[string]
        try { & $fusionner -Pr 7 @options *>&1 | ForEach-Object { $lignes.Add("$_") } }
        catch { $lignes.Add("refus : $($_.Exception.Message)") }
        return $lignes -join "`n"
    }
    $enCours = Nouvelle-Pr @{ statusCheckRollup = @(Nouveau-Check 'tests' ''); mergeStateStatus = 'BLOCKED' }
    $fusion = "gh pr merge 7 --repo essai/Aria-Essai --squash --match-head-commit $tete"
    $attendus = @($fusion, 'git switch main', 'git pull --ff-only', 'git branch -D -- feat/x')

    $sortie = Jouer-Fusion @{ Montrer = $true }
    Verifier ($faux.Ecrits.Count -eq 0 -and $sortie -match 'squash' -and $sortie -match 'git branch -D' -and $sortie -match 'rien n''a été') '-Montrer dit la méthode et le rangement, et n''écrit rien'
    $sortie = Jouer-Fusion @{ Montrer = $true } @{ Pr = $enCours }
    Verifier ($faux.Ecrits.Count -eq 0 -and $sortie -match 'tests' -and $sortie -notmatch 'refus') '-Montrer n''attend pas les checks, il dit lesquels manquent'
    $sortie = Jouer-Fusion @{ Oui = $true } @{ Pr = $enCours; Suite = @($enCours, $enCours, (Nouvelle-Pr)) }
    Verifier (($faux.Ecrits -join "`n") -ceq ($attendus -join "`n")) 'après l''attente : une fusion, sur la tête lue, puis le poste au propre'
    Verifier (@($sortie -split "`n" | Where-Object { $_ -match 'en attente' }).Count -eq 1) 'l''attente ne dit que ce qui change'
    $null = Jouer-Fusion @{} @{ Reponse = 'n' }
    Verifier ($faux.Ecrits.Count -eq 0) 'sans accord, rien n''est fusionné'
    $null = Jouer-Fusion @{} @{ Reponse = 'o' }
    Verifier ($faux.Ecrits.Count -eq 4) 'avec l''accord, la PR est fusionnée'
    $sortie = Jouer-Fusion @{}
    Verifier ($faux.Ecrits.Count -eq 0 -and $sortie -match 'refus : .*-Oui') 'sans console, la question échoue et cite -Oui'

    $aBouge = Nouvelle-Pr @{ headRefOid = 'c' * 40 }
    $echoue = Nouvelle-Pr @{ statusCheckRollup = @(Nouveau-Check 'tests' 'FAILURE') }
    $bloquee = Nouvelle-Pr @{ mergeStateStatus = 'BLOCKED' }
    foreach ($cas in @(
            @('une tête qui change pendant l''attente', @{ Pr = $enCours; Suite = @($enCours, $aBouge) }, 'tête a changé'),
            @('un check qui échoue pendant l''attente', @{ Pr = $enCours; Suite = @($enCours, $echoue) }, 'en échec'),
            @('une règle qui bloque encore après trois lectures', @{ Pr = $bloquee }, 'règle'),
            @('des changements en attente', @{ EnAttente = @(' M suivi.txt') }, 'changements'),
            @('un dépôt local qui n''est pas celui de la PR', @{ Origine = 'https://moi:jeton-prive@github.com/autre/Aria-Essai.git' }, 'autre/Aria-Essai'))) {
        $sortie = Jouer-Fusion @{ Oui = $true } $cas[1]
        Verifier ($faux.Ecrits.Count -eq 0 -and $sortie -match "refus : .*$($cas[2])") "$($cas[0]) : refus, rien n'est fusionné"
    }
    Verifier ($sortie -notmatch 'jeton-prive') 'l''adresse d''origin n''est jamais montrée : elle peut porter un jeton'
    $sortie = Jouer-Fusion @{ Oui = $true; AttenteMinutes = 0 } @{ Pr = $enCours }
    Verifier ($faux.Ecrits.Count -eq 0 -and $sortie -match 'refus : .*tests') 'le délai passé, il s''arrête et dit ce qui manque'
    $sortie = Jouer-Fusion @{ Oui = $true } @{ Fusion = 'coupée' }
    Verifier (($faux.Ecrits -join "`n") -ceq ($attendus -join "`n")) 'une réponse perdue : la fusion n''est pas refaite, la PR est relue'
    $sortie = Jouer-Fusion @{ Oui = $true } @{ Fusion = 'refusée' }
    Verifier (($faux.Ecrits -join "`n") -ceq $fusion -and $sortie -match 'refus : .*connection reset') 'une fusion refusée par GitHub : le poste ne change pas'
    $sortie = Jouer-Fusion @{ Oui = $true } @{ Fusion = 'sans réseau' }
    Verifier (($faux.Ecrits -join "`n") -ceq $fusion -and $sortie -match 'refus : .*no such host.*avant de relancer') 'réseau perdu après la demande : elle n''est pas refaite, et il dit de regarder la PR'
    foreach ($nom in 'Start-Sleep', 'Read-Host', 'gh', 'git') { Remove-Item -Path "function:$nom" }

    Write-Host "`n23. essai-profil.ps1 à côté de l'appli ouverte"
    $arbreProfil = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\essai-profil.ps1'), [ref]$null, [ref]$null)
    $fonctionAPart = $arbreProfil.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Est-APart' }, $true)
    Verifier ($null -ne $fonctionAPart) 'essai-profil.ps1 a une fonction Est-APart'
    if ($null -ne $fonctionAPart) {
        . ([scriptblock]::Create($fonctionAPart.Extent.Text))
        # Une ligne du journal de l'appli, telle que ConvertFrom-Json la rend.
        function Nouvelle-Ligne([string]$bilan) { [pscustomobject]@{ date = '2026-12-22 10:00:00'; type = 'lancement'; bilan = $bilan } }
        Verifier (Est-APart @((Nouvelle-Ligne 'Aria Essai 1.0.0 (socle 2.20.0)'))) 'socle 2.20.0 : une instance à part'
        Verifier (Est-APart @((Nouvelle-Ligne 'préparation'), (Nouvelle-Ligne 'Aria Essai 1.0.0-essai.2 (socle 10.0.1)'))) 'un numéro à deux chiffres se compare en nombre'
        Verifier (-not (Est-APart @((Nouvelle-Ligne 'Aria Essai 1.0.0 (socle 2.19.0)')))) 'socle 2.19.0 : il a rendu la main à l''appli ouverte'
        Verifier (-not (Est-APart @((Nouvelle-Ligne 'Aria Essai 1.0.0')))) 'aucun socle nommé : le doute vaut non'
        Verifier (-not (Est-APart @())) 'journal vide ou absent : le doute vaut non'
    }
    # Une appli qui plante montre une boîte d'erreur : son processus vit encore, et seul son journal le dit.
    $fonctionJuger = $arbreProfil.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Juger-Essai' }, $true)
    Verifier ($null -ne $fonctionJuger) 'essai-profil.ps1 a une fonction Juger-Essai'
    if ($null -ne $fonctionJuger) {
        . ([scriptblock]::Create($fonctionJuger.Extent.Text))
        $lancement = [pscustomobject]@{ date = '2026-12-22 10:00:00'; type = 'lancement'; bilan = 'Aria Essai 1.0.0 (socle 2.20.0)' }
        $plantage = [pscustomobject]@{ date = '2026-12-22 10:00:01'; type = 'plantage'; bilan = 'index hors bornes (src/main.rs:12)' }
        Verifier ($null -eq (Juger-Essai @($lancement) $false)) 'lancée, puis fermée à la demande : réussi'
        Verifier ((Juger-Essai @($lancement, $plantage) $false) -match 'planté.*index hors bornes') 'une ligne « plantage » : échec, avec sa cause'
        Verifier ((Juger-Essai @($lancement, $plantage) $true) -match 'planté') 'plantée puis arrêtée de force : c''est le plantage qui se dit'
        Verifier ((Juger-Essai @($lancement) $true) -match 'arrêt forcé') 'arrêtée de force : échec'
        Verifier ((Juger-Essai @() $false) -match 'journal') 'aucun journal : échec'
    }
    # Le socle dit une fenêtre restée vide au bout de DELAI_INTERFACE : un essai plus court ne la verrait pas.
    $delai = [regex]::Match((Texte $racine 'socle\coeur\src\fenetre\mod.rs'), 'DELAI_INTERFACE: std::time::Duration = std::time::Duration::from_secs\((\d+)\)')
    $attente = $arbreProfil.ParamBlock.Parameters | Where-Object { $_.Name.VariablePath.UserPath -eq 'Secondes' }
    Verifier ($delai.Success -and [int]$attente.DefaultValue.Extent.Text -gt [int]$delai.Groups[1].Value) "l'essai dure plus que l'attente de l'interface ($($attente.DefaultValue.Extent.Text) s, contre $($delai.Groups[1].Value) s)"

    Write-Host "`n24. essayer-appli.ps1 juge le socle, pas l'appli"
    $arbreEssai = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\essayer-appli.ps1'), [ref]$null, [ref]$null)
    foreach ($nomFonction in 'Lire-Flotte', 'Pointer-Socle', 'Jouer') {
        $fonction = $arbreEssai.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $nomFonction }, $true)
        Verifier ($null -ne $fonction) "essayer-appli.ps1 a une fonction $nomFonction"
        . ([scriptblock]::Create($fonction.Extent.Text))
    }
    $tableau = @(
        '| Appli | Stack actuelle (GitHub) | Dernière version | Socle épinglé | Socle commun | Ordre de migration |'
        '| --- | --- | --- | --- | --- | --- |'
        '| Aria-Un (ex-Zero) | Rust | v0.27.0 | v2.18.0 | à jour | faite |'
        '| Aria-Deux | Go | v0.6.0 | aucun | sans objet | à décider |'
        '| Aria-Trois | Rust | aucune | v2.17.0 | 2 fichiers en retard | faite |'
    ) -join "`r`n"
    Verifier (((Lire-Flotte $tableau) -join ' ') -ceq 'Aria-Un Aria-Trois') 'seules les applis qui épinglent une version du socle sont essayées'
    $manifeste = "[dependencies]`r`naria-coeur = { git = `"https://github.com/essai/essai`", tag = `"v2.18.0`", features = [`"fenetre`"] }`r`ntauri = { version = `"2`" }`r`n"
    $attendu = "[dependencies]`r`naria-coeur = { path = `"C:/un dossier/coeur`", features = [`"fenetre`"] }`r`ntauri = { version = `"2`" }`r`n"
    Verifier ((Pointer-Socle $manifeste 'C:/un dossier/coeur') -ceq $attendu) 'la crate vient du dossier, les fonctions activées restent, le reste ne bouge pas'
    $inverse = 'aria-coeur = { tag = "v2.18.0", features = ["fenetre"], git = "https://github.com/essai/essai" }'
    Verifier ((Pointer-Socle $inverse 'C:/coeur') -match '\Aaria-coeur = \{ path = "C:/coeur", features = \["fenetre"\],? ?\}\z') 'l''ordre des clés ne compte pas'
    Verifier ((Pointer-Socle 'aria-coeur = { path = "ailleurs" }' 'C:/coeur') -ceq 'aria-coeur = { path = "ailleurs" }') 'sans tag, rien ne change'

    $jetable = Join-Path ([IO.Path]::GetTempPath()) "aria-modele-essai-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    $copies += $jetable
    [void](New-Item -ItemType Directory -Path $jetable)
    # cargo écrit ses erreurs, lignes vides comprises, sur la sortie d'erreur.
    $utf8 = New-Object Text.UTF8Encoding $false
    $journalEssai = Join-Path $jetable 'sortie.log'
    $reussi = Jouer $jetable $journalEssai 'cmd.exe' @('/d', '/c', 'echo un& echo.>&2& echo deux>&2& exit 3')
    $lignesEssai = @([IO.File]::ReadAllLines($journalEssai) | ForEach-Object { $_.TrimEnd() })
    Verifier (-not $reussi -and ($lignesEssai -join '|') -ceq 'un||deux') "un programme qui échoue : son code compte, sa sortie se lit telle quelle ($($lignesEssai -join '|'))"

    # Un faux modèle et une fausse appli dans un dossier jetable ; npm et cargo sont faux : ils disent avec quel socle ils
    # ont tourné, et échouent sur demande.
    $fauxModele = Join-Path $jetable 'modele'
    $fausseAppli = Join-Path $jetable 'Aria-Essai é'
    foreach ($d in 'tools', 'socle\coeur', 'socle\interface\src\vues') { [void](New-Item -ItemType Directory -Path (Join-Path $fauxModele $d) -Force) }
    foreach ($d in 'appli', 'interface') { [void](New-Item -ItemType Directory -Path (Join-Path $fausseAppli $d) -Force) }
    Copy-Item -LiteralPath (Join-Path $racine 'tools\essayer-appli.ps1') -Destination (Join-Path $fauxModele 'tools')
    $outilEssai = Join-Path $fauxModele 'tools\essayer-appli.ps1'
    [IO.File]::WriteAllText((Join-Path $fauxModele 'socle\coeur\Cargo.toml'), "[package]`nname = `"aria-coeur`"`nversion = `"9.9.9`"`n")
    [IO.File]::WriteAllText((Join-Path $fauxModele 'socle\interface\src\index.ts'), 'neuf')
    [IO.File]::WriteAllText((Join-Path $fauxModele 'socle\interface\src\vues\Menu.svelte'), 'neuf')
    [IO.File]::WriteAllText((Join-Path $fauxModele 'socle\interface\src\index.test.ts'), 'essai, absent du paquet')
    [IO.File]::WriteAllText((Join-Path $fausseAppli 'appli\Cargo.toml'), $manifeste)
    [IO.File]::WriteAllText((Join-Path $fausseAppli 'interface\package.json'), '{}')
    git -C $fausseAppli init --quiet --initial-branch main
    git -C $fausseAppli add --all 2>$null
    git -C $fausseAppli -c user.name=essai -c user.email=essai@exemple.invalid commit --quiet -m 'essai'
    $releveAppli = { @(Get-ChildItem -LiteralPath $fausseAppli -Recurse -File -Force | Where-Object { $_.Name -ne 'index' } | ForEach-Object { "$($_.FullName)|$($_.Length)|$($_.LastWriteTimeUtc.Ticks)" }) -join "`n" }
    $appliAvant = & $releveAppli

    $faux = @{ Appels = @(); Echoue = @(); PaquetGarde = $false }
    & {
        function npm {
            $global:LASTEXITCODE = 0
            $modules = Join-Path (Get-Location).ProviderPath 'node_modules\aria-interface\src'
            switch ("$($args[0])") {
                'ci' {
                    [void](New-Item -ItemType Directory -Path $modules -Force)
                    [IO.File]::WriteAllText((Join-Path $modules 'index.ts'), 'ancien')
                }
                'pack' { [IO.File]::WriteAllText((Join-Path $args[2] 'aria-interface-9.9.9.tgz'), 'paquet') }
                'install' { if (-not $faux.PaquetGarde) { Copy-Item -Path (Join-Path $fauxModele 'socle\interface\src\*') -Destination $modules -Recurse -Force -Exclude '*.test.ts' } }
                default { Repondre "npm $($args -join ' ')" ([IO.File]::ReadAllText((Join-Path $modules 'index.ts'))) }
            }
        }
        function cargo {
            $socle = if ([IO.File]::ReadAllText((Join-Path (Get-Location).ProviderPath 'appli\Cargo.toml')).Contains("path = `"$($fauxModele.Replace('\', '/'))/socle/coeur`"")) { 'neuf' } else { 'ancien' }
            Repondre "cargo $($args[0])" $socle
        }
        function Repondre([string]$commande, [string]$socle) {
            $faux.Appels += "$commande ($socle)"
            $global:LASTEXITCODE = [int]($faux.Echoue -contains "$commande ($socle)")
            "sortie de $commande"
        }
        function Essayer([hashtable]$options) {
            $faux.Appels = @()
            $global:LASTEXITCODE = 0
            try { return & $outilEssai -Appli $fausseAppli @options *>&1 | Out-String -Width 400 }
            catch { return "refus : $($_.Exception.Message)" }
        }
        $essais = Join-Path $fauxModele '.work\essai-appli'

        $sortie = Essayer @{ Ref = 'main' }
        Verifier ($LASTEXITCODE -eq 0 -and $sortie -match 'rien ne casse avec ce socle') 'tout passe : code 0'
        Verifier (($faux.Appels -join ', ') -ceq 'npm run check (neuf), npm test (neuf), npm run build (neuf), cargo clippy (neuf), cargo test (neuf)') 'les cinq contrôles tournent, tous avec le socle d''ici'
        Verifier (@(Get-ChildItem -LiteralPath $essais -Force).Count -eq 0) 'la copie et les journaux ne restent pas'

        $faux.Echoue = @('npm run check (neuf)', 'cargo test (neuf)', 'cargo test (ancien)')
        $sortie = Essayer @{ Ref = 'main' }
        Verifier ($LASTEXITCODE -eq 1 -and $sortie -match 'Ce socle casse Aria-Essai é : interface, types\.') 'un contrôle que ce socle casse : code 1, et lui seul est nommé'
        Verifier ($sortie -match 'échouait déjà, sans ce socle : Rust, tests') 'un contrôle qui échouait déjà se dit'
        Verifier ((@($faux.Appels | Select-Object -Skip 5) -join ', ') -ceq 'npm run build (ancien), npm run check (ancien), cargo test (ancien)') 'seuls les contrôles manqués sont rejoués avec le socle épinglé'
        Verifier ($sortie -match 'sortie de npm run check') "la sortie d'un contrôle manqué se lit"
        Verifier (((Get-ChildItem -LiteralPath $essais -Force).Name -join ' ') -ceq 'Aria-Essai é-journaux') 'après un échec, seuls les journaux restent'

        $faux.Echoue = @('cargo clippy (neuf)', 'cargo clippy (ancien)')
        $sortie = Essayer @{ Ref = 'main'; Garder = $true }
        Verifier ($LASTEXITCODE -eq 0 -and $sortie -match 'échouait déjà, sans ce socle : Rust, clippy') 'une appli déjà en échec ne compte pas contre ce socle'
        Verifier ((Test-Path -LiteralPath (Join-Path $essais 'Aria-Essai é\appli\Cargo.toml'))) '-Garder laisse la copie'

        $faux.Echoue = @()
        $faux.PaquetGarde = $true
        Verifier ((Essayer @{ Ref = 'main' }) -match "\Arefus : npm n'a pas pris le paquet d'ici") 'npm garde le paquet épinglé : l''essai s''arrête au lieu de ne rien prouver'
        Verifier ($faux.Appels.Count -eq 0) 'aucun contrôle n''a tourné'
        $faux.PaquetGarde = $false
        Verifier ((Essayer @{ Ref = 'absente' }) -match '\Arefus : « absente » est introuvable.*fetch') 'une branche inconnue : le script dit de relire GitHub'
        Verifier ((& $releveAppli) -ceq $appliAvant -and -not (git -C $fausseAppli status --porcelain)) "le dossier de l'appli n'a pas changé"

        [IO.File]::WriteAllText((Join-Path $fausseAppli 'appli\Cargo.toml'), "[dependencies]`r`ntauri = `"2`"`r`n")
        git -C $fausseAppli -c user.name=essai -c user.email=essai@exemple.invalid commit --quiet --all -m 'sans socle'
        Verifier ((Essayer @{ Ref = 'main' }) -match "\Arefus : .*n'est pas sur le socle") 'une appli hors du socle est refusée'
    }
    # Windows PowerShell 5.1 rend un tableau JSON en un seul objet : il faut le dérouler.
    $listees = & (Join-Path $racine 'tools\essayer-appli.ps1') -Liste | ConvertFrom-Json
    $listees = @($listees | ForEach-Object { $_ })
    Verifier ($listees.Count -gt 0 -and @($listees | Where-Object { $_ -notmatch '\AAria-\w+\z' }).Count -eq 0) "docs\APPLIS.md donne la liste au workflow ($($listees.Count) applis)"

    Write-Host "`n25. essai-bac.ps1 essaie une version dans Windows Sandbox"
    $arbreBac = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\essai-bac.ps1'), [ref]$null, [ref]$null)
    foreach ($nomFonction in 'Lire-NomZip', 'Ecrire-Configuration', 'Juger-Passage', 'Lire-File') {
        $fonction = $arbreBac.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $nomFonction }, $true)
        Verifier ($null -ne $fonction) "essai-bac.ps1 a une fonction $nomFonction"
        . ([scriptblock]::Create($fonction.Extent.Text))
    }
    $lu = Lire-NomZip 'C:\un dossier\Aria-Essai-1.2.0-essai.3.zip'
    Verifier ($lu.Nom -ceq 'Aria-Essai' -and $lu.Version -ceq '1.2.0-essai.3') "le nom et la version viennent du zip, version d'essai comprise"
    foreach ($mauvais in 'Aria-Essai-1.2.0 (1).zip', 'Aria-Essai.zip', 'essai-1.2.0.zip') {
        $refus = ''
        try { $null = Lire-NomZip $mauvais } catch { $refus = $_.Exception.Message }
        Verifier ($refus -match 'Aria-Nom-X\.Y\.Z\.zip') "« $mauvais » est refusé, avec le nom attendu"
    }

    $configuration = [xml](Ecrire-Configuration 'C:\Projets & essais\é\entree' 'C:\moteur' 'C:\resultats' $false)
    $dossiersBac = @($configuration.Configuration.MappedFolders.MappedFolder)
    Verifier ($dossiersBac[0].HostFolder -ceq 'C:\Projets & essais\é\entree') 'un chemin avec « & » et des accents passe dans le .wsb'
    Verifier ((@($dossiersBac | Where-Object ReadOnly -NE 'true' | ForEach-Object HostFolder) -join ',') -ceq 'C:\resultats') 'le bac ne peut écrire que dans les résultats'
    Verifier ($configuration.Configuration.Networking -ceq 'Disable') 'sans -Reseau, le bac est hors ligne'
    Verifier (([xml](Ecrire-Configuration 'a' 'b' 'c' $true)).Configuration.Networking -ceq 'Enable') '-Reseau lui donne le réseau'

    $bon = '10:00:00 === Installation', '10:00:01 OK    installée', '10:00:02 INFO  ECHEC dans un texte lu', '10:00:03 FIN'
    Verifier ((Juger-Passage $bon).Reussi) 'des contrôles réussis, puis FIN : réussi'
    Verifier (-not (Juger-Passage $bon[0..2]).Reussi) 'sans FIN : le passage est mort en route, pas réussi'
    Verifier (-not (Juger-Passage @($bon[0], $bon[3])).Reussi) 'FIN sans un seul contrôle joué : pas réussi'
    Verifier (-not (Juger-Passage @()).Reussi) 'aucun bilan : pas réussi'
    $rate = Juger-Passage @($bon[1], '10:00:02 ECHEC le menu se lit | absent', '10:00:03 ARRET la suite en dépend', $bon[3])
    Verifier (-not $rate.Reussi -and $rate.Manques.Count -eq 2) 'un contrôle manqué et un arrêt se comptent'
    Verifier (-not (Juger-Passage $bon -ABlanc).Reussi) "à blanc, un vrai verdict ne vaut pas un contrôle prévu"

    $jetableBac = Join-Path ([IO.Path]::GetTempPath()) "aria-modele-essai-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    $copies += $jetableBac
    $entreeBac = Join-Path $jetableBac 'entree é'
    [void](New-Item -ItemType Directory -Path $entreeBac, (Join-Path $jetableBac 'moteur') -Force)
    # La file est partagée avec les lanceurs des autres applis : son format ne change pas.
    $fileBac = Join-Path $jetableBac 'attente.txt'
    $lignesFile = "2 $(Get-Date -Format s) $PID | Aria-Deux | 30 min | ", "2 2001-01-01T00:00:00 $PID | Aria-Repris | 5 min | ",
    "1 $(Get-Date -Format s) $PID | Aria-Un | 8 min | Aria-Un 12", "1 $(Get-Date -Format s) 999999999 | Aria-Mort | 8 min | ", 'illisible'
    [IO.File]::WriteAllLines($fileBac, [string[]]$lignesFile)
    $attente = @(Lire-File $fileBac | ForEach-Object { ($_ -split ' \| ')[1] })
    Verifier (($attente -join ' ') -ceq 'Aria-Un Aria-Deux') "la file : l'urgent d'abord, ni ligne morte ni numéro de processus repris ($($attente -join ' '))"

    # Une fenêtre restée noire ne passe pas pour une photo, même avec le fond d'écran qui dépasse au bord.
    $arbreOutils = [Management.Automation.Language.Parser]::ParseFile((Join-Path $racine 'tools\essai-bac-outils.ps1'), [ref]$null, [ref]$null)
    $compteur = $arbreOutils.Find({ param($n) $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -eq 'Add-Type' -and $n.Extent.Text -match 'int Traits' }, $true)
    $mesure = $arbreOutils.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Mesurer-Image' }, $true)
    Verifier ($null -ne $compteur -and $null -ne $mesure) 'essai-bac-outils.ps1 mesure ses photos'
    Add-Type -AssemblyName System.Drawing
    . ([scriptblock]::Create($compteur.Extent.Text))
    . ([scriptblock]::Create($mesure.Extent.Text))
    # Des rayures blanches sur du noir, toute la largeur ou les deux bords seulement.
    function Nouvelle-Photo([int]$bord) {
        $image = New-Object Drawing.Bitmap 400, 300
        $dessin = [Drawing.Graphics]::FromImage($image)
        $dessin.Clear([Drawing.Color]::Black)
        for ($x = 0; $x -lt 400; $x += 4) { if ($x -lt $bord -or $x -ge 400 - $bord) { $dessin.FillRectangle([Drawing.Brushes]::White, $x, 0, 2, 300) } }
        $dessin.Dispose()
        return $image
    }
    $noire = Nouvelle-Photo 30; $pleine = Nouvelle-Photo 200
    Verifier ((Mesurer-Image $noire) -eq 0) "une fenêtre noire se voit, malgré ce qui dépasse au bord ($(Mesurer-Image $noire) trait)"
    Verifier ((Mesurer-Image $pleine) -gt 1500) "une page pleine compte assez de traits ($(Mesurer-Image $pleine))"
    $noire.Dispose(); $pleine.Dispose()

    # L'assistant face à une page qui perd des clics. Les gestes sont imités, dans une portée à part.
    $fermeture = $arbreOutils.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Passer-Assistant' }, $true)
    Verifier ($null -ne $fermeture) 'essai-bac-outils.ps1 ferme l''assistant'
    $jouerAssistant = {
        param([int]$perdus)
        $boutonAssistant = '^Passer$'
        $faux = @{ Bouton = $boutonAssistant; Perdus = $perdus; Clics = 0; Notes = 0; Menu = $false }
        function Chercher-Actif([string]$nom) { if (($nom -eq $faux.Bouton) -ne $faux.Menu) { 'élément' } }
        function Actionner { $faux.Clics++; $faux.Menu = $faux.Clics -gt $faux.Perdus }
        function Cliquer { Actionner; return $true }
        function Attendre([scriptblock]$condition) { return [bool](& $condition) }
        function Noter { $faux.Notes++ }
        function Exiger([bool]$condition) { $faux.Lu = $condition }
        . ([scriptblock]::Create($fermeture.Extent.Text))
        Passer-Assistant
        "$($faux.Clics) clic(s), $($faux.Notes) note(s), menu lu : $($faux.Lu)"
    }
    foreach ($cas in @(0, '1 clic(s), 0 note(s), menu lu : True'), @(1, '2 clic(s), 1 note(s), menu lu : True'), @(9, '2 clic(s), 1 note(s), menu lu : False')) {
        $obtenu = & $jouerAssistant $cas[0]
        Verifier ($obtenu -ceq $cas[1]) "assistant, $($cas[0]) clic(s) perdu(s) par la page : $obtenu"
    }

    # Échap face à un dialogue qui l'ignore : preuves gardées avant de refermer, échec compté, touche jamais rejouée.
    $echap = $arbreOutils.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Fermer-ParEchap' }, $true)
    Verifier ($null -ne $echap) 'essai-bac-outils.ps1 ferme un dialogue par Échap'
    $jouerEchap = {
        param([bool]$obeit, [bool]$boutonMarche)
        Set-Variable -Name Montrer -Value $false
        $faux = @{ Ouvert = $true; Obeit = $obeit; Marche = $boutonMarche; Suite = New-Object Collections.Generic.List[string] }
        function Activer-Fenetre { $null = $faux }
        function Dire-Clavier { 'lu avant' }
        function Appuyer([string]$touches) { $faux.Suite.Add($touches); if ($faux.Obeit) { $faux.Ouvert = $false } }
        function Attendre([scriptblock]$condition) { return [bool](& $condition) }
        function Verifier([bool]$condition) { $faux.Suite.Add($(if ($condition) { 'OK' } else { 'ECHEC' })) }
        function Garder-Clavier([string]$nom, [string]$avant) { $faux.Suite.Add("$nom $avant, ouvert : $($faux.Ouvert)") }
        function Chercher-Actif { [pscustomobject]@{ Current = [pscustomobject]@{ BoundingRectangle = [pscustomobject]@{ X = 100; Y = 40; Top = 40; Width = 80; Height = 20 } } } }
        function Cliquer-Point([int]$x, [int]$y) { $faux.Suite.Add("clic $x,$y"); if ($faux.Marche) { $faux.Ouvert = $false } }
        . ([scriptblock]::Create($echap.Extent.Text))
        Fermer-ParEchap 'Échap le ferme' { -not $faux.Ouvert } '^Annuler$'
        $faux.Suite -join ' > '
    }
    foreach ($cas in @($true, $true, '{ESC} > OK'),
        @($false, $true, '{ESC} > ECHEC > clavier-echap lu avant, ouvert : True > clic 140,50 > OK'),
        @($false, $false, '{ESC} > ECHEC > clavier-echap lu avant, ouvert : True > clic 140,50 > ECHEC')) {
        $obtenu = & $jouerEchap $cas[0] $cas[1]
        Verifier ($obtenu -ceq $cas[2]) "Échap obéi : $($cas[0]), bouton qui marche : $($cas[1]) : $obtenu"
    }

    # Les touches retenues par la fenêtre interne de WebView2 : rendues avant l'appui, et toujours dites au bilan.
    $gestesTouches = foreach ($nom in 'Rendre-Clavier', 'Appuyer') {
        $arbreOutils.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $nom }, $true)
    }
    Verifier (@($gestesTouches | Where-Object { $_ }).Count -eq 2) 'essai-bac-outils.ps1 rend les touches à la page'
    Add-Type -AssemblyName System.Windows.Forms
    $jouerTouches = {
        param([string]$classe, [string]$ensuite)
        Set-Variable -Name Montrer -Value $false
        $faux = @{ Classe = $classe; Ensuite = $ensuite; Suite = New-Object Collections.Generic.List[string] }
        function Lire-Clavier { [pscustomobject]@{ Poignee = [IntPtr]7; Classe = $faux.Classe } }
        function Donner-ALaMere([IntPtr]$poignee) { $faux.Suite.Add("mère de $poignee"); $faux.Classe = $faux.Ensuite }
        function Noter([string]$message) { $faux.Suite.Add(($message -split ' : ')[-1]) }
        foreach ($geste in $gestesTouches) { . ([scriptblock]::Create($geste.Extent.Text)) }
        # Aucune touche : rien ne part vers la fenêtre ouverte sur ce poste.
        Appuyer '' 0
        $faux.Suite -join ' > '
    }
    foreach ($cas in @('Chrome_WidgetWin_1', '', ''),
        @('Chrome_RenderWidgetHostHWND', 'Chrome_WidgetWin_1', "mère de 7 > rendues à la page avant l'appui"),
        @('Chrome_RenderWidgetHostHWND', 'Chrome_RenderWidgetHostHWND', "mère de 7 > pas rendues, l'appui risque de se perdre")) {
        $obtenu = & $jouerTouches $cas[0] $cas[1]
        Verifier ($obtenu -ceq $cas[2]) "touches servies à $($cas[0]) : $(if ($obtenu) { $obtenu } else { 'rien à rendre' })"
    }

    # Un faux zip et un faux moteur : à blanc, rien n'est lancé.
    foreach ($nom in 'essai-bac-outils.ps1', 'essai-bac-passage.ps1') { Copy-Item -LiteralPath (Join-Path $racine "tools\$nom") -Destination $entreeBac }
    [IO.File]::WriteAllText((Join-Path $jetableBac 'moteur\msedgewebview2.exe'), 'faux')
    foreach ($numero in '1.0.0', '1.1.0') {
        $contenu = Join-Path $jetableBac "Aria-Essai-$numero"
        [void](New-Item -ItemType Directory -Path $contenu)
        [IO.File]::WriteAllText((Join-Path $contenu 'Aria-Essai.exe'), "faux $numero")
        [IO.File]::WriteAllText((Join-Path $contenu 'fichiers.txt'), 'Aria-Essai.exe')
        Compress-Archive -LiteralPath $contenu -DestinationPath (Join-Path $entreeBac "Aria-Essai-$numero.zip")
    }
    [IO.File]::WriteAllText((Join-Path $entreeBac 'passage.json'), (@{
                nom = 'Aria-Essai'; version = '1.1.0'; zip = 'Aria-Essai-1.1.0.zip'; versionAncienne = '1.0.0'; zipAncien = 'Aria-Essai-1.0.0.zip'; elevee = $false; etapes = @()
            } | ConvertTo-Json))
    # Windows PowerShell, le seul du bac.
    $jouerBlanc = {
        param([string]$dossier, [string[]]$options)
        $resultatsBlanc = Join-Path $jetableBac $dossier
        # Vaut pour ce bloc seul : en 5.1, une ligne d'erreur redirigée arrêterait tout.
        $ErrorActionPreference = 'Continue'
        & "$env:windir\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy RemoteSigned -File (Join-Path $entreeBac 'essai-bac-passage.ps1') -Resultats $resultatsBlanc -Moteur (Join-Path $jetableBac 'moteur') @options 2>&1 | Out-Null
        $chemin = Join-Path $resultatsBlanc 'resultats.txt'
        if (Test-Path -LiteralPath $chemin) { [IO.File]::ReadAllLines($chemin) }
    }
    $accent = New-Object Text.UTF8Encoding $true
    [IO.File]::WriteAllText((Join-Path $entreeBac 'essai-bac-appli.ps1'), "function Scenario-Appli { `$null = Aller 'Réglages'; Verifier `$true 'geste propre à l''appli' }", $accent)
    $blancBac = @(& $jouerBlanc 'blanc' @('-Montrer'))
    $jugeBlanc = Juger-Passage $blancBac -ABlanc
    Verifier $jugeBlanc.Reussi "l'essai à blanc va au bout, mise à jour comprise ($($jugeBlanc.Joues) contrôles prévus) $($jugeBlanc.Manques -join ' ; ')"
    Verifier (@($blancBac | Where-Object { $_ -match "geste propre à l'appli" }).Count -eq 1) "le scénario de l'appli est joué, accents compris"
    Verifier (@($blancBac | Where-Object { $_ -match ' OK ' }).Count -eq 0) "à blanc, aucun contrôle ne se dit réussi"
    Verifier (@($blancBac | Where-Object { $_ -match 'INFO  clavier-tab, (avant|après) : ' }).Count -eq 2) "un contrôle de Tab manqué note où allaient les touches, avant et après"
    Verifier (@($blancBac | Where-Object { $_ -match 'INFO  clavier-echap, (avant|après) : ' }).Count -eq 2) "un contrôle d'Échap manqué le note aussi"
    # « (à blanc) lancerait » : chaque exe visé est celui du faux poste.
    $lancements = @($blancBac | Where-Object { $_ -match 'lancerait' })
    Verifier ($lancements.Count -gt 5 -and @($lancements | Where-Object { $_ -notmatch 'faux-poste' }).Count -eq 0) "à blanc, aucun chemin du vrai poste n'est visé ($($lancements.Count) lancements)"

    # Deux installations ferment l'assistant dans tous les cas ; la réouverture et la mise à jour, seulement s'il revient.
    $compterFermetures = { param($lignes) @($lignes | Where-Object { $_ -match 'le menu se lit, assistant fermé' }).Count }
    [IO.File]::WriteAllText((Join-Path $entreeBac 'essai-bac-appli.ps1'), '$assistantRevient = $true', $accent)
    $revient = @(& $jouerBlanc 'revient' @('-Montrer'))
    $jugeRevient = Juger-Passage $revient -ABlanc
    Verifier ($jugeRevient.Reussi -and (& $compterFermetures $revient) -gt (& $compterFermetures $blancBac) + 1) "un assistant qui revient est refermé à chaque ouverture ($(& $compterFermetures $blancBac) fermetures sans lui, $(& $compterFermetures $revient) avec)"
    $jugesRetour = "l'assistant ne revient pas|sans repasser par l'assistant"
    Verifier (@($blancBac | Where-Object { $_ -match $jugesRetour }).Count -eq 2 -and @($revient | Where-Object { $_ -match $jugesRetour }).Count -eq 0) "son retour n'est un échec que pour une appli qui ne l'annonce pas"

    [IO.File]::WriteAllText((Join-Path $entreeBac 'essai-bac-appli.ps1'), 'function Scenario-Appli { Geste-Absent }', $accent)
    $fauteBac = Juger-Passage @(& $jouerBlanc 'faute' @('-Montrer')) -ABlanc
    Verifier (-not $fauteBac.Reussi -and "$($fauteBac.Manques)" -match 'Geste-Absent.*essai-bac-appli\.ps1, ligne 1') "une faute du scénario se voit à blanc, avec son fichier et sa ligne"
    Verifier $fauteBac.Fini "une étape ratée n'empêche pas les autres"
    $refuse = @(& $jouerBlanc 'refus' @())
    Verifier ($refuse.Count -eq 0 -and -not (Test-Path -LiteralPath (Join-Path $jetableBac 'refus'))) 'hors du bac, sans -Montrer, il refuse de partir'

    Write-Host "`n26. essai-sourdine.ps1 ne montre rien et ne laisse rien"
    $jetableSourd = Join-Path ([IO.Path]::GetTempPath()) "aria-modele-essai-$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    [void](New-Item -ItemType Directory -Path $jetableSourd)
    $copies += $jetableSourd
    $titreSourd = "Aria en sourdine $PID"
    $recherche = "[DllImport(`"user32.dll`", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string classe, string titre);"
    if (-not ('Aria.Chercheur' -as [type])) { Add-Type -Namespace Aria -Name Chercheur -MemberDefinition $recherche }
    # L'essai ouvre une fenêtre, dit s'il la voit, laisse un programme derrière lui et rend 7.
    $essaiSourd = Join-Path $jetableSourd 'essai.ps1'
    [IO.File]::WriteAllText($essaiSourd, @"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace Aria -Name Chercheur -MemberDefinition '$($recherche)'
`$fenetre = New-Object Windows.Forms.Form -Property @{ Text = '$titreSourd' }
`$fenetre.Show(); [Windows.Forms.Application]::DoEvents()
"vue d'où elle est, prête : `$([Aria.Chercheur]::FindWindow([NullString]::Value, '$titreSourd') -ne [IntPtr]::Zero)"
"empreinte : `$((Get-FileHash -LiteralPath '$jetableSourd\essai.ps1').Hash.Length)"
[IO.File]::WriteAllText('$jetableSourd\reste.txt', (Start-Process ping -ArgumentList '-n', '120', '127.0.0.1' -PassThru).Id)
`$fin = (Get-Date).AddSeconds(60)
while (-not (Test-Path -LiteralPath '$jetableSourd\regarde.txt') -and (Get-Date) -lt `$fin) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 100 }
exit 7
"@, (New-Object Text.UTF8Encoding $true))
    $sortieSourd = Join-Path $jetableSourd 'neuf\sortie.txt'
    $lancerSourd = {
        param([string]$commande, [int]$secondes)
        $arguments = '-NoProfile', '-File', "`"$(Join-Path $racine 'tools\essai-sourdine.ps1')`"", '-Commande', "`"$commande`"", '-Secondes', $secondes, '-Sortie', "`"$sortieSourd`""
        $lance = Start-Process -FilePath $hote -ArgumentList $arguments -WindowStyle Hidden -PassThru
        # Sans cette lecture, le code de retour se perd à la fin du processus.
        $null = $lance.Handle
        $lance
    }
    $sourd = & $lancerSourd "powershell -NoProfile -File $essaiSourd" 90
    $finSourd = (Get-Date).AddSeconds(60)
    while (-not (Test-Path -LiteralPath (Join-Path $jetableSourd 'reste.txt')) -and (Get-Date) -lt $finSourd) { Start-Sleep -Milliseconds 100 }
    $vueIci = [Aria.Chercheur]::FindWindow([NullString]::Value, $titreSourd) -ne [IntPtr]::Zero
    [IO.File]::WriteAllText((Join-Path $jetableSourd 'regarde.txt'), 'vu')
    $aFini = $sourd.WaitForExit(90000)
    $ditSourd = if (Test-Path -LiteralPath $sortieSourd) { Texte $jetableSourd 'neuf\sortie.txt' } else { '' }
    Verifier ($ditSourd -match "vue d'où elle est, prête : True") "l'essai voit sa fenêtre, et ses accents reviennent dans un dossier neuf"
    Verifier ($ditSourd -match 'empreinte : 64') 'Windows PowerShell garde ses commandes, même lancé depuis PowerShell 7'
    Verifier (-not $vueIci) "d'ici, elle ne se voit pas"
    Verifier ($aFini -and $sourd.ExitCode -eq 7) "son code de retour est rendu ($($sourd.ExitCode))"
    $resteSourd = [int][IO.File]::ReadAllText((Join-Path $jetableSourd 'reste.txt'))
    Verifier ($null -eq (Get-Process -Id $resteSourd -ErrorAction SilentlyContinue)) 'le programme laissé derrière est fermé'
    # Un nombre à lui : un autre passage de ces tests, à côté, a le sien.
    $nombre = 200 + $PID
    $sourd = & $lancerSourd "ping -n $nombre 127.0.0.1" 2
    $aFini = $sourd.WaitForExit(60000)
    Verifier ($aFini -and $sourd.ExitCode -ne 0) 'un essai trop long est arrêté, et compte un échec'
    Verifier (@(Get-CimInstance Win32_Process -Filter "Name='PING.EXE'" | Where-Object { "$($_.CommandLine)" -match "-n $nombre " }).Count -eq 0) 'avec ce qu''il avait lancé'
}
finally {
    foreach ($copie in $copies) {
        # Seulement les dossiers jetables créés par ce script.
        if ($copie -like '*aria-modele-essai-*' -and (Test-Path -LiteralPath $copie)) {
            Remove-Item -LiteralPath $copie -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

Write-Host ""
if ($echecs.Count -gt 0) {
    Write-Host "$($echecs.Count) contrôle(s) manqué(s)." -ForegroundColor Red
    exit 1
}
Write-Host "Tous les contrôles passent." -ForegroundColor Cyan
exit 0
