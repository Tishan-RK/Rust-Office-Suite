//! Reads the document aloud with the voices that are part of Windows. Nothing leaves the computer.
//! The word being read is selected, until the reader clicks somewhere else.
use super::*;use std::cell::RefCell;use windows_sys::{core::GUID,Win32::System::Com::*};
pub(super) const TIMER:usize=45;
/// Places in the table of functions of the Windows voice.
const SPEAK:usize=20;const STATUS:usize=22;const RATE:usize=28;const VOLUME:usize=30;
struct Reader{voice:*mut c_void,doc:HWND,from:i32,/// The word selected last; None once the reader chose another place.
    word:Option<(i32,i32)>}
impl Reader{unsafe fn slot(&self,n:usize)->*const c_void{unsafe{*(*(self.voice as *const *const *const c_void)).add(n)}}
    unsafe fn speak(&self,t:*const u16,flags:u32)->i32{unsafe{let f:unsafe extern "system" fn(*mut c_void,*const u16,u32,*mut u32)->i32=std::mem::transmute(self.slot(SPEAK));f(self.voice,t,flags,null_mut())}}
    /// Whether it still reads, and the word it is at.
    unsafe fn at(&self)->Option<(i32,i32)>{unsafe{let f:unsafe extern "system" fn(*mut c_void,*mut u32,*mut *mut u16)->i32=std::mem::transmute(self.slot(STATUS));let mut v=[0u32;32];let r=f(self.voice,v.as_mut_ptr(),null_mut());(r>=0&&v[3]&1==0).then_some((v[4] as i32,v[5] as i32))}}}
impl Drop for Reader{fn drop(&mut self){unsafe{self.speak(null(),1|2);let f:unsafe extern "system" fn(*mut c_void)->u32=std::mem::transmute(self.slot(2));f(self.voice);}}}
thread_local!{static NOW:RefCell<Option<Reader>>=const{RefCell::new(None)};}
/// What can be spoken, with every place kept: signs of tables and objects become pauses.
fn spoken(raw:&[u16])->Vec<u16>{raw.iter().map(|&u|match u{13|10=>u,7=>b',' as u16,0..=31|0x2610..=0x2612|0xfff9..=0xffff=>32,_=>u}).chain([0]).collect()}
pub(super) fn reading(h:HWND)->bool{NOW.with(|n|n.borrow().as_ref().is_some_and(|r|r.doc==h))}
pub(super) unsafe fn stop(h:HWND){unsafe{if reading(h){KillTimer(h,TIMER);drop(NOW.with(|n|n.borrow_mut().take()));}}}
/// `rate` goes from -10 to 10.
pub(super) unsafe fn start(hwnd:HWND,s:&mut State,rate:i32,volume:u16)->io::Result<()>{unsafe{
    let bad=|t:&str|io::Error::other(t.to_owned());drop(NOW.with(|n|n.borrow_mut().take()));let raw=raw_units(s.edit)?;let r=selection(s.edit);let (mut a,b)=(r.min.max(0) as usize,if r.max>r.min{r.max as usize}else{raw.len()});let b=b.min(raw.len());
    // Begin with the whole word at the cursor.
    if r.min==r.max{while a>0&&a<=raw.len()&&char::from_u32(raw[a-1] as u32).is_some_and(char::is_alphanumeric){a-=1;}}
    let text=spoken(raw.get(a..b).unwrap_or(&[]));if !text.iter().any(|&u|u>32&&u!=b',' as u16){return Err(bad("There is no text after the cursor to read."));}
    let class=GUID::from_u128(0x96749377_3391_11d2_9ee3_00c04f797396);let face=GUID::from_u128(0x6c44df74_72b9_4992_a1ec_ef996e0422d4);let mut voice=null_mut();
    if CoCreateInstance(&class,null_mut(),CLSCTX_ALL,&face,&mut voice)<0||voice.is_null(){return Err(bad("Windows has no voice to read with. Add one in Windows Settings under Time & language, Speech."));}
    let q=Reader{voice,doc:hwnd,from:a as i32,word:Some((r.min,r.max))};let set:unsafe extern "system" fn(*mut c_void,i32)->i32=std::mem::transmute(q.slot(RATE));set(voice,rate);let loud:unsafe extern "system" fn(*mut c_void,u16)->i32=std::mem::transmute(q.slot(VOLUME));loud(voice,volume);
    // 1: do not wait, 16: the text is not markup.
    if q.speak(text.as_ptr(),1|16)<0{return Err(bad("Windows could not read this aloud. Check the sound output."));}
    NOW.with(|n|*n.borrow_mut()=Some(q));SetTimer(hwnd,TIMER,90,None);std::result::Result::Ok(())
}}
/// Follow the voice.
pub(super) unsafe fn tick(hwnd:HWND,s:&mut State){unsafe{
    if !reading(hwnd){KillTimer(hwnd,TIMER);return;}let Some(at)=NOW.with(|n|n.borrow().as_ref().and_then(|r|r.at())) else{stop(hwnd);s.status="Finished reading.".into();InvalidateRect(hwnd,null(),0);return;};
    let next=NOW.with(|n|{let mut n=n.borrow_mut();let r=n.as_mut()?;let q=selection(s.edit);let word=(r.from+at.0,r.from+at.0+at.1);if r.word!=Some((q.min,q.max))||s.dirty&&word.1>pages::text_length(s.edit){r.word=None;return None;}(at.1>0&&r.word!=Some(word)).then(||{r.word=Some(word);word})});
    if let Some((a,b))=next{select_range(s.edit,a,b);pages::sync(hwnd,s,true);let q=selection(s.edit);NOW.with(|n|if let Some(r)=n.borrow_mut().as_mut(){r.word=Some((q.min,q.max));});}
}}
pub(super) unsafe fn button(hwnd:HWND,s:&mut State){unsafe{
    if reading(hwnd){stop(hwnd);s.status="Stopped reading.".into();InvalidateRect(hwnd,null(),0);return;}
    let Some(n)=dropdown::simple(hwnd,&["Read at normal speed","Read slowly","Read fast","Read very fast"],None,Some(Cmd::Aloud)) else{return};
    s.status=match start(hwnd,s,[0,-4,3,6][n],100){std::result::Result::Ok(())=>"Reading aloud. Choose Stop reading to end it.".into(),Err(e)=>e.to_string()};InvalidateRect(hwnd,null(),0);
}}
#[cfg(test)]mod tests{use super::*;
/// Without a sound: the volume is 0.
#[test]fn the_voice_follows_the_words(){unsafe{
    assert_eq!(spoken(&[65,7,65532,13]),[65,44,32,13,0]);
    CoInitializeEx(null_mut(),COINIT_APARTMENTTHREADED as u32);let h=create(null_mut(),false,None,false);let p=tabs::state(h);let s=&mut *p;blank(s);load_document(s.edit,&Document::from_text("First words here.\nThen some more words to read.")).unwrap();s.pages.clear();ensure_pages(s);layout(h,s);
    select_range(s.edit,8,8);s.dirty=false;if let Err(e)=start(h,s,10,0){eprintln!("no voice on this computer: {e}");DestroyWindow(h);return;}assert!(reading(h));let mut seen=vec![];
    for _ in 0..300{let mut m:MSG=std::mem::zeroed();while PeekMessageW(&mut m,null_mut(),0,0,PM_REMOVE)!=0{DispatchMessageW(&m);}if !reading(h){break;}let r=selection(s.edit);if r.max>r.min&&seen.last()!=Some(&(r.min,r.max)){seen.push((r.min,r.max));}std::thread::sleep(std::time::Duration::from_millis(20));}
    let raw=raw_units(s.edit).unwrap();let words:Vec<String>=seen.iter().map(|v|String::from_utf16_lossy(&raw[v.0 as usize..v.1 as usize])).collect();eprintln!("{words:?}");assert!(!reading(h)&&s.status=="Finished reading.");assert!(words.iter().all(|w|w.chars().all(|c|c.is_alphanumeric()||".,".contains(c))),"{words:?}");assert!(seen.iter().all(|v|v.0>=6),"starts at the word with the cursor");assert!(!s.dirty);
    // A click elsewhere keeps the voice but leaves the cursor alone; closing ends it.
    select_range(s.edit,0,0);start(h,s,-10,0).unwrap();select_range(s.edit,3,3);tick(h,s);tick(h,s);let r=selection(s.edit);assert_eq!((r.min,r.max),(3,3));assert!(reading(h));DestroyWindow(h);assert!(!reading(h));
}}}
