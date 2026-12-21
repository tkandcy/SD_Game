#[cfg(not(target_arch = "wasm32"))]
fn write_key(key: &str, data: &str) -> Result<(), String> {
    write_at(std::path::Path::new("saves"), key, data)
}

#[cfg(not(target_arch = "wasm32"))]
fn write_at(dir: &std::path::Path, key: &str, data: &str) -> Result<(), String> {
    use std::fs;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{key}.json"));
    let temp = dir.join(format!("{key}.tmp"));
    fs::write(&temp, data).map_err(|e| e.to_string())?;
    if path.exists() {
        fs::copy(&path, dir.join(format!("{key}.bak"))).map_err(|e| e.to_string())?;
    }
    fs::rename(temp, path).map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_key(key: &str) -> Result<String, String> {
    std::fs::read_to_string(format!("saves/{key}.json")).map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .ok_or("找不到瀏覽器視窗")?
        .local_storage()
        .map_err(|_| "無法使用本機儲存")?
        .ok_or_else(|| "瀏覽器停用本機儲存".into())
}

#[cfg(target_arch = "wasm32")]
fn write_key(key: &str, data: &str) -> Result<(), String> {
    storage()?
        .set_item(&format!("sd-game-{key}"), data)
        .map_err(|_| "瀏覽器儲存失敗".into())
}

#[cfg(target_arch = "wasm32")]
fn read_key(key: &str) -> Result<String, String> {
    storage()?
        .get_item(&format!("sd-game-{key}"))
        .map_err(|_| "瀏覽器讀取失敗")?
        .ok_or_else(|| "尚無存檔".into())
}

fn slot_key(slot: usize) -> Result<String, String> {
    if slot < 3 {
        Ok(format!("slot-{}", slot + 1))
    } else {
        Err("存檔欄位無效".into())
    }
}

pub fn write(slot: usize, data: &str) -> Result<(), String> {
    write_key(&slot_key(slot)?, data)
}

pub fn read(slot: usize) -> Result<String, String> {
    let key = slot_key(slot)?;
    read_key(&key).or_else(|e| {
        if slot != 0 {
            return Err(e);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::fs::read_to_string("saves/quick.json").map_err(|_| e)
        }
        #[cfg(target_arch = "wasm32")]
        {
            storage()?
                .get_item("sd-game-quick-v1")
                .map_err(|_| e.clone())?
                .ok_or(e)
        }
    })
}

pub fn read_profile() -> Result<String, String> {
    read_key("campaign")
}
pub fn write_profile(data: &str) -> Result<(), String> {
    write_key("campaign", data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_distinct_and_bounded() {
        assert_ne!(slot_key(0).unwrap(), slot_key(1).unwrap());
        assert_ne!(slot_key(1).unwrap(), slot_key(2).unwrap());
        assert!(slot_key(3).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_slots_keep_independent_backups() {
        let dir = std::env::temp_dir().join(format!("starfront-save-test-{}", std::process::id()));
        assert!(!dir.exists());
        write_at(&dir, "slot-1", "first").unwrap();
        write_at(&dir, "slot-2", "other").unwrap();
        write_at(&dir, "slot-1", "updated").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("slot-1.json")).unwrap(),
            "updated"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("slot-1.bak")).unwrap(),
            "first"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("slot-2.json")).unwrap(),
            "other"
        );
        for file in ["slot-1.json", "slot-1.bak", "slot-2.json"] {
            std::fs::remove_file(dir.join(file)).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
