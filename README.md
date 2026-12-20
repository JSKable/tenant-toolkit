# Tenant Toolkit

A desktop utility for Microsoft Entra ID admin tasks, built on Microsoft Graph. It's written in Rust with [Tauri 2](https://tauri.app) and runs on Windows and Linux.

## Features

| Area | What it does |
|---|---|
| **Overview** | Per-tenant dashboard covering several things:<br>• **Microsoft 365 service health**: status of each service and open incidents and advisories. Click one for its full history and **Copy for client**.<br>• Message center posts.<br>• Users and guests, and **Secure Score** against the Microsoft average.<br>• **Unused licences** and global admin count.<br>• Active admin role holders.<br>• Accounts **inactive for 90+ days**, flagging the ones still licensed.<br>• **Export users report**: a CSV of every account for access reviews. By default it has UserPrincipalName, LastSignInDate and MailboxType; optional columns are display name, enabled, member/guest, licensed, created, last activity including background apps, synced from AD, and SamAccountName. A **Status** column says Active, Blocked or Deleted, and **Include deleted accounts** adds offboarded users still in the recycle bin (last 30 days) with their DeletedDate.<br>• **Export app access**: the apps that sign in with Entra ID (SAML, OpenID Connect and so on), filterable to one app. For each app it lists whether assignment is required, who is assigned (directly or through a group, with groups optionally expanded to members) and their role, plus optionally each person's last sign-in from the last 30 days (needs Entra ID P1). People who signed in without an assignment are listed too, which matters for apps open to everyone. |
| **Reports** | Every client-ready export in one place: **Users report** (with offboarded and deleted accounts), **App access** (who can use each Entra-connected app, with progress and a Stop button for big tenants), **Device report** (laptops and desktops, fully or partially managed), **Compliance checks** and the raw **All devices** export, plus a link to **All tenants**.<br>• **Compliance checks** (BYOD by default, or all personal devices, or all computers): for each device, pass or fail on **OS updates** (against the policy's minimum OS version), **encryption** (BitLocker or FileVault), **endpoint protection** (Defender, antivirus, real-time protection, firewall), **password complexity** and **screen lock after inactivity**, with the reason when it fails, every failing setting, and the compliance policies applied. A check reads *Not checked by policy* when no assigned compliance policy includes it, and the report says which checks those are. |
| **All tenants** | One report across **every saved tenant** without switching between them: unused paid seats by licence, accounts that are **blocked but still licensed**, people **without MFA** (admins called out), Global Administrator count (flagged below 2 or above 4), licensed accounts with **no sign-in for 90 days**, Intune devices **not seen for 30 days** and non-compliant ones, and Secure Score. Click a tenant for the names, **Open** to switch to it, or **Export CSV**. Tenants whose saved sign-in has expired are listed with a **Sign in** button. Checks that need Entra ID P1/P2 or Intune show a dash, with the reason, in tenants that don't have them. |
| **Message trace** | "Did the email arrive?" Search mail flow by sender, recipient (wildcards like `*@domain.com` work), subject and date, over the last 24 hours to 10 days, or a custom window within the last 90 days. You get the delivery status with a plain-English explanation and a timeline of delivery events, plus **Copy for ticket** and CSV export. It uses `Get-MessageTraceV2` and falls back to `Get-MessageTrace`. |
| **Mailboxes** | From a user's lookup page or a shared mailbox, there are five tabs:<br>• **Size & archive**: usage against the quota with a warning when it's nearly full, turn on the online archive or the auto-expanding archive, *Apply retention now*, and change the quota.<br>• **Permissions**: Full Access (with Outlook auto-mapping), Send As, Send on Behalf, and **calendar sharing** (levels, delegate, and the organisation-wide default).<br>• **Forwarding & rules**: see, set or turn off mailbox forwarding, which is flagged when it goes outside the organisation. **Inbox rules** are flagged when they forward mail externally, delete it, hide it, mark it read, watch for payment keywords, or have meaningless names, all common signs of a compromised account. You can turn rules off or delete them.<br>• **Automatic replies**: turn out-of-office on, off or schedule it with a start and end time, with separate replies for inside and outside the organisation (everyone, contacts only, or nobody outside).<br>• **Addresses & settings**: add or remove email aliases, make an alias the primary address (the old one is kept as an alias), **convert between user and shared mailbox**, hide from the address list, and turn **litigation hold** on or off. Addresses on mailboxes synced from on-premises AD are shown read-only. |
| **Shared mailboxes** | List, filter, and create shared mailboxes (name, address, the people who get Full Access, optional Send As). Click one to manage it. |
| **Distribution lists** | List every distribution list and mail-enabled security group. Create one (name, address, owners, members, whether people outside the organisation can email it). Click one to add or remove **members** (people from the directory, or any typed address such as a mail contact or another group) and **owners**, allow or block outside senders, hide it from the address list, or delete it. Lists synced from on-premises AD are read-only. |
| **Quarantine** | "Why didn't I get that email?" Search quarantined mail by recipient, sender, subject, reason (spam, bulk, phishing, malware, mail flow rule) and release status over the last 2 to 30 days. **Preview** a message safely: the body is shown as plain text only (links aren't clickable, HTML and scripts never run), with attachment names and the full headers. **Release** to all recipients (optionally reporting it to Microsoft as not junk and allowing the sender) or **delete**, one at a time or many at once. Phishing and malware get an extra warning. The **Allow / block list** tab manages the Tenant Allow/Block List for senders and domains, URLs and file hashes: add entries with an expiry and notes, or remove them. |
| **Entra audit log** | "Who removed Bob from that group?" Search the directory audit log by the user or group changed, who made the change, the activity (with a list of common ones) and category, over 24 hours, 7 days or 30 days. Click an entry to see each property's before and after values. |
| **Sign-in** | Opens a Microsoft sign-in in your browser for the account you enter (auth code + PKCE, loopback redirect). Supports MFA, passkeys and Conditional Access. The tenant is worked out from your account's domain, or you can set it yourself. |
| **Remembered sign-in** | With *Keep me signed in* ticked, the refresh token is stored in Windows Credential Manager or the Linux Secret Service (GNOME Keyring/KWallet). The next launch signs you straight back in with no browser step. Saved accounts appear on the login screen. *Sign out* forgets the saved token. |
| **Tenant switching** | Click the tenant card at the bottom of the sidebar to switch between saved tenants/accounts or add another. Tenants you've already opened stay signed in, so switching back is instant, and you stay on the page and tab you were on. **Each tenant has its own colour**, the same as its avatar: a stripe across the top of the window, a name tag at the top, and a tag on every dialog, so it's always clear which client a change applies to. |
| **User lookup** | Lists **every user** in the tenant (members and guests), with **All / Members / Guests / Blocked** filters and counts. Typing filters the list straight away by name, UPN or email; Enter opens the first match, or searches Graph by object ID or alias when nothing in the list matches. User pickers elsewhere (offboarding, licences and so on) also list everyone as soon as you click them. Shows the profile, sign-in activity, email aliases, manager and direct reports (click to jump to them), licences (direct or via group), admin roles and group memberships (filterable). Action buttons: **reset password**, **block/unblock sign-in**, **revoke sessions**, **manage licences** and **offboard**. |
| **User details, groups and apps** | On each user's lookup page:<br>• **Shortcuts**: Temporary Access Pass, add to group, mailbox, **new account like this** (opens Create accounts filled in from them), and their entries in the Activity log and the Entra audit log.<br>• **Edit** profile fields and the manager.<br>• **Change username and email** for a name change: new UPN, new primary SMTP address via Exchange Online, with the old address optionally kept as an alias.<br>• **Groups**: add or remove one at a time. Distribution lists go through Exchange Online; dynamic and AD-synced groups are locked. Click a group to see and manage its **members and owners**.<br>• **Apps**: give or remove **enterprise app (SSO) access**, and **install an Intune app** by adding them to one of the app's assignment groups. |
| **Devices (Intune)** | Search Intune devices by name, serial number, or a user's name or email. Non-compliant devices are listed when the search is empty. Each device shows its compliance: a result for **OS updates, encryption, endpoint protection, password complexity and screen lock**, with the reason when one fails (for example OS below the policy minimum), and the compliance policies that apply to it with their result, configuration profiles with errors or conflicts, hardware and storage, and a warning if it hasn't checked in recently. You can reveal the **BitLocker recovery key** and the **Windows LAPS local admin password**; each reveal is recorded in the activity log. Actions, filtered by platform: **sync, restart, remote lock, antivirus scan or update, rotate the local admin password, rotate BitLocker keys, Fresh Start, change primary user, retire, wipe** (you type the device name to confirm) and **delete the record**. Each user's lookup page lists their devices, and offboarding can retire their personal devices.<br>Each device also shows:<br>• Its **Entra groups**, which you can add or remove.<br>• **Intune app install status**, with failed apps first, their error codes and an *Install an app* option.<br>• A searchable list of **installed software**.<br>The **Autopilot** tab lists registered devices, lets you edit the group tag, assigned user and device name, and remove old registrations.<br>The other tabs on the Devices page:<br>• **Compliance**: a tenant-wide dashboard of every managed device (up to 20,000). It shows the compliance rate, non-compliant and grace-period counts, devices that haven't checked in for 30+ days, Windows devices without BitLocker, and devices with no primary user. Click a tile to list those devices. There's a per-platform breakdown with the most common OS versions, check-in recency and ownership. **Export all devices** to CSV, or produce a client-ready **Device report** (Windows and Mac computers, laptops only, or all devices): device name, primary user, serial number, OS and version (Windows release names such as 11 24H2), compliance, encryption, enrolment date, last check-in, and **enrolment type**: *Fully managed* (company-owned and Entra or hybrid joined, or Apple Automated Device Enrolment) or *Partially managed* (personal, Entra registered only, or BYOD user enrolment), with the ownership, join type and enrolment method it's based on, or send the filtered list straight to Bulk actions (for example, to delete stale records).<br>• **Bulk actions**: paste or import device names, serial numbers or IDs and run **sync, restart, quick scan, antivirus update, rotate local admin password, retire or delete record** on all of them. Validate first shows which devices were found and skips ones the action doesn't apply to. Destructive actions need you to type the number of devices to confirm. Wipe and Fresh Start stay one device at a time on purpose.<br>• **Policies**: every compliance policy, configuration profile and settings catalog profile, with its platform, **who it's assigned to** (groups, exclusions, all users, all devices), and how many devices succeed, fail, conflict or are pending. Filter to only policies with errors, and click one to see each device's result (problems first); clicking a device opens it.<br>• **Scripts**: PowerShell platform scripts and **remediations** with their results (no issue, fixed, issue, recurred, error). Click one for each device's result, including the script's output and errors. A remediation can be **run on demand** on any Windows device, from here or from the device's *More* menu. |
| **Recycle bin** | Restore deleted users and Microsoft 365 groups within 30 days, with their licences, memberships and data, or delete them permanently. |
| **MFA** | On each user's lookup page: every registered sign-in method (Authenticator with device name, phone numbers, passkeys and security keys, Windows Hello, email, Temporary Access Pass) with the date it was added. You can **remove** a single method, **add or change** a phone number, issue a **Temporary Access Pass** (respects your tenant's TAP policy, with copyable sign-in instructions), and **Reset MFA**: pick the methods to remove, sign them out everywhere, and issue a pass so they can register again. You can also change the method they're **prompted with first** and the **legacy per-user MFA** state. These fixes also appear in Sign-in logs for MFA errors, offboarding has a *Remove MFA methods* step, and single account creation can issue a day-one Temporary Access Pass. |
| **Sign-in logs** | For when someone can't sign in. Pick a user to get an **account health check** (blocked, password expired or expiring, Identity Protection risk, MFA methods registered, missing licences, recently revoked sessions, stale AD sync) with one-click fixes. Below that is a **"what's going wrong" summary** that groups failures by error code, explains each in plain English with the likely fix, and spots patterns such as wrong-password attempts from several countries or users stuck at the MFA prompt. Every attempt is listed with app, location, IP, device and Conditional Access result. Click one for full details, including which policy blocked it, plus **Copy for ticket** and the correlation ID for Microsoft support. Leave the user empty to see failures across the whole tenant. There's also an **error code decoder** for AADSTS codes from users' screenshots. You can optionally include background (non-interactive) sign-ins, which uses the Graph beta endpoint. |
| **Licences** | Assign or remove licences for many users from a list or CSV, with live seat counts. You can also pick licences when creating accounts. Users without a usage location are flagged, and group-inherited licences are left alone. |
| **Offboarding** | A guided run of these steps: block sign-in, sign out everywhere, reset to a random password, set an automatic reply, convert to a shared mailbox, hide from address lists, **give someone access to the mailbox** (Full Access, optionally shown in their Outlook and with Send As), **give someone access to OneDrive** (makes them an admin of the OneDrive and gives its address), remove from all groups (including distribution lists), and remove licences. Access goes to **the person's manager** in Entra or **someone you choose**. The OneDrive step uses the SharePoint admin API, so it needs the SharePoint Administrator or Global Administrator role and a one-off browser sign-in to SharePoint Online. Each step shows its own result, and you can export a report.<br>Switch to **A list** to offboard several people at once: paste email addresses or usernames, or import a CSV (the UPN or email column is picked up). **Check list** shows who each entry is, flags people not found, already blocked, synced from AD or holding admin roles, and skips duplicates. You type the number of people to confirm. The same steps then run for each person in turn, with a grid of results per person and step, a Stop button, and one exported report for everyone.<br>**Export report** gives one row per account. It has the job title, department and manager, when and by whom the account was offboarded, and the result of each step, naming the devices retired, the MFA methods removed and the groups and licences removed. Each account is read before and after offboarding, so the report also lists licences and groups before, what was actually removed, what's still assigned (for example licences that come through a group, or dynamic groups) and any admin roles still held. **Step log** has one row per account and step. In the automatic reply, **{name}** is replaced with each person's name. |
| **Activity log** | Every change (including sign-ins and sign-outs) is appended to a local `audit.log` (JSON lines) and shown in the app with filtering and CSV export. Passwords and tokens are never logged. |
| **Notifications and undo** | The bell at the bottom of the sidebar keeps a history of messages, including background work such as Exchange steps for new accounts. Removing someone from a group, distribution list or mailbox permission, and blocking or unblocking sign-in, happen straight away with an **Undo** button for 8 seconds instead of a confirmation box. Irreversible actions still ask first. |
| **Group membership** | **Add** users to, or **remove** them from, a group in bulk. Paste users (UPN, email or object ID) or import a CSV. Users are resolved. When adding, existing members are skipped; when removing, non-members are skipped. Validate shows what would happen first, and dynamic, AD-synced or mail-enabled groups that Graph can't change are flagged. |
| **Invite guests** | Accepts `email, Name` or `Name <email>` lines, or a CSV. You can set a redirect URL, choose whether to send the email, add a personal message, skip people who are already guests, and add the invited guests to a group. Redemption links can be copied or exported. |
| **Create accounts** | **Copy from an existing user or a role**: search a colleague, or a job title or department. Picking a person copies their job details, manager, usage location, licences and groups. Picking a role looks at the newest people with that title and fills in what at least half of them share (department, office, manager, licences, groups), showing how many hold each group. Add **any number of groups and distribution lists**, and give **Full Access (plus optional Send As) to shared mailboxes**. Exchange steps are **queued and finish in the background** once Exchange sees the new account, **even if you close the app**: they're retried every 30 seconds, then every 5 minutes, for up to a day, in whichever tenant they belong to. They're listed under **Exchange steps** on this page (with Retry and Remove), the sidebar shows how many are left, and you're notified as each one finishes. In a bulk CSV, each person can also have **their own groups and shared mailboxes**. Create a single account with a form (display name and username fill in automatically, verified-domain picker, password generator, manager), or create accounts in bulk from a CSV with column aliases, default domain and usage location, and a preview. |

Every bulk action has a **Validate** (dry-run) mode, a live progress bar, a results table you can filter, and a **CSV export**. Requests go through Graph JSON batching (20 per call) and retry automatically when throttled (`429`/`503`).

## Installing and updating

**Install:** download the latest release from **[GitHub Releases](https://github.com/JSKable/tenant-toolkit/releases/latest)**.
- **Windows:** run `Tenant.Toolkit_<version>_x64-setup.exe`. No admin rights are needed. It installs to `%LOCALAPPDATA%\Tenant Toolkit` with a Start menu shortcut, and you can uninstall it from *Settings → Apps*. The installer isn't code-signed, so SmartScreen may warn you the first time: choose *More info → Run anyway*.
- **Linux:** use the `.AppImage` (make it executable and run it) or install the `.deb`.

**Updates:** the app checks GitHub when it starts and every 4 hours. When there's a new release, **Update available** appears at the bottom of the sidebar. Click **Install** and the app downloads the update, **verifies its signature**, installs it and restarts. You can also check any time with the gear button → **Check for updates**. Your settings, saved sign-ins and activity log are kept.

Only one copy of the app runs at a time. Opening it again brings the existing window to the front.

### Publishing a release (maintainers)
```powershell
.\scripts\release.ps1                 # next patch version, e.g. 0.1.5 -> 0.1.6
.\scripts\release.ps1 -Minor          # 0.1.6 -> 0.2.0
.\scripts\release.ps1 -Version 1.0.0  # a specific version
```
This bumps the version in `Cargo.toml`, commits, tags `vX.Y.Z` and pushes. The [Release workflow](.github/workflows/release.yml) then builds the Windows and Linux installers on GitHub, signs the update files, and publishes the release with a `latest.json` that installed apps read. It takes about 10 minutes; progress is on the repository's *Actions* tab.

Update signing uses a private key kept **outside the repository**: the signing key file in the `.tauri` folder of the maintainer's user profile, which is also stored as the `TAURI_SIGNING_PRIVATE_KEY` repository secret. The matching public key is in `tauri.conf.json`. **Back up the private key.** If it's lost, existing installs can't verify new updates and would need a manual reinstall.

**Testing local changes:** `install.cmd`, or `.\scripts\install.ps1`, builds the current code and installs it on this PC without changing the version. `-BuildOnly` only builds the installer into `dist\`. On Linux use `scripts/install.sh`.

## On-premises AD export

`scripts\export-ad-users.ps1` exports every Active Directory user (including disabled and stale accounts) to CSV with SamAccountName, DisplayName, Enabled, LastLogonDate and WhenCreated. Run it on the client's domain controller. It's read-only. `-Precise` asks every DC for the exact last logon time instead of the replicated value, which can be up to 14 days behind. `-SearchBase` limits it to an OU, and `-OutFile` sets the save location (the default is the Desktop).

## Running it (development)

### Windows
Requirements: Rust (`rustup`), the Visual Studio 2022 Build Tools with the C++ workload, and WebView2 (included with Windows 11).

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\tenant-toolkit-target"   # keeps build output out of OneDrive
cargo run              # debug build
cargo build --release  # optimised exe in $env:CARGO_TARGET_DIR\release
```

To build an MSI/NSIS installer: `cargo install tauri-cli --version "^2"` then `cargo tauri build`.

### Linux (Debian/Ubuntu)
```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev pkg-config build-essential curl
cargo run
cargo tauri build   # produces .deb / .AppImage
```

## Permissions

The app signs in with delegated permissions:
`User.ReadWrite.All`, `User-PasswordProfile.ReadWrite.All`, `GroupMember.ReadWrite.All`, `User.Invite.All`, `Directory.Read.All`, `AuditLog.Read.All`, `UserAuthenticationMethod.ReadWrite.All`, `Policy.ReadWrite.AuthenticationMethod`, `IdentityRiskyUser.ReadWrite.All`, `DeviceManagementManagedDevices.ReadWrite.All`, `DeviceManagementManagedDevices.PrivilegedOperations.All`, `DeviceManagementConfiguration.Read.All`, `BitLockerKey.Read.All`, `DeviceLocalCredential.Read.All`, `Group.ReadWrite.All`, `AppRoleAssignment.ReadWrite.All`, `Application.Read.All`, `DeviceManagementApps.Read.All`, `DeviceManagementServiceConfig.ReadWrite.All`, `ServiceHealth.Read.All`, `ServiceMessage.Read.All`, `SecurityEvents.Read.All`.

Service health needs a role such as Service Support Administrator, Helpdesk Administrator or Global Reader. Enterprise app access needs Application Administrator or Cloud Application Administrator. Autopilot needs Intune Administrator. Device app install status uses the Intune reports API (beta).

Device features need Intune and a role such as **Intune Administrator** or **Help Desk Operator**. Settings catalog profiles, platform scripts, remediations and running a remediation on demand use the Graph beta endpoint. Running a remediation also needs Windows Enterprise E3/E5 licensing (included in Microsoft 365 E3/E5 and Business Premium). Reading BitLocker keys and LAPS passwords needs a role such as **Cloud Device Administrator**, **Helpdesk Administrator** or **Intune Administrator**. The following use the Graph beta endpoint: rotating the local admin password, rotating BitLocker keys, changing the primary user, and non-interactive sign-ins.

The app only uses `Policy.ReadWrite.AuthenticationMethod` to read your Temporary Access Pass policy and to read or set a user's legacy per-user MFA state. It never changes tenant-wide policies. Changing someone's sign-in methods needs the **Authentication Administrator** role, or **Privileged Authentication Administrator** if the user is an admin. The preferred method and per-user MFA settings use the Graph beta endpoint.

Sign-in logs need **Entra ID P1 or P2** and a role that can read them (for example Reports Reader, Security Reader or Global Reader). The user-risk check needs P2 for full detail. Reading MFA methods needs Authentication Administrator or higher. If a check isn't available, it shows "Couldn't check" and the rest still work.

### Exchange Online steps
Graph can't convert mailboxes, set another user's automatic reply, hide someone from the GAL, edit distribution lists, or manage quarantine and the allow/block list. For those steps the app calls the Exchange Online admin REST endpoint used by the `ExchangeOnlineManagement` v3 PowerShell module, signing in with that module's public client (`fb78d390-0c51-40cd-8e17-fdbfab77341b`). The first Exchange step may open a quick browser sign-in. After that the token is cached, and remembered if you chose *Keep me signed in*. You need an Exchange admin role (for example Exchange Administrator). Quarantine and the Tenant Allow/Block List need **Security Administrator**, **Security Operator** or Exchange Administrator; releasing high-confidence phishing or malware may need Security Administrator. Litigation hold needs Exchange Online Plan 2 (included in E3/E5) or the Archiving add-on. This endpoint is the one Microsoft's module uses, but it isn't publicly documented, so it could change.

### Where things are stored
| What | Windows | Linux |
|---|---|---|
| Settings and saved accounts (no secrets) | `%APPDATA%\dev.tenanttoolkit.desktop\settings.json` | `~/.config/dev.tenanttoolkit.desktop/` |
| Activity log | `%APPDATA%\dev.tenanttoolkit.desktop\audit.log` | `~/.local/share/dev.tenanttoolkit.desktop/` |
| Refresh tokens | Credential Manager, entries `*.TenantToolkit` | Secret Service, service `TenantToolkit` |

By default it uses the **Microsoft Graph Command Line Tools** public client (`14d82eec-204b-4c2f-b7e8-296a70dab67e`), which exists in every tenant. The first time, a Global Administrator or Privileged Role Administrator has to consent to these scopes for the organisation. Your own role still limits what you can do: for example, you need User Administrator to create users.

To use **your own app registration**, create one with these settings, then paste its client ID under *Advanced* on the login screen:
- Platform: *Mobile and desktop applications*, redirect URI `http://localhost`
- *Allow public client flows*: Yes
- The delegated Graph permissions above, with admin consent granted

Sign-in activity requires Entra ID P1 or P2. Without it, that section shows "Not available".

## CSV formats

**Add to group**: one column named `userPrincipalName`, `upn`, `email`, `mail` or `id`. If none of those headers is present, the first column is used.

**Invite guests**: `email,displayName` (a *Template* button saves a sample file).

**Create accounts**: header names are case-insensitive and these aliases are accepted:

| Field | Accepted headers |
|---|---|
| UPN (required) | userPrincipalName, upn, username (if there's no `@`, the default domain is added) |
| Name | displayName, givenName/firstName, surname/lastName |
| Password | password (left blank = a 16-character password is generated) |
| Other | usageLocation, jobTitle, department, officeLocation, companyName, mobilePhone, employeeId, city, country, manager (UPN/email), forceChangePassword, accountEnabled |
| This person's groups | groups / group / distributionLists: group names, email addresses or IDs, separated by `;`. Mail-enabled groups go through Exchange. A name that matches more than one group is rejected: use its email address or ID |
| This person's shared mailboxes | sharedMailboxes / fullAccess: Full Access only. sendAs: Full Access and Send As. Addresses separated by `;` |

These add to whatever groups and shared mailboxes you pick for everyone above the upload. *Validate* checks that every group exists before anything is created. Rows that fail can be **edited in place** and validated again, without changing the CSV.

## Project layout

```
src/main.rs       Tauri entry point and command registration
src/auth.rs       PKCE + loopback browser sign-in and token refresh
src/session.rs    Saved accounts, remembered sign-in, tenant switching, audit commands
src/vault.rs      OS credential store (chunked for Windows' 2.5 KB limit)
src/audit.rs      Local activity log
src/graph.rs      Graph client: retries, paging, $batch
src/exo.rs        Exchange Online admin client (InvokeCommand)
src/commands.rs   Lookup, group, invite and create logic
src/licensing.rs  Licence listing and bulk assign/remove
src/users.rs      Password reset, block/unblock, revoke sessions
src/offboard.rs   Offboarding steps
src/spo.rs        SharePoint Online admin calls (OneDrive access for offboarding)
src/signins.rs    Sign-in log queries, account health check, dismiss user risk
src/devices.rs    Intune devices: search, compliance, BitLocker/LAPS, remote actions
src/groups.rs     Add/remove one user or device, group members and owners
src/apps.rs       Enterprise app access, Intune app status and install-by-group
src/tenant.rs     Overview dashboard, service health, recycle bin, Autopilot
src/exchange.rs   Message trace, mailbox size/archive/quota, permissions, rules, shared mailboxes
src/entra_audit.rs  Entra directory audit log search
src/updates.rs    Update-folder check and silent self-update
src/mfa.rs        MFA methods, Temporary Access Pass, reset MFA, phones, per-user MFA
src/onboarding.rs Copy-from-a-role search and templates for new accounts
src/exqueue.rs    Queued Exchange steps for new accounts (survive restarts)
src/msp.rs        All-tenants report
src/tenants.rs    Background work against any signed-in or remembered tenant
src/state.rs      Session state and saved preferences (no secrets)
ui/               HTML/CSS/JS front end (no build step, no Node needed)
```
