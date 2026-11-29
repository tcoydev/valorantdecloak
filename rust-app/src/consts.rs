pub const VERSION: &str = "3.0.0";
pub const HIDDEN_NAME: &str = "Gizli";
pub const HENRIK_PLACEHOLDER: &str = "YOUR_APIKEY";

pub const BEFORE_ASCENDANT: [&str; 17] = [
    "0df5adb9-4dcb-6899-1306-3e9860661dd3",
    "3f61c772-4560-cd3f-5d3f-a7ab5abda6b3",
    "0530b9c4-4980-f2ee-df5d-09864cd00542",
    "46ea6166-4573-1128-9cea-60a15640059b",
    "fcf2c8f4-4324-e50b-2e23-718e4a3ab046",
    "97b6e739-44cc-ffa7-49ad-398ba502ceb0",
    "ab57ef51-4e59-da91-cc8d-51a5a2b9b8ff",
    "52e9749a-429b-7060-99fe-4595426a0cf7",
    "71c81c67-4fae-ceb1-844c-aab2bb8710fa",
    "2a27e5d2-4d30-c9e2-b15a-93b8909a442c",
    "4cb622e1-4244-6da3-7276-8daaf1c01be2",
    "a16955a5-4ad0-f761-5e9e-389df1c892fb",
    "97b39124-46ce-8b55-8fd1-7cbf7ffe173f",
    "573f53ac-41a5-3a7d-d9ce-d6a6298e5704",
    "d929bc38-4ab6-7da4-94f0-ee84f8ac141e",
    "3e47230a-463c-a301-eb7d-67bb60357d4f",
    "808202d6-4f2b-a8ff-1feb-b3a0590ad79f",
];

pub const SOCKET_SKIN: &str = "bcef87d6-209b-46c6-8b19-fbe40bd95abc";
pub const SOCKET_CHROMA: &str = "3ad1b2b2-acdb-4524-852f-954a76ddae0a";
pub const SOCKET_BUDDY: &str = "77258665-71d1-4623-bc72-44db9bd5b3b3";
pub const SPRAY_TYPE: &str = "d5f120f8-ff8c-4aac-92ea-f2b5acbe9475";

pub const PARTY_COLORS: [(u8, u8, u8); 6] = [
    (245, 196, 81),
    (76, 151, 237),
    (67, 209, 122),
    (224, 101, 138),
    (176, 124, 240),
    (90, 209, 205),
];

type Rgb = (u8, u8, u8);

/// Rank tier -> (name, colour). Index = competitive tier number.
pub fn rank_info(tier: i64) -> (&'static str, Rgb) {
    const UNR: Rgb = (110, 110, 110);
    const IRON: Rgb = (112, 109, 102);
    const BRONZE: Rgb = (187, 143, 90);
    const SILVER: Rgb = (174, 178, 178);
    const GOLD: Rgb = (197, 186, 63);
    const PLAT: Rgb = (24, 167, 185);
    const DIA: Rgb = (216, 100, 199);
    const ASC: Rgb = (24, 148, 82);
    const IMM: Rgb = (221, 68, 68);
    const RAD: Rgb = (255, 253, 205);
    match tier {
        3 => ("Iron 1", IRON),
        4 => ("Iron 2", IRON),
        5 => ("Iron 3", IRON),
        6 => ("Bronze 1", BRONZE),
        7 => ("Bronze 2", BRONZE),
        8 => ("Bronze 3", BRONZE),
        9 => ("Silver 1", SILVER),
        10 => ("Silver 2", SILVER),
        11 => ("Silver 3", SILVER),
        12 => ("Gold 1", GOLD),
        13 => ("Gold 2", GOLD),
        14 => ("Gold 3", GOLD),
        15 => ("Platinum 1", PLAT),
        16 => ("Platinum 2", PLAT),
        17 => ("Platinum 3", PLAT),
        18 => ("Diamond 1", DIA),
        19 => ("Diamond 2", DIA),
        20 => ("Diamond 3", DIA),
        21 => ("Ascendant 1", ASC),
        22 => ("Ascendant 2", ASC),
        23 => ("Ascendant 3", ASC),
        24 => ("Immortal 1", IMM),
        25 => ("Immortal 2", IMM),
        26 => ("Immortal 3", IMM),
        27 => ("Radiant", RAD),
        _ => ("Unranked", UNR),
    }
}

pub fn gamemode_name(queue_id: Option<&str>) -> Option<String> {
    let q = queue_id?;
    let direct = match q {
        "newmap" => "Yeni Harita",
        "competitive" => "Dereceli",
        "unrated" => "Derecesiz",
        "swiftplay" => "Tam Gaz",
        "spikerush" => "Spike'a Hücum",
        "deathmatch" => "Ölüm Maçı",
        "ggteam" => "Tırmanış",
        "onefa" => "Kopya",
        "hurm" => "Takımlı Ölüm Maçı",
        "custom" => "Özel",
        "snowball" => "Kartopu Savaşı",
        "valaram" => "ARAM",
        "premier" => "Premier",
        "skirmish" => "Skirmish",
        "tournamentmode" => "Turnuva",
        "" => "Custom",
        _ => "",
    };
    if !direct.is_empty() {
        return Some(direct.to_string());
    }
    let low = q.to_lowercase();
    for (p, n) in [("premier", "Premier"), ("skirmish", "Skirmish"), ("tournament", "Turnuva")] {
        if low.starts_with(p) {
            return Some(n.to_string());
        }
    }
    let words: Vec<String> = q
        .split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect();
    Some(words.join(" "))
}

const CITIES: &[(&str, &str)] = &[
    ("frankfurt", "Frankfurt"), ("fra", "Frankfurt"), ("london", "London"), ("lhr", "London"),
    ("ldn", "London"), ("paris", "Paris"), ("cdg", "Paris"), ("par", "Paris"),
    ("stockholm", "Stockholm"), ("arn", "Stockholm"), ("madrid", "Madrid"), ("mad", "Madrid"),
    ("milan", "Milan"), ("mil", "Milan"), ("mxp", "Milan"), ("warsaw", "Warsaw"),
    ("waw", "Warsaw"), ("istanbul", "İstanbul"), ("ist", "İstanbul"), ("isb", "İstanbul"),
    ("bahrain", "Bahrain"), ("bhr", "Bahrain"), ("bah", "Bahrain"), ("dubai", "Dubai"),
    ("dxb", "Dubai"), ("tokyo", "Tokyo"), ("tyo", "Tokyo"), ("nrt", "Tokyo"),
    ("osaka", "Osaka"), ("kix", "Osaka"), ("seoul", "Seoul"), ("icn", "Seoul"),
    ("hongkong", "Hong Kong"), ("hkg", "Hong Kong"), ("singapore", "Singapore"),
    ("sgp", "Singapore"), ("sin", "Singapore"), ("sydney", "Sydney"), ("syd", "Sydney"),
    ("mumbai", "Mumbai"), ("bom", "Mumbai"), ("saopaulo", "São Paulo"), ("gru", "São Paulo"),
    ("sao", "São Paulo"), ("santiago", "Santiago"), ("scl", "Santiago"), ("oregon", "Oregon"),
    ("pdx", "Oregon"), ("ohio", "Ohio"), ("cmh", "Ohio"), ("virginia", "Virginia"),
    ("iad", "Virginia"), ("ashburn", "Virginia"), ("california", "California"),
    ("sjc", "California"), ("texas", "Texas"), ("dfw", "Texas"), ("atlanta", "Atlanta"),
    ("atl", "Atlanta"), ("chicago", "Chicago"), ("ord", "Chicago"), ("miami", "Miami"),
    ("mia", "Miami"),
];

fn city_of(tok: &str) -> Option<&'static str> {
    CITIES.iter().find(|(k, _)| *k == tok).map(|(_, v)| *v)
}

pub fn server_city(gamepod: &str) -> String {
    if gamepod.is_empty() {
        return String::new();
    }
    let low = gamepod.to_lowercase();
    for tok in low.split(|c: char| !c.is_ascii_alphanumeric()) {
        if let Some(c) = city_of(tok) {
            return c.to_string();
        }
        let base = tok.trim_end_matches(|c: char| c.is_ascii_digit());
        if !base.is_empty() {
            if let Some(c) = city_of(base) {
                return c.to_string();
            }
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn city_lookup() {
        assert_eq!(server_city("aresqa1-eu-fra1-1"), "Frankfurt");
        assert_eq!(server_city(""), "");
        assert_eq!(server_city("xyz"), "");
    }

    #[test]
    fn modes() {
        assert_eq!(gamemode_name(Some("competitive")).as_deref(), Some("Dereceli"));
        assert_eq!(gamemode_name(Some("premier-seasonmatch")).as_deref(), Some("Premier"));
        assert_eq!(gamemode_name(Some("new-mode_x")).as_deref(), Some("New Mode X"));
        assert_eq!(gamemode_name(None), None);
    }
}
