# Signature des nouvelles versions de bBrowser.
#
#   tools\signature.ps1 -Creer            une seule fois : crée la clé sur ce PC et écrit sa partie publique
#   tools\signature.ps1 -Signer 0.3.0     après la publication : signe la version et envoie la signature
#   tools\signature.ps1 -Essai            une clé jetable et une signature, pour les tests
#
# La clé reste dans le coffre de Windows de cette session : ni dans le dossier, ni sur GitHub.
param([switch]$Creer, [string]$Signer, [switch]$Essai, [string]$Depot = 'MasterBougli/bBrowser')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Core
$nom = 'bBrowser mises a jour'
$racine = Split-Path $PSScriptRoot
$fichierCle = Join-Path $racine 'assets\update-key.txt'

function Get-Public($cle) { [Convert]::ToBase64String($cle.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)) }
function Get-Signature($cle, [string]$version, [string]$empreinte) {
  $ecdsa = New-Object Security.Cryptography.ECDsaCng $cle
  $ecdsa.HashAlgorithm = [Security.Cryptography.CngAlgorithm]::Sha256
  $message = "bBrowser $($version.TrimStart('v')) $($empreinte.ToLower())"
  [Convert]::ToBase64String($ecdsa.SignData([Text.Encoding]::UTF8.GetBytes($message)))
}

if ($Essai) {
  $cle = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256)
  Get-Public $cle
  Get-Signature $cle '1.2.3' ('ab' * 32)
  return
}

if ($Creer) {
  if ([Security.Cryptography.CngKey]::Exists($nom)) {
    'La cle existe deja sur ce PC : elle est gardee.'
    $cle = [Security.Cryptography.CngKey]::Open($nom)
  } else {
    $p = New-Object Security.Cryptography.CngKeyCreationParameters
    # Windows demande une confirmation a chaque signature : un programme malveillant ne peut pas signer en cachette.
    $p.UIPolicy = New-Object Security.Cryptography.CngUIPolicy ([Security.Cryptography.CngUIProtectionLevels]::ProtectKey), $nom, 'Signature des versions de bBrowser'
    $p.ExportPolicy = [Security.Cryptography.CngExportPolicies]::None
    $cle = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256, $nom, $p)
  }
  [IO.File]::WriteAllText($fichierCle, (Get-Public $cle))
  "Partie publique ecrite dans $fichierCle. Les versions compilees a partir de maintenant exigeront une signature."
  return
}

if ($Signer) {
  $version = $Signer.TrimStart('v')
  if (-not [Security.Cryptography.CngKey]::Exists($nom)) { throw 'Pas de cle sur ce PC : lancer d''abord tools\signature.ps1 -Creer' }
  $cle = [Security.Cryptography.CngKey]::Open($nom)
  if ((Get-Public $cle) -ne ([IO.File]::ReadAllText($fichierCle)).Trim()) { throw 'La cle de ce PC n''est pas celle de assets\update-key.txt' }
  $dossier = Join-Path ([IO.Path]::GetTempPath()) "bbrowser-signature-$version"
  New-Item -ItemType Directory -Force $dossier | Out-Null
  gh release download "v$version" --repo $Depot --pattern bBrowser.exe --dir $dossier --clobber
  if ($LASTEXITCODE) { throw 'Telechargement impossible' }
  $programme = Join-Path $dossier 'bBrowser.exe'
  $annoncee = (Get-Item $programme).VersionInfo.FileVersion
  if (-not $annoncee.StartsWith("$version.")) { throw "Le programme publie se dit en version $annoncee" }
  $empreinte = (Get-FileHash $programme -Algorithm SHA256).Hash
  [IO.File]::WriteAllText("$programme.sig", (Get-Signature $cle $version $empreinte))
  gh release upload "v$version" "$programme.sig" --repo $Depot --clobber
  if ($LASTEXITCODE) { throw "Envoi impossible ; la signature est dans $programme.sig" }
  "Version $version signee (empreinte $($empreinte.ToLower()))."
  return
}

Get-Content $PSCommandPath -TotalCount 7
