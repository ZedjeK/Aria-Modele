<#
.SYNOPSIS
Essaie une appli avec le socle de ce dossier, avant qu'une version ne le publie.

.DESCRIPTION
Fichier du dépôt modèle seulement : init.ps1 le supprime dans l'appli créée, avec .github\workflows\essai-applis.yml,
qui le lance sur chaque appli quand une PR monte la version du socle.

Une version publiée du socle ne se reprend pas : une appli qui ne compile plus avec elle attendrait la suivante. Ce
script copie l'appli dans un dossier jetable (.work\essai-appli), y met la crate et le paquet du socle d'ici à la place
de ceux qu'elle épingle, puis joue ses contrôles : types, tests et compilation de l'interface, clippy et tests du Rust.
L'appli ne change pas, ni dans son dossier, ni sur GitHub. npm et cargo téléchargent ce qui leur manque, comme pour ses
propres tests.

    .\tools\essayer-appli.ps1 -Appli ..\Aria-Scope                  sa branche main, telle que lue au dernier git fetch
    .\tools\essayer-appli.ps1 -Appli ..\Aria-Scope -Ref feat/tri    une autre branche, un tag ou un commit
    .\tools\essayer-appli.ps1 -Liste                                les applis sur le socle, d'après docs\APPLIS.md

Un contrôle manqué est rejoué avec le socle que l'appli épingle : s'il échouait déjà, ce socle n'y est pour rien, et
c'est dit. Le code de retour est 1 si ce socle casse au moins un contrôle.
#>
#Requires -Version 5.1
[CmdletBinding(DefaultParameterSetName = 'Essai')]
param(
    # Le dossier d'un clone de l'appli.
    [Parameter(Mandatory, ParameterSetName = 'Essai')]
    [ValidateNotNullOrEmpty()]
    [string]$Appli,

    # La branche, le tag ou le commit à essayer, tel que le clone le connaît.
    [Parameter(ParameterSetName = 'Essai')]
    [ValidatePattern('\A[^-\s]\S*\z')]
    [string]$Ref = 'origin/main',

    # Garde la copie, pour chercher la cause d'un échec : le prochain essai de l'appli la remplace.
    [Parameter(ParameterSetName = 'Essai')]
    [switch]$Garder,

    # Écrit seulement le nom des applis sur le socle, en JSON : le workflow en fait un job chacune.
    [Parameter(Mandatory, ParameterSetName = 'Liste')]
    [switch]$Liste
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$racine = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object Text.UTF8Encoding $false

# Les applis qui épinglent une version du socle : la quatrième colonne du tableau de docs\APPLIS.md.
function Lire-Flotte([string]$texte) {
    return @([regex]::Matches($texte, '(?m)^\|\s*(Aria-\w+)[^|\r\n]*\|[^|\r\n]*\|[^|\r\n]*\|\s*v\d+\.\d+\.\d+\s*\|') |
        ForEach-Object { $_.Groups[1].Value })
}

# Un manifeste Cargo dont la crate du socle vient d'un dossier, au lieu du tag que l'appli épingle ; le reste ne bouge pas.
function Pointer-Socle([string]$texte, [string]$crate) {
    return [regex]::Replace($texte, '(?m)^(\s*aria-coeur\s*=\s*\{)([^}]*\btag\s*=\s*"v\d[^}]*)\}', {
            param($trouve)
            $dedans = [regex]::Replace($trouve.Groups[2].Value, '\bgit\s*=\s*"[^"]*"\s*,?\s*', '')
            $dedans = [regex]::Replace($dedans, '\btag\s*=\s*"[^"]*"', "path = `"$crate`"")
            $trouve.Groups[1].Value + $dedans + '}'
        })
}

if ($Liste) {
    $applis = Lire-Flotte ([IO.File]::ReadAllText((Join-Path $racine 'docs\APPLIS.md'), [Text.Encoding]::UTF8))
    ConvertTo-Json -InputObject @($applis) -Compress
    return
}

foreach ($programme in 'git', 'npm', 'cargo') {
    if (-not (Get-Command $programme -ErrorAction SilentlyContinue)) { throw "$programme est introuvable." }
}
$clone = (Resolve-Path -LiteralPath $Appli).ProviderPath
$nom = Split-Path -Leaf $clone
$commit = git -C $clone rev-parse --verify --quiet "$Ref^{commit}"
if ($LASTEXITCODE -ne 0) { throw "« $Ref » est introuvable dans $clone. Relis GitHub d'abord : git -C `"$clone`" fetch" }

$travail = Join-Path $racine '.work\essai-appli'
$copie = Join-Path $travail $nom
$temoin = Join-Path $travail "$nom-temoin"
$journaux = Join-Path $travail "$nom-journaux"

function Supprimer([string]$chemin) {
    if (Test-Path -LiteralPath $chemin) { Remove-Item -LiteralPath $chemin -Recurse -Force }
}

# Lance un programme dans un dossier, toute sa sortie dans un journal ; vrai s'il réussit.
function Jouer([string]$dossier, [string]$journal, [string]$programme, [string[]]$arguments) {
    # Sous Windows PowerShell 5.1, la première ligne écrite sur la sortie d'erreur arrêterait tout : cargo et npm y
    # écrivent leur avancement. Ils écrivent en UTF-8, ce que la console ne sait pas d'elle-même.
    $ErrorActionPreference = 'Continue'
    $encodage = [Console]::OutputEncoding
    Push-Location -LiteralPath $dossier
    try {
        [Console]::OutputEncoding = $utf8
        # Une ligne vide de la sortie d'erreur, écrite en texte, deviendrait le nom de son type sous 5.1.
        & $programme @arguments 2>&1 |
            ForEach-Object { if ($_ -is [Management.Automation.ErrorRecord]) { $_.Exception.Message } else { "$_" } } |
            Out-File -LiteralPath $journal -Encoding utf8
        return $LASTEXITCODE -eq 0
    } finally {
        Pop-Location
        [Console]::OutputEncoding = $encodage
    }
}

function Exiger([string]$quoi, [string]$dossier, [string]$programme, [string[]]$arguments) {
    $journal = Join-Path $journaux 'preparation.log'
    if (Jouer $dossier $journal $programme $arguments) { return }
    Get-Content -LiteralPath $journal -Encoding UTF8 -Tail 30 | ForEach-Object { Write-Host "    $_" }
    throw "$quoi : échec. L'essai n'a pas pu commencer."
}

# L'appli au commit essayé, sans son historique, et ses modules npm. Une archive : le clone n'est que lu.
function Copier-Appli([string]$vers) {
    Supprimer $vers
    $zip = "$vers.zip"
    git -C $clone archive --format=zip "--output=$zip" $commit
    if ($LASTEXITCODE -ne 0) { throw "L'archive de $nom n'a pas pu être faite." }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $vers)
    Remove-Item -LiteralPath $zip
    Exiger 'npm ci' (Join-Path $vers 'interface') 'npm' @('ci', '--no-audit', '--no-fund')
}

# Met la crate et le paquet d'ici à la place de ceux qu'épingle la copie, et vérifie que les deux sont pris.
function Poser-Socle([string]$vers) {
    $crate = (Join-Path $racine 'socle\coeur').Replace('\', '/')
    $pris = 0
    foreach ($manifeste in Get-ChildItem -LiteralPath $vers -Recurse -File -Filter Cargo.toml) {
        if ($manifeste.FullName -match '\\(node_modules|target)\\') { continue }
        $avant = [IO.File]::ReadAllText($manifeste.FullName)
        $apres = Pointer-Socle $avant $crate
        if ($apres -ceq $avant) { continue }
        [IO.File]::WriteAllText($manifeste.FullName, $apres, $utf8)
        $pris++
    }
    if ($pris -eq 0) { throw "$nom n'est pas sur le socle : aucun de ses Cargo.toml ne prend aria-coeur par un tag." }

    # Le paquet tel qu'une version le publierait. --no-save : le verrou de l'appli reste le sien.
    $source = Join-Path $racine 'socle\interface'
    $paquets = Join-Path $journaux 'paquet'
    [void](New-Item -ItemType Directory -Path $paquets -Force)
    Exiger 'npm pack' $source 'npm' @('pack', '--pack-destination', $paquets)
    $paquet = @(Get-ChildItem -LiteralPath $paquets -Filter 'aria-interface-*.tgz')
    if ($paquet.Count -ne 1) { throw "npm pack a donné $($paquet.Count) paquet(s) au lieu d'un." }
    Exiger 'npm install' (Join-Path $vers 'interface') 'npm' @('install', '--no-save', '--no-audit', '--no-fund', $paquet[0].FullName)

    # Même numéro que la version épinglée, npm pourrait garder celle-ci : l'essai ne prouverait rien.
    $pose = Join-Path $vers 'interface\node_modules\aria-interface'
    foreach ($fichier in Get-ChildItem -LiteralPath (Join-Path $source 'src') -Recurse -File) {
        if ($fichier.Name -like '*.test.ts') { continue }
        $jumeau = Join-Path $pose $fichier.FullName.Substring($source.Length + 1)
        if (-not (Test-Path -LiteralPath $jumeau) -or (Get-FileHash -LiteralPath $jumeau).Hash -ne (Get-FileHash -LiteralPath $fichier.FullName).Hash) {
            throw "npm n'a pas pris le paquet d'ici : $($fichier.Name) n'est pas le même dans la copie."
        }
    }
}

$controles = @(
    @{ Nom = "interface, types"; Dans = 'interface'; Programme = 'npm'; Arguments = @('run', 'check') }
    @{ Nom = "interface, tests"; Dans = 'interface'; Programme = 'npm'; Arguments = @('test') }
    @{ Nom = "interface, compilation"; Dans = 'interface'; Programme = 'npm'; Arguments = @('run', 'build') }
    @{ Nom = 'Rust, clippy'; Dans = '.'; Programme = 'cargo'; Arguments = @('clippy', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings') }
    @{ Nom = 'Rust, tests'; Dans = '.'; Programme = 'cargo'; Arguments = @('test', '--workspace', '--all-features') }
)

# Joue des contrôles dans une copie, dit chacun, et rend ceux qui manquent.
function Controler([string]$dossier, [object[]]$aJouer, [string]$prefixe) {
    foreach ($c in $aJouer) {
        $journal = Join-Path $journaux ("$prefixe$($c.Nom)".Replace(', ', '-').Replace(' ', '-') + '.log')
        $debut = Get-Date
        $passe = Jouer (Join-Path $dossier $c.Dans) $journal $c.Programme $c.Arguments
        Write-Host ('  {0} {1} ({2:n0} s)' -f $(if ($passe) { 'OK    ' } else { 'ÉCHEC ' }), $c.Nom, ((Get-Date) - $debut).TotalSeconds)
        if ($passe) { continue }
        Get-Content -LiteralPath $journal -Encoding UTF8 -Tail 40 | ForEach-Object { Write-Host "    $_" }
        $c
    }
}

$casses = @()
Supprimer $journaux
[void](New-Item -ItemType Directory -Path $journaux -Force)
try {
    $version = [regex]::Match([IO.File]::ReadAllText((Join-Path $racine 'socle\coeur\Cargo.toml')), '(?m)^version = "([^"]+)"').Groups[1].Value
    Write-Host "$nom ($Ref, $($commit.Substring(0, 7))) avec le socle d'ici ($version)"
    Copier-Appli $copie
    Poser-Socle $copie
    $manques = @(Controler $copie $controles '')
    if ($manques.Count -gt 0) {
        Write-Host "Les mêmes, avec le socle que $nom épingle"
        # Deux compilations de Tauri ne tiennent pas toujours sur le disque d'un runner.
        if (-not $Garder) { Supprimer (Join-Path $copie 'target') }
        Copier-Appli $temoin
        # Sans interface compilée, le Rust de la copie témoin ne compilerait pas : l'exe l'embarque.
        if (@($manques | Where-Object { $_.Programme -eq 'cargo' }).Count -gt 0) {
            [void](Jouer (Join-Path $temoin 'interface') (Join-Path $journaux 'temoin-compilation.log') 'npm' @('run', 'build'))
        }
        $deja = @(Controler $temoin $manques 'temoin-' | ForEach-Object { $_.Nom })
        $casses = @($manques | Where-Object { $deja -notcontains $_.Nom } | ForEach-Object { $_.Nom })
        if ($deja.Count -gt 0) { Write-Warning "$nom échouait déjà, sans ce socle : $($deja -join ' ; ')." }
    }
} finally {
    if (-not $Garder) { Supprimer $copie; Supprimer $temoin }
}

if ($casses.Count -gt 0) {
    Write-Host "Ce socle casse $nom : $($casses -join ' ; '). Journaux : $journaux"
    exit 1
}
Supprimer $journaux
Write-Host "$nom : rien ne casse avec ce socle."
exit 0
