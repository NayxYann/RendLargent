# Essai réel de l'installeur sur une machine Windows (lancé par la CI) :
# installer, démarrer, fermer, mettre à jour, désinstaller en gardant les
# données, réinstaller, puis tout supprimer.
#   pwsh packaging/windows/essai.ps1 -Setup dist\RendLargent-0.0.1-windows-setup.exe
# À ne pas lancer sur un ordinateur où RendLargent contient un vrai budget.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Réservé à la CI : cet essai supprime les données de RendLargent.' }

$app = "$env:LOCALAPPDATA\Programs\RendLargent"
$exe = "$app\rendlargent.exe"
$data = "$env:APPDATA\RendLargent"
$log = "$data\rendlargent.log"

function Check($ok, $what) { if (-not $ok) { throw "ÉCHEC : $what" }; Write-Host "ok  $what" }
function Wait-For([scriptblock]$test, $what, $seconds = 90) {
  for ($i = 0; $i -lt $seconds * 2; $i++) { if (& $test) { Write-Host "ok  $what"; return }; Start-Sleep -Milliseconds 500 }
  if (Test-Path $log) { Get-Content $log }
  throw "ÉCHEC (délai dépassé) : $what"
}
function Count($text) { if (Test-Path $log) { @(Select-String -Path $log -Pattern $text -SimpleMatch).Count } else { 0 } }
function Running { [bool](Get-Process rendlargent -ErrorAction SilentlyContinue) }
function Install($label) {
  $before = Count 'interface prête'
  $p = Start-Process $Setup -ArgumentList '/SILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru
  $p.WaitForExit()
  Check ($p.ExitCode -eq 0) "$label (code $($p.ExitCode))"
  Wait-For { (Count 'interface prête') -gt $before } "$label : RendLargent démarre et affiche son interface"
}
function Close-App {
  $before = Count 'fermeture'
  Get-Process rendlargent | ForEach-Object { [void]$_.CloseMainWindow() }
  Wait-For { -not (Running) } 'fermeture propre' 20
  Check ((Count 'fermeture') -gt $before) 'fermeture notée au journal'
}
function Uninstall { Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES'; Wait-For { -not (Test-Path $exe) } 'programme retiré' 60; Start-Sleep 3 }

Install 'première installation'
Check (Test-Path "$data\budget.db") 'budget créé'
Check (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\RendLargent.lnk") 'raccourci du menu Démarrer'
# Installation silencieuse (mises à jour) : l'icône du bureau ne revient pas toute seule.
Check (-not (Test-Path "$([Environment]::GetFolderPath('Desktop'))\RendLargent.lnk")) "pas d'icône du bureau imposée"
Start-Sleep 3
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$image = New-Object System.Drawing.Bitmap $b.Width, $b.Height
[System.Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
$image.Save("$PWD\dist\ecran.png")

# Un second lancement ne doit pas ouvrir une seconde copie.
Start-Process $exe; Start-Sleep 4
Check (@(Get-Process rendlargent).Count -eq 1) 'une seule fenêtre à la fois'

Close-App
Check (@(Get-ChildItem "$data\sauvegardes\auto-*.rendlargent").Count -eq 1) 'copie du jour'

# L'application installée, pilotée comme par un utilisateur. La porte de débogage
# de WebView2 est ouverte par une stratégie de cette machine d'essai : le
# programme livré, lui, ne sait pas l'ouvrir.
$policy = 'HKLM:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
function Screen($step) {
  $closed = Count 'fermeture'
  # Les processus d'affichage du lancement précédent s'arrêtent un peu après.
  Wait-For { -not (Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -match 'rendlargent') } 'affichage précédent arrêté' 60
  New-Item $policy -Force | Out-Null
  Set-ItemProperty $policy 'rendlargent.exe' '--remote-debugging-port=9333'
  $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9333'
  Start-Process $exe
  node ui/tests/windows.mjs $step
  $ok = $LASTEXITCODE -eq 0
  Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
  Remove-Item $policy -Recurse
  if (-not $ok) {
    if (Test-Path $log) { Get-Content $log }
    Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -notmatch '--type=' | ForEach-Object { Write-Host $_.CommandLine }
    throw "ÉCHEC : parcours $step"
  }
  Wait-For { -not (Running) } "parcours $step : toutes les fenêtres sont fermées" 30
  Check ((Count 'fermeture') -gt $closed) "parcours $step : fermeture propre"
}
Screen 'premier'
Screen 'retour'
$hash = (Get-FileHash "$data\budget.db").Hash

Install 'mise à jour par-dessus'
Close-App
Check ((Get-FileHash "$data\budget.db").Hash -eq $hash) 'budget intact après mise à jour'

Uninstall
Check (Test-Path "$data\budget.db") 'budget gardé après désinstallation'

Install 'réinstallation'
Close-App
Check ((Get-FileHash "$data\budget.db").Hash -eq $hash) 'budget retrouvé après réinstallation'
Set-Content "$data\desinstallation-complete" '1'
Uninstall
Wait-For { -not (Test-Path $data) } 'tout supprimé quand on le demande' 20
Check (-not (Test-Path "$env:LOCALAPPDATA\io.github.nayxyann.rendlargent")) "cache d'affichage supprimé"
Write-Host 'Essai réussi.'
