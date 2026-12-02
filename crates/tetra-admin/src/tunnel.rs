use crate::vault::AdminConfig;
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct SshTunnel {
    child: Child,
    pub local_port: u16,
}

impl SshTunnel {
    pub fn start(cfg: &AdminConfig) -> Result<Self, String> {
        if !Path::new(&cfg.tunnel_key_path).exists() {
            return Err(format!(
                "Missing SSH tunnel private key: {}",
                cfg.tunnel_key_path
            ));
        }
        if !Path::new(&cfg.known_hosts_path).exists() {
            return Err(format!(
                "Missing pinned SSH known_hosts: {}",
                cfg.known_hosts_path
            ));
        }

        let probe = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Failed picking ephemeral localhost port: {e}"))?;
        let local_port = probe
            .local_addr()
            .map_err(|e| format!("Failed reading local_addr: {e}"))?
            .port();
        drop(probe);

        let ssh_bin = if Path::new(r"C:\Windows\System32\OpenSSH\ssh.exe").exists() {
            r"C:\Windows\System32\OpenSSH\ssh.exe"
        } else {
            "ssh"
        };

        let forward_spec = format!("127.0.0.1:{local_port}:{}", cfg.remote_admin_addr);
        let target = format!("{}@{}", cfg.ssh_user, cfg.ssh_host);

        let mut cmd = Command::new(ssh_bin);
        cmd.args([
            "-i",
            &cfg.tunnel_key_path,
            "-o",
            "IdentitiesOnly=yes",
            "-o",
            "BatchMode=yes",
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            &format!("UserKnownHostsFile={}", cfg.known_hosts_path),
            "-o",
            "ExitOnForwardFailure=yes",
            "-o",
            "ConnectTimeout=5",
            "-o",
            "ServerAliveInterval=15",
            "-o",
            "ServerAliveCountMax=3",
            "-N",
            "-L",
            &forward_spec,
            &target,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed spawning ssh.exe tunnel: {e}"))?;

        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline {
            if let Ok(Some(status)) = child.try_wait() {
                let mut err_txt = String::new();
                if let Some(mut se) = child.stderr.take() {
                    use std::io::Read;
                    let _ = se.read_to_string(&mut err_txt);
                }
                return Err(format!(
                    "SSH tunnel exited early ({status}): {}",
                    err_txt.trim()
                ));
            }
            if TcpStream::connect(("127.0.0.1", local_port)).is_ok() {
                return Ok(Self { child, local_port });
            }
            std::thread::sleep(Duration::from_millis(80));
        }

        let _ = child.kill();
        let _ = child.wait();
        Err(format!(
            "Timed out waiting for SSH tunnel 127.0.0.1:{local_port} -> {}",
            cfg.remote_admin_addr
        ))
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for SshTunnel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
