//! Pictures of PDF pages, drawn by the PDF component of Windows in a thread of its own.
use std::{collections::VecDeque,ffi::c_void,ptr::{null,null_mut},sync::{Arc,Condvar,Mutex}};
use windows_sys::{core::GUID,Win32::{Foundation::HWND,System::LibraryLoader::{GetProcAddress,LoadLibraryW},UI::WindowsAndMessaging::PostMessageW}};
type P=*mut c_void;
macro_rules! call{($o:expr,$n:expr,($($t:ty),*)$(,$a:expr)*)=>{{let o:P=$o;let f:unsafe extern "system" fn(P$(,$t)*)->i32=std::mem::transmute(*(*(o as *const *const *const c_void)).add($n));f(o$(,$a)*)}}}
const fn id(a:u32,b:u16,c:u16,d:[u8;8])->GUID{GUID{data1:a,data2:b,data3:c,data4:d}}
const STATICS:GUID=id(0x433a0b5f,0xc007,0x4788,[0x90,0xf2,0x08,0x14,0x3d,0x92,0x25,0x99]);const OPTIONS:GUID=id(0x3c98056f,0xb7cf,0x4c29,[0x9a,0x04,0x52,0xd9,0x02,0x67,0xf4,0x25]);const INFO:GUID=id(0x36,0,0,[0xc0,0,0,0,0,0,0,0x46]);const STREAM:GUID=id(0x905a0fe1,0xbc53,0x11df,[0x8c,0x49,0,0x1e,0x4f,0xc6,0x86,0xda]);const CLOSE:GUID=id(0x30d5a829,0x7fa4,0x4026,[0x83,0xbb,0xd7,0x5b,0xae,0x4e,0xa9,0x9e]);const BMP:GUID=id(0x69be8bb4,0xd66d,0x47c8,[0x86,0x5a,0xed,0x15,0x89,0x43,0x37,0x82]);
/// A COM object that is given back when it is no longer used.
struct Own(P);
impl Drop for Own{fn drop(&mut self){unsafe{if !self.0.is_null(){let mut c=null_mut();if call!(self.0,0,(*const GUID,*mut P),&CLOSE,&mut c)>=0&&!c.is_null(){call!(c,6,());call!(c,2,());}call!(self.0,2,());}}}}
struct Winrt{string:unsafe extern "system" fn(*const u16,u32,*mut P)->i32,free:unsafe extern "system" fn(P)->i32,factory:unsafe extern "system" fn(P,*const GUID,*mut P)->i32,make:unsafe extern "system" fn(P,*mut P)->i32,over:unsafe extern "system" fn(P,u32,*const GUID,*mut P)->i32,memory:unsafe extern "system" fn(*const u8,u32)->P}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
unsafe fn find<T:Copy>(dll:&str,name:&[u8])->Option<T>{unsafe{let h=LoadLibraryW(wide(dll).as_ptr());if h.is_null(){return None;}let f=GetProcAddress(h,name.as_ptr())?;assert_eq!(std::mem::size_of::<T>(),std::mem::size_of_val(&f));Some(std::mem::transmute_copy(&f))}}
impl Winrt{
    unsafe fn new()->Option<Self>{unsafe{let start:unsafe extern "system" fn(u32)->i32=find("combase.dll",b"RoInitialize\0")?;start(1);Some(Self{string:find("combase.dll",b"WindowsCreateString\0")?,free:find("combase.dll",b"WindowsDeleteString\0")?,factory:find("combase.dll",b"RoGetActivationFactory\0")?,make:find("combase.dll",b"RoActivateInstance\0")?,over:find("shcore.dll",b"CreateRandomAccessStreamOverStream\0")?,memory:find("shlwapi.dll",b"SHCreateMemStream\0")?})}}
    unsafe fn named<T>(&self,n:&str,f:impl FnOnce(P)->T)->T{unsafe{let mut s=null_mut();let w=wide(n);(self.string)(w.as_ptr(),w.len() as u32-1,&mut s);let v=f(s);(self.free)(s);v}}
}
/// Wait for an asynchronous call of Windows, but not for ever.
unsafe fn wait(op:P)->bool{unsafe{let op=Own(op);let mut i=null_mut();if call!(op.0,0,(*const GUID,*mut P),&INFO,&mut i)<0{return false;}let mut s=0i32;let from=std::time::Instant::now();loop{if call!(i,7,(*mut i32),&mut s)<0||s!=0{break;}if from.elapsed().as_secs()>30{call!(i,9,());break;}std::thread::sleep(std::time::Duration::from_micros(if from.elapsed().as_millis()<20{200}else{2000}));}call!(i,2,());std::mem::forget(op);s==1}}
pub struct Picture{pub w:i32,pub h:i32,/// Rows from the top, four bytes for each point.
    pub bgra:Vec<u8>}
struct Open{doc:Own,_stream:Own}
unsafe fn open(r:&Winrt,b:&[u8])->Option<Open>{unsafe{let m=(r.memory)(b.as_ptr(),b.len() as u32);if m.is_null(){return None;}let m=Own(m);let mut s=null_mut();if (r.over)(m.0,0,&STREAM,&mut s)<0{return None;}let s=Own(s);let mut f=null_mut();if r.named("Windows.Data.Pdf.PdfDocument",|n|(r.factory)(n,&STATICS,&mut f))<0{return None;}let f=Own(f);let mut op=null_mut();if call!(f.0,8,(P,*mut P),s.0,&mut op)<0||op.is_null(){return None;}let ok=wait(op);let op=Own(op);if !ok{return None;}let mut d=null_mut();if call!(op.0,8,(*mut P),&mut d)<0||d.is_null(){return None;}Some(Open{doc:Own(d),_stream:s})}}
#[repr(C)]#[derive(Clone,Copy)]struct Area{x:f32,y:f32,w:f32,h:f32}
unsafe fn draw(r:&Winrt,d:&Open,page:u32,w:u32,h:u32)->Option<Picture>{unsafe{
    let mut p=null_mut();if call!(d.doc.0,6,(u32,*mut P),page,&mut p)<0||p.is_null(){return None;}let p=Own(p);let mut o=null_mut();if r.named("Windows.Data.Pdf.PdfPageRenderOptions",|n|(r.make)(n,&mut o))<0{return None;}let o=Own(o);let mut q=null_mut();if call!(o.0,0,(*const GUID,*mut P),&OPTIONS,&mut q)<0{return None;}let q=Own(q);
    call!(q.0,9,(u32),w);call!(q.0,11,(u32),h);call!(q.0,15,(u8),1);call!(q.0,17,(*const GUID),&BMP);let _=Area{x:0.0,y:0.0,w:0.0,h:0.0};
    let m=(r.memory)(null(),0);if m.is_null(){return None;}let m=Own(m);let mut s=null_mut();if (r.over)(m.0,0,&STREAM,&mut s)<0{return None;}let s=Own(s);let mut op=null_mut();if call!(p.0,7,(P,P,*mut P),s.0,q.0,&mut op)<0||op.is_null(){return None;}let ok=wait(op);let _op=Own(op);if !ok{return None;}
    // What was written, from the start.
    let mut end=0u64;if call!(m.0,5,(i64,u32,*mut u64),0,2,&mut end)<0||end<54||end>1<<30{return None;}call!(m.0,5,(i64,u32,*mut u64),0,0,null_mut());let mut v=vec![0u8;end as usize];let mut n=0u32;let mut at=0usize;while at<v.len(){if call!(m.0,3,(*mut u8,u32,*mut u32),v.as_mut_ptr().add(at),(v.len()-at) as u32,&mut n)<0||n==0{return None;}at+=n as usize;}bitmap(&v)
}}
fn bitmap(v:&[u8])->Option<Picture>{let u=|i:usize|Some(i32::from_le_bytes(v.get(i..i+4)?.try_into().ok()?));if v.get(..2)?!=b"BM"{return None;}let (at,w,h)=(u(10)? as usize,u(18)?,u(22)?);let bits=u16::from_le_bytes(v.get(28..30)?.try_into().ok()?) as usize;if w<=0||h==0||!matches!(bits,24|32){return None;}let up=h>0;let h=h.abs();let line=(w as usize*bits/8+3)/4*4;let mut o=Vec::with_capacity(w as usize*h as usize*4);for y in 0..h as usize{let r=at+line*if up{h as usize-1-y}else{y};let r=v.get(r..r+line)?;if bits==32{o.extend_from_slice(&r[..w as usize*4]);}else{for c in r[..w as usize*3].chunks_exact(3){o.extend_from_slice(&[c[0],c[1],c[2],255]);}}}Some(Picture{w,h,bgra:o})}
/// Draw one page at once, for export and tests.
pub fn picture(pdf:&[u8],page:u32,w:u32,h:u32)->Option<Picture>{let pdf=pdf.to_vec();std::thread::spawn(move||unsafe{let r=Winrt::new()?;let d=open(&r,&pdf)?;draw(&r,&d,page,w,h)}).join().ok()?}
/// How many pages Windows sees, to check what was written.
#[cfg(test)]pub fn count(pdf:&[u8])->Option<u32>{let pdf=pdf.to_vec();std::thread::spawn(move||unsafe{let r=Winrt::new()?;let d=open(&r,&pdf)?;let mut n=0u32;(call!(d.doc.0,7,(*mut u32),&mut n)>=0).then_some(n)}).join().ok()?}
/// `key` says which state of which page this is, so that nothing is drawn twice.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]pub struct Key{pub page:u64,pub version:u64,pub w:u32,pub h:u32}
struct Job{key:Key,pdf:Arc<Vec<u8>>,to:usize,message:u32}
#[derive(Default)]struct Queue{jobs:VecDeque<Job>,done:Vec<(usize,Key,Option<Picture>)>,busy:Vec<(usize,Key)>,started:bool}
static Q:(Mutex<Queue>,Condvar)=(Mutex::new(Queue{jobs:VecDeque::new(),done:Vec::new(),busy:Vec::new(),started:false}),Condvar::new());
fn lock()->std::sync::MutexGuard<'static,Queue>{Q.0.lock().unwrap_or_else(|e|e.into_inner())}
/// Have a page drawn; the window gets the message when it can be fetched. What was asked for last comes first.
pub fn ask(to:HWND,message:u32,key:Key,pdf:impl FnOnce()->Vec<u8>){{let q=lock();if q.busy.contains(&(to as usize,key)){return;}}let pdf=Arc::new(pdf());let mut q=lock();q.busy.push((to as usize,key));q.jobs.push_front(Job{key,pdf,to:to as usize,message});if !q.started{q.started=true;std::thread::spawn(work);}Q.1.notify_one();}
/// Forget what is no longer wanted.
pub fn only(to:HWND,want:&dyn Fn(&Key)->bool){let mut q=lock();let gone:Vec<Key>=q.jobs.iter().filter(|j|j.to==to as usize&&!want(&j.key)).map(|j|j.key).collect();q.jobs.retain(|j|j.to!=to as usize||want(&j.key));for k in gone{q.busy.retain(|b|*b!=(to as usize,k));}}
pub fn fetch(to:HWND)->Vec<(Key,Option<Picture>)>{let mut q=lock();let l=std::mem::take(&mut q.done);let mut o=vec![];for (h,k,p) in l{if h==to as usize{q.busy.retain(|b|*b!=(h,k));o.push((k,p));}else{q.done.push((h,k,p));}}o}
fn work(){unsafe{
    let r=Winrt::new();let mut open_:VecDeque<((u64,u64),Option<Open>)>=VecDeque::new();
    loop{let j=loop{let mut q=lock();if let Some(j)=q.jobs.pop_front(){break j;}drop(Q.1.wait(q));};let k=(j.key.page,j.key.version);
        let p=r.as_ref().and_then(|r|{if !open_.iter().any(|o|o.0==k){open_.push_front((k,open(r,&j.pdf)));open_.truncate(6);}let d=open_.iter().find(|o|o.0==k)?.1.as_ref()?;draw(r,d,0,j.key.w,j.key.h)});
        lock().done.push((j.to,j.key,p));PostMessageW(j.to as HWND,j.message,0,0);}
}}
#[cfg(test)]mod tests{use super::*;
    #[test]fn windows_draws_pages(){
        let mut p=b"%PDF-1.4\n".to_vec();let mut at=vec![];for (i,o) in ["<</Type/Catalog/Pages 2 0 R>>".to_owned(),"<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),"<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R/Annots[5 0 R 7 0 R]>>".into(),"<</Length 31>>stream\n1 0 0 rg 0 50 100 50 re f       \nendstream".into(),"<</Type/Annot/Subtype/Square/Rect[100 0 200 50]/F 4/AP<</N 6 0 R>>>>".into(),"<</Type/XObject/Subtype/Form/BBox[0 0 100 50]/Length 24>>stream\n0 0 1 rg 0 0 100 50 re f\nendstream".into(),"<</Type/Annot/Subtype/Stamp/Rect[100 50 200 100]/F 4/AP<</N 6 0 R>>>>".into()].iter().enumerate(){at.push(p.len());p.extend(format!("{} 0 obj\n{o}\nendobj\n",i+1).bytes());}
        let x=p.len();p.extend(format!("xref\n0 {}\n0000000000 65535 f \n",at.len()+1).bytes());for a in &at{p.extend(format!("{a:010} 00000 n \n").bytes());}p.extend(format!("trailer<</Size {}/Root 1 0 R>>\nstartxref\n{x}\n%%EOF",at.len()+1).bytes());
        let t=std::time::Instant::now();let q=picture(&p,0,200,100).unwrap();println!("{:?}",t.elapsed());let c=|x:usize,y:usize|{let i=(y*q.w as usize+x)*4;[q.bgra[i+2],q.bgra[i+1],q.bgra[i]]};println!("{} {} red {:?} square {:?} stamp {:?} empty {:?}",q.w,q.h,c(20,20),c(150,80),c(150,20),c(20,80));assert_eq!(c(20,20),[255,0,0]);assert_eq!(count(&p),Some(1));assert!(picture(b"no pdf",0,10,10).is_none());
    }
}
