<#
.SYNOPSIS
  Exports every Active Directory user account to CSV for an access review.

.DESCRIPTION
  Read-only: it changes nothing in AD. Run it on a domain controller, or any
  domain-joined PC with the Active Directory PowerShell module (RSAT), as a
  user who can read the directory (any domain user can).

  Columns: SamAccountName, DisplayName, Enabled, LastLogonDate, WhenCreated
  Includes disabled accounts and accounts that haven't been used in a while.
  Dates are in this computer's local time, formatted yyyy-MM-dd HH:mm.

  LastLogonDate comes from the replicated lastLogonTimestamp attribute, which
  can be up to ~14 days behind. Use -Precise to ask every domain controller
  for its own lastLogon value and keep the newest (slower on big domains).

.PARAMETER OutFile
  Where to save the CSV. Defaults to the Desktop.

.PARAMETER SearchBase
  Only export users under this OU, e.g. "OU=Staff,DC=contoso,DC=local".

.PARAMETER Precise
  Query every domain controller for the exact last logon time.

.EXAMPLE
  .\export-ad-users.ps1
.EXAMPLE
  .\export-ad-users.ps1 -Precise -OutFile C:\Temp\AD-Users.csv
#>
[CmdletBinding()]
param(
    [string]$OutFile,
    [string]$SearchBase,
    [switch]$Precise
)

$ErrorActionPreference = 'Stop'
if (-not (Get-Module -ListAvailable -Name ActiveDirectory)) {
    throw 'The ActiveDirectory PowerShell module is not installed. Run this on a domain controller, or install RSAT: Active Directory tools.'
}
Import-Module ActiveDirectory

$domain = Get-ADDomain
if (-not $OutFile) {
    $OutFile = Join-Path ([Environment]::GetFolderPath('Desktop')) ("{0}-AD-Users-{1:yyyyMMdd}.csv" -f $domain.NetBIOSName, (Get-Date))
}

$params = @{ Filter = '*'; Properties = @('DisplayName', 'Enabled', 'LastLogonDate', 'WhenCreated') }
if ($SearchBase) { $params.SearchBase = $SearchBase }
Write-Host "Reading user accounts from $($domain.DNSRoot)..."
$users = Get-ADUser @params

# Optional: newest lastLogon across all domain controllers (lastLogon isn't replicated).
$exact = @{}
if ($Precise) {
    $dcs = Get-ADDomainController -Filter * | Select-Object -ExpandProperty HostName
    foreach ($dc in $dcs) {
        Write-Host "Checking last logon times on $dc..."
        try {
            $p = @{ Filter = '*'; Properties = 'lastLogon'; Server = $dc }
            if ($SearchBase) { $p.SearchBase = $SearchBase }
            foreach ($u in Get-ADUser @p) {
                if ($u.lastLogon -and $u.lastLogon -gt 0) {
                    $t = [DateTime]::FromFileTime($u.lastLogon)
                    if (-not $exact.ContainsKey($u.SID.Value) -or $exact[$u.SID.Value] -lt $t) { $exact[$u.SID.Value] = $t }
                }
            }
        } catch {
            Write-Warning "Couldn't read $dc ($($_.Exception.Message)); using the replicated value for its users."
        }
    }
}

function Format-Date($d) { if ($d) { $d.ToString('yyyy-MM-dd HH:mm') } else { '' } }

$rows = foreach ($u in $users) {
    $last = $u.LastLogonDate
    if ($Precise -and $exact.ContainsKey($u.SID.Value) -and (-not $last -or $exact[$u.SID.Value] -gt $last)) { $last = $exact[$u.SID.Value] }
    [pscustomobject]@{
        SamAccountName = $u.SamAccountName
        DisplayName    = $u.DisplayName
        Enabled        = $u.Enabled
        LastLogonDate  = Format-Date $last
        WhenCreated    = Format-Date $u.WhenCreated
    }
}

$rows | Sort-Object SamAccountName | Export-Csv -LiteralPath $OutFile -NoTypeInformation -Encoding UTF8
$total = @($rows).Count
$disabled = @($rows | Where-Object { -not $_.Enabled }).Count
$never = @($rows | Where-Object { -not $_.LastLogonDate }).Count
Write-Host "`nExported $total accounts ($disabled disabled, $never never logged on) to:" -ForegroundColor Green
Write-Host $OutFile
