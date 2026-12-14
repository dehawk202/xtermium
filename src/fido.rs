//! SSH logins signed by a FIDO2 security key: sk-ssh-ed25519@openssh.com and
//! sk-ecdsa-sha2-nistp256@openssh.com (OpenSSH's PROTOCOL.u2f). The private key file holds only the
//! key's handle; the security key signs when it's touched, either through the SSH agent or, on
//! Windows, by xtermium itself through webauthn.dll (ordinary programs can't open FIDO devices
//! there). `FileKey` and `AgentKey` are the two signers ssh.rs gives russh.

use crate::prompt::Prompter;
use anyhow::{Context, Result, anyhow, bail, ensure};
use russh::Signer;
use russh::client::{AuthResult, Handle, Handler};
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::signature::Verifier;
use russh::keys::ssh_key::{Signature, private::KeypairData};
use russh::keys::{Algorithm, HashAlg, PrivateKey};
use sha2::{Digest, Sha256};
use std::time::Duration;

/// The question's title; App.svelte shows it with Cancel only.
pub const TITLE: &str = "Touch your security key";
const WAIT: Duration = Duration::from_secs(60);
/// The private key file's flag for a key made with `verify-required`: its PIN is asked for too.
const VERIFY: u8 = 4;

/// What a security key answers: the authenticator data and its signature over that and the
/// message's SHA-256.
struct Assertion {
    data: Vec<u8>,
    signature: Vec<u8>,
}

pub fn is_sk(a: &Algorithm) -> bool {
    matches!(a, Algorithm::SkEd25519 | Algorithm::SkEcdsaSha2NistP256)
}

/// Waits for `sign` with "Touch your security key" on screen, for a minute at most; Cancel there
/// (or the tab closing, which drops this future) stops it. One at a time: Windows shows one
/// such question, and tabs reconnecting together would each ask.
async fn touch<T>(prompt: &Prompter, name: &str, sign: impl Future<Output = Result<T>>) -> Result<T> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _turn = TURN.lock().await;
    let text = format!("Logging in with {name}.\nTouch your security key to go on. It may ask for its PIN first.");
    tokio::select! {
        biased;
        r = tokio::time::timeout(WAIT, sign) => r.unwrap_or_else(|_| Err(anyhow!("it wasn't touched within {} s", WAIT.as_secs()))),
        _ = prompt.confirm(TITLE, text) => bail!("you cancelled"),
    }
}

/// Signs with the security key a private key file points at.
pub struct FileKey<'a> {
    pub key: &'a PrivateKey,
    pub name: &'a str,
    pub prompt: &'a Prompter,
    /// Set once a touch was asked for: a login that then fails isn't tried again by itself.
    pub touched: &'a mut bool,
}

impl Signer for FileKey<'_> {
    type Error = anyhow::Error;

    async fn auth_sign(&mut self, _: &AgentIdentity, _: Option<HashAlg>, mut data: Vec<u8>) -> Result<Vec<u8>> {
        *self.touched = true;
        let blob = touch(self.prompt, self.name, sign(self.key, &data)).await?;
        string(&mut data, &blob);
        Ok(data)
    }
}

/// Signs with a key in the SSH agent, asking for the touch when it's a security key's.
pub struct AgentKey<'a, S: AgentStream> {
    pub agent: &'a mut AgentClient<S>,
    pub name: &'a str,
    pub prompt: &'a Prompter,
    pub touched: &'a mut bool,
}

impl<S: AgentStream + Unpin + Send> Signer for AgentKey<'_, S> {
    type Error = anyhow::Error;

    async fn auth_sign(&mut self, id: &AgentIdentity, hash: Option<HashAlg>, data: Vec<u8>) -> Result<Vec<u8>> {
        let sign = async { self.agent.sign_request(id, hash, data).await.context("the SSH agent didn't sign") };
        if !is_sk(&id.public_key().algorithm()) {
            return sign.await;
        }
        *self.touched = true;
        touch(self.prompt, self.name, sign).await
    }
}

/// Offers `id`, a key or a certificate, to the server; `signer` signs if it's accepted.
pub async fn offer<H: Handler>(
    h: &mut Handle<H>,
    user: &str,
    id: AgentIdentity,
    hash: Option<HashAlg>,
    signer: &mut impl Signer<Error = anyhow::Error>,
) -> Result<AuthResult> {
    match id {
        AgentIdentity::PublicKey { key, .. } => h.authenticate_publickey_with(user, key, hash, signer).await,
        AgentIdentity::Certificate { certificate, .. } => h.authenticate_certificate_with(user, certificate, hash, signer).await,
    }
}

/// SSH's `string`: the length, then the bytes.
fn string(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_be_bytes());
    out.extend(bytes);
}

/// `message` signed by the security key behind `key`, as the server expects it.
async fn sign(key: &PrivateKey, message: &[u8]) -> Result<Vec<u8>> {
    let (application, flags, handle) = match key.key_data() {
        KeypairData::SkEd25519(k) => (k.public().application(), k.flags(), k.key_handle()),
        KeypairData::SkEcdsaSha2NistP256(k) => (k.public().application(), k.flags(), k.key_handle()),
        _ => bail!("it isn't a security key's"),
    };
    let verify = flags & VERIFY != 0;
    #[cfg(not(test))]
    let answer = assertion(application, handle, message, verify).await?;
    #[cfg(test)]
    let answer = tests::assertion(application, handle, message, verify).await?;
    let blob = blob(&key.algorithm(), application, &answer)?;
    // Checked here, where a wrong answer can be told from a server's refusal.
    let signature = Signature::try_from(&blob[..]).context("the security key's answer")?;
    key.public_key().key_data().verify(message, &signature).map_err(|_| anyhow!("its signature doesn't match the key"))?;
    Ok(blob)
}

/// PROTOCOL.u2f's signature: string algorithm, string signature, byte flags, uint32 counter. The
/// server rebuilds what was signed from the application, the flags and the counter alone, so
/// authenticator data holding anything more can't be used.
fn blob(algorithm: &Algorithm, application: &str, a: &Assertion) -> Result<Vec<u8>> {
    ensure!(a.data.len() == 37 && a.data[..32] == Sha256::digest(application.as_bytes())[..], "the security key's answer is for something else");
    let mut out = vec![];
    string(&mut out, algorithm.as_str().as_bytes());
    match algorithm {
        Algorithm::SkEcdsaSha2NistP256 => {
            let (r, s) = der(&a.signature).context("the security key's signature can't be read")?;
            let mut rs = vec![];
            string(&mut rs, r);
            string(&mut rs, s);
            string(&mut out, &rs);
        }
        _ => string(&mut out, &a.signature),
    }
    out.extend(&a.data[32..]);
    Ok(out)
}

/// The two integers of a DER ECDSA signature (SEQUENCE of two INTEGERs; P-256's always has
/// one-byte lengths). Their bytes are what an SSH mpint holds: big-endian, signed, shortest form.
fn der(sig: &[u8]) -> Option<(&[u8], &[u8])> {
    fn part(b: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
        let (head, rest) = b.split_at_checked(2)?;
        if head[0] == tag && head[1] < 0x80 { rest.split_at_checked(head[1].into()) } else { None }
    }
    let (seq, end) = part(sig, 0x30)?;
    let (r, rest) = part(seq, 2)?;
    let (s, rest) = part(rest, 2)?;
    (end.is_empty() && rest.is_empty()).then_some((r, s))
}

// ponytail: the agent on Linux and macOS, which talks to the key there (ssh-sk-helper). Signing
// here too needs a CTAP2 HID stack with cancel and PINs, and real keys on both systems to try it.
#[cfg(not(windows))]
#[cfg_attr(test, allow(dead_code))]
async fn assertion(_: &str, _: &[u8], _: &[u8], _: bool) -> Result<Assertion> {
    bail!("on Linux and macOS a security key works through your SSH agent: add it with ssh-add")
}

/// The window Windows puts its question over when none of ours is in front (main.rs sets it).
#[cfg(windows)]
pub static WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Asks Windows (webauthn.dll) for the signature. Its dialog takes the touch and the PIN.
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
async fn assertion(application: &str, handle: &[u8], message: &[u8], verify: bool) -> Result<Assertion> {
    let api = win::Api::load()?;
    let op = win::Operation::start(api)?;
    let (id, done) = (op.id, op.done.clone());
    let (application, mut handle, mut message) = (windows::core::HSTRING::from(application), handle.to_vec(), message.to_vec());
    tokio::task::spawn_blocking(move || {
        let r = api.assertion(&application, &mut handle, &mut message, verify, id);
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        r
    })
    .await?
}

#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
mod win {
    use super::*;
    use std::sync::{Arc, atomic::AtomicBool, atomic::Ordering::Relaxed};
    use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_TIMEOUT, HWND, NTE_DEVICE_NOT_FOUND, NTE_NOT_FOUND, NTE_USER_CANCELLED};
    use windows::Win32::Networking::WindowsWebServices::*;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible};
    use windows::core::{GUID, HRESULT, HSTRING, PCWSTR, s, w};

    type Get = unsafe extern "system" fn(
        HWND,
        PCWSTR,
        *const WEBAUTHN_CLIENT_DATA,
        *const WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS,
        *mut *mut WEBAUTHN_ASSERTION,
    ) -> HRESULT;
    type Free = unsafe extern "system" fn(*const WEBAUTHN_ASSERTION);
    type NewId = unsafe extern "system" fn(*mut GUID) -> HRESULT;
    type Cancel = unsafe extern "system" fn(*const GUID) -> HRESULT;

    /// webauthn.dll's functions, looked up when first needed: linked, the app wouldn't start on a
    /// Windows older than 10 1903, which lacks the file.
    #[derive(Clone, Copy)]
    pub struct Api {
        get: Get,
        free: Free,
        new_id: NewId,
        cancel: Cancel,
    }

    impl Api {
        pub fn load() -> Result<Self> {
            type Any = unsafe extern "system" fn() -> isize;
            let find = || unsafe {
                let dll = LoadLibraryExW(w!("webauthn.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                // SAFETY: the signatures are webauthn.h's, as the `windows` crate declares them.
                Some(Api {
                    get: std::mem::transmute::<Any, Get>(GetProcAddress(dll, s!("WebAuthNAuthenticatorGetAssertion"))?),
                    free: std::mem::transmute::<Any, Free>(GetProcAddress(dll, s!("WebAuthNFreeAssertion"))?),
                    new_id: std::mem::transmute::<Any, NewId>(GetProcAddress(dll, s!("WebAuthNGetCancellationId"))?),
                    cancel: std::mem::transmute::<Any, Cancel>(GetProcAddress(dll, s!("WebAuthNCancelCurrentOperation"))?),
                })
            };
            find().context("this Windows has no support for security keys (Windows 10 1903 or newer does)")
        }

        pub fn assertion(self, application: &HSTRING, handle: &mut [u8], message: &mut [u8], verify: bool, mut id: GUID) -> Result<Assertion> {
            let window = window().context("there is no xtermium window on screen to ask over; show it and connect again")?;
            // Windows hashes the "client data" with SHA-256 and the key signs that hash: given the
            // SSH message itself, that is exactly OpenSSH's signature.
            let client = WEBAUTHN_CLIENT_DATA {
                dwVersion: WEBAUTHN_CLIENT_DATA_CURRENT_VERSION,
                cbClientDataJSON: message.len() as u32,
                pbClientDataJSON: message.as_mut_ptr(),
                pwszHashAlgId: WEBAUTHN_HASH_ALGORITHM_SHA_256,
            };
            let mut credential = WEBAUTHN_CREDENTIAL {
                dwVersion: WEBAUTHN_CREDENTIAL_CURRENT_VERSION,
                cbId: handle.len() as u32,
                pbId: handle.as_mut_ptr(),
                pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
            };
            let options = WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS {
                dwVersion: WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS_VERSION_3,
                dwTimeoutMilliseconds: WAIT.as_millis() as u32,
                CredentialList: WEBAUTHN_CREDENTIALS { cCredentials: 1, pCredentials: &mut credential },
                dwAuthenticatorAttachment: WEBAUTHN_AUTHENTICATOR_ATTACHMENT_ANY,
                dwUserVerificationRequirement: if verify {
                    WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED
                } else {
                    WEBAUTHN_USER_VERIFICATION_REQUIREMENT_DISCOURAGED
                },
                pCancellationId: &mut id,
                ..Default::default()
            };
            let mut out = std::ptr::null_mut();
            OPEN.store(true, Relaxed);
            // SAFETY: everything the options point at lives until the call returns; the answer is
            // Windows' until `free`.
            unsafe {
                let hr = (self.get)(window, PCWSTR(application.as_ptr()), &client, &options, &mut out);
                OPEN.store(false, Relaxed);
                if hr.is_err() || out.is_null() {
                    bail!(said(hr));
                }
                let a = &*out;
                let copy = |p: *const u8, n: u32| if p.is_null() { vec![] } else { std::slice::from_raw_parts(p, n as usize).to_vec() };
                let answer = Assertion { data: copy(a.pbAuthenticatorData, a.cbAuthenticatorData), signature: copy(a.pbSignature, a.cbSignature) };
                (self.free)(out);
                Ok(answer)
            }
        }
    }

    /// Windows' error as a person would say it.
    fn said(hr: HRESULT) -> String {
        match hr {
            NTE_USER_CANCELLED => "you cancelled, or it wasn't touched in time".into(),
            NTE_NOT_FOUND | NTE_DEVICE_NOT_FOUND => "no security key plugged in holds this key".into(),
            h if h == ERROR_CANCELLED.to_hresult() => "you cancelled".into(),
            h if h == ERROR_TIMEOUT.to_hresult() => "it wasn't touched in time".into(),
            h => format!("Windows said {}", windows::core::Error::from_hresult(h)),
        }
    }

    /// Our window in front (a detached one too), else the main one while it shows. Never another
    /// program's: Windows takes the keyboard and mouse from the window its question is over.
    fn window() -> Option<HWND> {
        unsafe {
            let front = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(front, Some(&mut pid));
            let main = HWND(WINDOW.load(Relaxed) as _);
            if pid == GetCurrentProcessId() { Some(front) } else { IsWindowVisible(main).as_bool().then_some(main) }
        }
    }

    /// Windows is showing a question of ours.
    static OPEN: AtomicBool = AtomicBool::new(false);

    /// One question on screen. Dropped before Windows answered, it asks Windows to take the
    /// question away.
    ///
    /// Windows 11 can ignore that (seen on build 26300: the dialog that looks for the key stays, the
    /// timeout ignored too) and wait for its own Cancel. The login has gone on by then, and only a
    /// blocking thread waits; `start` keeps a second question from opening on top.
    pub struct Operation {
        api: Api,
        pub id: GUID,
        pub done: Arc<AtomicBool>,
    }

    impl Operation {
        pub fn start(api: Api) -> Result<Self> {
            ensure!(!OPEN.load(Relaxed), "Windows is still showing its last question: close it and try again");
            let mut id = GUID::zeroed();
            unsafe { (api.new_id)(&mut id) }.ok().context("asking Windows for the security key")?;
            Ok(Self { api, id, done: Default::default() })
        }
    }

    impl Drop for Operation {
        fn drop(&mut self) {
            if self.done.load(Relaxed) {
                return;
            }
            let (api, id, done) = (self.api, self.id, self.done.clone());
            // Windows says yes to a cancel even before the question is up, when it does nothing, so
            // it's said again until the waiting thread is back.
            std::thread::spawn(move || {
                for _ in 0..120 {
                    if done.load(Relaxed) {
                        return;
                    }
                    let _ = unsafe { (api.cancel)(&id) };
                    std::thread::sleep(Duration::from_millis(500));
                }
            });
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, Ed25519KeyPair, KeyPair};
    use russh::keys::ssh_key::{private, public};

    /// A security key in software: its handle is the private key itself (`e` + an Ed25519 seed or
    /// `p` + PKCS#8), and any other handle is one nobody touches.
    pub(super) async fn assertion(application: &str, handle: &[u8], message: &[u8], verify: bool) -> Result<Assertion> {
        let mut data = Sha256::digest(application.as_bytes()).to_vec();
        data.push(if verify { 5 } else { 1 });
        data.extend(7u32.to_be_bytes());
        let mut signed = data.clone();
        signed.extend(Sha256::digest(message));
        let rng = ring::rand::SystemRandom::new();
        let signature = match handle.split_first() {
            Some((b'e', seed)) => Ed25519KeyPair::from_seed_unchecked(seed).unwrap().sign(&signed).as_ref().to_vec(),
            Some((b'p', pkcs8)) => {
                EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8, &rng).unwrap().sign(&rng, &signed).unwrap().as_ref().to_vec()
            }
            _ => std::future::pending().await,
        };
        Ok(Assertion { data, signature })
    }

    /// The private key files ssh-keygen would write for that software security key.
    pub fn keys() -> [PrivateKey; 2] {
        let seed: [u8; 32] = rand::random();
        let ed = Ed25519KeyPair::from_seed_unchecked(&seed).unwrap();
        let ed = public::Ed25519PublicKey(ed.public_key().as_ref().try_into().unwrap());
        let ed = private::SkEd25519::new(public::SkEd25519::new(ed, "ssh:"), 1, [b"e", &seed[..]].concat()).unwrap();
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let ec = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).unwrap();
        let Ok(public::EcdsaPublicKey::NistP256(point)) = public::EcdsaPublicKey::from_sec1_bytes(ec.public_key().as_ref()) else { panic!() };
        let ec = private::SkEcdsaSha2NistP256::new(public::SkEcdsaSha2NistP256::new(point, "ssh:"), 1 | VERIFY, [b"p", pkcs8.as_ref()].concat()).unwrap();
        [PrivateKey::new(ed.into(), "ed").unwrap(), PrivateKey::new(ec.into(), "ec").unwrap()]
    }

    /// A key nobody touches.
    pub fn untouched() -> PrivateKey {
        let k = public::SkEd25519::new(public::Ed25519PublicKey([1; 32]), "ssh:");
        PrivateKey::new(private::SkEd25519::new(k, 1, *b"h").unwrap().into(), "").unwrap()
    }

    /// The rule of PROTOCOL.u2f, written out here apart from ssh-key's own check: what's signed is
    /// SHA256(application) || flags || counter || SHA256(message), and the blob is the algorithm,
    /// the signature (for ECDSA r and s as mpints), the flags and the counter.
    #[tokio::test]
    async fn signatures_follow_the_sk_rule() {
        fn take<'a>(b: &mut &'a [u8]) -> &'a [u8] {
            let (n, rest) = b.split_at(4);
            let (s, rest) = rest.split_at(u32::from_be_bytes(n.try_into().unwrap()) as usize);
            *b = rest;
            s
        }
        // Many, as r and s are shorter or sign-padded only now and then.
        for (i, key) in std::iter::repeat_with(keys).take(40).flatten().enumerate() {
            let message = format!("message {i}").into_bytes();
            let out = sign(&key, &message).await.unwrap();
            let mut b = &out[..];
            assert_eq!(take(&mut b), key.algorithm().as_str().as_bytes());
            let mut sig = take(&mut b);
            assert_eq!(b, [if i % 2 == 0 { 1 } else { 5 }, 0, 0, 0, 7], "flags and counter, then nothing");
            let signed = [&Sha256::digest("ssh:")[..], b, &Sha256::digest(&message)[..]].concat();
            let check = |alg: &'static dyn ring::signature::VerificationAlgorithm, point: &[u8], sig: &[u8]| {
                ring::signature::UnparsedPublicKey::new(alg, point).verify(&signed, sig).unwrap();
            };
            match key.public_key().key_data() {
                public::KeyData::SkEd25519(k) => check(&ring::signature::ED25519, &k.public_key().0, sig),
                public::KeyData::SkEcdsaSha2NistP256(k) => {
                    let (r, s) = (take(&mut sig), take(&mut sig));
                    let fixed = [r, s].map(|n| {
                        assert!(n[0] < 0x80 && !(n[0] == 0 && n[1] < 0x80), "a positive mpint in its shortest form");
                        let n = n.strip_prefix(&[0]).unwrap_or(n);
                        [&vec![0; 32 - n.len()], n].concat()
                    });
                    check(&ring::signature::ECDSA_P256_SHA256_FIXED, k.ec_point().as_bytes(), &fixed.concat());
                }
                _ => panic!(),
            }
        }
        // Extension data after the counter was signed too, and the server couldn't know.
        let more = Assertion { data: [&Sha256::digest("ssh:")[..], &[0x81, 0, 0, 0, 7, 0xa0]].concat(), signature: vec![0; 64] };
        assert!(blob(&Algorithm::SkEd25519, "ssh:", &more).is_err());
        assert!(der(&[0x30, 6, 2, 1, 1, 2, 1]).is_none() && der(b"").is_none());
    }

    /// A minute without a touch ends the wait and says so.
    #[tokio::test(start_paused = true)]
    async fn an_untouched_key_gives_up() {
        let (prompt, asked) = Prompter::new();
        let e = touch(&prompt, "id", sign(&untouched(), b"x")).await.unwrap_err();
        assert!(e.to_string().contains("within 60 s"), "{e}");
        let q = asked.recv().unwrap();
        assert!(q.title == TITLE && q.reply.is_closed(), "the question goes too");
    }

    /// Cancel ends it at once.
    #[tokio::test]
    async fn a_touch_can_be_cancelled() {
        let (prompt, asked) = Prompter::new();
        std::thread::spawn(move || asked.recv().unwrap().reply.send(None));
        let e = touch(&prompt, "id", sign(&untouched(), b"x")).await.unwrap_err();
        assert!(e.to_string().contains("you cancelled"), "{e}");
    }
}
