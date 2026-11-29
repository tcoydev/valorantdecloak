//! Silah skin / buddy / sprey / unvan verisi (Loadouts.py portu).

use std::collections::HashMap;

use serde_json::Value;

use crate::consts::{SOCKET_BUDDY, SOCKET_CHROMA, SOCKET_SKIN, SPRAY_TYPE};
use crate::data::ValApi;
use crate::model::{Spray, Weapon};
use crate::riot::Riot;
use crate::util::{gs, log};

#[derive(Clone, Debug, Default)]
pub struct LoadoutOut {
    pub agent_img: Option<String>,
    pub title: Option<String>,
    pub weapons: Vec<Weapon>,
    pub sprays: Vec<Spray>,
}

fn find_by_uuid<'a>(list: &'a Value, uuid: &str) -> Option<&'a Value> {
    list.as_array()?
        .iter()
        .find(|x| x["uuid"].as_str().map(|u| u.eq_ignore_ascii_case(uuid)).unwrap_or(false))
}

fn s(v: &Value) -> Option<String> {
    v.as_str().map(String::from)
}

/// Bir silah için skin görünen ad ve ikon.
fn skin_entry(weapon: &Value, skin_id: &str, chroma_id: &str) -> (String, Option<String>) {
    let Some(skin) = find_by_uuid(&weapon["skins"], skin_id) else {
        return (String::new(), None);
    };
    let name = gs(skin, "displayName");
    let mut icon: Option<String> = None;
    if let Some(chroma) = find_by_uuid(&skin["chromas"], chroma_id) {
        icon = s(&chroma["fullRender"])
            .or_else(|| s(&chroma["displayIcon"]))
            .or_else(|| s(&skin["displayIcon"]));
    }
    if icon.is_none() {
        icon = s(&skin["displayIcon"]);
    }
    if icon.is_none() {
        icon = skin["levels"].as_array().and_then(|l| l.first()).and_then(|l| s(&l["displayIcon"]));
    }
    if name.starts_with("Standard") || name.starts_with("Melee") {
        icon = s(&weapon["displayIcon"]);
    }
    (name, icon)
}

fn weapons_from_items(items: &Value, val: &ValApi) -> Vec<Weapon> {
    let weapons = val.get("weapons");
    let buddies = val.get("buddies");
    let mut out = Vec::new();
    let Some(obj) = items.as_object() else { return out };
    for (wid, item) in obj {
        let Some(weapon) = find_by_uuid(&weapons["data"], wid) else { continue };
        let sockets = &item["Sockets"];
        let skin_id = sockets[SOCKET_SKIN]["Item"]["ID"].as_str().unwrap_or("");
        let chroma_id = sockets[SOCKET_CHROMA]["Item"]["ID"].as_str().unwrap_or("");
        let (skin_name, skin_icon) = skin_entry(weapon, skin_id, chroma_id);
        let buddy_id = sockets[SOCKET_BUDDY]["Item"]["ID"].as_str().unwrap_or("");
        let buddy_icon = find_by_uuid(&buddies["data"], buddy_id).and_then(|b| s(&b["displayIcon"]));
        out.push(Weapon {
            weapon: gs(weapon, "displayName"),
            skin_name,
            skin_icon,
            buddy_icon,
        });
    }
    out
}

/// Maç içi herkesin loadout'u: puuid -> LoadoutOut.
pub fn match_loadouts(
    riot: &Riot,
    val: &ValApi,
    match_id: &str,
    players: &[Value],
) -> HashMap<String, LoadoutOut> {
    let mut out = HashMap::new();
    let Some(resp) = riot.fetch("glz", &format!("/core-game/v1/matches/{match_id}/loadouts"), "get")
    else {
        log("loadout isteği başarısız, bu turda skin verisi atlanıyor");
        return out;
    };
    let mut by_subject: HashMap<String, Value> = HashMap::new();
    for e in resp.json["Loadouts"].as_array().cloned().unwrap_or_default() {
        let subj = gs(&e, "Subject").to_lowercase();
        if !subj.is_empty() && !gs(&e, "CharacterID").is_empty() {
            by_subject.insert(subj, e["Loadout"].clone());
        }
    }
    let agents = val.get("agents");
    let titles = val.get("playertitles");
    let sprays = val.get("sprays");

    for p in players {
        let subject = gs(p, "Subject");
        let Some(inv) = by_subject.get(&subject.to_lowercase()) else {
            out.insert(subject, LoadoutOut::default());
            continue;
        };
        let mut lo = LoadoutOut::default();
        let title_id = p["PlayerIdentity"]["PlayerTitleID"].as_str().unwrap_or("");
        lo.title = find_by_uuid(&titles["data"], title_id).and_then(|t| s(&t["titleText"]));
        let char_id = gs(p, "CharacterID");
        lo.agent_img = find_by_uuid(&agents["data"], &char_id).and_then(|a| s(&a["displayIcon"]));
        for sel in inv["Expressions"]["AESSelections"].as_array().cloned().unwrap_or_default() {
            if sel["TypeID"].as_str() != Some(SPRAY_TYPE) {
                continue;
            }
            let asset = gs(&sel, "AssetID");
            if let Some(sp) = find_by_uuid(&sprays["data"], &asset) {
                lo.sprays.push(Spray {
                    name: gs(sp, "displayName"),
                    icon: s(&sp["fullTransparentIcon"]).or_else(|| s(&sp["displayIcon"])),
                });
            }
        }
        lo.weapons = weapons_from_items(&inv["Items"], val);
        out.insert(subject, lo);
    }
    out
}

/// Menüdeyken kendi loadout'umuz (personalization endpoint).
pub fn self_loadout(riot: &Riot, val: &ValApi) -> Option<Vec<Weapon>> {
    let r = riot.fetch("pd", &format!("/personalization/v2/players/{}/playerloadout", riot.puuid()), "get")?;
    let guns = r.json["Guns"].as_array()?.clone();
    let weapons = val.get("weapons");
    let buddies = val.get("buddies");
    let mut out = Vec::new();
    for g in guns {
        let wid = gs(&g, "ID");
        let Some(weapon) = find_by_uuid(&weapons["data"], &wid) else { continue };
        let (skin_name, skin_icon) = skin_entry(weapon, &gs(&g, "SkinID"), &gs(&g, "ChromaID"));
        let buddy_icon =
            find_by_uuid(&buddies["data"], &gs(&g, "CharmID")).and_then(|b| s(&b["displayIcon"]));
        out.push(Weapon { weapon: gs(weapon, "displayName"), skin_name, skin_icon, buddy_icon });
    }
    Some(out)
}
