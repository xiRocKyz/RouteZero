# RouteZero

RouteZero is a portable Rust desktop app for Windows 10 and 11. Pick individual game server locations, inspect the remote addresses, and apply a pair of Windows Firewall block rules for one game executable. The built-in catalog covers Rocket League and Overwatch 2. Add another game with its own executable, labels and addresses.

![RouteZero server browser](docs/routezero.png)

## Block a location

1. Select the game and choose the actual game executable. If Steam and Epic both have Rocket League installed, choose the one you'll launch. Each game entry targets one executable.
2. Search by city, code or address with **Ctrl + F**. Open a location row to inspect its hosts and source. Toggle **Block** on the rows you want to exclude.
3. Start with **Exact IPs only**. The scope control can switch to **Provider ranges** for hosts with known cloud prefixes. This can cover rotating addresses and can also interrupt unrelated connections from that game. Custom entries always use the addresses you supplied.
4. Choose **Review rules**, check the program, addresses and protocol, then **Apply rules**. Windows may ask for administrator permission. Only the helper that changes the rules needs elevation.
5. Check **Firewall rules** for the installed inbound and outbound pair. To undo the block, choose **Remove game rules** there. To change just one location, update your selection and review the replacement pair.

**Test outside competitive matchmaking.** Blocking a connection can cause a failed join, disconnect or leaver penalty. A game may still assign you to a blocked location. RouteZero cannot force a particular matchmaking result.

## How filtering works

- Selections are saved drafts. Changing a switch, file, protocol or address scope has no firewall effect until you confirm. Closing the app leaves installed rules in place.
- Each game entry has two persistent rules in the `RouteZero` group, limited to its program and selected remote IPs on all profiles and ports. UDP is the default. You can switch a game to TCP in Settings. Rules apply to one protocol at a time.
- The helper validates the plan, checks rule ownership, updates the pair using the [Windows Firewall COM API](https://learn.microsoft.com/en-us/windows/win32/api/netfw/nn-netfw-inetfwrules), reads it back and attempts to restore the previous pair on failure. Group Policy and disabled firewall profiles can prevent enforcement.
- For recovery without the app, open `wf.msc` and inspect both Inbound Rules and Outbound Rules. Remove only the intended RouteZero entries in the RouteZero group. Do this before deleting your configuration or moving the app to another PC.
- Custom servers accept comma-separated IPv4 or IPv6 addresses and aligned CIDRs, up to 128 per entry and 256 distinct targets per game selection. Minimum prefixes are /8 for IPv4 and /32 for IPv6.
- Settings, drafts, local observations and custom entries live in `%LOCALAPPDATA%\RouteZero\settings.json`. The app has no background service, telemetry, packet capture or online catalog requests.

## Server data and limitations

The [catalog](data/servers.txt) is a December 2026 snapshot. Hosts rotate. Locations describe the provider region or reported endpoint and may differ from the match host. The prefixes are shared infrastructure. They cover the listed samples only and do not represent complete game-specific allocations.

**Rocket League** has 36 distinct regional probe addresses across 19 inferred codes. The mapping uses the order of `PingRegions` and numbered `All Regions Pinged` results from two PC log samples, excluding ME3, ME1 and ME2, which had cached failures and no corresponding live targets. The ME4 and ME6 samples fall within Google Cloud Doha and Tel Aviv prefixes respectively. These are inferences from probes. The game publisher has not confirmed the mapping. Exact probe blocks may affect only ping measurements.

- **Settings → Refresh from local logs** reads up to five recent `Launch*.log` files of at most 16 MiB each in `Documents\My Games\Rocket League\TAGame\Logs`. It recognizes regional ping lists and same-line reservation records with a game address. Only unambiguous IP matches to bundled prefixes are kept, up to ten per code. A successful refresh replaces previous local observations and retains built-in hosts. Raw lines, credentials and account data are never saved.
- Cloud geography was checked using the [AWS EC2 feed](https://ip-ranges.amazonaws.com/ip-ranges.json), [AWS region names](https://docs.aws.amazon.com/global-infrastructure/latest/regions/aws-region-billing-codes.html), [AWS Local Zones](https://docs.aws.amazon.com/pdfs/local-zones/latest/ug/local-zones.pdf), [Google Cloud IP feed](https://www.gstatic.com/ipranges/cloud.json) and [Google Cloud regions](https://docs.cloud.google.com/compute/docs/regions-zones).

**Overwatch 2** has seven locations based on [February 2026 custom-game observations](https://us.forums.blizzard.com/en/overwatch/t/consistent-10%E2%80%9320-packet-loss-since-new-season-on-linux/998697?page=2). The Amsterdam relay can carry traffic for other regions. Shared relays make some locations impossible to isolate by IP. Use the in-game network graph to check your own endpoint and add custom entries as needed. See the [Blizzard forum discussion of blocking and connection failures](https://us.forums.blizzard.com/en/overwatch/t/how-can-i-block-specific-server-ip-addresses/353976).

## Build

Use stable Rust with the x86_64 MSVC target, Visual Studio C++ build tools and a Windows SDK. The desktop renderer uses OpenGL and the Windows Segoe UI and Consolas fonts.

```powershell
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Run `target\release\routezero.exe`. Two optional tests need local Rocket League logs and read access to Windows Firewall. Run those with `cargo test --release --locked -- --include-ignored`. Tests construct unattached COM rules, simulate write failures and exercise the UI. They never modify the live policy.
