#[cfg(not(target_arch = "wasm32"))]
pub fn write(data: &str) -> Result<(), String> {
    use std::fs;
    let dir = std::path::Path::new("saves");
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let temp = dir.join("quick.tmp");
    let path = dir.join("quick.json");
    fs::write(&temp, data).map_err(|e| e.to_string())?;
    if path.exists() {
        fs::copy(&path, dir.join("quick.bak")).map_err(|e| e.to_string())?;
    }
    fs::rename(temp, path).map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read() -> Result<String, String> {
    std::fs::read_to_string("saves/quick.json").map_err(|e| e.to_string())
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
pub fn write(data: &str) -> Result<(), String> {
    storage()?
        .set_item("sd-game-quick-v1", data)
        .map_err(|_| "瀏覽器儲存失敗".into())
}

#[cfg(target_arch = "wasm32")]
pub fn read() -> Result<String, String> {
    storage()?
        .get_item("sd-game-quick-v1")
        .map_err(|_| "瀏覽器讀取失敗")?
        .ok_or_else(|| "尚無存檔".into())
}
