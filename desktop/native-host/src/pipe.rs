//! One local pipe per user. As on Linux, processes under the same account are trusted.
use std::{io, os::windows::io::AsRawHandle, ptr::null_mut, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::*,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, *},
    System::Threading::*,
};

struct Local(*mut std::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}

fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text = null_mut();
    // Both token and security descriptor callers retain the SID through conversion.
    unsafe {
        if sid.is_null() || ConvertSidToStringSidW(sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let _free = Local(text.cast());
        let mut n = 0;
        while *text.add(n) != 0 {
            n += 1;
        }
        Ok(String::from_utf16_lossy(std::slice::from_raw_parts(
            text, n,
        )))
    }
}
fn identity() -> io::Result<String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        // Aligned storage for TOKEN_USER and its inline SID. Fail closed on overflow.
        let mut buf = [0usize; 128];
        let mut used = 0;
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            std::mem::size_of_val(&buf) as u32,
            &mut used,
        );
        let err = io::Error::last_os_error();
        CloseHandle(token);
        if ok == 0 {
            return Err(err);
        }
        sid_text((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}
fn name(id: &str) -> String {
    format!(r"\\.\pipe\maglev.desktop.v1.{id}")
}
pub fn listen(first: bool) -> io::Result<NamedPipeServer> {
    let id = identity()?;
    let acl: Vec<u16> = format!("O:{id}D:P(A;;GA;;;{id})\0")
        .encode_utf16()
        .collect();
    unsafe {
        let mut sd = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            acl.as_ptr(),
            1,
            &mut sd,
            null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let _free = Local(sd);
        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        ServerOptions::new()
            .reject_remote_clients(true)
            .first_pipe_instance(first)
            .create_with_security_attributes_raw(name(&id), std::ptr::addr_of_mut!(sa).cast())
    }
}
fn check_owner(c: &NamedPipeClient, id: &str) -> io::Result<()> {
    unsafe {
        let mut owner = null_mut();
        let mut sd = null_mut();
        let rc = GetSecurityInfo(
            c.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut sd,
        );
        if rc != 0 {
            return Err(io::Error::from_raw_os_error(rc as i32));
        }
        let _free = Local(sd);
        if sid_text(owner)? != id {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}
pub fn exchange(body: &[u8]) -> io::Result<Vec<u8>> {
    let id = identity()?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(4), async {
                let mut c = loop {
                    match ClientOptions::new().open(name(&id)) {
                        Ok(c) => break c,
                        Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                            tokio::time::sleep(Duration::from_millis(25)).await
                        }
                        Err(e) => return Err(e),
                    }
                };
                check_owner(&c, &id)?;
                c.write_u32_le(body.len() as u32).await?;
                c.write_all(body).await?;
                let n = c.read_u32_le().await? as usize;
                if !(1..=super::MAX).contains(&n) {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let mut response = vec![0; n];
                c.read_exact(&mut response).await?;
                Ok(response)
            })
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
        })
}

#[test]
fn local_round_trip() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(8), async {
                let mut server = listen(true).unwrap();
                assert!(listen(true).is_err());
                let client = tokio::task::spawn_blocking(|| exchange(b"ping").unwrap());
                server.connect().await.unwrap();
                let _next = listen(false).unwrap();
                assert_eq!(server.read_u32_le().await.unwrap(), 4);
                let mut bytes = [0; 4];
                server.read_exact(&mut bytes).await.unwrap();
                assert_eq!(&bytes, b"ping");
                server.write_u32_le(4).await.unwrap();
                server.write_all(b"pong").await.unwrap();
                assert_eq!(client.await.unwrap(), b"pong");
            })
            .await
            .unwrap()
        })
}
