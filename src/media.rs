//! Sound and video. Windows plays both; it is asked by name while the program runs, because some
//! editions of Windows come without a media player and the rest of the program has to work there.
use std::{collections::HashMap,ffi::c_void,io,path::{Path,PathBuf},sync::{Arc,Mutex,OnceLock}};
use serde::{Deserialize,Serialize};
use windows_sys::{Win32::{Foundation::HWND,System::{Com::{CoInitializeEx,COINIT_APARTMENTTHREADED},LibraryLoader::{GetProcAddress,LoadLibraryW}}},core::GUID};
type P=*mut c_void;type HR=i32;
/// How a sound or a video in a presentation is played. The file itself is kept once, by number.
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]pub struct Clip{pub file:u64,pub video:bool,/// 0 when it is clicked, 1 by itself, 2 with the next click.
    pub how:u8,pub again:bool,/// Not seen while it does not play.
    pub hide:bool,/// Goes on when the slide changes.
    pub across:bool,pub full:bool,/// In percent.
    pub loud:u8,/// Cut off at the start and at the end, in thousandths of a second.
    pub cut:(u32,u32),pub long:u32,/// The file or the cut is another one than in the presentation it came from.
    pub new:bool}
pub const VIDEO:&[(&str,&str)]=&[("mp4","video/mp4"),("m4v","video/mp4"),("mov","video/quicktime"),("wmv","video/x-ms-wmv"),("avi","video/avi"),("mkv","video/x-matroska"),("mpg","video/mpeg"),("mpeg","video/mpeg"),("webm","video/webm"),("3gp","video/3gpp")];
pub const SOUND:&[(&str,&str)]=&[("mp3","audio/mpeg"),("wav","audio/wav"),("m4a","audio/mp4"),("wma","audio/x-ms-wma"),("aac","audio/aac"),("flac","audio/flac"),("aif","audio/aiff"),("aiff","audio/aiff"),("mid","audio/midi"),("midi","audio/midi"),("ogg","audio/ogg")];
pub fn type_of(ext:&str)->&'static str{VIDEO.iter().chain(SOUND).find(|v|v.0==ext).map_or("application/octet-stream",|v|v.1)}
/// Some(true) for a video, Some(false) for a sound.
pub fn sort_of(path:&Path)->Option<bool>{let e=path.extension()?.to_string_lossy().to_lowercase();if VIDEO.iter().any(|v|v.0==e){Some(true)}else if SOUND.iter().any(|v|v.0==e){Some(false)}else{None}}
type Files=HashMap<u64,(Arc<Vec<u8>>,String)>;
fn files()->std::sync::MutexGuard<'static,Files>{static S:OnceLock<Mutex<Files>>=OnceLock::new();S.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner())}
/// Keep a file for as long as the program runs.
pub fn keep(b:Arc<Vec<u8>>,ext:&str)->u64{let mut id=0xcbf29ce484222325u64;for c in b.chunks(8){let mut v=[0u8;8];v[..c.len()].copy_from_slice(c);id=(id^u64::from_le_bytes(v)).wrapping_mul(0x100000001b3).rotate_left(23);}id^=b.len() as u64;files().entry(id).or_insert((b,ext.to_lowercase()));id}
pub fn file(id:u64)->Option<(Arc<Vec<u8>>,String)>{files().get(&id).cloned()}

fn bad(s:&str)->io::Error{io::Error::other(s)}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
/// The function behind a number in the table of an object.
macro_rules! call{($p:expr,$n:expr,($($t:ty),*$(,)?),$($a:expr),*)=>{{let p:P=$p;let f:unsafe extern "system" fn(P,$($t),*)->HR=std::mem::transmute(*(*(p as *const *const usize)).add($n));f(p,$($a),*)}}}
unsafe fn free(p:P){unsafe{if !p.is_null(){let f:unsafe extern "system" fn(P)->u32=std::mem::transmute(*(*(p as *const *const usize)).add(2));f(p);}}}
unsafe fn function(lib:&str,name:&[u8])->Option<unsafe extern "system" fn()->isize>{unsafe{let l=LoadLibraryW(wide(lib).as_ptr());if l.is_null(){None}else{GetProcAddress(l,name.as_ptr())}}}
const NONE:&str="This edition of Windows comes without a media player. Install the Media Feature Pack in the Windows settings.";
const UNKNOWN:&str="Windows cannot play this file. Save it as MP4 or MP3 and insert it again.";
/// A copy that the player can read. Gone when the player is.
struct Copy(PathBuf);
impl Copy{fn new(id:u64)->io::Result<Self>{let (b,e)=file(id).ok_or_else(||bad("The file of this clip is missing."))?;use std::sync::atomic::{AtomicU32,Ordering};static N:AtomicU32=AtomicU32::new(0);let p=std::env::temp_dir().join(format!("office-clip-{}-{}.{}",std::process::id(),N.fetch_add(1,Ordering::Relaxed),if e.chars().all(|c|c.is_ascii_alphanumeric()){&e}else{"bin"}));std::fs::write(&p,&**b)?;Ok(Self(p))}}
impl Drop for Copy{fn drop(&mut self){for _ in 0..20{if std::fs::remove_file(&self.0).is_ok()||!self.0.exists(){return;}std::thread::sleep(std::time::Duration::from_millis(10));}}}
#[repr(C)]#[derive(Clone,Copy)]struct Var{kind:u16,pad:[u16;3],v:i64,w:i64}
const ZERO:GUID=GUID::from_u128(0);
/// One sound or video that plays.
pub struct Player{p:P,_copy:Copy,ready:bool,/// Wants to play as soon as Windows has looked into the file.
    want:bool,going:bool,clip:Clip,pub over:bool}
impl Player{
    /// `h` is the window the picture goes to; none for a sound.
    pub fn new(clip:&Clip,h:HWND)->io::Result<Self>{unsafe{
        CoInitializeEx(std::ptr::null(),COINIT_APARTMENTTHREADED as u32);let f=function("mfplay.dll",b"MFPCreateMediaPlayer\0").ok_or_else(||bad(NONE))?;let make:unsafe extern "system" fn(*const u16,i32,u32,P,HWND,*mut P)->HR=std::mem::transmute(f);
        let copy=Copy::new(clip.file)?;let mut p:P=std::ptr::null_mut();if make(std::ptr::null(),0,0,std::ptr::null_mut(),h,&mut p)<0||p.is_null(){return Err(bad(NONE));}
        let mut s=Self{p,_copy:copy,ready:false,want:false,going:false,clip:clip.clone(),over:false};let name:Vec<u16>={use std::os::windows::ffi::OsStrExt;s._copy.0.as_os_str().encode_wide().chain([0]).collect()};
        let mut item:P=std::ptr::null_mut();if call!(p,14,(*const u16,i32,usize,*mut P),name.as_ptr(),1,0,&mut item)<0||item.is_null(){return Err(bad(UNKNOWN));}
        let mut l=Var{kind:0,pad:[0;3],v:0,w:0};if call!(item,13,(*const GUID,*mut Var),&ZERO,&mut l)>=0{s.clip.long=(l.v/10000).clamp(0,u32::MAX as i64) as u32;}
        if clip.cut!=(0,0){let at=|v:u32|Var{kind:20,pad:[0;3],v:v as i64*10000,w:0};let end=s.clip.long.saturating_sub(clip.cut.1);let none=Var{kind:0,pad:[0;3],v:0,w:0};let (a,b)=(at(clip.cut.0),if clip.cut.1>0&&end>clip.cut.0{at(end)}else{none});call!(item,9,(*const GUID,*const Var,*const GUID,*const Var),&ZERO,&a,&ZERO,&b);}
        let r=call!(p,16,(P,),item);free(item);if r<0{return Err(bad(UNKNOWN));}s.volume(clip.loud);Ok(s)
    }}
    /// 0 nothing yet, 1 stands at the start or the end, 2 plays, 3 waits.
    pub fn state(&self)->u32{unsafe{let mut v=0u32;call!(self.p,13,(*mut u32,),&mut v);v}}
    pub fn play(&mut self){self.want=true;self.over=false;self.step();}
    pub fn pause(&mut self){self.want=false;unsafe{call!(self.p,4,(),);}}
    pub fn toggle(&mut self){if self.want&&!self.over{self.pause();}else{self.play();}}
    pub fn plays(&self)->bool{self.want&&!self.over}
    pub fn volume(&mut self,v:u8){let v=if cfg!(test){0}else{v};unsafe{call!(self.p,20,(f32,),v.min(100) as f32/100.0);}}
    /// Call this about ten times a second.
    pub fn step(&mut self){unsafe{let s=self.state();if s!=0{self.ready=true;}if !self.ready||!self.want||self.over{return;}
        match s{2=>self.going=true,1 if self.going&&!self.clip.again=>{self.over=true;self.going=false;}1|3=>{if self.going&&s==1{self.seek(0);}self.going=false;call!(self.p,3,(),);}_=>{}}}}
    /// Thousandths of a second from the start of what is played, and how long that is.
    pub fn at(&self)->(u32,u32){unsafe{let mut v=Var{kind:0,pad:[0;3],v:0,w:0};call!(self.p,8,(*const GUID,*mut Var),&ZERO,&mut v);let from=self.clip.cut.0;let all=self.clip.long.saturating_sub(from+self.clip.cut.1);if self.over{return(all,all);}(((v.v/10000).max(0) as u32).saturating_sub(from).min(all),all)}}
    pub fn seek(&mut self,ms:u32){let v=Var{kind:20,pad:[0;3],v:(ms as i64+self.clip.cut.0 as i64)*10000,w:0};unsafe{call!(self.p,7,(*const GUID,*const Var),&ZERO,&v);}self.over=false;self.going=false;}
    /// Draw the picture again after the window was covered or changed its size.
    pub fn refresh(&self){unsafe{call!(self.p,32,(),);}}
}
impl Drop for Player{fn drop(&mut self){unsafe{call!(self.p,38,(),);free(self.p);}}}

/// How long a file is, and for a video a picture from it as PNG.
pub fn look(id:u64,video:bool,at:Option<u32>)->io::Result<(u32,Option<Vec<u8>>)>{unsafe{
    CoInitializeEx(std::ptr::null(),COINIT_APARTMENTTHREADED as u32);let start:unsafe extern "system" fn(u32,u32)->HR=std::mem::transmute(function("mfplat.dll",b"MFStartup\0").ok_or_else(||bad(NONE))?);let set:unsafe extern "system" fn(*mut P,u32)->HR=std::mem::transmute(function("mfplat.dll",b"MFCreateAttributes\0").ok_or_else(||bad(NONE))?);let kind:unsafe extern "system" fn(*mut P)->HR=std::mem::transmute(function("mfplat.dll",b"MFCreateMediaType\0").ok_or_else(||bad(NONE))?);
    let open:unsafe extern "system" fn(*const u16,P,*mut P)->HR=std::mem::transmute(function("mfreadwrite.dll",b"MFCreateSourceReaderFromURL\0").ok_or_else(||bad(NONE))?);
    static ON:OnceLock<i32>=OnceLock::new();if *ON.get_or_init(||start(0x20070,1))<0{return Err(bad(NONE));}
    let copy=Copy::new(id)?;let name:Vec<u16>={use std::os::windows::ffi::OsStrExt;copy.0.as_os_str().encode_wide().chain([0]).collect()};let mut a:P=std::ptr::null_mut();set(&mut a,1);if a.is_null(){return Err(bad(NONE));}call!(a,21,(*const GUID,u32),&GUID::from_u128(0xfb394f3d_ccf1_42ee_bbb3_f9b845d5681d),1);
    let mut r:P=std::ptr::null_mut();let e=open(name.as_ptr(),a,&mut r);free(a);if e<0||r.is_null(){return Err(bad(UNKNOWN));}
    struct Free(P);impl Drop for Free{fn drop(&mut self){unsafe{free(self.0);}}}let r=Free(r);
    let mut v=Var{kind:0,pad:[0;3],v:0,w:0};call!(r.0,12,(u32,*const GUID,*mut Var),0xffff_ffff,&GUID::from_u128(0x6c990d33_bb8e_477a_8598_0d5d96fcd88a),&mut v);let long=(v.v/10000).clamp(0,u32::MAX as i64) as u32;if !video{return Ok((long,None));}
    const FIRST:u32=0xffff_fffc;const TYPE:GUID=GUID::from_u128(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f);const SUB:GUID=GUID::from_u128(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5);
    let mut t:P=std::ptr::null_mut();kind(&mut t);let t=Free(t);if t.0.is_null(){return Err(bad(NONE));}call!(t.0,24,(*const GUID,*const GUID),&TYPE,&GUID::from_u128(0x73646976_0000_0010_8000_00aa00389b71));call!(t.0,24,(*const GUID,*const GUID),&SUB,&GUID::from_u128(0x00000016_0000_0010_8000_00aa00389b71));
    if call!(r.0,7,(u32,*const u32,P),FIRST,std::ptr::null(),t.0)<0{return Err(bad(UNKNOWN));}let mut now:P=std::ptr::null_mut();if call!(r.0,6,(u32,*mut P),FIRST,&mut now)<0{return Err(bad(UNKNOWN));}let now=Free(now);
    let mut size=0u64;call!(now.0,8,(*const GUID,*mut u64),&GUID::from_u128(0x1652c33d_d6b2_4012_b834_72030849a37d),&mut size);let (w,h)=((size>>32) as usize,(size&0xffff_ffff) as usize);if w==0||h==0||w*h>40_000_000{return Err(bad(UNKNOWN));}let mut stride=0u32;call!(now.0,7,(*const GUID,*mut u32),&GUID::from_u128(0x644b4e48_1e02_4516_b0eb_c01ca9d49ac6),&mut stride);
    // The first picture is often black. A little later there is more to see.
    let mut best=None;let list:Vec<u32>=match at{Some(v)=>vec![v],None=>vec![0,1000,3000,long/3]};for at in list{if at>0&&at>=long{continue;}if at>0{call!(r.0,8,(*const GUID,*const Var),&ZERO,&Var{kind:20,pad:[0;3],v:at as i64*10000,w:0});}
        for _ in 0..600{let (mut flags,mut time)=(0u32,0i64);let mut s:P=std::ptr::null_mut();if call!(r.0,9,(u32,u32,*mut u32,*mut u32,*mut i64,*mut P),FIRST,0,std::ptr::null_mut(),&mut flags,&mut time,&mut s)<0||flags&2!=0{free(s);break;}if s.is_null(){continue;}let s=Free(s);if time+400_000<at as i64*10000{continue;}
            let mut b:P=std::ptr::null_mut();if call!(s.0,41,(*mut P,),&mut b)<0||b.is_null(){break;}let b=Free(b);let mut d:*mut u8=std::ptr::null_mut();let mut n=0u32;if call!(b.0,3,(*mut *mut u8,*mut u32,*mut u32),&mut d,std::ptr::null_mut(),&mut n)<0{break;}let row=if stride==0{w*4}else{(stride as i32).unsigned_abs() as usize};let up=(stride as i32)<0;
            if row>=w*4&&n as usize>=row*(h-1)+w*4{let data=std::slice::from_raw_parts(d,n as usize);let mut p=vec![255u8;w*h*4];for y in 0..h{let from=if up{h-1-y}else{y}*row;p[y*w*4..(y+1)*w*4].copy_from_slice(&data[from..from+w*4]);}for q in p.chunks_exact_mut(4){q[3]=255;}
                let light=p.chunks_exact(4).step_by(97).map(|q|(q[0] as u32+q[1] as u32+q[2] as u32)/3).fold((0u32,u32::MAX),|m,v|(m.0.max(v),m.1.min(v)));let good=light.0-light.1.min(light.0)>40;if best.is_none()||good{best=Some(p);}if good{call!(b.0,4,(),);let p=best.unwrap();return Ok((long,Some(crate::objects::Pixels{w:w as i32,h:h as i32,data:p}.png(false)?)));}}call!(b.0,4,(),);break;}}
    match best{Some(p)=>Ok((long,Some(crate::objects::Pixels{w:w as i32,h:h as i32,data:p}.png(false)?))),None=>Err(bad(UNKNOWN))}
}}
/// The sign that stands for a sound on a slide.
pub fn speaker()->io::Result<Vec<u8>>{
    const N:i32=256;let mut p=crate::objects::Pixels::new(N,N)?;let inside=|x:f32,y:f32|->Option<bool>{let (a,b)=(x-128.0,y-128.0);if (a*a+b*b).sqrt()>124.0{return None;}
        let body=(60.0..=92.0).contains(&x)&&b.abs()<=24.0;let horn=(92.0..=130.0).contains(&x)&&b.abs()<=24.0+(x-92.0);let (c,d)=(x-118.0,(b/(x-118.0).max(0.01)).abs());let r=(c*c+b*b).sqrt();let wave=c>0.0&&d<1.1&&[40.0,64.0,88.0].iter().any(|v|(r-v).abs()<5.0);Some(body||horn||wave)};
    for y in 0..N{for x in 0..N{let (mut all,mut ink)=(0u32,0u32);for k in 0..16{let q=inside(x as f32+(k%4) as f32/4.0+0.125,y as f32+(k/4) as f32/4.0+0.125);if let Some(w)=q{all+=1;ink+=w as u32;}}let i=((y*N+x)*4) as usize;if all>0{for (j,c) in [0x5b,0x43,0x33].into_iter().enumerate(){p.data[i+j]=((c*(all-ink)+255*ink)/all) as u8;}}p.data[i+3]=(all*255/16) as u8;}}
    p.png(true)
}
pub fn clock(ms:u32)->String{let s=ms/1000;if s>=3600{format!("{}:{:02}:{:02}",s/3600,s/60%60,s%60)}else{format!("{}:{:02}",s/60,s%60)}}
#[cfg(test)]pub mod tests{use super::*;
/// A quiet tone of some length, so that tests need no file from elsewhere.
pub fn tone(ms:u32)->Vec<u8>{let n=8*ms;let mut v=b"RIFF".to_vec();v.extend((36+n).to_le_bytes());v.extend(b"WAVEfmt ");v.extend(16u32.to_le_bytes());v.extend([1,0,1,0]);v.extend(8000u32.to_le_bytes());v.extend(8000u32.to_le_bytes());v.extend([1,0,8,0]);v.extend(b"data");v.extend(n.to_le_bytes());v.extend((0..n).map(|i|if i/10%2==0{124u8}else{132}));v}
#[test]fn a_sound_is_measured_and_played(){let id=keep(Arc::new(tone(700)),"wav");let (long,p)=look(id,false,None).unwrap();assert!((650..=760).contains(&long)&&p.is_none(),"{long}");
    let c=Clip{file:id,loud:100,..Clip::default()};let mut q=Player::new(&c,std::ptr::null_mut()).unwrap();q.play();let from=std::time::Instant::now();let mut most=0;while !q.over&&from.elapsed().as_secs()<8{unsafe{use windows_sys::Win32::UI::WindowsAndMessaging::*;let mut m:MSG=std::mem::zeroed();while PeekMessageW(&mut m,std::ptr::null_mut(),0,0,PM_REMOVE)!=0{DispatchMessageW(&m);}}q.step();most=most.max(q.at().0);std::thread::sleep(std::time::Duration::from_millis(20));}
    assert!(q.over,"it never ended");assert!(most>200,"{most}");let copy=q._copy.0.clone();assert!(copy.exists());drop(q);assert!(!copy.exists(),"the copy is gone");assert!(look(keep(Arc::new(b"nonsense".to_vec()),"mp3"),false,None).is_err());}
}
