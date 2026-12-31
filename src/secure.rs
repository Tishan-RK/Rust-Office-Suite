use std::io;
use aes_gcm::{Aes256Gcm,Nonce,aead::{Aead,KeyInit,Payload}};
use argon2::{Argon2,Algorithm,Version,Params};
use zeroize::Zeroizing;
const MAGIC:&[u8;8]=b"ROSX0001";
const LEN:usize=36;
pub const MAX:usize=100*1024*1024;
fn err(s:&str)->io::Error{io::Error::other(s)}
fn cipher(password:&[u8],salt:&[u8])->io::Result<Aes256Gcm>{
 let mut key=Zeroizing::new([0u8;32]);let params=Params::new(65536,3,1,Some(32)).map_err(|_|err("Invalid key parameters"))?;
 Argon2::new(Algorithm::Argon2id,Version::V0x13,params).hash_password_into(password,salt,key.as_mut()).map_err(|_|err("Key derivation failed"))?;
 Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_|err("Key initialisation failed"))
}
pub fn encrypt(plain:&[u8],password:&[u8])->io::Result<Vec<u8>>{
 if plain.len()>MAX||password.len()<12||password.len()>1024{return Err(err("Use at least 12 password bytes and a document under 100 MB."));}
 let mut header=[0u8;LEN];header[..8].copy_from_slice(MAGIC);getrandom::fill(&mut header[8..]).map_err(|_|err("Secure random source failed"))?;
 let c=cipher(password,&header[8..24])?;let nonce=Nonce::try_from(&header[24..36]).map_err(|_|err("Nonce error"))?;
 let data=c.encrypt(&nonce,Payload{msg:plain,aad:&header}).map_err(|_|err("Encryption failed"))?;let mut out=header.to_vec();out.extend(data);Ok(out)
}
pub fn decrypt(data:&[u8],password:&[u8])->io::Result<Zeroizing<Vec<u8>>>{
 if data.len()<LEN+16||data.len()>MAX+LEN+16||&data[..8]!=MAGIC||password.is_empty()||password.len()>1024{return Err(err("Unsupported or damaged encrypted document."));}
 let c=cipher(password,&data[8..24])?;let nonce=Nonce::try_from(&data[24..36]).map_err(|_|err("Nonce error"))?;
 c.decrypt(&nonce,Payload{msg:&data[LEN..],aad:&data[..LEN]}).map(Zeroizing::new).map_err(|_|err("Incorrect password or damaged encrypted document."))
}
#[cfg(test)]#[test]fn encrypted_roundtrip_tamper(){let plain=crate::docx::encode_docx(&crate::docx::Document::from_text("Confidential test sentence")).unwrap();let pass=b"test password long";let a=encrypt(&plain,pass).unwrap();let b=encrypt(&plain,pass).unwrap();assert_ne!(a,b);assert!(!a.windows(plain.len()).any(|v|v==plain));let dec=decrypt(&a,pass).unwrap();assert_eq!(&*dec,&plain);let d=crate::docx::read_docx_reader(std::io::Cursor::new(&*dec)).unwrap();assert_eq!(d.plain(),"Confidential test sentence");assert!(decrypt(&a,b"incorrect password").is_err());let mut a=a;a[44]^=1;assert!(decrypt(&a,pass).is_err());}
