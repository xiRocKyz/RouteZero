use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    net::IpAddr,
    path::{Path, PathBuf},
};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Server {
    pub region: String,
    pub code: String,
    pub city: String,
    pub country: String,
    pub hosts: String,
    pub networks: String,
}

impl Server {
    pub fn targets(&self, broad: bool) -> &str {
        if broad && !self.networks.is_empty() {
            &self.networks
        } else {
            &self.hosts
        }
    }
    pub fn matches(&self, text: &str) -> bool {
        let q = text.trim().to_lowercase();
        [
            &self.region,
            &self.code,
            &self.city,
            &self.country,
            &self.hosts,
            &self.networks,
        ]
        .iter()
        .any(|s| s.to_lowercase().contains(&q))
    }
}

pub const GAMES: &[(u64, &str)] = &[
    (1, "Rocket League"),
    (2, "Overwatch 2"),
    (3, "Counter-Strike 2"),
    (4, "Dota 2"),
    (5, "Deadlock"),
    (6, "Team Fortress 2"),
    (7, "Fortnite"),
];

pub fn title(id: u64) -> Option<&'static str> {
    GAMES.iter().find(|(key, _)| *key == id).map(|(_, s)| *s)
}

pub fn catalog(id: u64) -> Vec<Server> {
    include_str!("../data/servers.txt")
        .lines()
        .filter(|s| !s.starts_with('#'))
        .filter_map(|line| {
            let [key, region, code, city, country, hosts, networks]: [&str; 7] =
                line.split('|').collect::<Vec<_>>().try_into().unwrap();
            key.split(',')
                .any(|k| k.parse::<u64>().unwrap() == id)
                .then(|| Server {
                    region: region.into(),
                    code: code.into(),
                    city: city.into(),
                    country: country.into(),
                    hosts: hosts.into(),
                    networks: networks.into(),
                })
        })
        .collect()
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Game {
    pub id: u64,
    pub name: String,
    pub exe: String,
    pub broad: bool,
    #[serde(default)]
    pub tcp: bool,
    #[serde(default)]
    pub observed: std::collections::BTreeMap<String, BTreeSet<std::net::Ipv4Addr>>,
    pub selected: BTreeSet<String>,
    pub custom: Vec<Server>,
    #[serde(skip)]
    pub presets: Vec<Server>,
}

impl Game {
    pub fn rows(&self) -> impl Iterator<Item = &Server> {
        self.presets.iter().chain(&self.custom)
    }
    pub fn addresses(&self) -> BTreeSet<String> {
        self.rows()
            .filter(|s| self.selected.contains(&s.code))
            .flat_map(|s| s.targets(self.broad).split(','))
            .map(String::from)
            .collect()
    }
    pub fn add(&mut self, mut s: Server) -> Result<(), String> {
        s.city = s.city.trim().into();
        s.code = s.code.trim().into();
        if s.city.is_empty() || s.code.is_empty() {
            return Err("Enter a location and a server label.".into());
        }
        if self.rows().any(|r| r.code.eq_ignore_ascii_case(&s.code)) {
            return Err("This game already has that label.".into());
        }
        let hosts: BTreeSet<_> = s
            .hosts
            .split(',')
            .map(|v| network(v.trim(), false))
            .collect::<Result<_, _>>()?;
        if hosts.len() > 128 {
            return Err("Use at most 128 addresses per server.".into());
        }
        s.hosts = hosts.into_iter().collect::<Vec<_>>().join(",");
        s.region = "Custom".into();
        s.networks.clear();
        self.custom.push(s);
        Ok(())
    }
}

pub fn valid_exe(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute()
        && path.as_bytes().get(1) == Some(&b':')
        && !path.contains(['*', '?', '%', '"', '\0'])
        && p.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && p.is_file()
}

// Windows can return IPv4 netmasks in dotted decimal. Never accept firewall keywords or wildcards.
pub fn network(target: &str, windows_mask: bool) -> Result<String, String> {
    let error = "Use valid IPs or aligned CIDRs (IPv4 /8–32, IPv6 /32–128).";
    let (host, bits) = target
        .split_once('/')
        .map_or((target, None), |(h, b)| (h, Some(b)));
    let ip: IpAddr = host.parse().map_err(|_| error)?;
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        return Err(error.into());
    }
    let (value, width, min) = match ip {
        IpAddr::V4(a) => (u32::from(a) as u128, 32, 8),
        IpAddr::V6(a) => (u128::from(a), 128, 32),
    };
    let Some(mask) = bits else {
        return Ok(ip.to_string());
    };
    let n = if windows_mask && width == 32 && mask.contains('.') {
        let m = u32::from(mask.parse::<std::net::Ipv4Addr>().map_err(|_| error)?);
        if m.leading_ones() != m.count_ones() {
            return Err(error.into());
        }
        m.leading_ones()
    } else {
        mask.parse::<u32>().map_err(|_| error)?
    };
    if n < min || n > width || value.trailing_zeros() < width - n {
        return Err(error.into());
    }
    Ok(if n == width {
        ip.to_string()
    } else {
        format!("{ip}/{n}")
    })
}

pub fn installs(id: u64) -> Vec<String> {
    let suffixes: &[&str] = match id {
        1 => &[
            r"SteamLibrary\steamapps\common\rocketleague\Binaries\Win64\RocketLeague.exe",
            r"Program Files (x86)\Steam\steamapps\common\rocketleague\Binaries\Win64\RocketLeague.exe",
            r"Epic Games\rocketleague\Binaries\Win64\RocketLeague.exe",
            r"Program Files\Epic Games\rocketleague\Binaries\Win64\RocketLeague.exe",
        ],
        2 => &[
            r"Battle.net\Overwatch\_retail_\Overwatch.exe",
            r"Program Files (x86)\Overwatch\_retail_\Overwatch.exe",
            r"SteamLibrary\steamapps\common\Overwatch\Overwatch.exe",
            r"Program Files (x86)\Steam\steamapps\common\Overwatch\Overwatch.exe",
        ],
        3 => &[
            r"SteamLibrary\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
            r"Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
        ],
        4 => &[
            r"SteamLibrary\steamapps\common\dota 2 beta\game\bin\win64\dota2.exe",
            r"Program Files (x86)\Steam\steamapps\common\dota 2 beta\game\bin\win64\dota2.exe",
        ],
        5 => &[
            r"SteamLibrary\steamapps\common\Deadlock\game\bin\win64\deadlock.exe",
            r"Program Files (x86)\Steam\steamapps\common\Deadlock\game\bin\win64\deadlock.exe",
        ],
        6 => &[
            r"SteamLibrary\steamapps\common\Team Fortress 2\tf_win64.exe",
            r"Program Files (x86)\Steam\steamapps\common\Team Fortress 2\tf_win64.exe",
        ],
        7 => &[
            r"Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe",
            r"Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe",
        ],
        _ => return vec![],
    };
    let mut paths = vec![];
    for drive in b'C'..=b'Z' {
        let root = format!("{}:\\", drive as char);
        if unsafe {
            windows::Win32::Storage::FileSystem::GetDriveTypeW(&windows::core::HSTRING::from(&root))
        } != 3
        {
            continue;
        }
        for suffix in suffixes {
            let path = format!("{root}{suffix}");
            if valid_exe(&path) {
                paths.push(path)
            }
        }
    }
    paths
}

#[derive(Serialize, Deserialize, Default)]
pub struct Config {
    pub games: Vec<Game>,
    pub light: bool,
    pub accent: usize,
    pub compact: bool,
    pub collapsed: bool,
    pub motion: usize,
    pub current: usize,
}

fn path() -> Result<PathBuf, String> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?)
            .join("RouteZero")
            .join("settings.json"),
    )
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let mut cfg: Self = match fs::read(path()?) {
            Ok(data) => serde_json::from_slice(&data).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e.to_string()),
        };
        for &(id, name) in GAMES {
            if !cfg.games.iter().any(|g| g.id == id) {
                let found = installs(id);
                cfg.games.push(Game {
                    id,
                    name: name.into(),
                    exe: if found.len() == 1 {
                        found[0].clone()
                    } else {
                        String::new()
                    },
                    ..Game::default()
                })
            }
        }
        for g in &mut cfg.games {
            g.presets = catalog(g.id);
            if g.id == 1 {
                crate::rocket::merge(g);
            }
        }
        cfg.current = cfg.current.min(cfg.games.len() - 1);
        cfg.accent = cfg.accent.min(3);
        cfg.motion = cfg.motion.min(2);
        Ok(cfg)
    }
    pub fn save(&self) -> Result<(), String> {
        let file = path()?;
        fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap())
            .and_then(|_| fs::rename(tmp, file))
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inputs() {
        for s in [
            "",
            "*",
            "Any",
            "1.2.3.256",
            "1.2.3.4/24",
            "0.0.0.0/0",
            "127.0.0.1",
            "1.2.3.4:80",
            "::/0",
            "10.0.0.0/7",
            "1.2.3.4,Any",
            "192.0.2.0/255.255.255.0",
        ] {
            assert!(network(s, false).is_err(), "{s}");
        }
        assert_eq!(
            network("192.0.2.0/255.255.255.0", true).unwrap(),
            "192.0.2.0/24"
        );
        assert_eq!(network("2001:db8::1/128", false).unwrap(), "2001:db8::1");
    }
    #[test]
    fn catalog_integrity() {
        for (game, count) in [
            (1, 19),
            (2, 11),
            (3, 46),
            (4, 37),
            (5, 34),
            (6, 34),
            (7, 16),
        ] {
            let rows = catalog(game);
            assert_eq!(rows.len(), count);
            let mut codes = BTreeSet::new();
            for s in rows {
                assert!(codes.insert(s.code.clone()));
                for host in s.hosts.split(',') {
                    assert_eq!(network(host, false).unwrap(), host);
                    if host.contains('/') {
                        assert!(s.networks.is_empty());
                        continue;
                    }
                    let value = u32::from(host.parse::<std::net::Ipv4Addr>().unwrap());
                    assert!(
                        s.networks.is_empty()
                            || s.networks.split(',').any(|n| {
                                assert_eq!(network(n, false).unwrap(), n);
                                let (a, b) = n.split_once('/').unwrap();
                                (value ^ u32::from(a.parse::<std::net::Ipv4Addr>().unwrap()))
                                    .leading_zeros()
                                    >= b.parse().unwrap()
                            })
                    );
                }
            }
        }
    }
    #[test]
    fn selective() {
        let mut g = Game {
            presets: catalog(1),
            ..Default::default()
        };
        g.selected.extend(["ME6".into(), "EU5".into()]);
        let exact = g.addresses();
        assert_eq!(exact.len(), 4);
        assert!(exact.contains("34.165.169.23") && exact.contains("34.165.118.240"));
        assert!(exact.iter().all(|entry| !entry.contains('/')));
        g.broad = true;
        assert_eq!(
            g.addresses(),
            BTreeSet::from([
                "18.156.0.0/14".into(),
                "34.165.0.0/16".into(),
                "35.252.0.0/19".into()
            ])
        );
        g.broad = false;
        assert_eq!(g.addresses(), exact);
        assert!(
            g.add(Server {
                city: "Test".into(),
                code: "me6".into(),
                hosts: "192.0.2.2".into(),
                ..Default::default()
            })
            .is_err()
        );
    }
}
