use ed25519_dalek::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminConfig {
    pub device_id: String,
    pub pubkey_hex: String,
    pub ssh_host: String,
    pub ssh_user: String,
    pub remote_admin_addr: String,
    pub tunnel_key_path: String,
    pub known_hosts_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProvisionInfo {
    pub device_id: String,
    pub pubkey_hex: String,
    pub data_dir: String,
}

pub fn data_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .ok_or_else(|| "Neither LOCALAPPDATA nor HOME is set".to_string())?;
    Ok(PathBuf::from(base).join("TetraAdmin"))
}

pub fn dpapi_key_path(dir: &Path) -> PathBuf {
    dir.join("device.key.dpapi")
}

pub fn config_path(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

#[cfg(windows)]
fn read_machine_guid() -> Result<String, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    let subkey = to_wide(r"SOFTWARE\Microsoft\Cryptography");
    let value = to_wide("MachineGuid");
    let mut buf = [0u16; 256];
    let mut bytes_len = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut bytes_len,
        )
    };
    if status != 0 {
        return Err(format!("RegGetValueW(MachineGuid) failed with code {status}"));
    }
    let u16_len = (bytes_len as usize / 2).saturating_sub(1);
    let guid = String::from_utf16_lossy(&buf[..u16_len]).trim().to_string();
    if guid.is_empty() {
        return Err("Empty MachineGuid from registry".into());
    }
    Ok(guid)
}

#[cfg(not(windows))]
fn read_machine_guid() -> Result<String, String> {
    fs::read_to_string("/etc/machine-id")
        .map(|s| s.trim().to_string())
        .map_err(|e| format!("Failed reading /etc/machine-id: {e}"))
}

fn machine_entropy() -> Result<Vec<u8>, String> {
    let guid = read_machine_guid()?;
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(b"TetraAdmin-v1-DeviceKey:");
    hasher.update(guid.as_bytes());
    hasher.update(b":");
    hasher.update(host.as_bytes());
    Ok(hasher.finalize().to_vec())
}

#[cfg(windows)]
fn seal_key(secret: &[u8; 32]) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut entropy = machine_entropy()?;
    let mut secret_copy = *secret;

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: secret_copy.len() as u32,
        pbData: secret_copy.as_mut_ptr(),
    };
    let mut entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            &mut entropy_blob,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("Windows DPAPI CryptProtectData failed".into());
    }
    let sealed =
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    Ok(sealed)
}

#[cfg(not(windows))]
fn seal_key(_secret: &[u8; 32]) -> Result<Vec<u8>, String> {
    Err("DPAPI hardware vault is only supported on Windows".into())
}

#[cfg(windows)]
fn unseal_key(blob: &[u8]) -> Result<[u8; 32], String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut entropy = machine_entropy()?;
    let mut blob_copy = blob.to_vec();

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: blob_copy.len() as u32,
        pbData: blob_copy.as_mut_ptr(),
    };
    let mut entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            &mut entropy_blob,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return Err(
            "Windows DPAPI CryptUnprotectData denied (wrong Windows account, different PC, or corrupted key)."
                .into(),
        );
    }
    let raw =
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as _);
    }
    let arr: [u8; 32] = raw
        .try_into()
        .map_err(|_| "Unsealed key has invalid length".to_string())?;
    Ok(arr)
}

#[cfg(not(windows))]
fn unseal_key(_blob: &[u8]) -> Result<[u8; 32], String> {
    Err("DPAPI hardware vault is only supported on Windows".into())
}

pub fn provision_device(
    force: bool,
    ssh_host: &str,
    ssh_user: &str,
    remote_admin_addr: &str,
) -> Result<ProvisionInfo, String> {
    let dir = data_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating {}: {e}", dir.display()))?;

    let key_file = dpapi_key_path(&dir);
    let cfg_file = config_path(&dir);

    if !force && key_file.exists() && cfg_file.exists() {
        let (cfg, _) = load_identity()?;
        return Ok(ProvisionInfo {
            device_id: cfg.device_id,
            pubkey_hex: cfg.pubkey_hex,
            data_dir: dir.to_string_lossy().to_string(),
        });
    }

    let mut secret = [0u8; 32];
    getrandom::getrandom(&mut secret).map_err(|e| format!("RNG error: {e}"))?;
    let signing_key = SigningKey::from_bytes(&secret);
    let verifying_key: VerifyingKey = signing_key.verifying_key();
    let pubkey_bytes = verifying_key.to_bytes();
    let pubkey_hex = hex::encode(pubkey_bytes);

    let mut id_hasher = Sha256::new();
    id_hasher.update(&pubkey_bytes);
    let id_hex = hex::encode(id_hasher.finalize());
    let device_id = format!("tetra-pc-{}", &id_hex[..12]);

    let sealed = seal_key(&secret)?;
    fs::write(&key_file, &sealed)
        .map_err(|e| format!("Failed writing {}: {e}", key_file.display()))?;

    let cfg = AdminConfig {
        device_id: device_id.clone(),
        pubkey_hex: pubkey_hex.clone(),
        ssh_host: ssh_host.to_string(),
        ssh_user: ssh_user.to_string(),
        remote_admin_addr: remote_admin_addr.to_string(),
        tunnel_key_path: dir.join("tunnel_ed25519").to_string_lossy().to_string(),
        known_hosts_path: dir.join("known_hosts").to_string_lossy().to_string(),
    };
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(&cfg_file, json)
        .map_err(|e| format!("Failed writing {}: {e}", cfg_file.display()))?;

    Ok(ProvisionInfo {
        device_id,
        pubkey_hex,
        data_dir: dir.to_string_lossy().to_string(),
    })
}

pub fn load_identity() -> Result<(AdminConfig, SigningKey), String> {
    let dir = data_dir()?;
    let cfg_file = config_path(&dir);
    let key_file = dpapi_key_path(&dir);

    let cfg_raw = fs::read_to_string(&cfg_file).map_err(|e| {
        format!(
            "Missing {} ({e}). Run `TetraAdmin.exe --provision` on this PC first.",
            cfg_file.display()
        )
    })?;
    let cfg: AdminConfig = serde_json::from_str(&cfg_raw)
        .map_err(|e| format!("Invalid {}: {e}", cfg_file.display()))?;

    let sealed = fs::read(&key_file)
        .map_err(|e| format!("Missing {} ({e}).", key_file.display()))?;
    let secret = unseal_key(&sealed)?;
    let signing_key = SigningKey::from_bytes(&secret);
    let derived_pub = hex::encode(signing_key.verifying_key().to_bytes());
    if derived_pub != cfg.pubkey_hex {
        return Err("Unsealed Ed25519 key does not match configured pubkey_hex".into());
    }

    Ok((cfg, signing_key))
}
