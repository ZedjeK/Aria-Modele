<#
.SYNOPSIS
Débloque les PR « Monter le socle » de la flotte : celles dont les checks de PR n'ont rien exécuté sont fermées puis
rouvertes depuis ton compte, pour que leurs workflows repartent sous ton nom.

.DESCRIPTION
Fichier du dépôt modèle seulement : init.ps1 le retire de l'appli créée.

Une PR ouverte par le jeton d'Actions reçoit des runs « pull_request » attribués au bot, qui n'exécutent rien
(conclusion action_required, ou failure sans job). Ils retiennent la PR même quand les runs lancés par le workflow sont
verts. Fermer puis rouvrir la PR depuis un compte d'utilisateur relance ces workflows sous son nom (issue #378).

Le script lit les applis (dépôts publics et non archivés du propriétaire du modèle, « Aria-* », modèle exclu), garde
les PR ouvertes par github-actions[bot] dont le titre commence par « Monter le socle à v », et juge chacune sur les
runs de sa tête : « bloquée » si un run pull_request du bot a fini sans rien exécuter et qu'aucun run pull_request
lancé par quelqu'un d'autre n'est venu après. Il affiche le plan, puis ferme et rouvre les PR bloquées après ton
accord. Il ne fusionne rien, ne change aucun réglage et ne touche à aucune autre PR.

    .\tools\debloquer-montees.ps1              le plan, puis la question
    .\tools\debloquer-montees.ps1 -Montrer     essai à blanc : le plan seul, rien n'est écrit
    .\tools\debloquer-montees.ps1 -Oui         sans la question (tâche planifiée, console non interactive)

Retour arrière : rien à défaire. Une PR rouverte garde sa branche, ses commits et son numéro ; si la réouverture
échouait, « gh pr reopen <n> --repo <dépôt> » la rouvre.
#>
#Requires -Version 5.1
[CmdletBinding()]
param(
    # Le dépôt modèle, « propriétaire/nom » : son propriétaire donne la liste des applis.
    [ValidatePattern('\A[\w.-]+/[\w.-]+\z')]
    [string]$Modele = 'ZedjeK/Aria-Modele',

    # Essai à blanc : le plan seul, rien n'est fermé ni rouvert.
    [switch]$Montrer,

    # Tient l'accord pour donné : sous un PowerShell non interactif, la question ne peut pas se poser.
    [switch]$Oui
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Ce que le bot d'Actions écrit comme auteur d'une PR ou d'un run.
$bot = 'github-actions[bot]'

# Juge une PR de montée d'après les runs de sa tête (objets de l'API actions/runs : event, conclusion, status, id,
# triggering_actor.login), sans rien lire ni écrire. Rend « bloquée », « en cours » ou « libre », avec la raison.
function Juger-Montee([object[]]$runs) {
    $deLaPr = @(@($runs) | Where-Object { $_ -and "$($_.event)" -eq 'pull_request' })
    $parLeBot = @($deLaPr | Where-Object { "$($_.triggering_actor.login)" -eq $bot })
    $morts = @($parLeBot | Where-Object { "$($_.status)" -eq 'completed' -and @('action_required', 'failure', 'startup_failure') -contains "$($_.conclusion)" })
    if ($morts.Count -eq 0) {
        if (@($deLaPr | Where-Object { "$($_.status)" -ne 'completed' }).Count -gt 0) {
            return [pscustomobject]@{ Etat = 'en cours'; Raison = 'des checks de PR tournent' }
        }
        return [pscustomobject]@{ Etat = 'libre'; Raison = 'aucun run de PR du bot resté sans rien exécuter' }
    }
    # Un run de PR lancé par quelqu'un d'autre après le dernier run mort du bot : la PR a déjà été relancée.
    $dernierMort = ($morts | Measure-Object -Property id -Maximum).Maximum
    $relances = @($deLaPr | Where-Object { "$($_.triggering_actor.login)" -ne $bot -and [long]$_.id -gt [long]$dernierMort })
    if ($relances.Count -gt 0) {
        return [pscustomobject]@{ Etat = 'libre'; Raison = "déjà relancée par $($relances[0].triggering_actor.login)" }
    }
    $noms = @($morts | ForEach-Object { "$($_.name) ($($_.conclusion))" }) -join ', '
    return [pscustomobject]@{ Etat = 'bloquée'; Raison = "runs de PR du bot sans rien exécuté : $noms" }
}

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw 'gh est introuvable : ce script lit et écrit GitHub par gh.' }

# Une lecture de l'API de GitHub (GET seulement) ; les objets d'un tableau, ou $null si la lecture échoue. Sous
# PowerShell 5.1, une sortie d'erreur de gh redirigée arrêterait le script : on lit son code de retour à la place. La
# sortie de gh est en UTF-8 : sans le dire à la console, « Monter le socle à v » ne se reconnaîtrait pas sous 5.1.
function Lire-Liste([string]$adresse, [string]$champ) {
    $filtre = if ($champ) { ".$champ[]" } else { '.[]' }
    $encodage = [Console]::OutputEncoding
    $ErrorActionPreference = 'Continue'
    try {
        [Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
        $tout = @(& gh api --method GET $adresse --jq "$filtre | @json" 2>&1)
        $code = $LASTEXITCODE
    }
    finally { [Console]::OutputEncoding = $encodage }
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { return $null }
    return , @($tout | Where-Object { $_ -isnot [Management.Automation.ErrorRecord] -and "$_" } | ForEach-Object { "$_" | ConvertFrom-Json })
}

# Une écriture par gh ; lève une erreur avec ce qu'il a dit s'il échoue.
function Lancer-Gh([string[]]$arguments) {
    $ErrorActionPreference = 'Continue'
    $tout = @(& gh @arguments 2>&1)
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "gh $($arguments -join ' ') a échoué (code $code) : $($tout -join ' ')" }
}

$proprietaire = $Modele.Split('/')[0]
$depots = Lire-Liste "users/$proprietaire/repos?type=owner&per_page=100"
if ($null -eq $depots) { throw "La liste des dépôts de $proprietaire ne se lit pas." }
$applis = @($depots | Where-Object {
        -not $_.private -and -not $_.archived -and $_.name.StartsWith('Aria-') -and $_.full_name -ne $Modele
    } | Sort-Object name)

$bloquees = New-Object Collections.Generic.List[object]
foreach ($appli in $applis) {
    $depot = $appli.full_name
    $demandes = Lire-Liste "repos/$depot/pulls?state=open&per_page=100"
    if ($null -eq $demandes) { Write-Warning "$depot : PR illisibles, appli sautée."; continue }
    $montees = @($demandes | Where-Object { "$($_.user.login)" -eq $bot -and "$($_.title)".StartsWith('Monter le socle à v') })
    foreach ($pr in $montees) {
        $runs = Lire-Liste "repos/$depot/actions/runs?head_sha=$($pr.head.sha)&per_page=100" 'workflow_runs'
        if ($null -eq $runs) { Write-Warning "$depot#$($pr.number) : runs illisibles, PR sautée."; continue }
        $jugement = Juger-Montee $runs
        Write-Host ("  {0}#{1}  {2}  {3}  ({4})" -f $depot, $pr.number, $pr.title, $jugement.Etat, $jugement.Raison)
        if ($jugement.Etat -eq 'bloquée') { $bloquees.Add([pscustomobject]@{ Depot = $depot; Numero = $pr.number }) }
    }
}

if ($bloquees.Count -eq 0) {
    Write-Host 'Aucune PR de montée bloquée : rien à faire.'
    return
}
Write-Host ''
Write-Host "$($bloquees.Count) PR de montée à fermer puis rouvrir depuis ton compte."
if ($Montrer) {
    Write-Host 'Essai à blanc : rien n''a été modifié.'
    return
}
if (-not $Oui) {
    try { $reponse = "$(Read-Host 'Fermer puis rouvrir ces PR ? (o/N)')".Trim() }
    catch { throw 'La question ne peut pas se poser ici : relance avec -Oui.' }
    if ($reponse -notin 'o', 'O', 'oui', 'Oui') {
        Write-Host 'Annulé : rien n''a été modifié.'
        return
    }
}
foreach ($pr in $bloquees) {
    $numero = "$($pr.Numero)"
    Lancer-Gh @('pr', 'close', $numero, '--repo', $pr.Depot)
    Lancer-Gh @('pr', 'reopen', $numero, '--repo', $pr.Depot)
    Write-Host "  $($pr.Depot)#$numero fermée puis rouverte : ses checks repartent sous ton nom."
}
Write-Host 'Terminé. Relance avec -Montrer dans quelques minutes : chaque PR doit être « en cours » ou « libre ».'
