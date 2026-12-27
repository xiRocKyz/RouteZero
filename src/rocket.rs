//! Opt-in, local extraction. Only keep addresses inside one of the documented
//! provider prefixes. Never retain account, lobby or reservation strings.
use crate::model::{Game, Server};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    net::{Ipv4Addr, SocketAddrV4},
    path::PathBuf,
};
use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};

fn contains(net: &str, ip: Ipv4Addr) -> bool {
    let Some((base, len)) = net.split_once('/') else {
        return false;
    };
    let (Ok(base), Ok(len)) = (base.parse::<Ipv4Addr>(), len.parse::<u32>()) else {
        return false;
    };
    (u32::from(base) ^ u32::from(ip)).leading_zeros() >= len
}

fn endpoints(body: &str) -> BTreeSet<Ipv4Addr> {
    let mut result = BTreeSet::new();
    for line in body.lines() {
        if let Some((_, list)) = line.split_once(" PingRegions (") {
            for item in list.trim_end_matches(')').split(',') {
                if let Ok(addr) = item.trim().trim_matches('"').parse::<SocketAddrV4>() {
                    result.insert(*addr.ip());
                }
            }
        } else if line.contains("ServerName=\"")
            && line.contains("Reservation=")
            && let Some((_, value)) = line.split_once("GameURL=\"")
            && let Some((addr, _)) = value.split_once('"')
            && let Ok(addr) = addr.parse::<SocketAddrV4>()
        {
            result.insert(*addr.ip());
        }
    }
    result
}

fn read_logs() -> Result<BTreeSet<Ipv4Addr>, String> {
    let docs = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None)
            .map_err(|e| e.to_string())?;
        let path = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        PathBuf::from(path.map_err(|e| e.to_string())?)
    };
    let dir = docs.join(r"My Games\Rocket League\TAGame\Logs");
    let mut files = fs::read_dir(dir)
        .map_err(|_| "Rocket League logs unavailable in Documents. Launch the game first.")?
        .flatten()
        .filter(|f| {
            let name = f.file_name().to_string_lossy().to_lowercase();
            name.starts_with("launch")
                && name.ends_with(".log")
                && f.file_type().is_ok_and(|t| t.is_file())
        })
        .collect::<Vec<_>>();
    files.sort_by_cached_key(|f| std::cmp::Reverse(f.metadata().and_then(|m| m.modified()).ok()));
    let mut ips = BTreeSet::new();
    for f in files.into_iter().take(5) {
        if f.metadata().is_ok_and(|m| m.len() <= 16 * 1024 * 1024)
            && let Ok(data) = fs::read(f.path())
        {
            ips.extend(endpoints(&String::from_utf8_lossy(&data)));
        }
    }
    Ok(ips)
}

type Observations = BTreeMap<String, BTreeSet<Ipv4Addr>>;
fn assign(presets: &[Server], ips: BTreeSet<Ipv4Addr>) -> Observations {
    let mut observations = Observations::new();
    for ip in ips {
        let mut possible = presets
            .iter()
            .filter(|s| s.networks.split(',').any(|n| contains(n, ip)));
        if let Some(server) = possible.next()
            && possible.next().is_none()
        {
            let bucket = observations.entry(server.code.clone()).or_default();
            if bucket.len() < 10 {
                bucket.insert(ip);
            }
        }
    }
    observations
}

pub fn merge(game: &mut Game) {
    for s in &mut game.presets {
        if let Some(ips) = game.observed.get(&s.code) {
            let mut values: Vec<_> = s.hosts.split(',').map(String::from).collect();
            for ip in ips {
                let host = ip.to_string();
                if !values.contains(&host) && s.networks.split(',').any(|n| contains(n, *ip)) {
                    values.push(host)
                }
            }
            s.hosts = values.join(",");
        }
    }
}

pub fn refresh(game: &mut Game) -> Result<String, String> {
    let ips = read_logs()?;
    let observations = assign(&game.presets, ips);
    let count: usize = observations.values().map(|v| v.len()).sum();
    if count == 0 {
        return Err("No addresses matched the documented regions. Existing data was kept.".into());
    }
    game.observed = observations;
    game.presets = crate::model::catalog(1);
    merge(game);
    Ok(format!(
        "Matched {count} unique addresses across {} codes in recent Rocket League logs. Exact IPs now include these observations alongside the presets. Review pending changes before applying.",
        game.observed.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn me6_stops_before_the_dammam_range() {
        let ips = ["35.252.0.1", "35.252.31.255", "35.252.32.0", "35.252.64.1"]
            .map(|s| s.parse::<Ipv4Addr>().unwrap());
        let map = assign(&crate::model::catalog(1), ips.into());
        assert_eq!(map["ME6"], BTreeSet::from([ips[0], ips[1]]));
    }
    #[test]
    fn filters_other_services() {
        let data = r#"DevOnline: 34.18.14.1:443
RegionPinger_X_0 PingRegions ("34.18.14.9:15001","34.18.14.9:15002","192.0.2.5:15001")
Reservation=(ServerName="ME6-example",GameURL="34.165.1.2:7777",Other="discard")"#;
        let map = assign(&crate::model::catalog(1), endpoints(data));
        assert_eq!(map.len(), 2);
        assert_eq!(map["ME4"].len(), 1);
        assert_eq!(map["ME6"].len(), 1);
    }
    #[test]
    #[ignore = "requires a local Rocket League installation with logs"]
    fn local_logs() {
        let mut game = Game {
            presets: crate::model::catalog(1),
            ..Default::default()
        };
        println!("{}", refresh(&mut game).unwrap());
    }
}
