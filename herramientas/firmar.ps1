# Firma de las versiones de Solus (para que se pueda actualizar solo, y solo con lo que tu firmes).
#
#   powershell -ExecutionPolicy Bypass -File herramientas\firmar.ps1 crear
#   powershell -ExecutionPolicy Bypass -File herramientas\firmar.ps1 firmar -Zip dist\Solus-0.5.0-beta.zip -Version 0.5.0
#   powershell -ExecutionPolicy Bypass -File herramientas\firmar.ps1 copia      (pide una contrasena)
#   powershell -ExecutionPolicy Bypass -File herramientas\firmar.ps1 restaurar -Archivo copia.txt
#
# La clave privada vive en %APPDATA%\Solus-firma\clave.bin, cifrada con tu usuario de Windows.
# NUNCA va en el proyecto ni en GitHub. (Sin tildes a proposito: Windows PowerShell 5.1.)
param(
    [Parameter(Mandatory = $true, Position = 0)][ValidateSet('crear', 'firmar', 'publica', 'copia', 'restaurar')][string]$Accion,
    [string]$Zip, [string]$Version, [string]$Archivo
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$carpeta = Join-Path $env:APPDATA 'Solus-firma'
$guardada = Join-Path $carpeta 'clave.bin'
$formatoPrivado = [System.Security.Cryptography.CngKeyBlobFormat]::EccPrivateBlob
$formatoPublico = [System.Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob

function ConvertTo-Hex([byte[]]$b) { ($b | ForEach-Object { $_.ToString('x2') }) -join '' }
function Save-Clave([byte[]]$privada) {
    if (Test-Path $guardada) { throw "Ya hay una clave en $guardada. No se pisa." }
    New-Item -ItemType Directory -Force $carpeta | Out-Null
    $cifrada = [System.Security.Cryptography.ProtectedData]::Protect($privada, $null, 'CurrentUser')
    [IO.File]::WriteAllBytes($guardada, $cifrada)
}
function Read-Clave {
    $cifrada = [IO.File]::ReadAllBytes($guardada)
    [System.Security.Cryptography.ProtectedData]::Unprotect($cifrada, $null, 'CurrentUser')
}
function Get-Clave { [System.Security.Cryptography.CngKey]::Import([byte[]](Read-Clave), $formatoPrivado) }
function Read-Contrasena([string]$texto) {
    $s = Read-Host $texto -AsSecureString
    (New-Object System.Net.NetworkCredential('', $s)).Password
}
function New-Aes([string]$contrasena, [byte[]]$sal) {
    $d = New-Object System.Security.Cryptography.Rfc2898DeriveBytes($contrasena, $sal, 300000)
    $aes = [System.Security.Cryptography.Aes]::Create()
    $aes.Key = $d.GetBytes(32); $aes.IV = $d.GetBytes(16)
    $aes
}

switch ($Accion) {
    'crear' {
        $p = New-Object System.Security.Cryptography.CngKeyCreationParameters
        $p.ExportPolicy = [System.Security.Cryptography.CngExportPolicies]::AllowPlaintextExport
        $k = [System.Security.Cryptography.CngKey]::Create([System.Security.Cryptography.CngAlgorithm]::ECDsaP256, $null, $p)
        Save-Clave $k.Export($formatoPrivado)
        "Clave creada. Parte publica (va dentro de Solus):"
        ConvertTo-Hex $k.Export($formatoPublico)
    }
    'publica' { ConvertTo-Hex (Get-Clave).Export($formatoPublico) }
    'firmar' {
        if (-not $Zip -or $Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Uso: firmar -Zip archivo.zip -Version 0.5.0' }
        $ruta = (Resolve-Path $Zip).Path
        $sha = (Get-FileHash $ruta -Algorithm SHA256).Hash.ToLower()
        $firmador = New-Object System.Security.Cryptography.ECDsaCng((Get-Clave))
        $mensaje = [Text.Encoding]::UTF8.GetBytes("solus`n$Version`n$sha")
        $firma = ConvertTo-Hex $firmador.SignData($mensaje, [System.Security.Cryptography.HashAlgorithmName]::SHA256)
        $salida = Join-Path (Split-Path $ruta) 'solus-actualizacion.txt'
        [IO.File]::WriteAllText($salida, "version=$Version`nsha256=$sha`nfirma=$firma`n")
        "Firmado: $salida  (subelo a la version junto al zip)"
    }
    'copia' {
        $c1 = Read-Contrasena 'Contrasena para la copia (minimo 10 letras)'
        if ($c1.Length -lt 10) { throw 'Demasiado corta.' }
        if ($c1 -cne (Read-Contrasena 'Repitela')) { throw 'No coinciden.' }
        $sal = New-Object byte[] 16
        [System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($sal)
        $datos = [byte[]](Read-Clave)
        $cifrado = (New-Aes $c1 $sal).CreateEncryptor().TransformFinalBlock($datos, 0, $datos.Length)
        $salida = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'solus-clave-copia.txt'
        [IO.File]::WriteAllText($salida, [Convert]::ToBase64String($sal) + "`n" + [Convert]::ToBase64String($cifrado))
        "Copia guardada en $salida . Llevala a un USB u otro sitio seguro, fuera de este PC."
    }
    'restaurar' {
        $lineas = Get-Content $Archivo
        $sal = [Convert]::FromBase64String($lineas[0]); $cifrado = [Convert]::FromBase64String($lineas[1])
        $aes = New-Aes (Read-Contrasena 'Contrasena de la copia') $sal
        Save-Clave ($aes.CreateDecryptor().TransformFinalBlock($cifrado, 0, $cifrado.Length))
        'Clave restaurada.'
    }
}
