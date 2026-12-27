# RouteZero

RouteZero is a portable Rust desktop app for Windows 10 and 11. Pick individual game server locations, inspect the remote addresses, and apply a pair of Windows Firewall block rules for one game executable. The built-in catalog includes 197 entries across seven games. Add another game with its own executable, labels and addresses.

**[Download RouteZero for Windows x64](https://github.com/xiRocKyz/RouteZero/releases/latest/download/RouteZero.exe)** · [Latest release and SHA-256 checksum](https://github.com/xiRocKyz/RouteZero/releases/latest)

Run the standalone executable from a folder you control. No installation is needed. The executable is unsigned. You can compare the output of `Get-FileHash .\RouteZero.exe -Algorithm SHA256` with the release checksum.

## Updates and other projects

Choose **Settings → Check for updates** to compare your version with the latest stable GitHub release. If an update is available, **View release** opens GitHub in your browser. Close the running app and replace its executable to update. Your settings are stored separately.

The update check contacts GitHub only when requested. It sends no game settings, IP selections or logs and never downloads or runs a replacement binary. **Settings → Other Projects → [RockyKit](https://github.com/xiRocKyz/RockyKit)** opens the project on GitHub.

![RouteZero server browser](docs/routezero.png)

## Block a location

1. Select the game and choose the actual game executable. If Steam and Epic both have Rocket League installed, choose the one you'll launch. Each game entry targets one executable.
2. Select a region or use **Ctrl + F** to find a location, code or IP. Click a row to inspect its targets and source. Use the row switches for individual sites. **Select region** and **Select results** change several at once.
3. Leave **Wider ranges** off to use the displayed entries. A few Overwatch entries are explicitly labeled relay ranges even in this mode. Turning on wider ranges includes shared network prefixes where available. This may block unrelated services used by that game.
4. Choose **Review changes**. If you haven't picked the executable yet, selecting one takes you directly to the review. Confirm **Apply rules** and approve the Windows administrator prompt. The app stays on your server list.
5. Use the **Blocking on** switch at the bottom of the list or in **Firewall rules** to pause the entire game. Click **Paused** to resume. Windows may request elevation each time. Both switches control the last installed pair, leaving pending edits alone. Saving edited rules while paused keeps them paused.
6. To uninstall a game's pair and clear its selection, open **Firewall rules → Remove game rules**. Other games keep their own rules.

**Test outside competitive matchmaking.** Blocking a connection can cause a failed join, disconnect or leaver penalty. A game may still assign you to a blocked location. RouteZero cannot force a particular matchmaking result.

## How filtering works

- Selections are saved drafts. Changing server selections, files, protocols or address scope has no firewall effect until you confirm. The game switch pauses or resumes installed rules directly. Closing the app leaves installed rules in place.
- Each game entry has two persistent rules in the `RouteZero` group, limited to its program and selected remote IPs on all profiles and ports. UDP is the default. You can switch a game to TCP in Settings. Rules apply to one protocol at a time.
- The helper validates the plan, checks rule ownership, updates the pair using the [Windows Firewall COM API](https://learn.microsoft.com/en-us/windows/win32/api/netfw/nn-netfw-inetfwrules), reads it back and attempts to restore the previous pair on failure. Group Policy and disabled firewall profiles can prevent enforcement.
- For recovery without the app, open `wf.msc` and inspect both Inbound Rules and Outbound Rules. Remove only the intended RouteZero entries in the RouteZero group. Do this before deleting your configuration or moving the app to another PC.
- Custom servers accept comma-separated IPv4 or IPv6 addresses and aligned CIDRs, up to 128 per entry and 256 distinct targets per game selection. Minimum prefixes are /8 for IPv4 and /32 for IPv6.
- Settings, drafts, local observations and custom entries live in `%LOCALAPPDATA%\RouteZero\settings.json`. The app has no background service, telemetry, packet capture or online catalog requests.

## Server data and limitations

The [catalog](data/servers.txt) is an offline snapshot from December 27, 2026. The first column identifies one or more game IDs. A shared relay counts once per game that lists it.

| ID | Game | Entries | What the addresses represent |
|---|---|---:|---|
| 1 | Rocket League | 19 | Inferred regional probes |
| 2 | Overwatch 2 | 11 | Reported matches, shared relays and relay ranges |
| 3 | Counter-Strike 2 | 46 | Steam relay sites |
| 4 | Dota 2 | 37 | Steam relay sites |
| 5 | Deadlock | 34 | Steam relay sites |
| 6 | Team Fortress 2 | 34 | Steam relay sites |
| 7 | Fortnite | 16 | Epic subregion probes |

Hosts rotate. Locations describe the provider region or reported endpoint and may differ from the match host. The prefixes are shared infrastructure. They cover the listed samples only and do not represent complete game-specific allocations.

**Rocket League** has 36 distinct regional probe addresses across 19 inferred codes. The mapping uses the order of `PingRegions` and numbered `All Regions Pinged` results from two PC log samples, excluding ME3, ME1 and ME2, which had cached failures and no corresponding live targets. The ME4 and ME6 samples fall within Google Cloud Doha and Tel Aviv prefixes respectively. These are inferences from probes. The game publisher has not confirmed the mapping. Exact probe blocks may affect only ping measurements.

- With **Wider ranges** on, ME6 covers `34.165.0.0/16` and `35.252.0.0/19`. Both are in Google Cloud's Tel Aviv region. Only the first appeared in the sampled Rocket League logs. The second ends at `35.252.31.255`, before Dammam's allocation. Existing rules change only when you review and apply the updated selection.
- **Settings → Refresh from local logs** reads up to five recent `Launch*.log` files of at most 16 MiB each in `Documents\My Games\Rocket League\TAGame\Logs`. It recognizes regional ping lists and same-line reservation records with a game address. Only unambiguous IP matches to bundled prefixes are kept, up to ten per code. A successful refresh replaces previous local observations and retains built-in hosts. Raw lines, credentials and account data are never saved.
- Cloud geography was checked using the [AWS EC2 feed](https://ip-ranges.amazonaws.com/ip-ranges.json), [AWS region names](https://docs.aws.amazon.com/global-infrastructure/latest/regions/aws-region-billing-codes.html), [AWS Local Zones](https://docs.aws.amazon.com/pdfs/local-zones/latest/ug/local-zones.pdf), [Google Cloud IP feed](https://www.gstatic.com/ipranges/cloud.json) and [Google Cloud regions](https://docs.cloud.google.com/compute/docs/regions-zones).

**Overwatch 2** combines [custom-game observations](https://us.forums.blizzard.com/en/overwatch/t/consistent-10%E2%80%9320-packet-loss-since-new-season-on-linux/998697?page=2) with community-maintained edge mappings from [Overwatch Server Lock](https://github.com/kaiser62/overwatch-server-lock/blob/main/src/ow-lock.ps1). The additional entries cover Chicago, Las Vegas, Seoul and Sydney. The Las Vegas and Sydney entries target entire /24 relay ranges. Game codes are location hints. A relay can carry multiple regions and is not a guarantee of the match location. Use the network graph to check your endpoint. See the [Blizzard forum discussion on connection failures](https://us.forums.blizzard.com/en/overwatch/t/how-can-i-block-specific-server-ip-addresses/353976).

**Steam games** use Valve's per-game SDR configuration, revision 1797464577. The sources are [Counter-Strike 2](https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=730), [Dota 2](https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=570), [Deadlock](https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=1422450) and [Team Fortress 2](https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=440). The catalog includes only sites with IPv4 relays, using Valve's site codes. Shared sets are stored once. Blocking a relay may change the network path while keeping the same game server. [YASP](https://github.com/dom1torii/yet-another-server-picker) uses this same source for CS2.

**Fortnite** uses DNS answers for [Epic's public subregion ping endpoints](https://www.epicgames.com/help/c-34254770/c-38015632/a22355516). Codes are hostname suffixes, not confirmed in-game match codes. Epic labels BAH as Bahrain. Its observed addresses were in a Google Doha range, so treat this as a logical subregion. Addresses may rotate and blocking these UDP endpoints may affect only latency estimates.

## Troubleshooting

Version 0.2 replaces the previous rule name separators. [Windows forbids the pipe character in rule names](https://learn.microsoft.com/en-us/windows/win32/api/netfw/nf-netfw-inetfwrule-put_name). If a previous apply failed, launch the updated executable, check your selections and apply again. The app now reports Windows error codes for native failures. If Windows reports a name conflict, inspect the existing rule and its group before making any manual changes.

## Build

Use stable Rust with the x86_64 MSVC target, Visual Studio C++ build tools and a Windows SDK. The desktop renderer uses OpenGL and the Windows Segoe UI and Consolas fonts.

```powershell
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Run `target\release\routezero.exe`. Optional tests need local Rocket League logs, read access to Windows Firewall and network access to the public GitHub release API. Run those with `cargo test --release --locked -- --include-ignored`. Tests construct unattached COM rules, simulate write failures and exercise the UI. The default suite never writes live policy.

A separate, feature-gated integration test requires explicit permission and an elevated test process. It creates, pauses, resumes, replaces, then removes a temporary pair limited to the test executable and the documentation address `192.0.2.1`. Run only `cargo test --features live-firewall-test --release firewall::tests::isolated_lifecycle -- --exact --ignored` in an authorized test environment. Do not combine this feature with the general `--include-ignored` command.
