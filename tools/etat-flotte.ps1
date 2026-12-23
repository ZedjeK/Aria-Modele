<#
.SYNOPSIS
État de la flotte : pour chaque appli publique de la famille, retard sur le socle et sa PR de montée, modules activés,
droits administrateur, workflows absents, PR Dependabot ouvertes, ruleset de la branche par défaut, dernière analyse
CodeQL, dernière version publiée.

.DESCRIPTION
Fichier du dépôt modèle seulement : init.ps1 le retire de l'appli créée.

Lecture seule : le script ne fait que des lectures (GET) de l'API de GitHub par gh, et n'écrit rien, ni sur GitHub ni
sur le disque. Les applis sont les dépôts du propriétaire du modèle dont le nom commence par « Aria- », publics et non
archivés, modèle exclu. Un dépôt privé est écarté par sa visibilité, sans être lu ni nommé.

Socle : la version qu'épingle l'appli (tag d'aria-coeur dans ses Cargo.toml), et la dernière publiée si c'en est une
autre ; « en retard » au-delà d'une version mineure. Montee : la version que vise la PR « Monter le socle » ouverte,
« périmée » si une plus récente est sortie : elle ne sera jamais fusionnée. Fichiers : les fichiers du socle commun
absents ou différents de ceux du modèle au tag épinglé, et non à la pointe de sa branche ; ce qui a changé depuis viendra
avec la montée. Workflows : ceux que init.ps1 pose et que l'appli n'a pas ; ils ont des marqueurs, donc seule leur
présence se vérifie. Modules : les fonctions d'aria-coeur activées. Droits : sans, à la demande (module droits), ou
administrateur en permanence. Une valeur qui ne se lit pas (accès refusé, API indisponible) s'affiche « non lu ».

    .\tools\etat-flotte.ps1
    .\tools\etat-flotte.ps1 | Format-Table -AutoSize
    .\tools\etat-flotte.ps1 -Modele proprietaire/nom
#>
#Requires -Version 5.1
[CmdletBinding()]
param(
    # Le dépôt modèle, « propriétaire/nom » : son socle sert de référence, son propriétaire donne la liste des applis.
    [ValidatePattern('\A[\w.-]+/[\w.-]+\z')]
    [string]$Modele = 'ZedjeK/Aria-Modele'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw 'gh est introuvable : ce script lit GitHub par gh.' }

# La lecture du tag épinglé et de la liste du socle : les mêmes règles que « Monter le socle ».
. (Join-Path $PSScriptRoot 'monter-socle.ps1')

# Une lecture de l'API de GitHub (GET seulement) ; les lignes de la réponse, ou $null si la lecture échoue. Sous
# PowerShell 5.1, une sortie d'erreur de gh redirigée arrêterait le script : on lit son code de retour à la place.
function Lire-GitHub([string]$adresse, [string]$filtre) {
    $arguments = @('api', '--method', 'GET', $adresse)
    if ($filtre) { $arguments += '--jq', $filtre }
    $ErrorActionPreference = 'Continue'
    $tout = @(& gh @arguments 2>&1)
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { return $null }
    return , @($tout | Where-Object { $_ -isnot [Management.Automation.ErrorRecord] } | ForEach-Object { "$_" })
}

# Le texte d'un fichier d'un dépôt, fins de ligne ramenées à LF ; $null s'il n'existe pas ou ne se lit pas. Le contenu
# arrive en base64 : aucun accent ne dépend de l'encodage de la console.
function Lire-Fichier([string]$depot, [string]$chemin) {
    $lignes = Lire-GitHub "repos/$depot/contents/$chemin" '.content'
    if ($null -eq $lignes) { return $null }
    $octets = [Convert]::FromBase64String(($lignes -join ''))
    return (New-Object Text.UTF8Encoding($false)).GetString($octets).Replace("`r`n", "`n")
}

# L'empreinte git de chaque fichier d'un dépôt à une branche ou un tag, par chemin : une lecture au lieu d'une par
# fichier. $null si l'arbre ne se lit pas, ou pas en entier.
function Lire-Arbre([string]$depot, [string]$ref) {
    $lignes = Lire-GitHub "repos/$depot/git/trees/$([uri]::EscapeDataString($ref))?recursive=1" '{truncated, tree: [.tree[] | {path, sha}]}'
    if ($null -eq $lignes) { return $null }
    $reponse = ($lignes -join '') | ConvertFrom-Json
    if ($reponse.truncated) { return $null }
    $arbre = New-Object 'Collections.Generic.Dictionary[string,string]' ([StringComparer]::Ordinal)
    foreach ($element in $reponse.tree) { $arbre[$element.path] = $element.sha }
    return , $arbre
}

# Le socle du modèle à un tag : l'empreinte de chaque fichier de la liste. Lu une fois par tag, partagé par les applis.
$socles = @{}
function Lire-SocleDuTag([string]$tag) {
    if ($socles.ContainsKey($tag)) { return $socles[$tag] }
    $liste = Lire-Fichier $Modele "tools/socle.txt?ref=$([uri]::EscapeDataString($tag))"
    $arbre = Lire-Arbre $Modele $tag
    $socle = $null
    if ($null -ne $liste -and $null -ne $arbre) {
        $socle = @{}
        foreach ($chemin in (Lire-ListeSocle $liste.TrimStart([char]0xFEFF))) {
            if (-not $arbre.ContainsKey($chemin)) { throw "Le modèle liste $chemin dans son socle de $tag, mais ne l'a pas." }
            $socle[$chemin] = $arbre[$chemin]
        }
    }
    $socles[$tag] = $socle
    return $socle
}

# Combien de fichiers du socle manquent à l'arbre d'une appli, ou y diffèrent.
function Compter-Retard($socle, $arbre) {
    return @($socle.Keys | Where-Object { -not $arbre.ContainsKey($_) -or $arbre[$_] -cne $socle[$_] }).Count
}

# Le texte de chaque Cargo.toml d'une appli ; $null si l'un d'eux ne se lit pas.
function Lire-Manifeste([string]$depot, $arbre) {
    if ($null -eq $arbre) { return $null }
    $textes = New-Object Collections.Generic.List[string]
    foreach ($chemin in @($arbre.Keys | Where-Object { ($_ -split '/')[-1] -ceq 'Cargo.toml' })) {
        $texte = Lire-Fichier $depot $chemin
        if ($null -eq $texte) { return $null }
        $textes.Add($texte)
    }
    return , $textes.ToArray()
}

# La version du socle qu'épingle une appli, d'après tous ses Cargo.toml : X.Y.Z, « aucun », « plusieurs » ou « non lu ».
function Lire-VersionEpinglee($textes) {
    if ($null -eq $textes) { return 'non lu' }
    $versions = @($textes | ForEach-Object { Lire-VersionsDuTexte $_ } | Select-Object -Unique)
    if ($versions.Count -eq 0) { return 'aucun' }
    if ($versions.Count -gt 1) { return 'plusieurs' }
    return $versions[0]
}

# Les modules du socle qu'une appli active, toutes ses crates réunies.
function Lire-Module($textes) {
    return @($textes | ForEach-Object { [regex]::Matches($_, '(?m)^\s*aria-coeur\s*=\s*\{[^}]*?\bfeatures\s*=\s*\[([^\]]*)\]') } |
        ForEach-Object { [regex]::Matches($_.Groups[1].Value, '"([\w-]+)"') } | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
}

# La version épinglée face à la dernière publiée (vX.Y.Z ; vide si elle ne se lit pas).
function Dire-Socle([string]$epinglee, [string]$derniere) {
    if (-not $derniere -or $derniere -eq "v$epinglee") { return "v$epinglee" }
    $ici = [version]$epinglee
    $la = [version]$derniere.TrimStart('v')
    $loin = $la.Major -gt $ici.Major -or ($la.Major -eq $ici.Major -and $la.Minor - $ici.Minor -gt 1)
    return "v$epinglee$(if ($loin) { ', en retard' }) (dernière : $derniere)"
}

# Les PR « Monter le socle » ouvertes, d'après la branche que ce workflow leur donne.
function Dire-Montee($demandes, [string]$derniere) {
    $visees = @($demandes | ForEach-Object { if ($_.head.ref -cmatch '\Adeps/socle-(v\d+\.\d+\.\d+)\z') { $Matches[1] } })
    if ($visees.Count -eq 0) { return 'aucune' }
    return @($visees | ForEach-Object { "$_$(if ($derniere -and $_ -ne $derniere) { ' périmée' })" }) -join ', '
}

# Les workflows que init.ps1 pose dans une appli : tous là, ou ceux qu'elle n'a pas.
function Dire-Workflow($arbre) {
    if ($null -eq $arbre) { return 'non lu' }
    $absents = @('tests', 'codeql', 'release', 'monter-socle' | Where-Object { -not $arbre.ContainsKey(".github/workflows/$_.yml") })
    if ($absents.Count -eq 0) { return 'complets' }
    return "sans $($absents -join ', ')"
}

# Comment une appli agit en administrateur, d'après ses modules et le texte de son point d'entrée.
function Dire-Droit([string[]]$modules, $principal) {
    if ($modules -notcontains 'droits') { return 'sans' }
    if ($null -eq $principal) { return 'non lu' }
    if ($principal -match '(?m)^\s*\.elevee_en_permanence\(\)') { return 'en permanence' }
    return 'à la demande'
}

# Les éléments d'une réponse en tableau, un objet par élément ; $null si la lecture échoue. Les filtres passés à gh
# n'ont jamais de guillemets doubles : Windows PowerShell 5.1 les perdrait en appelant un programme natif. Le tri se
# fait ici.
function Lire-Liste([string]$adresse) {
    $lignes = Lire-GitHub $adresse '.[]'
    if ($null -eq $lignes) { return $null }
    return , @($lignes | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json })
}

# Les applis : dépôts publics et non archivés du propriétaire, « Aria-* », modèle exclu.
$proprietaire = $Modele.Split('/')[0]
$depots = Lire-Liste "users/$proprietaire/repos?type=owner&per_page=100"
if ($null -eq $depots) { throw "La liste des dépôts de $proprietaire ne se lit pas." }
$applis = @($depots | Where-Object {
        -not $_.private -and -not $_.archived -and $_.name.StartsWith('Aria-') -and $_.full_name -ne $Modele
    } | Sort-Object name)

$derniere = (Lire-GitHub "repos/$Modele/releases/latest" '.tag_name') -join ''

foreach ($appli in $applis) {
    $depot = $appli.full_name

    # Socle : la version épinglée, puis les fichiers communs comparés à ceux du modèle à cette version.
    $arbreAppli = Lire-Arbre $depot $appli.default_branch
    $manifestes = Lire-Manifeste $depot $arbreAppli
    $epinglee = Lire-VersionEpinglee $manifestes
    $etatSocle = $epinglee
    $etatFichiers = if ($epinglee -eq 'non lu') { 'non lu' } else { 'sans objet' }
    if ($epinglee -match '^\d') {
        $etatSocle = Dire-Socle $epinglee $derniere
        $socle = Lire-SocleDuTag "v$epinglee"
        $etatFichiers = 'non lu'
        if ($null -ne $socle) {
            $retard = Compter-Retard $socle $arbreAppli
            $etatFichiers = if ($retard -eq 0) { 'à jour' } else { "$retard en retard" }
        }
    }

    $modules = @(Lire-Module $manifestes)
    $principal = if ($modules -contains 'droits') { Lire-Fichier $depot 'appli/src/main.rs' }

    $demandes = Lire-Liste "repos/$depot/pulls?state=open&per_page=100"
    $dependabot = if ($null -eq $demandes) { 'non lu' }
    else { "$(@($demandes | Where-Object { $_.user.login -eq 'dependabot[bot]' }).Count) PR" }

    $regles = Lire-Liste "repos/$depot/rules/branches/$($appli.default_branch)"
    $exiges = @($regles | Where-Object { $_ -and $_.type -eq 'required_status_checks' } |
        ForEach-Object { $_.parameters.required_status_checks } | ForEach-Object { $_.context })
    $etatRuleset = if ($null -eq $regles) { 'non lu' }
    elseif (@($regles).Count -eq 0) { 'aucun' }
    elseif ($exiges -contains 'tests') { 'tests exigé' }
    else { 'tests non exigé' }

    $analyses = Lire-Liste "repos/$depot/code-scanning/analyses?per_page=1"
    $codeql = if ($null -eq $analyses) { 'non lu' }
    elseif (@($analyses).Count -eq 0) { 'aucune' }
    # PowerShell 7 lit déjà la date dans le JSON, Windows PowerShell 5.1 garde le texte.
    else { ([datetime]@($analyses)[0].created_at).ToString('yyyy-MM-dd') }

    $version = Lire-GitHub "repos/$depot/releases/latest" '.tag_name'

    [pscustomobject]@{
        Appli      = $appli.name
        Stack      = if ($appli.language) { $appli.language } else { 'inconnue' }
        Version    = if ($null -eq $version) { 'aucune' } else { $version -join '' }
        Socle      = $etatSocle
        Montee     = if ($null -eq $demandes) { 'non lu' } else { Dire-Montee $demandes $derniere }
        Fichiers   = $etatFichiers
        Workflows  = Dire-Workflow $arbreAppli
        Modules    = if ($null -eq $manifestes) { 'non lu' } elseif ($modules.Count -eq 0) { 'aucun' } else { $modules -join ', ' }
        Droits     = if ($null -eq $manifestes) { 'non lu' } else { Dire-Droit $modules $principal }
        Dependabot = $dependabot
        Ruleset    = $etatRuleset
        CodeQL     = $codeql
    }
}
